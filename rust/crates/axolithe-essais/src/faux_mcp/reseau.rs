//! Le faux serveur sur HTTP, à une adresse de cet ordinateur : chaque message est un `POST` à lui seul, ses en-têtes sont
//! vérifiés un par un.

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use base64::Engine as _;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

use super::Caractere;
use super::outils::{Effet, entetes_attendus};
use super::regles::{MODELE, PING, Regles, Suite, reussite};
use super::tuyau::{aussitot, avancement};

const SESSION: &str = "session-d-essai";
const CLE: &str = "Bearer cle-d-essai";

struct Commun {
    regles: Mutex<Regles>,
    violations: Mutex<Vec<String>>,
    /// Ce qui a été demandé, dans l'ordre : `POST tools/list`, `DELETE`.
    vues: Mutex<Vec<String>>,
    /// Les demandes dont le client a fermé la connexion avant la réponse.
    quittees: Mutex<u32>,
    /// Les demandes que la session a encore devant elle (`oublieuse`).
    reste: Mutex<u32>,
}

/// Le faux serveur MCP sur HTTP ; lâché, il s'arrête.
pub struct FauxMcp {
    pub adresse: String,
    commun: Arc<Commun>,
    tache: JoinHandle<()>,
}

impl Drop for FauxMcp {
    fn drop(&mut self) {
        self.tache.abort();
    }
}

fn tenir<T>(verrou: &Mutex<T>) -> MutexGuard<'_, T> {
    verrou.lock().unwrap_or_else(PoisonError::into_inner)
}

impl FauxMcp {
    /// `mots` : son caractère, comme `AXOLITHE_FAUX_MCP`.
    pub async fn ouvrir(mots: &str) -> io::Result<FauxMcp> {
        let caractere = Caractere::lire(mots).map_err(io::Error::other)?;
        let ecoute = TcpListener::bind(("127.0.0.1", 0)).await?;
        let adresse = format!("http://{}/mcp", ecoute.local_addr()?);
        let commun = Arc::new(Commun {
            regles: Mutex::new(Regles::new(caractere, true)),
            violations: Mutex::default(),
            vues: Mutex::default(),
            quittees: Mutex::default(),
            reste: Mutex::new(3),
        });
        let tache = tokio::spawn({
            let commun = commun.clone();
            async move {
                while let Ok((client, _)) = ecoute.accept().await {
                    let commun = commun.clone();
                    tokio::spawn(async move {
                        // Une connexion coupée par le client n'est pas une faute.
                        let _ = servir(client, &commun).await;
                    });
                }
            }
        });
        Ok(FauxMcp { adresse, commun, tache })
    }

    /// Ce que le client a fait contre la règle.
    pub fn violations(&self) -> Vec<String> {
        tenir(&self.commun.violations).clone()
    }

    pub fn vues(&self) -> Vec<String> {
        tenir(&self.commun.vues).clone()
    }

    pub fn quittees(&self) -> u32 {
        *tenir(&self.commun.quittees)
    }
}

struct Recue {
    verbe: String,
    chemin: String,
    entetes: HashMap<String, String>,
    corps: Vec<u8>,
}

impl Recue {
    fn entete(&self, nom: &str) -> &str {
        self.entetes.get(nom).map_or("", String::as_str)
    }
}

async fn lire(flux: &mut BufReader<TcpStream>) -> io::Result<Option<Recue>> {
    let mut ligne = String::new();
    if flux.read_line(&mut ligne).await? == 0 {
        return Ok(None);
    }
    let mut mots = ligne.split_whitespace().map(str::to_owned);
    let (verbe, chemin) = (mots.next().unwrap_or_default(), mots.next().unwrap_or_default());
    let mut entetes = HashMap::new();
    loop {
        let mut ligne = String::new();
        if flux.read_line(&mut ligne).await? == 0 || ligne.trim().is_empty() {
            break;
        }
        if let Some((nom, valeur)) = ligne.split_once(':') {
            entetes.insert(nom.trim().to_ascii_lowercase(), valeur.trim().to_owned());
        }
    }
    let longueur = entetes.get("content-length").and_then(|n| n.parse().ok()).unwrap_or(0);
    let mut corps = vec![0; longueur];
    flux.read_exact(&mut corps).await?;
    Ok(Some(Recue {
        verbe,
        chemin,
        entetes,
        corps,
    }))
}

async fn repondre(flux: &mut BufReader<TcpStream>, statut: u16, plus: &str, corps: &str) -> io::Result<()> {
    let genre = if corps.is_empty() {
        ""
    } else {
        "Content-Type: application/json\r\n"
    };
    let tete = format!(
        "HTTP/1.1 {statut} X\r\n{genre}{plus}Content-Length: {}\r\n\r\n",
        corps.len()
    );
    flux.write_all(tete.as_bytes()).await?;
    flux.write_all(corps.as_bytes()).await?;
    flux.flush().await
}

