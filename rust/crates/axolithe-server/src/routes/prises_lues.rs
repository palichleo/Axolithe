//! Les prises et les images jointes lues pour le chat (`axolithe_boucle::prises_lues`), avec ou sans le Studio : rien ici
//! ne demande la création ni un moteur. Les copies réduites d'une prise pour le modèle sont faites ici, par FFmpeg.

use std::path::PathBuf;
use std::sync::Weak;

use futures_util::FutureExt;
use futures_util::future::BoxFuture;
use serde_json::{Map, Value, json};

use axolithe_boucle::prises_lues::PrisesLues;
use axolithe_core::Annulation;
use axolithe_store::medias;
use axolithe_store::prises;
use axolithe_store::reglages::{self, Cle};

use crate::etat::{Etat, Interieur};

/// Les prises du serveur, vues de la boucle.
pub(super) struct PrisesDuServeur {
    pub(super) etat: Weak<Interieur>,
}

impl PrisesDuServeur {
    fn etat(&self) -> Option<Etat> {
        Etat::depuis(&self.etat)
    }
}

impl PrisesLues for PrisesDuServeur {
    fn prises_de_l_appel<'a>(&'a self, conversation: &'a str, appel: &'a str) -> BoxFuture<'a, Vec<Value>> {
        async move {
            let Some(etat) = self.etat() else {
                return Vec::new();
            };
            let session = etat.session.clone();
            let (conversation, appel) = (conversation.to_string(), appel.to_string());
            etat.base
                .faire(move |connexion| prises::de_l_appel(connexion, &session, &conversation, &appel))
                .await
                .unwrap_or_default()
                .into_iter()
                .map(Value::Object)
                .collect()
        }
        .boxed()
    }

    fn resultats_arrives(&self, conversation: &str) -> Vec<(String, String)> {
        self.etat().map_or_else(Vec::new, |etat| etat.arrives.de(conversation))
    }

    fn refaire_les_copies<'a>(&'a self, conversation: &'a str, id: &'a str) -> BoxFuture<'a, ()> {
        async move {
            if let Some(etat) = self.etat() {
                faire_les_copies(&etat, conversation, id).await;
            }
        }
        .boxed()
    }

    fn copies_jointes<'a>(&'a self, conversation: &'a str, messages: &'a [Value]) -> BoxFuture<'a, Map<String, Value>> {
        async move {
            match self.etat() {
                Some(etat) => copies_jointes(&etat, conversation, messages).await,
                None => Map::new(),
            }
        }
        .boxed()
    }

    fn planche(&self, prises: Vec<(String, String)>) -> BoxFuture<'_, Option<String>> {
        async move {
            let etat = self.etat()?;
            let ffmpeg = etat.ffmpeg.obtenir().await.ok()?;
            let travail = etat.dossiers.donnees.join("tmp");
            tokio::fs::create_dir_all(&travail).await.ok()?;
            axolithe_media::planche::planche_des_prises(&ffmpeg, &prises, &travail, &Annulation::new())
                .await
                .inspect_err(|probleme| tracing::info!("planche des prises non dessinée : {probleme}"))
                .ok()
        }
        .boxed()
    }
}

/// L'historique est gardé : une prise s'écrit dans la base (sinon pour la session seulement).
async fn historique(etat: &Etat) -> bool {
    reglages::lire(&etat.base, Cle::Preferences)
        .await
        .ok()
        .flatten()
        .and_then(|p| p.get("saveHistory").cloned())
        != Some(Value::Bool(false))
}

/// Les copies réduites des images jointes qui n'ont pas la leur, comme la page les fait (`fillCopies`).
pub(crate) async fn copies_jointes(etat: &Etat, conversation: &str, messages: &[Value]) -> Map<String, Value> {
    let mut copies = Map::new();
    for parties in messages.iter().filter_map(|message| message["content"].as_array()) {
        let images: Vec<&Value> = parties.iter().filter(|partie| partie["type"] == "image_url").collect();
        for partie in &images {
            let Some(fichier) = partie["file"].as_str().filter(|_| partie.get("image_url").is_none()) else {
                continue;
            };
            let (dossier, id, nom) = (
                etat.dossiers.historique.clone(),
                conversation.to_string(),
                fichier.to_string(),
            );
            let trouvee =
                tokio::task::spawn_blocking(move || axolithe_store::conversations::piece_jointe(&dossier, &id, &nom))
                    .await;
            let (Ok(Ok((chemin, _))), Ok(ffmpeg)) = (trouvee, etat.ffmpeg.obtenir().await) else {
                continue;
            };
            let travail = etat.dossiers.donnees.join("tmp");
            let faite =
                axolithe_media::copie::copie_reduite(&ffmpeg, &chemin, images.len(), &travail, &Annulation::new())
                    .await;
            if let Ok(copie) = faite {
                copies.insert(fichier.to_string(), json!(copie));
            }
        }
    }
    copies
}

