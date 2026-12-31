//! Un bloc s'ajoute, sert et se retire sans redémarrer ; qui l'avait avant ne voit rien changer.

// Les aides ci-dessous sont des essais elles aussi : leurs `unwrap` font échouer l’essai qui les appelle.
#![cfg(test)]

use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use axolithe_core::chemins::Dossiers;
use axolithe_essais::{AU_PLUS, attendre_que};
use axolithe_server::blocs::pieces::Fausse;
use axolithe_server::{ChoixCoffre, Lance, Options, lancer};
use axolithe_store::Base;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const CONV: &str = "11111111-2222-4333-8444-555555555555";
const OUTIL: &str = "add_to_axolithe";

struct Instance {
    lance: Lance,
    donnees: axolithe_essais::Dossier,
    public: axolithe_essais::Dossier,
}

fn options(donnees: &Path, public: &Path) -> Options {
    Options {
        port: 0,
        dossiers: Dossiers::depuis(donnees.to_path_buf(), None, public.to_path_buf()),
        coffre: ChoixCoffre::Memoire,
        controle: Default::default(),
    }
}

impl Instance {
    /// Une installation neuve ; il lui manque `octets` de Python, prêts en un instant (ou en échec avec les mots de `rate`).
    async fn neuve(octets: u64, rate: Option<&str>) -> Instance {
        let [donnees, public] = [0; 2].map(|_| axolithe_essais::dossier().unwrap());
        std::fs::write(public.path().join("index.html"), "<!doctype html>").unwrap();
        let lance = lancer(options(donnees.path(), public.path())).await.unwrap();
        let piece = Fausse::new(octets, Duration::from_millis(500), rate.map(str::to_string));
        lance.etat.blocs.poser_une_piece("python", Arc::new(piece));
        Instance { lance, donnees, public }
    }

    /// Fermée puis rouverte sur les mêmes données.
    async fn rouverte(self) -> Instance {
        let Instance { lance, donnees, public } = self;
        fermer(lance).await;
        let lance = lancer(options(donnees.path(), public.path())).await.unwrap();
        Instance { lance, donnees, public }
    }

    async fn demander(&self, ligne: &str, corps: Option<Value>) -> (u16, Value) {
        let corps = corps.map(|corps| corps.to_string()).unwrap_or_default();
        let mut flux = TcpStream::connect(self.lance.adresse).await.unwrap();
        let demande = format!(
            "{ligne} HTTP/1.1\r\nConnection: close\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\n\
             Content-Type: application/json\r\nX-Axolithe-Tab: onglet-1\r\nContent-Length: {}\r\n\r\n{corps}",
            self.lance.adresse.port(),
            self.lance.etat.jeton,
            corps.len()
        );
        flux.write_all(demande.as_bytes()).await.unwrap();
        let mut octets = Vec::new();
        tokio::time::timeout(AU_PLUS, flux.read_to_end(&mut octets))
            .await
            .unwrap()
            .unwrap();
        let texte = String::from_utf8_lossy(&octets).into_owned();
        let (tete, corps) = texte.split_once("\r\n\r\n").unwrap();
        let statut = tete.split(' ').nth(1).unwrap().parse().unwrap();
        (statut, serde_json::from_str(corps).unwrap_or(Value::Null))
    }

    async fn poster(&self, chemin: &str, corps: Value) -> Value {
        let (statut, dit) = self.demander(&format!("POST {chemin}"), Some(corps)).await;
        assert!((200..300).contains(&statut), "{chemin} : {statut} {dit}");
        dit
    }

    async fn lire(&self, chemin: &str) -> Value {
        self.demander(&format!("GET {chemin}"), None).await.1
    }

    /// Le premier bloc, tel que la page le lit.
    async fn bloc(&self) -> Value {
        self.lire("/api/blocs").await["blocs"][0].clone()
    }

    async fn attendre_l_etat(&self, voulu: &str) -> Value {
        attendre_que(voulu, async || {
            let bloc = self.bloc().await;
            if bloc["etat"] == voulu {
                Ok(bloc)
            } else {
                Err(bloc.to_string())
            }
        })
        .await
    }

    /// Une création demandée à la main, sans proposition : refusée de toute façon, mais pas pour la même raison sans bloc.
    async fn creer(&self) -> Value {
        self.demander("POST /api/tools/execute", Some(json!({}))).await.1
    }