/// La valeur d'un en-tête recopié du corps, dépliée de son `=?base64?…?=`.
fn dite(valeur: &str) -> Option<String> {
    let Some(codee) = valeur
        .strip_prefix("=?base64?")
        .and_then(|reste| reste.strip_suffix("?="))
    else {
        return Some(valeur.to_owned());
    };
    let octets = base64::engine::general_purpose::STANDARD.decode(codee).ok()?;
    String::from_utf8(octets).ok()
}

/// Ce que les en-têtes d'un `POST` ont de faux.
fn fautes_d_entetes(recue: &Recue, message: &Value, regles: &Regles) -> Option<String> {
    if !recue.entete("content-type").starts_with("application/json") {
        return Some("Content-Type n'est pas application/json".into());
    }
    let accepte = recue.entete("accept");
    if !accepte.contains("application/json") || !accepte.contains("text/event-stream") {
        return Some(format!("Accept doit nommer les deux types : {accepte}"));
    }
    if Regles::est_moderne(message) {
        let version = &message["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"];
        if recue.entete("mcp-protocol-version") != version.as_str().unwrap_or_default() {
            return Some("MCP-Protocol-Version n'est pas la version du corps".into());
        }
        if recue.entete("mcp-method") != message["method"].as_str().unwrap_or_default() {
            return Some("Mcp-Method n'est pas la méthode du corps".into());
        }
        if recue.entetes.contains_key("mcp-session-id") {
            return Some("une session chez un serveur moderne".into());
        }
        if message["method"] == "tools/call" {
            let nom = message["params"]["name"].as_str().unwrap_or_default();
            if dite(recue.entete("mcp-name")).as_deref() != Some(nom) {
                return Some(format!(
                    "Mcp-Name n'est pas le nom du corps : {}",
                    recue.entete("mcp-name")
                ));
            }
            let attendus = entetes_attendus(nom, &message["params"]["arguments"]);
            for (entete, valeur) in &attendus {
                if dite(recue.entete(entete)).as_deref() != Some(valeur) {
                    return Some(format!(
                        "{entete} devrait dire {valeur}, et dit {}",
                        recue.entete(entete)
                    ));
                }
            }
            let donnes = recue.entetes.keys().filter(|nom| nom.starts_with("mcp-param-")).count();
            if donnes != attendus.len() {
                return Some("un en-tête Mcp-Param- de trop".into());
            }
        }
        return None;
    }
    if message["method"] == "initialize" {
        let session = recue.entetes.contains_key("mcp-session-id");
        return session.then(|| "« initialize » avec une session".into());
    }
    (regles.est_prete() && recue.entete("mcp-protocol-version").is_empty())
        .then(|| "MCP-Protocol-Version manque après la poignée de main".into())
}

async fn servir(client: TcpStream, commun: &Commun) -> io::Result<()> {
    let mut flux = BufReader::new(client);
    while let Some(recue) = lire(&mut flux).await? {
        let (caractere, prete) = {
            let regles = tenir(&commun.regles);
            (regles.caractere.clone(), regles.est_prete())
        };
        if caractere.pas_mcp || recue.chemin != "/mcp" {
            repondre(&mut flux, 404, "", "").await?;
            continue;
        }
        if caractere.cle && recue.entete("authorization") != CLE {
            let ou = "WWW-Authenticate: Bearer resource_metadata=\"https://exemple.test/.well-known/oauth-protected-resource\"\r\n";
            repondre(&mut flux, 401, ou, "").await?;
            continue;
        }
        let fausse_session = prete && recue.entete("mcp-session-id") != SESSION;
        if recue.verbe != "POST" {
            tenir(&commun.vues).push(recue.verbe.clone());
            if recue.verbe == "DELETE" && caractere.ancienne && !fausse_session {
                tenir(&commun.regles).oublier();
                repondre(&mut flux, 200, "", "").await?;
            } else {
                repondre(&mut flux, 405, "", "").await?;
            }
            continue;
        }
        let Ok(message) = serde_json::from_slice::<Value>(&recue.corps) else {
            faute(&mut flux, commun, "le corps n'est pas du JSON".into()).await?;
            continue;
        };
        let methode = message["method"].as_str().unwrap_or("(réponse)").to_owned();
        tenir(&commun.vues).push(format!("POST {methode}"));
        let entetes = fautes_d_entetes(&recue, &message, &tenir(&commun.regles));
        if let Some(quoi) = entetes {
            faute(&mut flux, commun, quoi).await?;
            continue;
        }
        let ancienne = !Regles::est_moderne(&message) && methode != "initialize";
        if ancienne && !recue.entete("mcp-session-id").is_empty() && caractere.oublieuse {
            let oubliee = {
                let mut reste = tenir(&commun.reste);
                let oubliee = *reste == 0;
                *reste = reste.saturating_sub(1);
                oubliee
            };
            if oubliee {
                // « after which it MUST respond to requests containing that session ID with HTTP 404 »
                tenir(&commun.regles).oublier();
                *tenir(&commun.reste) = u32::MAX;
                repondre(&mut flux, 404, "", "").await?;
                continue;
            }
        }
        if ancienne && fausse_session {
            repondre(&mut flux, 400, "", "").await?;
            continue;
        }
        let suite = tenir(&commun.regles).recevoir(&message);
        match suite {
            Suite::Rien | Suite::Annuler(_) => repondre(&mut flux, 202, "", "").await?,
            Suite::Ouvrir(reponse) => {
                let session = format!("Mcp-Session-Id: {SESSION}\r\n");
                repondre(&mut flux, 200, &session, &reponse.to_string()).await?;
            }
            Suite::Repondre(reponse, statut) => repondre(&mut flux, statut, "", &reponse.to_string()).await?,
            Suite::Mourir => return Ok(()),
            Suite::Faute(quoi) => faute(&mut flux, commun, quoi).await?,
            Suite::Outil {
                id,
                jeton,
                moderne,
                effet,
            } => {
                if effet == Effet::Mourir {
                    tenir(&commun.regles).en_cours.remove(&id.to_string());
                    return Ok(());
                }
                outil(&mut flux, commun, &caractere, &id, jeton.as_ref(), moderne, &effet).await?;
            }
        }
    }
    Ok(())
}

