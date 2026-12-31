//! Ajouter un bloc, le retirer, préparer une pièce commune (`crate::blocs`), sans redémarrer. Un bloc s'ajoute une fois ses pièces
//! prêtes ; ce qu'il apporte démarre alors, et s'arrête quand on le retire. Rien n'est effacé : ses créations, ses modèles et ses
//! réglages sont ceux de la base.

use std::collections::BTreeMap;
use std::sync::MutexGuard;

use axolithe_core::blocs::CREATION;
use axolithe_core::evenements::Genre;
use axolithe_core::{Annulation, Code, Probleme};
use axum::Router;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{get as route_get, post as route_post};
use serde_json::Value;

use super::creation;
use crate::blocs::{Ajout, connu};
use crate::corps;
use crate::etat::Etat;
use crate::reponse::{Erreur, Resultat, json};

pub fn routes() -> Router<Etat> {
    Router::new()
        .route("/api/blocs", route_get(lire))
        .route("/api/blocs/ajouter", route_post(ajouter))
        .route("/api/blocs/arreter", route_post(arreter))
        .route("/api/blocs/retirer", route_post(retirer))
        .route("/api/blocs/pieces/preparer", route_post(preparer))
        .route("/api/blocs/pieces/arreter", route_post(ne_plus_preparer))
}

/// Avant une route qui crée : le bloc qui l'apporte est là.
pub async fn exiger_la_creation(State(etat): State<Etat>, requete: Request, suite: Next) -> Response {
    match etat.blocs.exiger(CREATION) {
        Ok(()) => suite.run(requete).await,
        Err(absent) => Erreur(absent).into_response(),
    }
}

pub(crate) fn dire(etat: &Etat) {
    etat.fil.publier(Genre::Blocs, etat.blocs.vue());
}

/// Une pièce commune prête, préparée s'il le faut ; le fil dit où elle en est.
pub(crate) async fn preparer_une_piece(etat: &Etat, nom: &str, annulation: &Annulation) -> Result<(), Probleme> {
    let piece = etat.blocs.piece(nom).ok_or_else(|| Probleme::new(Code::BlocInconnu))?;
    let suivi = etat.faible();
    let dit = move || {
        if let Some(etat) = Etat::depuis(&suivi) {
            dire(&etat);
        }
    };
    let fait = etat.blocs.preparations.preparer(nom, piece, annulation, dit).await;
    dire(etat);
    fait
}

fn vue(etat: &Etat) -> Resultat {
    Ok(json(StatusCode::OK, &etat.blocs.vue()))
}

async fn lire(State(etat): State<Etat>) -> Resultat {
    // Le matériel décide si une pièce est possible ici : lu une fois, il l'est peut-être déjà.
    etat.moteur_python.materiel().await;
    vue(&etat)
}

async fn id_de(entetes: &HeaderMap, corps: Body) -> Result<String, Probleme> {
    let demande = corps::objet(entetes, corps, corps::LIMITE).await?;
    Ok(demande
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string())
}

/// `POST /api/blocs/pieces/preparer` `{id}` : une pièce commune, sans aucun bloc (le Lab) ; la suite se dit sur le fil.
async fn preparer(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let nom = id_de(&entetes, corps).await?;
    if etat.blocs.piece(&nom).is_none() {
        return Err(Probleme::new(Code::BlocInconnu).into());
    }
    commencer_une_piece(&etat, &nom);
    vue(&etat)
}

/// Prépare cette pièce en fond, pour elle-même ; un second clic ne change rien.
pub(crate) fn commencer_une_piece(etat: &Etat, nom: &str) {
    let annulation = Annulation::new();
    {
        let mut seules = etat.blocs.seules();
        if matches!(seules.get(nom), Some(Ajout::EnCours(_))) {
            return;
        }
        seules.insert(nom.to_string(), Ajout::EnCours(annulation.clone()));
    }
    let (etat, nom) = (etat.clone(), nom.to_string());
    tokio::spawn(async move {
        let fait = preparer_une_piece(&etat, &nom, &annulation).await;
        finir(&etat, etat.blocs.seules(), &nom, fait, &annulation);
    });
}

