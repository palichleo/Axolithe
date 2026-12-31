//! Le Lab (Paramètres) : les fichiers de modèle et pourquoi certains ne se convertissent pas (`axolithe_models::lab`), la
//! prévision pour sa carte ou une taille, puis la conversion (celle de `/api/generation/conversion`, qui la suit et
//! l'arrête), « L'utiliser », « Ouvrir le dossier » et la suppression de l'original. La page ne compte rien.

use std::path::{Path, PathBuf};

use axolithe_core::{Code, Probleme};
use axolithe_models::conversion::{Piece, cible, effacer_originaux};
use axolithe_models::fichiers::octets_convertis;
use axolithe_models::lab::{Fiche, Methode, couches, de_modele, du_dossier, fiche, prevoir};
use axolithe_models::reunis;
use axolithe_models::telechargements::EtatTache;
use axolithe_models::versions::{meme, originaux};
use axolithe_models::workflows::Workflow;
use axolithe_models::workflows::travail::DemandeFichier;
use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get as route_get, post as route_post};
use serde_json::{Map, Value, json};

use super::catalogue::{hors_du_fil, liste_actuelle, rafraichir};
use super::{lab_chat, lab_etude};
use crate::corps;
use crate::etat::Etat;
use crate::reponse::{Resultat, json};

const GO: f64 = (1u64 << 30) as f64;

pub fn routes() -> Router<Etat> {
    Router::new()
        .route("/api/lab", route_get(fichiers))
        .route("/api/lab/preview", route_post(prevision))
        .route("/api/lab/convert", route_post(convertir))
        .route("/api/lab/learn", route_post(apprendre))
        .route("/api/lab/release", route_post(rendre))
        .route("/api/lab/analysis", route_get(etude).post(etudier))
        .route("/api/lab/analysis/cancel", route_post(arreter_l_etude))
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
    let mut dite = hors_du_fil(move || {
        let mut dite = fiche(&chemin, &suivi.catalogue.familles.manifestes, famille.as_deref())?;
        if let Some(second) = second {
            dite.avec_second(&second);
        }
        Ok(dite)
    })
    .await?;
    let modele = modele.or_else(|| modeles.iter().find(|m| Some(&m.famille) == dite.family.as_ref()));
    if let Some(modele) = modele {
        let (suivi, livre, chemin) = (etat.clone(), modele.livre.clone(), PathBuf::from(&dite.path));
        dite = hors_du_fil(move || {
            let versions = &suivi.catalogue.versions;
            // La moitié d'une paire se convertit, mais ne sert pas ici.
            dite.missing = versions.manque_un_second(&livre, &chemin).map(|manque| manque.texte());
            dite.runs &= dite.missing.is_none();
            if seule && let Some(second) = versions.second_de(&livre, &chemin) {
                dite.avec_second(&second);
            }
            Ok(dite)
        })
        .await?;
    }
    if dite.kind.is_none()
        && let Some(famille) = famille_du_dossier(etat, Path::new(&dite.path)).await?
        && let Some(manifeste) = etat.catalogue.familles.manifestes.get(&famille)
    {
        dite.morceau_de(manifeste);
    }
    Ok(Nomme {
        fiche: dite,
        modele,
        version: !seule,
    })
}

/// La famille dont un modèle livré en dossier (TRELLIS) tient ce fichier.
async fn famille_du_dossier(etat: &Etat, chemin: &Path) -> Result<Option<String>, Probleme> {
    let listes = liste_actuelle(etat).await?;
    let (suivi, chemin) = (etat.clone(), chemin.to_path_buf());
    hors_du_fil(move || {
        let catalogue = &suivi.catalogue;
        let tient = |workflow: &Workflow| {
            let famille = workflow.pipeline();
            let specs = catalogue.familles.manifestes.get(famille)?.get("components")?;
            workflow.composants().iter().find_map(|(role, composant)| {
                (specs.get(role)?.get("format")?.as_str()? == "folder").then_some(())?;
                let demande = DemandeFichier {
                    sorte: role,
                    famille,
                    fichier: texte(composant, "file"),
                    encodeur: None,
                };
                let dossier = catalogue
                    .registre
                    .resoudre(texte(composant, "asset")?, demande)
                    .ok()?
                    .path;
                chemin
                    .ancestors()
                    .any(|parent| meme(parent, &dossier))
                    .then(|| famille.to_string())
            })
        };
        Ok(listes
            .into_iter()
            .filter_map(|workflow| serde_json::from_value::<Workflow>(workflow).ok())
            .find_map(|workflow| tient(&workflow)))
    })
    .await
}

