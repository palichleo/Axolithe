//! `GET /api/tools/sent/{requete}/{rang}` : une image que « Créer » d'une création payante enverrait (`referenceCount` en dit le
//! nombre). Montrée avant l'accord : une fois partie, elle ne revient pas.

use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;

use crate::etat::Etat;
use crate::reponse::Resultat;

pub(super) async fn image_a_envoyer(
    State(etat): State<Etat>,
    Path((requete, rang)): Path<(String, usize)>,
) -> Resultat {
    let image = etat.distant.image_a_envoyer(&requete, rang).await?;
    let entetes = [
        (header::CONTENT_TYPE, image.mime),
        (header::CACHE_CONTROL, "no-store".to_string()),
    ];
    Ok((StatusCode::OK, entetes, image.octets).into_response())
}
