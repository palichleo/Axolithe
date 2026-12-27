//! Le faux serveur sur son entrée et sa sortie : une ligne, un message. Chaque outil a son fil, pour que deux demandes se
//! croisent comme chez un vrai serveur.

use std::collections::HashSet;
use std::io::{self, BufRead, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};

use super::outils::Effet;
use super::regles::{MODELE, PING, Regles, Suite, erreur, reussite};
use super::{Caractere, FAUTE, MORT};

/// La variable qui fait d'un programme d'essais ce serveur, avec son caractère.
pub const VARIABLE: &str = "AXOLITHE_FAUX_MCP";
/// Le programme que lance un serveur `famille` : il dort.
const DORT: &str = "dort";
/// Un essai raté ne laisse rien tourner après lui.
const VIE_MAX: Duration = Duration::from_secs(300);

fn tenir<T>(verrou: &Mutex<T>) -> MutexGuard<'_, T> {
    verrou.lock().unwrap_or_else(PoisonError::into_inner)
}

/// À appeler en tête du `main` d'un programme d'essais : relancé avec `AXOLITHE_FAUX_MCP`, il ne fait que servir, et ne revient
/// pas.
pub fn servir_si_demande() {
    let Ok(mots) = std::env::var(VARIABLE) else {
        return;
    };
    if mots == DORT {
        std::thread::sleep(VIE_MAX);
        std::process::exit(0);
    }
    match Caractere::lire(&mots) {
        Ok(caractere) => std::process::exit(servir(caractere)),
        Err(raison) => {
            eprintln!("{raison}");
            std::process::exit(FAUTE);
        }
    }
}

/// Une ligne de la sortie, entière même quand deux fils écrivent.
fn ecrire(message: &Value) {
    let mut sortie = io::stdout().lock();
    // Le client a pu fermer : ce serveur s'arrêtera à la fin de son entrée.
    let _ = writeln!(sortie, "{message}").and_then(|()| sortie.flush());
}

fn servir(caractere: Caractere) -> i32 {
    if caractere.note {
        let note = std::fs::File::options().create(true).append(true).open("lancements");
        if let Err(cause) = note.and_then(|mut note| writeln!(note, "{}", std::process::id())) {
            eprintln!("pas de note : {cause}");
        }
    }
    if caractere.mort_nee {
        eprintln!("Error: AGENDA_TOKEN is required");
        return 1;
    }
    // Un vrai serveur écrit ce qu'il veut sur ses erreurs.
    eprintln!(
        "faux agenda : prêt, clé {}",
        std::env::var("AGENDA_TOKEN").unwrap_or_default()
    );
    let recues: Vec<String> = std::env::vars_os()
        .map(|(nom, _)| nom.to_string_lossy().into_owned())
        .collect();
    eprintln!("variables : {}", recues.join(" "));
    if caractere.banniere {
        println!("Need to install the following packages:\nfaux-agenda@1.0.0\n\n{{ pas du JSON");
    }
    let mut enfant: Option<Child> = None;
    if caractere.famille {
        let programme = std::env::current_exe().and_then(|moi| {
            Command::new(moi)
                .env(VARIABLE, DORT)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
        });
        match programme {
            Ok(lance) => enfant = Some(lance),
            Err(cause) => eprintln!("aucun enfant : {cause}"),
        }
    }
    if caractere.lente {
        std::thread::sleep(Duration::from_millis(1500));
    }
    let (sourde, bavarde) = (caractere.sourde, caractere.bavarde);
    let regles = Arc::new(Mutex::new(Regles::new(caractere, false)));
    let annulees: Arc<Mutex<HashSet<String>>> = Arc::default();
    for ligne in io::stdin().lock().lines() {
        let Ok(ligne) = ligne else { break };
        let suite = match serde_json::from_str::<Value>(&ligne) {
            Ok(message) => tenir(&regles).recevoir(&message),
            Err(cause) => Suite::Faute(format!("pas du JSON ({cause}) : {ligne}")),
        };
        match suite {
            Suite::Rien => {}
            Suite::Repondre(reponse, _) | Suite::Ouvrir(reponse) => {
                if bavarde {
                    avis_du_journal();
                }
                ecrire(&reponse);
            }
            Suite::Annuler(id) => {
                tenir(&annulees).insert(id.to_string());
            }
            Suite::Mourir => return MORT,
            Suite::Faute(quoi) => {
                eprintln!("VIOLATION {quoi}");
                return FAUTE;
            }
            Suite::Outil {
                id,
                jeton,
                moderne,
                effet,
            } => {
                if effet == Effet::Mourir {
                    return MORT;
                }
                if bavarde {
                    avis_du_journal();
                    if !moderne {
                        ecrire(&json!({"jsonrpc": "2.0", "id": PING, "method": "ping"}));
                        ecrire(
                            &json!({"jsonrpc": "2.0", "id": MODELE, "method": "sampling/createMessage", "params": {
                                "messages": [{"role": "user", "content": {"type": "text", "text": "Quelle heure ?"}}], "maxTokens": 10,
                            }}),
                        );
                    }
                }
                let pid = enfant.as_ref().map_or(0, Child::id);
                let (regles, annulees) = (regles.clone(), annulees.clone());
                std::thread::spawn(move || faire(&regles, &annulees, &id, jeton.as_ref(), moderne, effet, pid));
            }
        }
    }
    if sourde {
        std::thread::sleep(VIE_MAX);
    }
    0
}

