//! Ce que chaque version d'un modèle prend sur le disque (`GET /api/generation/storage`), et « Effacer »
//! (`POST /api/generation/storage/delete`, `{ key }`). Une version se désigne par ce que la page connaît d'elle : le workflow qui s'en
//! sert, ce qui la télécharge, ou `<workflow>/<fichier>` quand elle est là sans servir.

use axolithe_core::file::{Acces, Demande, Genre, Lieu, Politique};
use axolithe_core::{Code, Probleme};
use axolithe_models::poids::{self, Version};
use axolithe_models::workflows::Workflow;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use serde_json::{Value, json};

use super::{d_un_seul_regard, hors_du_fil, libre, liste, liste_actuelle, versions_seules};
use crate::corps;
use crate::etat::Etat;
use crate::reponse::{Resultat, json};

/// Chaque version, celles des workflows de l'utilisateur comprises : elles retiennent leurs fichiers comme les autres.
fn versions(etat: &Etat, workflows: &[Value]) -> Vec<Version> {
    let catalogue = &etat.catalogue;
    let telechargements = &etat.modeles.telechargements;
    let modeles = catalogue.versions.lignes(workflows, &|id| catalogue.livre(id));
    let mut lus: Vec<Workflow> = workflows
        .iter()
        .filter_map(|workflow| serde_json::from_value(workflow.clone()).ok())
        .collect();
    // Celles qui sont là sans servir, puis celles qui manquent.
    for entree in modeles.iter().flat_map(|ligne| liste(ligne.get("workflows"))) {
        let id = entree.get("id").and_then(Value::as_str).unwrap_or_default();
        let autres = liste(entree.get("versions"))
            .iter()
            .filter(|version| version.get("used") != Some(&Value::Bool(true)));
        for version in autres {
            let fichier = version.get("file").and_then(Value::as_str).unwrap_or_default();
            let mut version = version.clone();
            version["download"] = json!(format!("{id}/{fichier}"));
            lus.extend(
                catalogue
                    .livre(id)
                    .and_then(|livre| catalogue.versions.version_seule(&livre, &version)),
            );
        }
    }
    lus.extend(versions_seules(etat, workflows, &modeles, None));
    lus.iter()
        .map(|workflow| Version {
            cle: workflow.id().to_string(),
            nom: workflow.nom().to_string(),
            pieces: telechargements.avec_les_arrives(
                workflow,
                catalogue.registre.pieces(workflow, telechargements.catalogue()),
            ),
        })
        .collect()
}

/// Le dossier des modèles, tel qu'il est réglé.
fn dossier(etat: &Etat) -> std::path::PathBuf {
    let dossiers = etat.catalogue.dossiers.read();
    dossiers
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .dossier_des_modeles()
}

pub(super) async fn peser(State(etat): State<Etat>) -> Resultat {
    let workflows = liste_actuelle(&etat).await?;
    let suivi = etat.clone();
    let pesee = d_un_seul_regard(move || Ok(poids::peser(&versions(&suivi, &workflows), &dossier(&suivi)))).await?;
    Ok(json(StatusCode::OK, &pesee))
}

/// Jamais pendant qu'une création s'en sert, ni qu'un téléchargement compte sur ce qui est déjà là.
pub(super) async fn effacer(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let demande = corps::objet(&entetes, corps, corps::LIMITE).await?;
    let cle = demande
        .get("key")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    libre(&etat)?;
    if etat.modeles.telechargements.en_cours() {
        return Err(Probleme::new(Code::TelechargementEnCours).into());
    }
    // Rien ne se crée tant que ses fichiers partent.
    let seul = Demande::new(Genre::Telechargement, &[(Lieu::MoteurCreation, Acces::Seul)], false);
    let _place = etat
        .file
        .prendre(seul, Politique::SiLibre)
        .await
        .map_err(|_| Probleme::new(Code::OperationEnCours))?;
    // Le moteur garde ouverts les modèles de la dernière création.
    if let Err(probleme) = etat.moteur_python.decharger().await {
        tracing::warn!("déchargement avant d'effacer un modèle : {probleme}");
    }
    let workflows = liste_actuelle(&etat).await?;
    let suivi = etat.clone();
    let bilan = hors_du_fil(move || poids::effacer(&versions(&suivi, &workflows), &cle, &dossier(&suivi))).await?;
    for reste in &bilan.left {
        tracing::warn!("{} : {}", reste.path, reste.error);
    }
    tracing::info!("modèle effacé : {} octets rendus", bilan.freed);
    Ok(json(StatusCode::OK, &bilan))
}
