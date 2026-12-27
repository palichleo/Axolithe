//! Le Lab (Paramètres) : les fichiers de modèle et pourquoi certains ne se convertissent pas (`axolithe_models::lab`), la
//! prévision pour sa carte ou une taille, puis la conversion (celle de `/api/generation/conversion`, qui la suit et
//! l'arrête), « L'utiliser », « Ouvrir le dossier » et la suppression de l'original. La page ne compte rien.

use std::path::{Path, PathBuf};

use axolithe_core::{Code, Probleme};
use axolithe_models::conversion::{Piece, cible, effacer_originaux};
use axolithe_models::lab::{Fiche, detail, fiche, prevoir};
use axolithe_models::telechargements::EtatTache;
use axolithe_models::versions::{meme, originaux};
use axolithe_models::workflows::Workflow;
use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get as route_get, post as route_post};
use serde_json::{Map, Value, json};

use super::catalogue::{hors_du_fil, liste_actuelle, rafraichir};
use crate::corps;
use crate::etat::Etat;
use crate::reponse::{Resultat, json};

const GO: f64 = (1u64 << 30) as f64;

pub fn routes() -> Router<Etat> {
    Router::new()
        .route("/api/lab", route_get(fichiers))
        .route("/api/lab/preview", route_post(prevision))
        .route("/api/lab/convert", route_post(convertir))
        .route("/api/lab/use", route_post(utiliser))
        .route("/api/lab/folder", route_post(ouvrir_le_dossier))
        .route("/api/lab/original", route_post(supprimer_original))
}

/// Le modèle d'une famille : son workflow livré, et les versions qu'Axolithe lui connaît.
struct Modele {
    id: String,
    famille: String,
    livre: Workflow,
    liste: Vec<Value>,
}

/// Les modèles de création dont le fichier se choisit, un par famille.
async fn modeles(etat: &Etat) -> Result<Vec<Modele>, Probleme> {
    rafraichir(etat).await?;
    let listes = liste_actuelle(etat).await?;
    let suivi = etat.clone();
    hors_du_fil(move || {
        let mut modeles: Vec<Modele> = Vec::new();
        for ligne in listes.iter().filter(|w| w.get("builtin") == Some(&Value::Bool(true))) {
            let Some(id) = ligne.get("id").and_then(Value::as_str) else {
                continue;
            };
            let Some(livre) = suivi.catalogue.livre(id) else {
                continue;
            };
            if modeles.iter().any(|modele| modele.famille == livre.pipeline()) {
                continue;
            }
            let Some(mut liste) = suivi.catalogue.versions.liste(&livre, None) else {
                continue;
            };
            let liste = liste
                .get_mut("versions")
                .and_then(Value::as_array_mut)
                .map(std::mem::take)
                .unwrap_or_default();
            modeles.push(Modele {
                id: id.to_string(),
                famille: livre.pipeline().to_string(),
                livre,
                liste,
            });
        }
        Ok(modeles)
    })
    .await
}

fn texte<'a>(valeur: &'a Value, cle: &str) -> Option<&'a str> {
    valeur.get(cle).and_then(Value::as_str)
}

fn version_de<'a>(modele: &'a Modele, chemin: &Path) -> Option<&'a Value> {
    modele
        .liste
        .iter()
        .find(|version| texte(version, "path").is_some_and(|sien| meme(Path::new(sien), chemin)))
}

/// La fiche d'une version, avec son second fichier.
fn fiche_de(etat: &Etat, modele: &Modele, version: &Value) -> Result<Fiche, Probleme> {
    let chemin = Path::new(texte(version, "path").unwrap_or_default());
    let mut dite = fiche(chemin, &etat.catalogue.familles.manifestes, Some(&modele.famille))?;
    if let Some(second) = version.get("companion").and_then(|c| texte(c, "path")) {
        dite.avec_second(Path::new(second));
    }
    Ok(dite)
}

/// Un fichier nommé par la page : la version d'un modèle, ou un fichier choisi ailleurs.
struct Nomme<'a> {
    fiche: Fiche,
    /// Le second fichier de sa recette, converti avec lui.
    second: Option<PathBuf>,
    /// Le modèle dont il est une version, ou dont la famille le lit.
    modele: Option<&'a Modele>,
    version: bool,
}