/// Prête, arrêtée, ou pourquoi elle n'a pas pu l'être : retenu dans `suivis`, et dit.
fn finir(
    etat: &Etat,
    mut suivis: MutexGuard<'_, BTreeMap<String, Ajout>>,
    id: &str,
    fait: Result<(), Probleme>,
    annulation: &Annulation,
) {
    match fait {
        Err(probleme) if !annulation.est_annulee() && !etat.arret.est_annulee() => {
            tracing::warn!("{id} non ajouté : {probleme}");
            suivis.insert(id.to_string(), Ajout::Rate(probleme.texte()));
        }
        Ok(()) | Err(_) => {
            suivis.remove(id);
        }
    }
    drop(suivis);
    dire(etat);
}

async fn ne_plus_preparer(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let nom = id_de(&entetes, corps).await?;
    if let Some(Ajout::EnCours(annulation)) = etat.blocs.seules().get(&nom) {
        annulation.annuler();
    }
    vue(&etat)
}

/// `POST /api/blocs/ajouter` `{id}` : commence ; la suite se dit sur le fil.
async fn ajouter(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let bloc = connu(&id_de(&entetes, corps).await?)?;
    commencer(&etat, &bloc.id);
    vue(&etat)
}

/// Ajoute ce bloc, en fond ; un second clic ne change rien.
pub(crate) fn commencer(etat: &Etat, id: &'static str) {
    let annulation = Annulation::new();
    {
        let mut ajouts = etat.blocs.ajouts();
        if etat.blocs.present(id) || matches!(ajouts.get(id), Some(Ajout::EnCours(_))) {
            return;
        }
        ajouts.insert(id.to_string(), Ajout::EnCours(annulation.clone()));
    }
    dire(etat);
    let etat = etat.clone();
    tokio::spawn(async move {
        let fait = faire(&etat, id, &annulation).await;
        finir(&etat, etat.blocs.ajouts(), id, fait, &annulation);
    });
}

async fn faire(etat: &Etat, id: &'static str, annulation: &Annulation) -> Result<(), Probleme> {
    let bloc = connu(id)?;
    etat.moteur_python.materiel().await;
    for (nom, _) in etat.blocs.pieces_de(bloc).0 {
        preparer_une_piece(etat, &nom, annulation).await?;
    }
    if annulation.est_annulee() {
        return Err(Probleme::new(Code::OperationAnnulee));
    }
    let _seul = etat.blocs.un_seul.lock().await;
    etat.base
        .faire(move |connexion| axolithe_store::blocs::mettre(connexion, id, true))
        .await?;
    let creait = etat.blocs.apporte(CREATION);
    etat.blocs.mettre(id, true);
    if !creait && etat.blocs.apporte(CREATION) {
        etat.moteur_python.servir_la_creation(true).await;
        creation::demarrer(etat).await;
        let moteur = etat.moteur_python.clone();
        tokio::spawn(async move { moteur.au_lancement().await });
    }
    tracing::info!("bloc {id} ajouté");
    Ok(())
}

/// `POST /api/blocs/arreter` `{id}` : l'ajout s'arrête ; ce qui est téléchargé reste, il repartira de là.
async fn arreter(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let bloc = connu(&id_de(&entetes, corps).await?)?;
    if let Some(Ajout::EnCours(annulation)) = etat.blocs.ajouts().get(&bloc.id) {
        annulation.annuler();
    }
    vue(&etat)
}

/// `POST /api/blocs/retirer` `{id}` : jamais pendant qu'il travaille.
async fn retirer(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let bloc = connu(&id_de(&entetes, corps).await?)?;
    let _seul = etat.blocs.un_seul.lock().await;
    if !etat.blocs.present(&bloc.id) {
        return vue(&etat);
    }
    let apporte = |quoi: &str| bloc.apporte.iter().any(|un| un == quoi);
    if apporte(CREATION) && creation::occupee(&etat).await? {
        return Err(Probleme::new(Code::BlocOccupe).avec("bloc", &bloc.le_nom).into());
    }
    etat.base
        .faire(|connexion| axolithe_store::blocs::mettre(connexion, &bloc.id, false))
        .await?;
    etat.blocs.mettre(&bloc.id, false);
    if apporte(CREATION) && !etat.blocs.apporte(CREATION) {
        creation::arreter(&etat).await;
    }
    tracing::info!("bloc {} retiré", bloc.id);
    dire(&etat);
    vue(&etat)
}
