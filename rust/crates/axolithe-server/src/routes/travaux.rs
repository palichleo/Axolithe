//! Les travaux du projet par défaut (`axolithe_outils::dossiers`) vus de la page : `GET /api/agent/travaux`, la liste des
//! dossiers que l'agent a faits, le dernier touché d'abord ; `POST /api/agent/travaux/projet` (`{folder, name}`) : faire
//! d'un de ces dossiers un projet, dont il devient le Workspace. Le dossier reste où il est, rien n'est copié. Les conversations
//! sans projet qui y ont travaillé rejoignent le projet ; `GET /api/agent/travaux/conversations?folder=…` les dit avant, avec le
//! nombre de leurs prises, qui y changeront de numéro.

use std::collections::HashMap;
use std::path::Path;
use std::time::UNIX_EPOCH;

use axum::Router;
use axum::extract::{Query, Request, State};
use axum::http::StatusCode;
use axum::routing::{get as route_get, post as route_post};
use serde_json::{Value, json};

use axolithe_boucle::changements::travaux::remplis;
use axolithe_core::file::Genre;
use axolithe_core::{Code, Probleme};
use axolithe_outils::{Workspace, dossiers};
use axolithe_store::{conversations, corbeille, prises, projets};

use crate::corps;
use crate::etat::Etat;
use crate::reponse::{Resultat, json};
use crate::routes::creation::onglet;
use crate::routes::donnees::{dire_la_conversation, dire_les_projets, historique_garde, vue_historique};
use crate::routes::moteurs::occupe;
use crate::routes::tours::outils_d_agent::travaux;

/// Le nom d'un projet, en caractères (`projets::enregistrer`).
const NOM_MAX: usize = 80;

pub fn routes() -> Router<Etat> {
    Router::new()
        .route("/api/agent/travaux", route_get(lire))
        .route("/api/agent/travaux/conversations", route_get(les_conversations))
        .route("/api/agent/travaux/projet", route_post(en_faire_un_projet))
}

/// Les dossiers, lus sur le disque hors des tâches du serveur.
async fn lister(etat: &Etat) -> Result<Vec<dossiers::Travail>, Probleme> {
    let racine = travaux(etat);
    tokio::task::spawn_blocking(move || dossiers::lister(&racine))
        .await
        .map_err(Probleme::interne)
}

/// Le dossier `chemin` tel qu'un Workspace le garde.
fn garde(chemin: &Path) -> Result<String, Probleme> {
    Ok(Workspace::dossier(chemin)?.depart().to_string_lossy().into_owned())
}

async fn lire(State(etat): State<Etat>) -> Resultat {
    let liste = lister(&etat).await?;
    let chemins: Vec<String> = liste
        .iter()
        .map(|travail| garde(&travail.chemin).unwrap_or_default())
        .collect();
    let siens = {
        let chemins = chemins.clone();
        etat.base
            .faire(move |connexion| {
                chemins
                    .iter()
                    .map(|chemin| projets::par_workspace(connexion, chemin))
                    .collect::<Result<Vec<_>, _>>()
            })
            .await?
    };
    let vus: Vec<Value> = liste
        .iter()
        .zip(chemins)
        .zip(siens)
        .map(|((travail, chemin), projet)| {
            json!({
                "folder": travail.nom,
                "path": chemin,
                "about": travail.quoi,
                "modified": travail.modifie.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64),
                "project": projet,
            })
        })
        .collect();
    Ok(json(
        StatusCode::OK,
        &json!({ "path": travaux(&etat).to_string_lossy(), "travaux": vus }),
    ))
}

/// Le nom proposé pour le projet d'un dossier : « compteur-de-mots » se lit « Compteur de mots ».
fn nom_du_projet(dossier: &str) -> String {
    let texte = dossier.replace(['-', '_'], " ");
    let mut lettres = texte.trim().chars();
    let premiere = lettres.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    premiere.chars().chain(lettres).take(NOM_MAX).collect()
}

/// Le dossier `voulu` de la liste, par son nom exact : jamais un chemin.
async fn un_travail(etat: &Etat, voulu: &str) -> Result<dossiers::Travail, Probleme> {
    let mut liste = lister(etat).await?.into_iter();
    liste
        .find(|travail| travail.nom == voulu)
        .ok_or_else(|| Probleme::new(Code::DossierAbsent).avec("chemin", voulu))
}

