//! Où en est la conversion d'un modèle (`axolithe_models::conversion`), son arrêt, et où une version cesse d'apprendre. Elle commence dans le
//! Lab (`lab`). Le modèle choisi ne change pas : la version convertie se prend ensuite.

use std::path::{Component, Path};
use std::sync::Arc;

use axolithe_core::evenements::{Fil, Genre};
use axolithe_engines::python::MoteurPython;
use axolithe_models::conversion::{Conversions, Convertisseur, Etat as EtatConversion};
use axolithe_models::telechargements::PlaceDe;
use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get as route_get, post as route_post};
use serde_json::Value;

use crate::corps;
use crate::etat::Etat;
use crate::reponse::{Resultat, json};

pub fn routes() -> Router<Etat> {
    Router::new()
        .route("/api/generation/conversion", route_get(lire))
        .route("/api/generation/conversion/cancel", route_post(arreter))
        .route("/api/generation/conversion/learning", route_post(apprendre))
}

/// Les conversions de cette instance : faites par le Python du moteur, dites sur le fil.
pub fn construire(donnees: &Path, moteur: &MoteurPython, fil: Arc<Fil>, place: Arc<PlaceDe>) -> Conversions {
    Conversions::new(
        convertisseur(moteur),
        place,
        donnees.join("conversion.json"),
        move |etat| {
            fil.publier(Genre::Conversion, vue(etat));
        },
    )
    .avec_vitesse(donnees.join("conversion-vitesse.json"))
}

/// Ce qui réécrit un modèle pour le moteur, ceux du Lab comme ceux qui viennent d'être téléchargés.
pub fn convertisseur(moteur: &MoteurPython) -> Arc<Convertisseur> {
    let moteur = moteur.clone();
    Arc::new(move |source, sortie, annulation| {
        let moteur = moteur.clone();
        Box::pin(async move {
            moteur.convertir(&source, &sortie, annulation).await?;
            Ok(None)
        })
    })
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

/// `{until}` : le pas où la version cesse d'apprendre, 0 tout de suite ; `null` : quand elle n'a presque plus rien à y gagner.
async fn apprendre(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let demande = corps::objet(&entetes, corps, corps::LIMITE).await?;
    let pas = demande.get("until").and_then(Value::as_u64);
    etat.conversions
        .apprendre_jusqu_a(pas.map(|pas| u32::try_from(pas).unwrap_or(u32::MAX)));
    Ok(json(StatusCode::OK, &vue(&etat.conversions.etat())))
}

/// Ce qu'un téléchargement en cours doit encore écrire sur le disque de `cible`.
pub(super) fn a_telecharger(etat: &Etat, cible: &Path) -> u64 {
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
        etat.modeles.telechargements.etat().reste_a_ecrire()
    } else {
        0
    }
}
