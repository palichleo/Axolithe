//! Les copies des conversations (`axolithe_store::copies`), vues de la page et tenues par le serveur.
//!
//! - `GET /api/copies` : `{copies: [{name, day, return}], bytes, folder, absent, failed}`, la plus récente d'abord.
//! - `POST /api/copies/revenir` `{name}` : la copie se prépare, puis le serveur se relance et l'ouvre ; ce qui a été écrit depuis devient
//!   une copie. Refusé quand quelque chose tourne, comme « Redémarrer ».
//! - `POST /api/copies/dossier` `{folder}` : où vont les copies ; rien, avec les conversations.
//!
//! En fond (`en_continu`) : ce qui s'efface pour de bon part aussi des copies, aussitôt ; la copie du jour, elle, attend que rien ne
//! travaille, et s'arrête dès que quelque chose commence.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use axolithe_core::evenements::Genre as Evenement;
use axolithe_core::{Code, Probleme};
use axolithe_store::copies::{self, Moyens, Rate};
use axolithe_store::instants::maintenant_ms;
use axum::Router;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::routing::{get as route_get, post as route_post};
use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::time::Instant;

use super::systeme;
use crate::corps;
use crate::etat::Etat;
use crate::reponse::{Resultat, json};

/// Le calme : rien n'a travaillé, deux regards de suite.
const REGARD: Duration = Duration::from_secs(60);
/// Une fois le soin fait, le suivant n'est pas pressé ; un disque externe qui dort n'est pas réveillé toutes les minutes.
const SOIN: Duration = Duration::from_secs(3600);
/// Une version à l'essai, regardée jusqu'à sa confirmation.
const ESSAI: Duration = Duration::from_secs(1);
/// Le temps qu'une copie en cours met à voir que l'utilisateur travaille.
const TRAVAIL_VU_EN: Duration = Duration::from_millis(300);

pub fn routes() -> Router<Etat> {
    Router::new()
        .route("/api/copies", route_get(lire))
        .route("/api/copies/revenir", route_post(revenir))
        .route("/api/copies/dossier", route_post(dossier))
}

async fn a_part<T: Send + 'static>(travail: impl FnOnce() -> T + Send + 'static) -> Result<T, Probleme> {
    tokio::task::spawn_blocking(travail).await.map_err(Probleme::interne)
}

async fn vue(etat: &Etat) -> Result<Value, Probleme> {
    let donnees = etat.dossiers.donnees.clone();
    let vue = a_part(move || copies::voir(&donnees))
        .await?
        .map_err(Probleme::interne)?;
    let liste: Vec<Value> = vue
        .copies
        .iter()
        .map(|copie| json!({ "name": copie.nom, "day": copie.jour, "return": copie.retour }))
        .collect();
    Ok(json!({
        "copies": liste, "bytes": vue.octets, "folder": vue.ailleurs, "absent": vue.absent, "failed": vue.ratee,
    }))
}

async fn lire(State(etat): State<Etat>) -> Resultat {
    let vue = vue(&etat).await?;
    // Un disque rebranché se voit peut-être à cet instant : ce qui l'attendait se fait.
    copies::reveiller();
    Ok(json(StatusCode::OK, &vue))
}

async fn dossier(State(etat): State<Etat>, demande: Request) -> Resultat {
    let (parties, corps_) = demande.into_parts();
    let lu = corps::objet(&parties.headers, corps_, corps::LIMITE).await?;
    let choisi = lu
        .get("folder")
        .and_then(Value::as_str)
        .filter(|dossier| !dossier.trim().is_empty());
    let (donnees, choisi) = (etat.dossiers.donnees.clone(), choisi.map(PathBuf::from));
    a_part(move || copies::choisir(&donnees, choisi.as_deref())).await??;
    copies::reveiller();
    Ok(json(StatusCode::OK, &vue(&etat).await?))
}