async fn nommer<'a>(etat: &Etat, modeles: &'a [Modele], chemin: &Path) -> Result<Nomme<'a>, Probleme> {
    let connu = modeles
        .iter()
        .find_map(|modele| version_de(modele, chemin).map(|version| (modele, version.clone())));
    let (suivi, chemin) = (etat.clone(), chemin.to_path_buf());
    let (modele, version) = match connu {
        Some((modele, version)) => (Some(modele), Some(version)),
        None => (None, None),
    };
    let seule = version.is_none();
    let famille = modele.map(|m| m.famille.clone());
    let second = version
        .as_ref()
        .and_then(|v| v.get("companion"))
        .and_then(|c| texte(c, "path"))
        .map(PathBuf::from);
    let sien = second.clone();
    let dite = hors_du_fil(move || {
        let mut dite = fiche(&chemin, &suivi.catalogue.familles.manifestes, famille.as_deref())?;
        if let Some(second) = sien {
            dite.avec_second(&second);
        }
        Ok(dite)
    })
    .await?;
    let modele = modele.or_else(|| modeles.iter().find(|m| Some(&m.famille) == dite.family.as_ref()));
    Ok(Nomme {
        fiche: dite,
        second,
        modele,
        version: !seule,
    })
}

fn dite(fiche: &Fiche, modele: Option<&Modele>, utilisee: bool) -> Result<Value, Probleme> {
    let mut dite = serde_json::to_value(fiche).map_err(Probleme::interne)?;
    dite["used"] = json!(utilisee);
    if let Some(modele) = modele {
        dite["workflowId"] = json!(modele.id);
    }
    Ok(dite)
}

/// La mémoire de la carte qu'« Automatique » prend, en octets : la première.
async fn carte(etat: &Etat) -> Option<u64> {
    let memoire = etat.moteurs.cartes.memoire_de_la_premiere().await?;
    Some(memoire as u64)
}

/// `GET /api/lab` : `{ card, files }`, la mémoire de sa première carte, les versions des modèles de création et les modèles
/// de chat.
async fn fichiers(State(etat): State<Etat>) -> Resultat {
    let modeles = modeles(&etat).await?;
    let donnees = super::modeles::llm_connus(&etat).await;
    let chats = super::modeles::llm_trouves(&etat, &donnees).await;
    let suivi = etat.clone();
    let files = hors_du_fil(move || {
        let mut vus: Vec<PathBuf> = Vec::new();
        let mut files = Vec::new();
        for modele in &modeles {
            for version in &modele.liste {
                let Ok(fiche) = fiche_de(&suivi, modele, version) else {
                    continue;
                };
                let chemin = PathBuf::from(&fiche.path);
                if !vus.iter().any(|vu| meme(vu, &chemin)) {
                    let utilisee = version.get("used") == Some(&Value::Bool(true));
                    files.push(dite(&fiche, Some(modele), utilisee)?);
                    vus.push(chemin);
                }
            }
        }
        for llm in donnees.models.iter().chain(&chats) {
            let chemin = PathBuf::from(&llm.model_path);
            if vus.iter().any(|vu| meme(vu, &chemin)) {
                continue;
            }
            let Ok(fiche) = fiche(&chemin, &suivi.catalogue.familles.manifestes, None) else {
                continue;
            };
            files.push(dite(&fiche, None, false)?);
            vus.push(chemin);
        }
        Ok(files)
    })
    .await?;
    let carte = carte(&etat).await;
    Ok(json(StatusCode::OK, &json!({ "card": carte, "files": files })))
}

/// Le fichier que la demande nomme, et le reste de la demande.
async fn demande(entetes: &HeaderMap, corps: Body) -> Resultat<(PathBuf, Map<String, Value>)> {
    let demande = corps::objet(entetes, corps, corps::LIMITE).await?;
    let chemin = demande
        .get("path")
        .and_then(Value::as_str)
        .filter(|chemin| !chemin.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| Probleme::new(Code::VersionInvalide))?;
    Ok((chemin, demande))
}

fn octets_de(demande: &Map<String, Value>, cle: &str) -> Option<u64> {
    let go = demande.get(cle).and_then(Value::as_f64)?;
    (go > 0.0 && go < 100_000.0).then_some((go * GO) as u64)
}

