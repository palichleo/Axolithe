//! Les LoRA de l'utilisateur dans le Studio : ceux qui vont par moitiés (une famille à plusieurs modèles), et ce que le
//! modèle choisi prend de son dossier. Le moteur juge chaque fichier par son en-tête, comme il le fera avant la création ;
//! ce qu'il a dit d'un fichier resté tel quel ne lui est pas redemandé.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::UNIX_EPOCH;

use axolithe_core::{Code, Probleme};
use axolithe_models::loras::{Moities, pris};
use axolithe_models::workflows::Workflow;
use axolithe_models::workflows::travail::{DemandeFichier, Fichiers};
use axolithe_store::reglages::{self, Cle};
use axum::Router;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::routing::get as route_get;
use serde_json::{Map, Value, json};

use crate::etat::Etat;
use crate::reponse::{Resultat, json};

pub fn routes() -> Router<Etat> {
    Router::new().route("/api/studio/loras", route_get(juges))
}

/// Ce que le moteur a dit d'un LoRA pour un modèle : la clé porte l'état des deux fichiers.
static JUGES: LazyLock<Mutex<HashMap<String, Value>>> = LazyLock::new(Mutex::default);
/// Au-delà, on recommence : un dossier de LoRA pour chaque modèle y tient des dizaines de fois.
const PLUS: usize = 20_000;

fn etat_de(chemin: &Path) -> String {
    let infos = std::fs::metadata(chemin).ok();
    let date = infos
        .as_ref()
        .and_then(|i| i.modified().ok()?.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |duree| duree.as_nanos());
    format!("{}:{}:{date}", chemin.display(), infos.map_or(0, |i| i.len()))
}

/// Les LoRA qui vont par moitiés, pour chaque famille à plusieurs modèles : `{ famille: { fichier: { name } | { of } |
/// { note } } }`. La première moitié tient la ligne (`name`), les autres la suivent (`of`) ; une moitié sans l'autre le dit.
pub fn moities(etat: &Etat, styles: &[String]) -> Map<String, Value> {
    let mut vues = Map::new();
    for (famille, manifeste) in &etat.catalogue.familles.manifestes {
        let Some(moities) = Moities::de(Some(manifeste)) else {
            continue;
        };
        let mut siennes = Map::new();
        for ligne in moities.lignes(styles) {
            if let Some((partie, autre)) = &ligne.seule {
                let note = Probleme::new(Code::LoraMoitieSeule)
                    .avec("partie", partie.as_str())
                    .avec("autre", autre.as_str());
                siennes.insert(ligne.fichiers[0].clone(), json!({ "note": note.texte() }));
            } else if let Some(nom) = &ligne.nom {
                siennes.insert(ligne.fichiers[0].clone(), json!({ "name": nom }));
                for suivante in &ligne.fichiers[1..] {
                    siennes.insert(suivante.clone(), json!({ "of": ligne.fichiers[0] }));
                }
            }
        }
        if !siennes.is_empty() {
            vues.insert(famille.clone(), Value::Object(siennes));
        }
    }
    vues
}

/// Les fichiers d'un modèle que ses LoRA changent, tels que le moteur les lit : par composant, avec les morceaux de ceux qui
/// en ont plusieurs, et leur état sur le disque.
#[derive(Default)]
struct Modele {
    composants: Map<String, Value>,
    morceaux: Map<String, Value>,
    etat: String,
}

/// Le modèle d'un workflow ; rien s'il en manque un fichier.
fn du_modele(etat: &Etat, workflow: &Workflow) -> Option<Modele> {
    let manifeste = etat.catalogue.familles.manifestes.get(workflow.pipeline())?;
    let parties = manifeste.pointer("/loras/parts").and_then(Value::as_object);
    let roles: Vec<&str> = parties.map_or_else(
        || vec!["model"],
        |parties| parties.values().filter_map(|p| p.get("component")?.as_str()).collect(),
    );
    let mut modele = Modele::default();
    for role in roles {
        let politique = workflow.composant(role)?;
        let demande = DemandeFichier {
            sorte: role,
            famille: workflow.pipeline(),
            fichier: politique.get("file").and_then(Value::as_str),
            encodeur: None,
        };
        let trouve = Fichiers::resoudre(
            etat.catalogue.registre.as_ref(),
            politique.get("asset")?.as_str()?,
            demande,
        )
        .ok()?;
        modele.etat.push_str(&etat_de(&trouve.chemin));
        modele.composants.insert(role.into(), json!(trouve.chemin));
        if trouve.morceaux.len() > 1 {
            modele.morceaux.insert(role.into(), json!(trouve.morceaux));
        }
    }
    Some(modele)
}