    async fn retirer(&self) -> (u16, Value) {
        self.demander("POST /api/blocs/retirer", Some(json!({ "id": "studio" })))
            .await
    }
}

async fn fermer(lance: Lance) {
    lance.etat.arret.annuler();
    tokio::time::timeout(AU_PLUS, lance.fini).await.unwrap().unwrap();
}

/// Ce que chaque demande au modèle lui a donné : ses outils, et ses messages.
type Vues = Arc<Mutex<Vec<Value>>>;

/// Un faux service « compatible OpenAI » : il propose le bloc tant que son outil est offert et que rien n'y a répondu, sinon il répond.
fn faux_service() -> (String, Vues, mpsc::Receiver<()>) {
    let ecoute = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let base = format!("http://{}/v1", ecoute.local_addr().unwrap());
    let (vues, (dire, dit)) = (Vues::default(), mpsc::channel());
    let gardees = vues.clone();
    std::thread::spawn(move || {
        for client in ecoute.incoming() {
            let (mut client, mut lu, mut morceau) = (client.unwrap(), Vec::new(), [0; 16 * 1024]);
            let corps = loop {
                let fin = lu.windows(4).position(|suite: &[u8]| suite == b"\r\n\r\n");
                if let Some(fin) = fin {
                    let tete = String::from_utf8_lossy(&lu[..fin]).to_lowercase();
                    let longueur: usize = tete
                        .lines()
                        .find_map(|ligne| ligne.strip_prefix("content-length:")?.trim().parse().ok())
                        .unwrap_or(0);
                    if let Some(corps) = lu.get(fin + 4..fin + 4 + longueur) {
                        break corps.to_vec();
                    }
                }
                match client.read(&mut morceau) {
                    Ok(n) if n > 0 => lu.extend_from_slice(&morceau[..n]),
                    _ => break Vec::new(),
                }
            };
            let demande: Value = serde_json::from_slice(&corps).unwrap_or_default();
            let messages = demande["messages"].as_array().cloned().unwrap_or_default();
            let du_tour = messages.iter().any(|m| m.to_string().contains("une image de lynx"));
            if du_tour && demande["stream"] == true {
                gardees.lock().unwrap().push(demande.clone());
            }
            let propose = du_tour
                && outils(&demande).contains(&OUTIL.to_string())
                && !messages.iter().any(|m| m["role"] == "tool");
            let (delta, fin) = if propose {
                let _ = dire.send(());
                let appel = json!({"index": 0, "id": "call_bloc", "type": "function",
                    "function": {"name": OUTIL, "arguments": "{\"part\":\"studio\"}"}});
                (json!({"role": "assistant", "tool_calls": [appel]}), "tool_calls")
            } else {
                (json!({"role": "assistant", "content": "C’est noté."}), "stop")
            };
            let (nature, reponse) = if demande["stream"] == true {
                let morceau = json!({"choices": [{"index": 0, "delta": delta, "finish_reason": null}]});
                let fin = json!({"choices": [{"index": 0, "delta": {}, "finish_reason": fin}]});
                (
                    "text/event-stream",
                    format!("data: {morceau}\n\ndata: {fin}\n\ndata: [DONE]\n\n"),
                )
            } else {
                let choix = json!({"choices": [{"index": 0, "message": delta, "finish_reason": fin}]});
                ("application/json", choix.to_string())
            };
            let _ = write!(
                client,
                "HTTP/1.1 200 OK\r\nContent-Type: {nature}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{reponse}",
                reponse.len()
            );
        }
    });
    (base, vues, dit)
}

fn outils(demande: &Value) -> Vec<String> {
    let outils = demande["tools"].as_array().into_iter().flatten();
    outils
        .filter_map(|outil| Some(outil.pointer("/function/name")?.as_str()?.to_string()))
        .collect()
}

/// Demande une image ; rend le tour qui attend, sa demande telle que la page la reçoit.
async fn demander_une_image(instance: &Instance, service: &str) -> (String, Value) {
    let connexion = json!({ "preset": "custom", "name": "Essai", "baseUrl": service, "model": "essai", "key": "essai", "vision": true });
    let id = instance.poster("/api/remote/save", connexion).await["saved"]["id"].clone();
    instance.poster("/api/remote/select", json!({ "id": id })).await;
    let message = json!({ "role": "user", "content": "Fais-moi une image de lynx." });
    let demande = json!({ "conversationId": CONV, "project": "inbox", "message": message });
    let tour = instance.poster("/api/tours", demande).await;
    let tour = tour["id"].as_str().or(tour["tour"]["id"].as_str()).unwrap().to_string();
    let attente = attendre_que("la carte du bloc", async || {
        let vu = instance.lire(&format!("/api/tours/{tour}")).await;
        let attente = [&vu["attente"], &vu["tour"]["attente"]]
            .into_iter()
            .find(|une| une["kind"] == "bloc")
            .cloned();
        attente.ok_or_else(|| vu.to_string())
    })
    .await;
    (tour, attente)
}