/// `POST /api/lab/preview` `{path, go?, libre?}` (en Go) : `{ file, forecast, layers, precisions }`. `go` : une taille
/// choisie ; sinon sa première carte. `forecast.sizes` dit chaque taille d'un coup : la glissière ne redemande rien.
async fn prevision(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let (chemin, demande) = demande(&entetes, corps).await?;
    let modeles = modeles(&etat).await?;
    let nomme = nommer(&etat, &modeles, &chemin).await?;
    let visee = match octets_de(&demande, "go") {
        Some(taille) => Some(taille),
        None => carte(&etat).await,
    };
    let garde = octets_de(&demande, "libre");
    let vitesse = etat.conversions.vitesse();
    let reserve = super::conversion::a_telecharger(&etat, &chemin);
    let utilisee = nomme
        .modele
        .and_then(|modele| version_de(modele, &chemin))
        .is_some_and(|version| version.get("used") == Some(&Value::Bool(true)));
    let file = dite(&nomme.fiche, nomme.modele, utilisee)?;
    let (fiche, second) = (nomme.fiche, nomme.second);
    let (forecast, detail) = hors_du_fil(move || {
        let dossier = chemin.parent().unwrap_or(&chemin);
        let libre = axolithe_core::disque::place(dossier).ok().map(|place| place.libre);
        let fichiers: Vec<&Path> = [Some(chemin.as_path()), second.as_deref()]
            .into_iter()
            .flatten()
            .collect();
        let detail = fiche.method.map(|_| detail(&fichiers)).unwrap_or_default();
        let disque = libre.map(|libre| (libre, reserve));
        let prevue = prevoir(&fiche, detail.layers.as_ref(), visee, garde, vitesse, disque);
        Ok((prevue, detail))
    })
    .await?;
    let mut dite = serde_json::to_value(detail).map_err(Probleme::interne)?;
    dite["file"] = file;
    dite["forecast"] = serde_json::to_value(forecast).map_err(Probleme::interne)?;
    Ok(json(StatusCode::OK, &dite))
}

/// Pourquoi ce fichier ne se convertit pas.
fn refus(fiche: &Fiche) -> Probleme {
    if let Some(deja) = fiche.deja() {
        return deja;
    }
    let code = if fiche.kind.as_deref() == Some("llm") {
        Code::LabChat
    } else if fiche.family.is_none() {
        Code::LabInconnu
    } else {
        Code::ConversionPasEncore
    };
    Probleme::new(code).avec("fichier", &fiche.file)
}

/// `POST /api/lab/convert` `{path}` (la cible de la prévision en plus, pour les méthodes qui la liront) : commence, à côté de
/// l'original. Suivie et arrêtée par `/api/generation/conversion`.
async fn convertir(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let (chemin, _) = demande(&entetes, corps).await?;
    if etat.arret.est_annulee() {
        return Err(Probleme::new(Code::ApplicationFermeture).into());
    }
    let modeles = modeles(&etat).await?;
    let nomme = nommer(&etat, &modeles, &chemin).await?;
    let Some(modele) = nomme.modele else {
        return Err(refus(&nomme.fiche).into());
    };
    let pieces = if nomme.version {
        let (suivi, livre, fichier) = (etat.clone(), modele.livre.clone(), chemin.clone());
        hors_du_fil(move || suivi.catalogue.versions.a_convertir(&livre, &fichier)).await?
    } else {
        match nomme.fiche.converted_bytes {
            Some(octets) => vec![Piece {
                vers: cible(&chemin),
                de: chemin.clone(),
                octets,
            }],
            None => return Err(refus(&nomme.fiche).into()),
        }
    };
    if !pieces.is_empty() && !etat.moteur_python.a_un_python() {
        return Err(Probleme::new(Code::ConversionSansMoteur).into());
    }
    let reserve = pieces
        .first()
        .map_or(0, |piece| super::conversion::a_telecharger(&etat, &piece.vers));
    let commencee = etat.conversions.commencer(&modele.id, pieces, reserve)?;
    Ok(json(StatusCode::ACCEPTED, &commencee))
}