/// Les copies réduites d'une prise, faites ici d'après ses fichiers, gardées pour la session comme celles de la page
/// (`analysisDataUrl`, et pour une vidéo `analysisFrames` : son premier instant, celui du milieu, le dernier). Rend
/// ce que le modèle regarde : la copie d'une image, la planche d'une vidéo (`prepareStoryboard`, que la page dessinait
/// et ne gardait pas). Un son, un objet : rien.
pub(crate) async fn faire_les_copies(etat: &Etat, conversation: &str, id: &str) -> Vec<String> {
    let session = etat.session.clone();
    let (lue_conversation, lu_id) = (conversation.to_string(), id.to_string());
    let Ok(fiche) = etat
        .base
        .faire(move |connexion| prises::obtenir(connexion, &session, &lue_conversation, &lu_id, false))
        .await
    else {
        return Vec::new();
    };
    let video = match fiche.get("mediaType").and_then(Value::as_str) {
        None | Some("image") => false,
        Some("video") => true,
        Some(_) => return Vec::new(),
    };
    let Ok(ffmpeg) = etat.ffmpeg.obtenir().await else {
        return Vec::new();
    };
    let travail = etat.dossiers.donnees.join("tmp");
    let _ = tokio::fs::create_dir_all(&travail).await;
    let sorties = fiche
        .get("outputs")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let nombre = sorties.len();
    let fps = fiche
        .get("parameters")
        .and_then(|p| p.get("fps"))
        .and_then(Value::as_f64)
        .filter(|fps| *fps > 0.0)
        .unwrap_or(24.0);
    let mut images = Vec::new();
    // Par sortie : sa copie, et les instants d'une vidéo.
    let mut copies: Vec<Option<(String, Option<Value>)>> = Vec::new();
    for (rang, sortie) in sorties.iter().enumerate() {
        if sortie.get("removed") == Some(&Value::Bool(true)) {
            copies.push(None);
            continue;
        }
        let Some(chemin) = original(etat, &fiche, rang).await else {
            copies.push(None);
            continue;
        };
        let annulation = Annulation::new();
        let faite = if video {
            axolithe_media::planche::planche_de_video(&ffmpeg, &chemin, fps, &travail, &annulation)
                .await
                .ok()
                .and_then(|planche| {
                    let instants: Vec<Value> = planche
                        .images
                        .iter()
                        .map(|(temps, url)| json!({"time": temps, "url": url}))
                        .collect();
                    let premiere = planche.images.first()?.1.clone();
                    images.push(planche.planche);
                    Some((premiere, Some(Value::Array(instants))))
                })
        } else {
            axolithe_media::copie::copie_reduite(&ffmpeg, &chemin, nombre, &travail, &annulation)
                .await
                .ok()
                .map(|copie| {
                    images.push(copie.clone());
                    (copie, None)
                })
        };
        copies.push(faite);
    }
    if images.is_empty() {
        return Vec::new();
    }
    let mut gardee = fiche;
    if let Some(Value::Array(sorties)) = gardee.get_mut("outputs") {
        for (sortie, copie) in sorties.iter_mut().zip(&copies) {
            if let (Some((copie, instants)), Some(objet)) = (copie, sortie.as_object_mut()) {
                objet.insert("analysisDataUrl".into(), json!(copie));
                if let Some(instants) = instants {
                    objet.insert("analysisFrames".into(), instants.clone());
                }
            }
        }
    }
    let ecrite = historique(etat).await;
    let session = etat.session.clone();
    let (conversation, id) = (conversation.to_string(), id.to_string());
    let _ = etat
        .base
        .faire(move |connexion| {
            // Effacée pendant que ses copies se faisaient : elle ne revient pas.
            prises::obtenir(connexion, &session, &conversation, &id, false)?;
            prises::mettre(connexion, &session, &Value::Object(gardee), ecrite)
        })
        .await;
    images
}