fn dite(fiche: &Fiche, modele: Option<&Modele>, utilisee: bool) -> Result<Value, Probleme> {
    let mut dite = serde_json::to_value(fiche).map_err(Probleme::interne)?;
    dite["used"] = json!(utilisee);
    if fiche.kind.as_deref() == Some("llm") {
        dite["analysis"] = Value::Null;
    }
    if let Some(modele) = modele {
        dite["workflowId"] = json!(modele.id);
    }
    Ok(dite)
}

/// La mémoire de la carte qu'« Automatique » prend, en octets : la première.
pub(super) async fn carte(etat: &Etat) -> Option<u64> {
    let memoire = etat.moteurs.cartes.memoire_de_la_premiere().await?;
    Some(memoire as u64)
}

/// `GET /api/lab` : `{ card, files }`, la mémoire de sa première carte, les versions des modèles de création et les modèles
/// de chat.
async fn fichiers(State(etat): State<Etat>) -> Resultat {
    let modeles = modeles(&etat).await?;
    let donnees = super::modeles::llm_connus(&etat).await;
    let chats = super::modeles::llm_trouves(&etat, &donnees).await;
    let en_dossier = super::modeles::llm_en_dossier(&etat).await;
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
            let utilisee = meme(&chemin, Path::new(&donnees.en_usage.0));
            files.push(dite(&fiche, None, utilisee)?);
            vus.push(chemin);
        }
        for modele in &en_dossier {
            if let Ok(fiche) = de_modele(modele, &suivi.catalogue.familles.manifestes, None) {
                files.push(dite(&fiche, None, false)?);
            }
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

/// `POST /api/lab/learn` `{path, target}` : une version d'un modèle de chat apprend de son original, pour la première fois ou encore. Suivie et
/// arrêtée par `/api/generation/conversion`, comme sa conversion.
async fn apprendre(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let (chemin, demande) = demande(&entetes, corps).await?;
    if etat.arret.est_annulee() {
        return Err(Probleme::new(Code::ApplicationFermeture).into());
    }
    let commencee = lab_chat::faire_apprendre(&etat, &chemin, &demande).await?;
    Ok(json(StatusCode::ACCEPTED, &commencee))
}

/// `POST /api/lab/release` `{path}` : la place que prend encore l'analyse d'un modèle de chat (`file.kept`), pour que ses versions suivantes
/// aillent plus vite, revient à l'utilisateur. Ce qu'elle a appris reste.
async fn rendre(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let (chemin, _) = demande(&entetes, corps).await?;
    let rendus = lab_chat::rendre_la_place(&etat, &chemin).await?;
    Ok(json(StatusCode::OK, &json!({ "freed": rendus })))
}

fn octets_de(demande: &Map<String, Value>, cle: &str) -> Option<u64> {
    let go = demande.get(cle).and_then(Value::as_f64)?;
    (go > 0.0 && go < 100_000.0).then_some((go * GO) as u64)
}

/// Python manque à ce travail : à préparer d'abord, ce que la page propose, ou impossible sur cet ordinateur.
fn sans_python(etat: &Etat) -> Probleme {
    let piece = etat.blocs.piece(axolithe_core::blocs::PYTHON);
    match piece.filter(|piece| piece.possible() && !piece.la()) {
        Some(piece) => Probleme::new(Code::LabAPreparer).avec(
            "taille",
            axolithe_models::telechargements::octets_lisibles(piece.octets()),
        ),
        None => Probleme::new(Code::ConversionSansMoteur),
    }
}

/// Avant d'étudier ou de réduire un modèle de chat : les cartes d'ici le feraient elles-mêmes, il ne leur manque que Python.
/// `without` dans la demande : l'utilisateur s'en passe, l'outil du moteur le fera, moins fidèlement.
async fn exiger_python(etat: &Etat, demande: &Map<String, Value>) -> Result<(), Probleme> {
    if demande.get("without") == Some(&Value::Bool(true))
        || etat.moteur_python.a_un_python()
        || !lab_chat::les_cartes_le_pourraient(etat).await
    {
        return Ok(());
    }
    let manque = sans_python(etat);
    if manque.code == Code::LabAPreparer {
        Err(manque)
    } else {
        Ok(())
    }
}

/// `POST /api/lab/preview` `{path, go?, libre?}` (en Go) : `{ file, forecast, layers }`. `go` : une taille
/// choisie ; sinon sa première carte. `forecast.sizes` dit chaque taille d'un coup : la glissière ne redemande rien. `path` peut
/// être un dossier : `{ choices }` quand il tient plusieurs modèles, à redemander avec le `path` de l'un d'eux.
async fn prevision(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let (mut chemin, demande) = demande(&entetes, corps).await?;
    if chemin.is_dir() {
        let (suivi, dossier) = (etat.clone(), chemin.clone());
        let fiches = hors_du_fil(move || du_dossier(&dossier, &suivi.catalogue.familles.manifestes)).await?;
        match fiches.as_slice() {
            [seule] => chemin = PathBuf::from(&seule.path),
            plusieurs => {
                let choix: Result<Vec<Value>, _> = plusieurs.iter().map(|fiche| dite(fiche, None, false)).collect();
                return Ok(json(StatusCode::OK, &json!({ "choices": choix? })));
            }
        }
    }
    let modeles = modeles(&etat).await?;
    let nomme = nommer(&etat, &modeles, &chemin).await?;
    if nomme.fiche.method == Some(Methode::Gguf) {
        let chemin = PathBuf::from(&nomme.fiche.path);
        // (Livré en dossier, il ne se lit même pas sans Python.)
        let prevue = lab_chat::prevision(&etat, &chemin, &demande).await;
        let mut prevue = prevue.map_err(|probleme| {
            if probleme.code == Code::ConversionSansMoteur {
                sans_python(&etat)
            } else {
                probleme
            }
        })?;
        let mut prendre = |cle: &str| prevue.as_object_mut().and_then(|prevue| prevue.remove(cle));
        let dits = ["contextMax", "vision", "analysis", "kept"].map(|cle| (cle, prendre(cle)));
        prevue["file"] = dite(&nomme.fiche, None, lab_chat::en_usage(&etat, &chemin).await?)?;
        for (cle, dit) in dits {
            prevue["file"][cle] = json!(dit);
        }
        return Ok(json(StatusCode::OK, &prevue));
    }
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
    let fiche = nomme.fiche;
    let (forecast, layers) = hors_du_fil(move || {
        let dossier = chemin.parent().unwrap_or(&chemin);
        let disque = axolithe_core::disque::place(dossier)
            .ok()
            .map(|place| (place.libre, reserve));
        let layers = fiche.method.and_then(|_| couches(&chemin));
        let prevue = prevoir(&fiche, layers.as_ref(), visee, garde, vitesse, disque);
        Ok((prevue, layers))
    })
    .await?;
    Ok(json(
        StatusCode::OK,
        &json!({ "file": file, "forecast": forecast, "layers": layers }),
    ))
}

/// `POST /api/lab/convert` `{path, without?}` (la cible de la prévision en plus, pour les méthodes qui la liront) : commence, à côté de
/// l'original. Suivie et arrêtée par `/api/generation/conversion`.
async fn convertir(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let (chemin, demande) = demande(&entetes, corps).await?;
    if etat.arret.est_annulee() {
        return Err(Probleme::new(Code::ApplicationFermeture).into());
    }
    let modeles = modeles(&etat).await?;
    let nomme = nommer(&etat, &modeles, &chemin).await?;
    if nomme.fiche.method == Some(Methode::Gguf) {
        exiger_python(&etat, &demande).await?;
        let commencee = lab_chat::convertir(&etat, Path::new(&nomme.fiche.path), &demande).await?;
        return Ok(json(StatusCode::ACCEPTED, &commencee));
    }
    if nomme.fiche.converted_bytes.is_none() {
        return Err(nomme.fiche.refus().into());
    }
    let pieces = match nomme.modele.filter(|_| nomme.version) {
        Some(modele) => {
            let (suivi, livre, fichier) = (etat.clone(), modele.livre.clone(), chemin.clone());
            hors_du_fil(move || suivi.catalogue.versions.a_convertir(&livre, &fichier)).await?
        }
        None => {
            let livre = nomme.modele.map(|modele| modele.livre.clone());
            let (suivi, premier) = (etat.clone(), chemin.clone());
            hors_du_fil(move || {
                let versions = &suivi.catalogue.versions;
                let second = livre.and_then(|livre| versions.second_de(&livre, &premier));
                let second = second.filter(|second| !cible(second).exists());
                let piece = |un: PathBuf| {
                    let mut siens = reunis::de(&un).fichiers;
                    let octets = octets_convertis(&siens)?;
                    let de = siens.remove(0);
                    Some(Piece {
                        vers: cible(&de),
                        de,
                        suite: siens,
                        octets,
                        passage: None,
                    })
                };
                Ok(std::iter::once(premier).chain(second).filter_map(piece).collect())
            })
            .await?
        }
    };
    if !pieces.is_empty() && !etat.moteur_python.a_un_python() {
        return Err(sans_python(&etat).into());
    }
    let reserve = pieces
        .first()
        .map_or(0, |piece| super::conversion::a_telecharger(&etat, &piece.vers));
    let commencee = etat.conversions.commencer(pieces, reserve)?;
    Ok(json(StatusCode::ACCEPTED, &commencee))
}

/// `GET /api/lab/analysis` : où en est l'étude d'un modèle de chat, avec toutes les parties déjà essayées.
async fn etude(State(etat): State<Etat>) -> Resultat {
    Ok(json(StatusCode::OK, &etat.etudes.vue()))
}

/// `POST /api/lab/analysis` `{path, without?}` : étudie ce modèle de chat, en fond. Suivie sur le fil (`analyse`).
async fn etudier(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let (chemin, demande) = demande(&entetes, corps).await?;
    if etat.arret.est_annulee() {
        return Err(Probleme::new(Code::ApplicationFermeture).into());
    }
    let modeles = modeles(&etat).await?;
    let nomme = nommer(&etat, &modeles, &chemin).await?;
    if nomme.fiche.method != Some(Methode::Gguf) {
        return Err(nomme.fiche.refus().into());
    }
    exiger_python(&etat, &demande).await?;
    let commencee = lab_etude::commencer(&etat, Path::new(&nomme.fiche.path)).await?;
    Ok(json(StatusCode::ACCEPTED, &commencee))
}

async fn arreter_l_etude(State(etat): State<Etat>) -> Resultat {
    etat.etudes.arreter();
    Ok(json(StatusCode::OK, &etat.etudes.vue()))
}

/// `POST /api/lab/use` `{path}` (la version convertie, ou son original) : son modèle la prend, l'original gardé à côté. Un
/// fichier choisi hors des dossiers devient d'abord l'un des siens.
async fn utiliser(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    super::catalogue::libre(&etat)?;
    let (chemin, demande) = demande(&entetes, corps).await?;
    // Une version nommée : celle d'un modèle de chat, qui en a une par taille.
    if demande.contains_key("target") {
        let prise = lab_chat::utiliser(&etat, &chemin, &demande).await?;
        return Ok(json(StatusCode::OK, &prise));
    }
    let modeles = modeles(&etat).await?;
    let nomme = nommer(&etat, &modeles, &chemin).await?;
    let convertie = match cible(&chemin) {
        convertie if convertie.is_file() => convertie,
        // Lui-même, quand il n'a plus rien à convertir et que son modèle le lit.
        _ if nomme.fiche.method.is_none() && nomme.fiche.runs => chemin.clone(),
        _ => return Err(Probleme::new(Code::VersionAbsente).into()),
    };
    let Some(modele) = nomme.modele else {
        return Err(nomme.fiche.refus().into());
    };
    let (suivi, livre, voulue) = (etat.clone(), modele.livre.clone(), convertie.clone());
    let manque = hors_du_fil(move || Ok(suivi.catalogue.versions.manque_un_second(&livre, &voulue))).await?;
    if let Some(manque) = manque {
        return Err(manque.into());
    }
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
    match nomme.fiche.method {
        Some(Methode::Int8) => {}
        Some(Methode::Gguf) => {
            let freed = lab_chat::supprimer_original(&etat, Path::new(&nomme.fiche.path)).await?;
            return Ok(json(StatusCode::OK, &json!({ "freed": freed })));
        }
        None => return Err(nomme.fiche.refus().into()),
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
