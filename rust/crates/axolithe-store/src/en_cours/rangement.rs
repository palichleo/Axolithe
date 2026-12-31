//! La prise d'une création de cet ordinateur rangée d'après ce que le moteur rend (`#saveRecord` de
//! lib/tool-runtime.mjs) : en la faisant, ou au lancement suivant.

use std::sync::Arc;

use axolithe_core::Probleme;
use serde_json::{Map, Value, json};

use super::EnCours;
use crate::Base;
use crate::instants::maintenant;
use crate::js::{entier, fini, vrai};
use crate::prises::{self, Session};

/// La prise rangée (`#saveRecord`) d'après ce que le moteur rend, la création en cours retirée dans la même transaction ;
/// sa fiche s'écrit dans son fichier chez qui appelle. `durees` : celles comptées ; d'une prise reprise au lancement, le
/// temps du moteur seul quand il se lit. La base la refuse : gardée pour la session, et `non_enregistree` le dit.
pub async fn ranger(
    base: &Base,
    session: &Arc<Session>,
    en_cours: &EnCours,
    reponse: &Value,
    durees: Option<&Value>,
    non_enregistree: impl FnOnce(&Probleme),
) -> Result<Map<String, Value>, Probleme> {
    let mut fiche = en_cours.fiche.clone();
    let dites = reponse.get("metadata").cloned().unwrap_or(Value::Null);
    let dessinees = dites.get("parameters").cloned().unwrap_or(Value::Null);
    if let Some(parametres) = fiche.get_mut("parameters").and_then(Value::as_object_mut) {
        let mut faits = Map::new();
        for cle in ["frames", "fps", "width", "height"] {
            let dessine = dessinees.get(cle).filter(|v| fini(Some(v)).is_some());
            let valeur = if dessine.is_some() || !["frames", "fps"].contains(&cle) {
                dessinees.get(cle)
            } else {
                dites.get(cle)
            };
            if let Some(v) = valeur.filter(|v| fini(Some(v)).is_some()) {
                faits.insert(cle.into(), v.clone());
            }
        }
        let suite = dites.get("continuation").filter(|s| vrai(Some(s))).cloned();
        let utilise = dessinees
            .get("prompt")
            .and_then(Value::as_str)
            .filter(|p| !p.trim_matches(axolithe_core::json::espace).is_empty())
            .filter(|_| vrai(parametres.get("expandPrompt")))
            .map(|p| p.chars().take(16000).collect::<String>());
        *parametres = ordonner(parametres, &faits, durees, suite, utilise);
    }
    fiche.insert("createdAt".into(), json!(maintenant()));
    let sorties: Vec<Value> = reponse
        .get("outputs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|source| {
            let mut sortie = Map::new();
            sortie.insert("source".into(), source.clone());
            let taille = [source.get("width"), source.get("height")]
                .iter()
                .all(|v| entier(*v).is_some_and(|n| n > 0 && n <= 131_072));
            if taille {
                sortie.insert("width".into(), source.get("width").cloned().unwrap_or(Value::Null));
                sortie.insert("height".into(), source.get("height").cloned().unwrap_or(Value::Null));
            }
            Value::Object(sortie)
        })
        .collect();
    fiche.insert("outputs".into(), Value::Array(sorties));
    let session = session.clone();
    let entree = Value::Object(fiche);
    let id = en_cours.id.clone();
    let ecrite = en_cours.ecrite;
    let rangee = {
        let (session, entree) = (session.clone(), entree.clone());
        base.faire(move |connexion| prises::mettre_et_finir(connexion, &session, &entree, ecrite, Some(&id)))
            .await
    };
    match rangee {
        Ok(rangee) => Ok(rangee),
        Err(probleme) if ecrite => {
            non_enregistree(&probleme);
            // Sa ligne en cours reste : le lancement suivant la rangera (`reprendre`).
            let (session, entree) = (session.clone(), entree.clone());
            base.faire(move |connexion| prises::mettre(connexion, &session, &entree, false))
                .await
        }
        Err(probleme) => Err(probleme),
    }
}

/// Les paramètres d'une prise dans l'ordre de `#saveRecord` : ceux du travail (ce que le moteur a fait à leur place),
/// ce qu'il a fait de plus, ce que la création ajoute ; ses durées après l'empreinte du workflow, sa suite après ses
/// versions, le prompt réécrit à la fin.
fn ordonner(
    parametres: &Map<String, Value>,
    faits: &Map<String, Value>,
    durees: Option<&Value>,
    suite: Option<Value>,
    utilise: Option<String>,
) -> Map<String, Value> {
    const APRES_LA_SUITE: [&str; 9] = [
        "user_overrides",
        "routing_notes",
        "styles",
        "seed_given",
        "camera",
        "camera_prompt",
        "cast_prompt",
        "refilm",
        "maquette",
    ];
    let mut rangee = Map::new();
    let mut ajoutes = false;
    let mut suite = suite;
    for (cle, valeur) in parametres {
        if cle == "reference_count" && !ajoutes {
            for (fait, v) in faits {
                if !rangee.contains_key(fait) {
                    rangee.insert(fait.clone(), v.clone());
                }
            }
            ajoutes = true;
        }
        if ajoutes
            && APRES_LA_SUITE.contains(&cle.as_str())
            && let Some(s) = suite.take()
        {
            rangee.insert("continuation".into(), s);
        }
        let valeur = if ajoutes {
            valeur
        } else {
            faits.get(cle).unwrap_or(valeur)
        };
        rangee.insert(cle.clone(), valeur.clone());
        if cle == "workflow_digest"
            && let Some(durees) = durees
        {
            let moteur = durees.get("engine_ms").cloned().unwrap_or(Value::Null);
            rangee.insert("generation_duration_ms".into(), moteur.clone());
            rangee.insert("runner_duration_ms".into(), moteur);
            // Le temps entier, seulement quand il a été compté (une prise reprise au lancement n'a que celui du moteur).
            if durees.get("total_ms").is_some() {
                rangee.insert("generation_time".into(), durees.clone());
            }
        }
    }
    if let Some(s) = suite {
        rangee.insert("continuation".into(), s);
    }
    if let Some(utilise) = utilise {
        rangee.insert("expanded_prompt".into(), json!(utilise));
    }
    rangee
}