/// Le fichier d'origine de la sortie `rang` d'une prise, quand il est là.
async fn original(etat: &Etat, fiche: &Map<String, Value>, rang: usize) -> Option<PathBuf> {
    let source = medias::source_d_origine(fiche, rang).ok()?;
    let sorties = etat.dossiers.sorties.clone();
    let lu = tokio::task::spawn_blocking(move || medias::media_genere(&sorties, &source)).await;
    lu.ok()?.ok().map(|(chemin, ..)| chemin)
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::{ChoixCoffre, Options, lancer};
    use axolithe_core::chemins::Dossiers;
    use axolithe_essais::attendre_que;

    const CONV: &str = "11111111-2222-4333-8444-555555555555";
    const VIDEO: &str = "aaaaaaaa-0000-4000-8000-000000000001";

    /// La prise effacée pour de bon pendant que ses copies se font : elle ne revient pas dans la base.
    #[tokio::test]
    async fn une_prise_effacee_pendant_ses_copies_ne_revient_pas() {
        let (donnees, public) = (axolithe_essais::dossier().unwrap(), axolithe_essais::dossier().unwrap());
        std::fs::write(public.path().join("index.html"), "<!doctype html>").unwrap();
        let lance = lancer(Options {
            port: 0,
            dossiers: Dossiers::depuis(donnees.path().to_path_buf(), None, public.path().to_path_buf()),
            coffre: ChoixCoffre::Memoire,
            controle: Default::default(),
        })
        .await
        .unwrap();
        let etat = &lance.etat;
        if let Some(ffmpeg) = axolithe_media::ffmpeg::Ffmpeg::trouver(&donnees.path().join("nulle-part")).await {
            let video = etat.dossiers.sorties.join("video");
            std::fs::create_dir_all(&video).unwrap();
            let mut arguments = axolithe_media::ffmpeg::debut();
            arguments.extend(axolithe_media::ffmpeg::args([
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=640x360:rate=24:duration=20",
                "-pix_fmt",
                "yuv420p",
            ]));
            arguments.push(axolithe_media::ffmpeg::fichier(&video.join("clip.mp4")));
            axolithe_media::ffmpeg::lancer(
                &ffmpeg.ffmpeg,
                &arguments,
                Default::default(),
                &Annulation::new(),
                |_| {},
            )
            .await
            .unwrap();
            let prise = json!({
                "mediaType": "video", "id": VIDEO, "conversationId": CONV, "workflowId": "ltx-2-5",
                "workflowName": "LTX 2.5", "prompt": "un renard", "parameters": {}, "provider": "native",
                "createdAt": "2026-12-01T10:00:00.000Z",
                "outputs": [{ "source": { "filename": "clip.mp4", "subfolder": "video", "type": "output" } }],
            });
            prises::mettre(&mut etat.base.tenir(), &etat.session, &prise, true).unwrap();
            let effacement = async {
                attendre_que("la planche commencée", async || {
                    let commencee = std::fs::read_dir(etat.dossiers.donnees.join("tmp"))
                        .into_iter()
                        .flatten()
                        .any(|entree| entree.unwrap().file_name().to_string_lossy().starts_with("planche-"));
                    if commencee { Ok(()) } else { Err("pas encore") }
                })
                .await;
                etat.base
                    .tenir()
                    .execute_batch("DELETE FROM sorties; DELETE FROM creations;")
                    .unwrap();
            };
            tokio::join!(faire_les_copies(etat, CONV, VIDEO), effacement);
            let revenues: i64 = etat
                .base
                .tenir()
                .query_row("SELECT COUNT(*) FROM creations", [], |ligne| ligne.get(0))
                .unwrap();
            assert_eq!(revenues, 0);
        } else {
            eprintln!("pas de FFmpeg sur cette machine : l'effacement pendant les copies n'est pas essayé");
        }
        lance.etat.arret.annuler();
        lance.fini.await.unwrap();
    }
}
