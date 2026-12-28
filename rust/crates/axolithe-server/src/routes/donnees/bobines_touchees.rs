//! `POST /api/history/bobines` `{ids}` ou `{toutes: true}` : les prises qui quitteront leurs bobines quand ces
//! conversations seront supprimées, pour que la question le dise avant. Rien n'est changé.

use std::collections::HashSet;

use axolithe_store::conversations;
use axolithe_store::{bobines, prises};
use axum::extract::{Request, State};
use serde_json::{Map, Value, json};

use super::{lire_corps, ok, vues_des_prises};
use crate::etat::Etat;
use crate::reponse::Resultat;

pub(super) async fn lire(State(etat): State<Etat>, requete: Request) -> Resultat {
    let (_, corps) = lire_corps(requete).await?;
    let ids = match corps.get("toutes") {
        Some(Value::Bool(true)) => None,
        _ => {
            let demandees = corps.get("ids").and_then(Value::as_array).into_iter().flatten();
            Some(
                demandees
                    .map(|id| conversations::verifier_id(Some(id)))
                    .collect::<Result<Vec<_>, _>>()?,
            )
        }
    };
    let citations = bobines::citations(&etat.base, ids).await?;
    let voulues: Vec<String> = citations
        .bobines
        .iter()
        .flat_map(|bobine| &bobine.prises)
        .map(|prise| prise.conversation.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let creations: Vec<Map<String, Value>> = if voulues.is_empty() {
        Vec::new()
    } else {
        let session = etat.session.clone();
        etat.base
            .faire(move |connexion| prises::de_ces_conversations(connexion, &session, &voulues))
            .await?
    };
    // Sans celles dont plus aucun fichier n'est là ; chacune avec l'adresse de sa vignette.
    let vues = vues_des_prises(&etat, creations, false).await?;
    let bobines: Vec<Value> = citations
        .bobines
        .iter()
        .filter_map(|bobine| {
            let siennes: Vec<Value> = bobine
                .prises
                .iter()
                .filter_map(|prise| {
                    let fiche = vues.iter().find(|fiche| {
                        fiche["conversationId"] == prise.conversation.as_str() && fiche["id"] == prise.creation.as_str()
                    })?;
                    let sortie = fiche["outputs"].get(usize::try_from(prise.sortie).ok()?)?;
                    if sortie.get("removed").is_some() || sortie.get("gone").is_some() {
                        return None;
                    }
                    Some(json!({
                        "de": prise.de,
                        "cle": format!("{}/{}/{}", prise.conversation, prise.creation, prise.sortie),
                        "media": fiche["mediaType"],
                        "numero": sortie["take"],
                        "image": sortie["thumbUrl"],
                    }))
                })
                .collect();
            (!siennes.is_empty()).then(|| json!({ "nom": bobine.nom, "prises": siennes }))
        })
        .collect();
    ok(&json!({ "bobines": bobines, "illisible": citations.une_illisible }))
}
