//! Un fichier de l'ordinateur gardé comme une prise : une image (la Distribution, la Bobine), une vidéo (la Bobine).

use axolithe_core::{Annulation, Code, Probleme};
use axolithe_media::sons::LIMITE;
use axolithe_store::medias::{self, Source};
use axolithe_store::{prises, projets};
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use serde_json::json;

use super::{connues, entete_texte, historique_garde, octets_du_corps, refus, vue_galerie};
use crate::etat::Etat;
use crate::reponse::{Resultat, json};
use crate::routes::medias::{recevoir, trop_gros};

/// Ce qu'un fichier reçu devient : le genre de la prise, son fichier, ses réglages.
struct Gardee {
    genre: &'static str,
    source: Source,
    largeur: u32,
    hauteur: u32,
    secondes: Option<f64>,
}

/// POST /api/distribution/import : un fichier de l'ordinateur gardé comme une prise de la conversation nommée, dans
/// son projet (`X-Cast-Name`, `X-Cast-Project`, `X-Cast-Conversation`) : une image PNG ou JPEG, une vidéo MP4 ou WebM.
pub(super) async fn importer(State(etat): State<Etat>, requete: Request) -> Resultat {
    if etat.arret.est_annulee() {
        return Err(refus(Code::ApplicationOccupee));
    }
    let (parties, corps) = requete.into_parts();
    let entetes = parties.headers;
    let decode =
        |texte: &str| axolithe_store::js::decoder_uri(texte).ok_or_else(|| Probleme::new(Code::NomFichierInvalide));
    let nom = decode(entete_texte(&entetes, "x-cast-name"))?;
    let nom = axolithe_store::texte::debut(nom.trim_matches(axolithe_store::js::espace), 120).to_string();
    let projet = match entete_texte(&entetes, "x-cast-project") {
        "" => projets::INBOX.to_string(),
        donne => decode(donne)?,
    };
    let projet = projets::verifier_id(Some(&json!(projet)))?;
    let conversation = entete_texte(&entetes, "x-cast-conversation").to_string();
    if !axolithe_store::js::est_uuid(&conversation) {
        return Err(refus(Code::ConversationInvalide));
    }
    if projet != projets::INBOX {
        let cible = projet.clone();
        etat.base
            .faire(move |connexion| projets::exiger(connexion, &cible))
            .await?;
    }
    etat.session.nommer_projet(&conversation, &projet);
    let mime = entete_texte(&entetes, "content-type")
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_string();
    let annoncee: u64 = entete_texte(&entetes, "content-length").parse().unwrap_or(0);
    let gardee = match mime.as_str() {
        "video/mp4" => video(&etat, corps, "mp4", annoncee).await?,
        "video/webm" => video(&etat, corps, "webm", annoncee).await?,
        _image => image(&etat, corps, mime, annoncee).await?,
    };
    let (atelier, titre) = match gardee.genre {
        "video" => ("video-importee", "Vidéo importée"),
        _image => ("image-importee", "Image importée"),
    };
    let mut reglages = json!({ "width": gardee.largeur, "height": gardee.hauteur });
    if let Some(secondes) = gardee.secondes {
        reglages["seconds"] = json!(secondes);
    }
    let fiche = json!({
        "id": uuid::Uuid::new_v4().to_string(),
        "conversationId": conversation,
        "provider": "native",
        "mediaType": gardee.genre,
        "workflowId": atelier,
        "workflowName": titre,
        "prompt": if nom.is_empty() { titre.to_string() } else { nom },
        "parameters": reglages,
        "createdAt": axolithe_store::instants::maintenant(),
        "outputs": [{
            "source": { "filename": gardee.source.nom, "subfolder": gardee.source.dossier, "type": "output" },
            "width": gardee.largeur,
            "height": gardee.hauteur,
        }],
    });
    let ecrite = historique_garde(&etat).await?;
    let session = etat.session.clone();
    let creation = etat
        .base
        .faire(move |connexion| prises::mettre(connexion, &session, &fiche, ecrite))
        .await?;
    let connues = connues(&etat).await?;
    Ok(json(StatusCode::CREATED, &vue_galerie(&etat, creation, &connues)))
}

/// Une image PNG ou JPEG, 64 Mio au plus.
async fn image(etat: &Etat, corps: Body, mime: String, annoncee: u64) -> Result<Gardee, crate::reponse::Erreur> {
    if mime != "image/png" && mime != "image/jpeg" {
        return Err(refus(Code::ImagePngOuJpeg));
    }
    if annoncee > 64 * 1024 * 1024 {
        return Err(refus(Code::ImageImporteeTropLourde));
    }
    let octets = octets_du_corps(corps, 64 * 1024 * 1024, Code::ImageImporteeTropLourde).await?;
    let sorties = etat.dossiers.sorties.clone();
    let (source, largeur, hauteur) =
        tokio::task::spawn_blocking(move || medias::garder_image_importee(&sorties, &octets, &mime))
            .await
            .map_err(Probleme::interne)??;
    Ok(Gardee {
        genre: "image",
        source,
        largeur,
        hauteur,
        secondes: None,
    })
}

/// Une vidéo, sa taille et sa durée lues par ffprobe : reçue à côté de sa place, gardée seulement si elle se lit.
async fn video(etat: &Etat, corps: Body, extension: &str, annoncee: u64) -> Result<Gardee, crate::reponse::Erreur> {
    if annoncee > LIMITE {
        return Err(trop_gros().into());
    }
    let (source, recue) = medias::place_de_video_importee(&etat.dossiers.sorties, extension)?;
    let lue = async {
        recevoir(corps, &recue).await?;
        // (Demandé après l'envoi, comme pour un son : refusée avant d'avoir tout lu, la raison n'arrivait pas à la page.)
        let ffmpeg = etat.ffmpeg.obtenir().await?;
        let jamais = Annulation::new();
        axolithe_media::film::mesurer(&ffmpeg, &recue, &jamais)
            .await
            .ok_or_else(|| Probleme::new(Code::VideoImporteeIllisible))
    }
    .await;
    let range = lue.and_then(|mesure| {
        std::fs::rename(&recue, etat.dossiers.sorties.join(&source.dossier).join(&source.nom))
            .map_err(Probleme::interne)?;
        Ok(mesure)
    });
    match range {
        Ok((largeur, hauteur, secondes)) => Ok(Gardee {
            genre: "video",
            source,
            largeur,
            hauteur,
            secondes: Some(secondes),
        }),
        Err(probleme) => {
            let _ = std::fs::remove_file(&recue);
            Err(probleme.into())
        }
    }
}
