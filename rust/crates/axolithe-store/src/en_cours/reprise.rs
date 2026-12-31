//! Au lancement : les créations envoyées au moteur et pas rangées (le serveur arrêté entre-temps) sont reprises
//! (ARCHITECTURE.md § 11). Le moteur écrit, avec le fichier d'une création, sa fiche (`output-manifests/<nom>.json`,
//! runner/media.py) : ce qu'il aurait répondu. Trouvée avec ses fichiers entiers, la prise est rangée sous son
//! identifiant (rangée deux fois, c'est la même), avec le temps de son moteur quand il se lit ; sinon les fichiers à
//! moitié écrits sont effacés, sa fiche aussi, et la création oubliée. La même lecture sert quand le moteur répond une
//! erreur après avoir tout écrit (`reponse_ecrite`).

use std::path::Path;
use std::sync::Arc;

use axolithe_core::Probleme;
use serde_json::{Map, Value};

use super::{EnCours, effacer_les_restes, fiche_du_moteur, ranger, reponse_ecrite, retirer, toutes};
use crate::Base;
use crate::prises::Session;

/// Ce que la reprise a fait.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reprise {
    /// Les prises rangées, telles qu'elles sont gardées : qui appelle écrit leur fiche dans leurs fichiers.
    pub rangees: Vec<Map<String, Value>>,
    /// Les créations qui n'avaient rien laissé, par leur identifiant.
    pub oubliees: Vec<String>,
}

/// Reprend les créations que le dernier lancement n'a pas rangées.
pub async fn reprendre(
    base: &Base,
    session: &Arc<Session>,
    sorties: &Path,
    donnees: &Path,
) -> Result<Reprise, Probleme> {
    let toutes = base.faire(|connexion| toutes(connexion)).await?;
    let mut reprise = Reprise::default();
    for creation in toutes {
        let fiche = fiche_du_moteur(donnees, &creation.nom_de_sortie);
        match reponse_ecrite(sorties, donnees, &creation).await {
            Some(reponse) => {
                let temps = temps_du_moteur(&creation, &fiche);
                match ranger(base, session, &creation, &reponse, temps.as_ref(), |_| {}).await {
                    Ok(rangee) => {
                        tracing::info!("prise reprise au lancement : {}", creation.id);
                        reprise.rangees.push(rangee);
                    }
                    Err(probleme) => {
                        tracing::warn!("prise non reprise au lancement ({}) : {probleme}", creation.id);
                    }
                }
            }
            None => {
                let (sorties, donnees) = (sorties.to_path_buf(), donnees.to_path_buf());
                let nom = creation.nom_de_sortie.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    effacer_les_restes(&sorties, &donnees, &nom);
                    // Sans prise, sa fiche (son prompt) ne sert plus à rien.
                    if !nom.is_empty() && !nom.contains(['/', '\\']) && !nom.contains("..") {
                        let _ = std::fs::remove_file(fiche);
                    }
                })
                .await;
                let id = creation.id.clone();
                base.faire(move |connexion| retirer(connexion, &id)).await?;
                reprise.oubliees.push(creation.id.clone());
            }
        }
    }
    Ok(reprise)
}

/// Le temps du moteur d'une création reprise, quand il se lit : de sa ligne gardée (écrite quand le moteur reçoit le
/// travail) à sa fiche écrite par le moteur (avec son fichier). Le temps d'avant le moteur, et donc le temps entier,
/// ne se savent pas : la prise dit celui du moteur seul (`generation_duration_ms`), comme les prises d'avant la 0.6.93.
fn temps_du_moteur(creation: &EnCours, fiche: &Path) -> Option<Value> {
    let debut = crate::instants::ms(&creation.commencee_le)?;
    let ecrite = std::fs::metadata(fiche).ok()?.modified().ok()?;
    let fin = i64::try_from(ecrite.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis()).ok()?;
    let moteur = u64::try_from(fin - debut).ok()?;
    Some(serde_json::json!({ "engine_ms": moteur }))
}