/// L'avis que les anciens serveurs envoient sans qu'on le demande.
fn avis_du_journal() {
    ecrire(
        &json!({"jsonrpc": "2.0", "method": "notifications/message", "params": {"level": "info", "data": "Je travaille."}}),
    );
    ecrire(&json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"}));
}

/// L'avis qui dit où en est un outil, sous le jeton que le client a donné.
pub(super) fn avancement(jeton: &Value, fait: u64, total: u64) -> Value {
    json!({"jsonrpc": "2.0", "method": "notifications/progress", "params": {
        "progressToken": jeton, "progress": fait, "total": total, "message": "Je lis l'agenda.",
    }})
}

/// La réponse d'un effet qui n'attend rien ; rien pour les autres.
pub(super) fn aussitot(id: &Value, moderne: bool, effet: &Effet, reponses: &[Value], pid: u32) -> Option<Value> {
    let texte = |texte: String| json!({"content": [{"type": "text", "text": texte}]});
    match effet {
        Effet::Rendre(resultat) => Some(reussite(id, resultat.clone(), moderne)),
        Effet::Demander => Some(reussite(
            id,
            json!({"resultType": "input_required", "inputRequests": {"nom": {"method": "elicitation/create", "params": {
                "mode": "form", "message": "Votre nom ?", "requestedSchema": {"type": "object", "properties": {"name": {"type": "string"}}},
            }}}, "requestState": "opaque"}),
            moderne,
        )),
        Effet::Erreur(code, message) => Some(erreur(id, *code, message, None)),
        Effet::Joindre(adresse) => {
            let dit = match TcpStream::connect(adresse) {
                // Tenue ouverte : qui l'a reçue a le temps de chercher d'où elle vient.
                Ok(connexion) => {
                    std::thread::spawn(move || {
                        std::thread::sleep(VIE_MAX);
                        drop(connexion);
                    });
                    "joint".to_owned()
                }
                Err(cause) => cause.to_string(),
            };
            Some(reussite(id, texte(dit), moderne))
        }
        Effet::DireLesReponses => Some(reussite(id, texte(json!(reponses).to_string()), moderne)),
        Effet::DireLEnfant => Some(reussite(id, texte(pid.to_string()), moderne)),
        Effet::Tarder { .. } | Effet::SeTaire | Effet::Mourir => None,
    }
}

fn faire(
    regles: &Mutex<Regles>,
    annulees: &Mutex<HashSet<String>>,
    id: &Value,
    jeton: Option<&Value>,
    moderne: bool,
    effet: Effet,
    pid: u32,
) {
    let annulee = || tenir(annulees).contains(&id.to_string());
    let reponse = if let Effet::Tarder { ms, avis, texte } = &effet {
        let pas = ms / (avis + 1);
        for fait in 0..=*avis {
            std::thread::sleep(Duration::from_millis(pas));
            if annulee() {
                break;
            }
            if let (Some(jeton), true) = (jeton, fait < *avis) {
                ecrire(&avancement(jeton, fait + 1, *avis));
            }
        }
        Some(reussite(
            id,
            json!({"content": [{"type": "text", "text": texte}]}),
            moderne,
        ))
    } else {
        let reponses = tenir(regles).reponses.clone();
        aussitot(id, moderne, &effet, &reponses, pid)
    };
    let Some(reponse) = reponse else { return };
    // « Servers MUST NOT send any further messages for it. » L'essai lit ce mot sur les erreurs.
    if annulee() {
        eprintln!("ANNULEE {id}");
        return;
    }
    tenir(regles).en_cours.remove(&id.to_string());
    ecrire(&reponse);
}