/// `POST /api/lab/use` `{path}` (l'original) : son modèle prend la version convertie, l'original gardé à côté. Un fichier
/// choisi hors des dossiers devient d'abord l'un des siens.
async fn utiliser(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    super::catalogue::libre(&etat)?;
    let (chemin, _) = demande(&entetes, corps).await?;
    let convertie = cible(&chemin);
    if !convertie.is_file() {
        return Err(Probleme::new(Code::VersionAbsente).into());
    }
    let modeles = modeles(&etat).await?;
    let nomme = nommer(&etat, &modeles, &chemin).await?;
    let Some(modele) = nomme.modele else {
        return Err(refus(&nomme.fiche).into());
    };
    if !nomme.version {
        let (suivi, famille, fichier) = (etat.clone(), modele.famille.clone(), chemin.clone());
        hors_du_fil(move || suivi.catalogue.versions.ajouter(&famille, &fichier)).await?;
        rafraichir(&etat).await?;
    }
    super::catalogue::prendre_version(&etat, modele.id.clone(), convertie).await?;
    Ok(json(StatusCode::OK, &json!({ "workflowId": modele.id })))
}

/// `POST /api/lab/folder` `{path}` : le dossier d'un fichier de modèle qui existe, montré dans l'explorateur du système.
async fn ouvrir_le_dossier(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let (chemin, _) = demande(&entetes, corps).await?;
    let dossier = hors_du_fil(move || {
        fiche(&chemin, &etat.catalogue.familles.manifestes, None)?;
        let dossier = chemin.parent().unwrap_or(&chemin).to_path_buf();
        axolithe_machine::systeme::montrer_le_dossier(&dossier)?;
        Ok(dossier)
    })
    .await?;
    Ok(json(StatusCode::OK, &json!({ "opened": dossier.to_string_lossy() })))
}

/// L'un des workflows de la famille se sert-il de `chemin` ?
async fn en_usage(etat: &Etat, modele: &Modele, chemin: &Path) -> Result<bool, Probleme> {
    let listes = liste_actuelle(etat).await?;
    let (suivi, livre, chemin) = (etat.clone(), modele.livre.clone(), chemin.to_path_buf());
    hors_du_fil(move || {
        Ok(listes
            .into_iter()
            .filter_map(|w| serde_json::from_value::<Workflow>(w).ok())
            .filter(|w| w.pipeline() == livre.pipeline())
            .any(|effectif| {
                let liste = suivi.catalogue.versions.liste(&livre, Some(&effectif));
                liste
                    .as_ref()
                    .and_then(|liste| liste.get("versions"))
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .any(|v| {
                        v.get("used") == Some(&Value::Bool(true))
                            && texte(v, "path").is_some_and(|sien| meme(Path::new(sien), &chemin))
                    })
            }))
    })
    .await
}

/// `POST /api/lab/original` `{path}` : l'original converti, supprimé pour rendre sa place (la page demande avant), son second
/// fichier avec lui s'il ne sert qu'à lui. Jamais un fichier dont un modèle se sert.
async fn supprimer_original(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    super::catalogue::libre(&etat)?;
    let (chemin, _) = demande(&entetes, corps).await?;
    if etat.conversions.etat().state == EtatTache::Running {
        return Err(Probleme::new(Code::ConversionEnCours).into());
    }
    let modeles = modeles(&etat).await?;
    let nomme = nommer(&etat, &modeles, &chemin).await?;
    // Seul un original de modèle qui se convertit s'efface ici.
    if nomme.fiche.method.is_none() {
        return Err(refus(&nomme.fiche).into());
    }
    let chemins = match nomme.modele.filter(|_| nomme.version) {
        Some(modele) => originaux(modele.liste.iter().filter_map(Value::as_object), &chemin),
        None => vec![chemin],
    };
    if let Some(modele) = nomme.modele {
        for chemin in &chemins {
            if en_usage(&etat, modele, chemin).await? {
                let nom = chemin.file_name().unwrap_or_default().to_string_lossy().into_owned();
                return Err(Probleme::new(Code::ConversionOriginalGarde).avec("fichier", nom).into());
            }
        }
    }
    let freed = hors_du_fil(move || effacer_originaux(&chemins)).await?;
    rafraichir(&etat).await?;
    Ok(json(StatusCode::OK, &json!({ "freed": freed })))
}
