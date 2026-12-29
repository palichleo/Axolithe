//! Où en est la conversion d'un modèle (`axolithe_models::conversion`), et son arrêt. Elle commence dans le Lab (`lab`). Le
//! modèle choisi ne change pas : la version convertie se prend ensuite.

use std::path::{Component, Path};
use std::sync::Arc;

use axolithe_core::evenements::{Fil, Genre};
use axolithe_engines::python::MoteurPython;
use axolithe_models::conversion::{Conversions, Etat as EtatConversion};
use axolithe_models::telechargements::{EtatTache, PlaceDe};
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get as route_get, post as route_post};
use serde_json::Value;

use crate::etat::Etat;
use crate::reponse::{Resultat, json};

pub fn routes() -> Router<Etat> {
    Router::new()
        .route("/api/generation/conversion", route_get(lire))
        .route("/api/generation/conversion/cancel", route_post(arreter))
}

/// Les conversions de cette instance : faites par le Python du moteur, dites sur le fil.
pub fn construire(donnees: &Path, moteur: &MoteurPython, fil: Arc<Fil>, place: Arc<PlaceDe>) -> Conversions {
    let moteur = moteur.clone();
    Conversions::new(
        Arc::new(move |source, sortie, annulation| {
            let moteur = moteur.clone();
            Box::pin(async move {
                moteur.convertir(&source, &sortie, annulation).await?;
                Ok(None)
            })
        }),
        place,
        donnees.join("conversion.json"),
        move |etat| {
            fil.publier(Genre::Conversion, vue(etat));
        },
    )
    .avec_vitesse(donnees.join("conversion-vitesse.json"))
}

fn vue(etat: &EtatConversion) -> Value {
    serde_json::to_value(etat).unwrap_or(Value::Null)
}

async fn lire(State(etat): State<Etat>) -> Resultat {
    Ok(json(StatusCode::OK, &vue(&etat.conversions.etat())))
}

async fn arreter(State(etat): State<Etat>) -> Resultat {
    etat.conversions.arreter();
    Ok(json(StatusCode::OK, &vue(&etat.conversions.etat())))
}

/// Ce qu'un téléchargement en cours doit encore écrire sur le disque de `cible`.
pub(super) fn a_telecharger(etat: &Etat, cible: &Path) -> u64 {
    let tache = etat.modeles.telechargements.etat();
    if tache.state != EtatTache::Running {
        return 0;
    }
    let disque = |chemin: &Path| match chemin.components().next() {
        Some(Component::Prefix(prefixe)) => Some(prefixe.as_os_str().to_ascii_lowercase()),
        Some(_) | None => None,
    };
    let modeles = etat
        .modeles
        .dossiers
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .dossier_des_modeles();
    if disque(&modeles) == disque(cible) {
        tache.total.saturating_sub(tache.received)
    } else {
        0
    }
}