/// Pourquoi un modèle ne prend pas un LoRA, dans les mots de l'utilisateur.
fn raison(dite: &Value) -> Option<String> {
    let propos = dite.get("about").and_then(Value::as_str).unwrap_or_default();
    let probleme = match dite.get("reason")?.as_str()? {
        "cut" => Probleme::new(Code::LoraIncomplet),
        "kind" => Probleme::new(Code::LoraTypeInconnu).avec("type", propos),
        "part" => Probleme::new(Code::LoraPartieInconnue).avec("partie", propos),
        "file" => Probleme::new(Code::LoraPasUnLora),
        "guide" => Probleme::new(Code::LoraGuide),
        _ => Probleme::new(Code::LoraAutreModele),
    };
    Some(probleme.texte())
}

/// Le nom d'un fichier, sans ses dossiers ni ses majuscules.
fn feuille(nom: &str) -> String {
    nom.rsplit(['/', '\\']).next().unwrap_or(nom).to_ascii_lowercase()
}

/// `GET /api/studio/loras?workflow=` : ce que le modèle de ce workflow prend des LoRA des dossiers. `held` : ceux qu'il ne
/// prend pas (ceux dont il se sert déjà compris : deux fois le même abîmerait la création), et pourquoi ; `said` : ce qui se dit d'un autre sans l'empêcher ; `known` : faux tant que le moteur n'a pas pu
/// tout lire (pas prêt, ou au travail), la page redemande alors plus tard.
async fn juges(State(etat): State<Etat>, Query(demande): Query<HashMap<String, String>>) -> Resultat {
    let id = demande.get("workflow").cloned().unwrap_or_default();
    let garde = reglages::lire(&etat.base, Cle::EtatWorkflows).await?;
    let styles = etat.createur.styles_des_dossiers().await;
    let suivi = etat.clone();
    let (mut retenus, lus) = tokio::task::spawn_blocking(move || {
        let workflow = suivi.catalogue.lire_workflow(&id, garde.as_ref())?;
        let famille = workflow.pipeline().to_string();
        if !pris(suivi.catalogue.familles.manifestes.get(&famille)) {
            return Ok((Map::new(), None));
        }
        let siens: HashSet<String> = workflow.fichiers().into_iter().map(|(_, nom)| feuille(nom)).collect();
        let (deja, autres): (Vec<String>, Vec<String>) =
            styles.into_iter().partition(|nom| siens.contains(&feuille(nom)));
        let deja: Map<String, Value> = deja
            .into_iter()
            .map(|nom| (nom, json!(Probleme::new(Code::LoraDejaPris).texte())))
            .collect();
        let dossiers = suivi
            .catalogue
            .dossiers
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .dossiers_de(&suivi.catalogue.familles, "", "lora");
        let fichiers: Vec<(String, String, String)> = autres
            .iter()
            .filter_map(|nom| {
                let chemin = axolithe_create::styles::trouver(&dossiers, nom)?;
                Some((nom.clone(), chemin.to_string_lossy().into_owned(), etat_de(&chemin)))
            })
            .collect();
        let modele = du_modele(&suivi, &workflow).map(|modele| (famille, modele, fichiers));
        Ok::<_, Probleme>((deja, modele))
    })
    .await
    .map_err(Probleme::interne)??;
    let vue = |held: Map<String, Value>, said: Map<String, Value>, known: bool| {
        Ok(json(
            StatusCode::OK,
            &json!({ "held": held, "said": said, "known": known }),
        ))
    };
    let Some((famille, modele, fichiers)) = lus else {
        return vue(retenus, Map::new(), true);
    };
    let cle = |etat_du_lora: &str| format!("{famille}|{}|{etat_du_lora}", modele.etat);
    let a_juger: Vec<&str> = {
        let connus = JUGES.lock().unwrap_or_else(PoisonError::into_inner);
        let neufs = fichiers.iter().filter(|(_, _, e)| !connus.contains_key(&cle(e)));
        neufs.map(|(_, chemin, _)| chemin.as_str()).collect()
    };
    let mut su = true;
    if !a_juger.is_empty() {
        let mut demande = json!({ "pipeline": famille, "components": modele.composants, "loras": a_juger });
        if !modele.morceaux.is_empty() {
            demande["pieces"] = json!(modele.morceaux);
        }
        let dits = etat.moteur_python.juger_les_loras(demande).await;
        su = dits.is_some();
        let mut connus = JUGES.lock().unwrap_or_else(PoisonError::into_inner);
        if connus.len() > PLUS {
            connus.clear();
        }
        for (_, chemin, e) in &fichiers {
            if let Some(dit) = dits.as_ref().and_then(|d| d.get(chemin)) {
                connus.insert(cle(e), dit.clone());
            }
        }
    }
    let connus = JUGES.lock().unwrap_or_else(PoisonError::into_inner);
    let mut notes = Map::new();
    for (nom, _, e) in &fichiers {
        let Some(dit) = connus.get(&cle(e)) else { continue };
        if let Some(raison) = raison(dit) {
            retenus.insert(nom.clone(), json!(raison));
        } else if let Some(pour) = dit.get("madeFor").and_then(Value::as_str) {
            notes.insert(
                nom.clone(),
                json!(Probleme::new(Code::LoraDitPour).avec("dit", pour).texte()),
            );
        }
    }
    vue(retenus, notes, su)
}