/// Une faute du client : notée, et dite par un refus.
async fn faute(flux: &mut BufReader<TcpStream>, commun: &Commun, quoi: String) -> io::Result<()> {
    tenir(&commun.violations).push(quoi);
    repondre(flux, 400, "", "").await
}

/// Un événement du flux. Une fois sur deux, les données tiennent sur plusieurs lignes `data:`, comme la norme le permet.
async fn evenement(flux: &mut BufReader<TcpStream>, message: &Value) -> io::Result<()> {
    let texte = message.to_string();
    let (debut, fin) = texte.split_at(1);
    let bloc = format!(": je suis là\r\nevent: message\r\ndata: {debut}\r\ndata: {fin}\r\n\r\n");
    flux.write_all(bloc.as_bytes()).await?;
    flux.flush().await
}

async fn outil(
    flux: &mut BufReader<TcpStream>,
    commun: &Commun,
    caractere: &Caractere,
    id: &Value,
    jeton: Option<&Value>,
    moderne: bool,
    effet: &Effet,
) -> io::Result<()> {
    let reponses = tenir(&commun.regles).reponses.clone();
    let prete = aussitot(id, moderne, effet, &reponses, 0);
    if let (Some(reponse), false) = (&prete, caractere.flux) {
        tenir(&commun.regles).en_cours.remove(&id.to_string());
        return repondre(flux, 200, "", &reponse.to_string()).await;
    }
    flux.write_all(b"HTTP/1.1 200 X\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n")
        .await?;
    if caractere.bavarde && !moderne {
        evenement(flux, &json!({"jsonrpc": "2.0", "id": PING, "method": "ping"})).await?;
        evenement(
            flux,
            &json!({"jsonrpc": "2.0", "id": MODELE, "method": "sampling/createMessage", "params": {}}),
        )
        .await?;
        // Ses réponses viennent chacune dans un `POST` à elle.
        for _ in 0..200 {
            if tenir(&commun.regles).reponses.len() >= 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
    let reponse = match effet {
        Effet::Tarder { ms, avis, texte } => {
            for fait in 0..=*avis {
                attendre_ou_partir(flux, commun, Duration::from_millis(ms / (avis + 1))).await?;
                if let (Some(jeton), true) = (jeton, fait < *avis) {
                    evenement(flux, &avancement(jeton, fait + 1, *avis)).await?;
                }
            }
            reussite(id, json!({"content": [{"type": "text", "text": texte}]}), moderne)
        }
        Effet::SeTaire => {
            attendre_ou_partir(flux, commun, Duration::from_secs(300)).await?;
            return Ok(());
        }
        Effet::DireLesReponses => {
            let reponses = tenir(&commun.regles).reponses.clone();
            let Some(reponse) = aussitot(id, moderne, effet, &reponses, 0) else {
                return Ok(());
            };
            reponse
        }
        Effet::Rendre(_)
        | Effet::Demander
        | Effet::Erreur(..)
        | Effet::Mourir
        | Effet::DireLEnfant
        | Effet::Joindre(_) => {
            let Some(reponse) = prete else { return Ok(()) };
            reponse
        }
    };
    tenir(&commun.regles).en_cours.remove(&id.to_string());
    evenement(flux, &reponse).await?;
    // « The final JSON-RPC response SHOULD terminate the stream. »
    flux.shutdown().await?;
    Err(io::Error::other("le flux est fini"))
}

/// Attend `duree` ; le client parti avant est compté, et sa demande lâchée.
async fn attendre_ou_partir(flux: &mut BufReader<TcpStream>, commun: &Commun, duree: Duration) -> io::Result<()> {
    let mut rien = [0; 1];
    tokio::select! {
        () = tokio::time::sleep(duree) => Ok(()),
        lu = flux.read(&mut rien) => {
            let _ = lu;
            *tenir(&commun.quittees) += 1;
            Err(io::Error::other("le client est parti"))
        }
    }
}