async fn revenir(State(etat): State<Etat>, demande: Request) -> Resultat {
    let (parties, corps_) = demande.into_parts();
    let lu = corps::objet(&parties.headers, corps_, corps::LIMITE).await?;
    let nom = lu.get("name").and_then(Value::as_str).unwrap_or_default().to_owned();
    let libre = async || {
        if etat.arret.est_annulee() || etat.llama.installation_en_cours() || systeme::occupe(&etat).await {
            return Err(Probleme::new(Code::RelanceOccupee));
        }
        Ok(())
    };
    libre().await?;
    let donnees = etat.dossiers.donnees.clone();
    let arret = etat.arret.clone();
    a_part(move || copies::preparer(&donnees, &nom, maintenant_ms(), &|| !arret.est_annulee())).await??;
    // Une réponse a pu commencer pendant ce temps : rien n'est changé.
    let parti = match libre().await {
        Ok(()) => systeme::lancer_le_suivant(&etat, true),
        Err(occupe) => Err(occupe),
    };
    if let Err(probleme) = parti {
        copies::annuler(&etat.dossiers.donnees);
        return Err(probleme.into());
    }
    Ok(json(StatusCode::ACCEPTED, &json!({ "relaunching": true })))
}

/// Ce qui s'est effacé pour de bon part des copies, et le disque débranché se dit, une fois.
async fn rattraper(etat: &Etat) {
    let (donnees, arret) = (etat.dossiers.donnees.clone(), etat.arret.clone());
    let fait = a_part(move || {
        copies::rattraper(&donnees, maintenant_ms(), &|| !arret.est_annulee());
        copies::a_dire(&donnees)
    });
    match fait.await {
        Ok(true) => {
            etat.fil.publier(Evenement::Copies, json!({ "absent": true }));
        }
        Ok(false) => {}
        Err(erreur) => tracing::warn!("effacement dans les copies : {erreur}"),
    }
}

/// Tout le soin des copies ; il s'arrête dès que quelque chose travaille, ou s'efface pour de bon. Faux : à refaire au prochain calme.
async fn soigner(etat: &Etat, reveil: &watch::Receiver<u64>) -> bool {
    let stop = Arc::new(AtomicBool::new(false));
    let (vu, dossiers) = (stop.clone(), etat.dossiers.clone());
    let soin = a_part(move || {
        let moyens = Moyens {
            continuer: &|| !vu.load(Ordering::Relaxed),
            libre: &|dossier| axolithe_core::disque::place(dossier).ok().map(|place| place.libre),
        };
        copies::entretenir(&dossiers.donnees, &dossiers.base(), &moyens, maintenant_ms())
    });
    tokio::pin!(soin);
    loop {
        tokio::select! {
            fait = &mut soin => return match fait {
                Ok(Ok(_)) => true,
                Ok(Err(Rate::Arretee)) => false,
                Ok(Err(rate)) => {
                    tracing::warn!("copie des conversations : {rate}");
                    true
                }
                Err(erreur) => {
                    tracing::warn!("copie des conversations : {erreur}");
                    true
                }
            },
            () = tokio::time::sleep(TRAVAIL_VU_EN) => {
                if etat.arret.est_annulee() || reveil.has_changed().unwrap_or(true) || systeme::occupe(etat).await {
                    stop.store(true, Ordering::Relaxed);
                }
            }
        }
    }
}

pub async fn en_continu(etat: Etat) {
    let mut reveil = copies::reveil();
    // Ce qu'un arrêt a coupé, d'abord.
    rattraper(&etat).await;
    let (mut calme, mut soin) = (false, Instant::now());
    // (À heure fixe : être réveillé ne repousse pas le regard suivant.)
    let mut regard = Instant::now() + REGARD;
    loop {
        let essai = copies::a_l_essai(&etat.dossiers.donnees);
        tokio::select! {
            () = etat.arret.annulee() => return,
            dit = reveil.changed() => {
                if dit.is_err() {
                    return;
                }
                rattraper(&etat).await;
                soin = Instant::now();
                continue;
            }
            () = tokio::time::sleep_until(if essai { Instant::now() + ESSAI } else { regard }) => {}
        }
        if essai {
            if !copies::a_l_essai(&etat.dossiers.donnees) {
                rattraper(&etat).await;
            }
            continue;
        }
        regard = Instant::now() + REGARD;
        let deja = calme;
        calme = !systeme::occupe(&etat).await;
        if calme && deja && Instant::now() >= soin {
            rattraper(&etat).await;
            if soigner(&etat, &reveil).await {
                soin = Instant::now() + SOIN;
            }
        }
    }
}