async fn la_reponse(instance: &Instance) -> String {
    attendre_que("la réponse gardée", async || {
        let gardee = instance.lire(&format!("/api/history/{CONV}")).await.to_string();
        if gardee.contains("C’est noté.") {
            Ok(gardee)
        } else {
            Err(gardee)
        }
    })
    .await
}

/// Celle qui a déjà le Studio, écrite par une version qui ne connaissait pas les blocs : rien ne lui est proposé, rien ne se
/// télécharge, et tout ce qui créait crée encore.
#[tokio::test(flavor = "multi_thread")]
async fn une_installation_d_avant_garde_son_studio_sans_rien_voir() {
    let instance = Instance::neuve(0, None).await;
    assert_eq!(instance.bloc().await["etat"], "absent");
    let Instance { lance, donnees, public } = instance;
    fermer(lance).await;
    Base::ouvrir(&donnees.path().join("axolithe.sqlite"))
        .unwrap()
        .tenir()
        .execute("DELETE FROM reglages WHERE cle = 'blocs'", [])
        .unwrap();
    let lance = lancer(options(donnees.path(), public.path())).await.unwrap();
    // Python lui manque peut-être : rien ne se prépare pour autant.
    lance
        .etat
        .blocs
        .poser_une_piece("python", Arc::new(Fausse::new(2_000, Duration::ZERO, None)));
    let instance = Instance { lance, donnees, public };
    let vue = instance.lire("/api/blocs").await;
    assert_eq!(vue["blocs"][0]["etat"], "present");
    assert_eq!(vue["pieces"]["python"]["part"], Value::Null);
    assert_eq!(instance.lire("/api/bootstrap").await["blocs"], vue);
    let (service, vues, _) = faux_service();
    let connexion = json!({ "preset": "custom", "name": "Essai", "baseUrl": service, "model": "essai", "key": "essai", "vision": true });
    let id = instance.poster("/api/remote/save", connexion).await["saved"]["id"].clone();
    instance.poster("/api/remote/select", json!({ "id": id })).await;
    let message = json!({ "role": "user", "content": "Fais-moi une image de lynx." });
    instance
        .poster(
            "/api/tours",
            json!({ "conversationId": CONV, "project": "inbox", "message": message }),
        )
        .await;
    la_reponse(&instance).await;
    // Le modèle ne lit rien de l'outil qui propose un bloc.
    assert!(!outils(&vues.lock().unwrap()[0]).contains(&OUTIL.to_string()));
    assert_ne!(instance.creer().await["code"], "bloc-absent");
    // Et elle reste ainsi au lancement suivant.
    let instance = instance.rouverte().await;
    assert_eq!(instance.bloc().await["etat"], "present");
    fermer(instance.lance).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn un_bloc_s_ajoute_se_retire_et_revient_sans_redemarrer() {
    let instance = Instance::neuve(2_000, Some("La connexion s’est coupée.")).await;
    let bloc = instance.bloc().await;
    assert_eq!((&bloc["etat"], &bloc["octets"]), (&json!("absent"), &json!(2_000)));
    assert_eq!(instance.creer().await["code"], "bloc-absent");
    // Raté : rien n'est ajouté, la raison est dite ; redemandé, il s'ajoute.
    instance.poster("/api/blocs/ajouter", json!({ "id": "studio" })).await;
    let rate = instance.attendre_l_etat("rate").await;
    assert_eq!(rate["erreur"], "La connexion s’est coupée.");
    // Arrêté en chemin : de nouveau absent.
    instance.poster("/api/blocs/ajouter", json!({ "id": "studio" })).await;
    instance.poster("/api/blocs/arreter", json!({ "id": "studio" })).await;
    instance.attendre_l_etat("absent").await;
    instance.poster("/api/blocs/ajouter", json!({ "id": "studio" })).await;
    let la = instance.attendre_l_etat("present").await;
    assert_eq!(la["octets"], 0);
    assert_ne!(instance.creer().await["code"], "bloc-absent");
    // Retiré, puis de nouveau là au même clic : rien à retélécharger.
    let (statut, _) = instance.retirer().await;
    assert_eq!(statut, 200);
    let bloc = instance.bloc().await;
    assert_eq!((&bloc["etat"], &bloc["octets"]), (&json!("absent"), &json!(0)));
    let instance = instance.rouverte().await;
    assert_eq!(instance.bloc().await["etat"], "absent");
    assert_eq!(
        instance
            .demander("POST /api/blocs/ajouter", Some(json!({ "id": "rien" })))
            .await
            .0,
        404
    );
    fermer(instance.lance).await;
}

/// La demande attend la carte ; le bloc ajouté, même d'ailleurs, elle reprend seule, avec ses outils et sans celui qui le proposait.
#[tokio::test(flavor = "multi_thread")]
async fn la_demande_reprend_seule_une_fois_le_bloc_ajoute() {
    let instance = Instance::neuve(2_000, None).await;
    let (service, vues, propose) = faux_service();
    let (_, attente) = demander_une_image(&instance, &service).await;
    assert_eq!(attente["bloc"], "studio");
    propose.recv_timeout(AU_PLUS).unwrap();
    instance.poster("/api/blocs/ajouter", json!({ "id": "studio" })).await;
    let gardee = la_reponse(&instance).await;
    assert!(gardee.contains("The user added studio."), "{gardee}");
    fermer(instance.lance).await;
    let vues = vues.lock().unwrap();
    let systeme = |vue: &Value| vue["messages"][0]["content"].as_str().unwrap().to_string();
    let (avant, apres) = (vues.first().unwrap(), vues.last().unwrap());
    assert!(outils(avant).contains(&OUTIL.to_string()) && !outils(apres).contains(&OUTIL.to_string()));
    assert!(systeme(avant).contains("You work as an agent on this computer"));
    assert!(
        systeme(apres).contains("You have two roles in Axolithe"),
        "{}",
        systeme(apres)
    );
}

/// « Pas maintenant » : le modèle répond, et l'outil reste pour la prochaine fois. L'Agent éteint, il est offert aussi.
#[tokio::test(flavor = "multi_thread")]
async fn pas_maintenant_le_modele_repond_sans_lui() {
    let instance = Instance::neuve(2_000, None).await;
    let base = instance.lance.etat.base.clone();
    let eteint = json!({ "allume": false });
    axolithe_store::reglages::ecrire(&base, axolithe_store::reglages::Cle::Agent, &eteint)
        .await
        .unwrap();
    let (service, vues, _) = faux_service();
    let (tour, attente) = demander_une_image(&instance, &service).await;
    let reponse = json!({ "questions": { "id": attente["id"], "reponses": "plus-tard" } });
    instance.poster(&format!("/api/tours/{tour}/reponse"), reponse).await;
    let gardee = la_reponse(&instance).await;
    assert!(gardee.contains("The user does not want it now"), "{gardee}");
    assert_eq!(instance.bloc().await["etat"], "absent");
    assert!(outils(vues.lock().unwrap().last().unwrap()).contains(&OUTIL.to_string()));
    fermer(instance.lance).await;
}

/// Axolithe fermé pendant que la carte attend : elle revient, et le bloc ajouté entre-temps la ferme.
#[tokio::test(flavor = "multi_thread")]
async fn fermee_pendant_l_attente_la_carte_revient_au_lancement_suivant() {
    let instance = Instance::neuve(0, None).await;
    let (service, _, _) = faux_service();
    let (tour, _) = demander_une_image(&instance, &service).await;
    let instance = instance.rouverte().await;
    instance
        .lance
        .etat
        .blocs
        .poser_une_piece("python", Arc::new(Fausse::new(0, Duration::ZERO, None)));
    attendre_que("la carte remontrée", async || {
        let vu = instance.lire(&format!("/api/tours/{tour}")).await.to_string();
        if vu.contains("\"kind\":\"bloc\"") {
            Ok(())
        } else {
            Err(vu)
        }
    })
    .await;
    instance.poster("/api/blocs/ajouter", json!({ "id": "studio" })).await;
    assert!(la_reponse(&instance).await.contains("The user added studio."));
    fermer(instance.lance).await;
}
