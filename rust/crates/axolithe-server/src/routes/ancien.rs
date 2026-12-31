//! Retrouver après coup l'ancienne version que l'installation n'a pas reprise (`axolithe_store::reprise::retrouver`) :
//! - `GET /api/ancien` : `{dossier}`, le dernier retrouvé, sinon celui que son raccourci montre ; null quand rien ne le dit.
//! - `POST /api/ancien` (`{dossier}`) : ce qui a été ajouté, en nombres. Une seconde fois : que des zéros.

use std::path::PathBuf;

use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::get as route_get;
use serde_json::{Value, json};

use axolithe_core::{Code, Probleme};
use axolithe_setup::emplacements::Emplacements;
use axolithe_store::reprise::retrouver::{dernier, retrouver};

use super::donnees::historique_garde;
use crate::corps;
use crate::etat::Etat;
use crate::reponse::{Resultat, json};

pub fn routes() -> Router<Etat> {
    Router::new().route("/api/ancien", route_get(connu).post(reprendre))
}

async fn connu(State(etat): State<Etat>) -> Resultat {
    let dossier =
        tokio::task::spawn_blocking(move || dernier(&etat.base).map(|dernier| dernier.or_else(par_son_raccourci)))
            .await
            .map_err(Probleme::interne)??;
    Ok(json(
        StatusCode::OK,
        &json!({ "dossier": dossier.map(|dossier| dossier.display().to_string()) }),
    ))
}

fn par_son_raccourci() -> Option<PathBuf> {
    let emplacements = Emplacements::du_systeme()?;
    let raccourcis: Vec<PathBuf> = [emplacements.bureau, emplacements.menu].into_iter().flatten().collect();
    axolithe_setup::reprise::trouver(&raccourcis)
}

async fn reprendre(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let demande = corps::json(&entetes, corps, corps::LIMITE).await?;
    let dossier = demande
        .get("dossier")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .filter(|dossier| dossier.is_absolute())
        .ok_or_else(|| Probleme::new(Code::JsonInvalide))?;
    if !historique_garde(&etat).await? {
        return Err(Probleme::new(Code::HistoriqueDesactive).into());
    }
    // À part : la page fermée pendant la copie, le travail va au bout.
    let retrouve = tokio::spawn(async move {
        let ici = etat.clone();
        let retrouve = tokio::task::spawn_blocking(move || retrouver(&dossier, &ici.base, &ici.dossiers))
            .await
            .map_err(Probleme::interne)??;
        if !retrouve.rien() {
            // Ce que le lancement fait d'une base qui vient d'être reprise.
            super::medias::ranger_les_sons(&etat).await;
            super::recherche::remplir_maintenant(&etat).await;
        }
        Ok::<_, Probleme>(retrouve)
    })
    .await
    .map_err(Probleme::interne)??;
    Ok(json(StatusCode::OK, &retrouve.json()))
}