/// Les conversations sans projet qui ont travaillé dans le dossier `nom`, la plus ancienne d'abord. Aucune quand l'historique est
/// éteint : rien ne s'y déplace.
async fn qui_y_a_travaille(etat: &Etat, nom: &str) -> Result<Vec<String>, Probleme> {
    if !historique_garde(etat).await? {
        return Ok(Vec::new());
    }
    let sans_projet = etat
        .base
        .faire(|connexion| conversations::ids_du_projet(connexion, projets::INBOX))
        .await?;
    let (racine, historique, nom) = (travaux(etat), etat.dossiers.historique.clone(), nom.to_string());
    tokio::task::spawn_blocking(move || {
        let racine = Workspace::dossier(&racine)?.depart().to_path_buf();
        let y_a_travaille = |id: &String| {
            remplis(&historique, id, &racine)
                .inspect_err(|probleme| tracing::warn!("Changements d'une conversation illisibles : {probleme}"))
                .is_ok_and(|siens| siens.contains(&nom))
        };
        Ok(sans_projet.into_iter().filter(y_a_travaille).collect())
    })
    .await
    .map_err(Probleme::interne)?
}

async fn les_conversations(State(etat): State<Etat>, Query(question): Query<HashMap<String, String>>) -> Resultat {
    let travail = un_travail(&etat, question.get("folder").map_or("", String::as_str)).await?;
    let elles = qui_y_a_travaille(&etat, &travail.nom).await?;
    let (session, siennes) = (etat.session.clone(), elles.clone());
    let nombre = etat
        .base
        .faire(move |connexion| prises::nombre(connexion, &session, &siennes))
        .await?;
    Ok(json(
        StatusCode::OK,
        &json!({ "name": nom_du_projet(&travail.nom), "conversations": elles, "count": nombre }),
    ))
}

async fn en_faire_un_projet(State(etat): State<Etat>, requete: Request) -> Resultat {
    let (parties, corps_) = requete.into_parts();
    let entree = corps::objet(&parties.headers, corps_, corps::LIMITE).await?;
    let voulu = entree.get("folder").and_then(Value::as_str).unwrap_or_default();
    let travail = un_travail(&etat, voulu).await?;
    let chemin = garde(&travail.chemin)?;
    let elles = qui_y_a_travaille(&etat, &travail.nom).await?;
    // Comme pour déplacer chacune : une réponse garde le projet où elle a commencé.
    if !elles.is_empty() && occupe(&etat, &[Genre::Creation, Genre::ReponseChat, Genre::DemandeChat]) {
        return Err(Probleme::new(Code::OperationEnCours).into());
    }
    for une in &elles {
        if etat.boucle().travaille(Some(une)).await {
            return Err(Probleme::new(Code::OperationEnCours).into());
        }
        if etat.boucle().pas_fini(une).await {
            return Err(Probleme::new(Code::ConversationPasFinieDeplacer).into());
        }
    }
    let nom = match entree.get("name") {
        None | Some(Value::Null) => json!(nom_du_projet(&travail.nom)),
        Some(nom) => nom.clone(),
    };
    let (session, onglet) = (etat.session.clone(), onglet(&parties.headers));
    let (projet, emmenees) = etat
        .base
        .faire(move |connexion| corbeille::en_faire_un_projet(connexion, &session, nom, &chemin, &elles, &onglet))
        .await?;
    dire_les_projets(&etat).await?;
    for resume in &emmenees {
        dire_la_conversation(&etat, resume);
    }
    let emmenees: Vec<Value> = emmenees
        .into_iter()
        .map(|resume| vue_historique(&etat, resume))
        .collect();
    Ok(json(StatusCode::OK, &json!({ "project": projet, "moved": emmenees })))
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn le_nom_d_un_dossier_se_lit_comme_un_nom_de_projet() {
        assert_eq!(nom_du_projet("compteur-de-mots"), "Compteur de mots");
        assert_eq!(nom_du_projet("été_2026"), "Été 2026");
        assert_eq!(nom_du_projet(&"a".repeat(200)).chars().count(), NOM_MAX);
    }
}
