//! Les modèles (étape 3, `axolithe-models`) : « Vos LLM », les téléchargements des modèles et leurs licences ; la page
//! Modèles ; la table des usages : `capacites.rs`. llama.cpp et le LLM conseillé : `llama.rs`.
//!
//! Ce que ces routes ne font pas encore : relancer le modèle de chat après un choix ou un retrait (les moteurs,
//! étape 4 : aucun ne tourne encore).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use axolithe_core::coffre::Coffre;
use axolithe_core::file::{Acces, Demande, Genre, Lieu, Politique};
use axolithe_core::{Code, Probleme};
use axolithe_engines::etat::EtatModele;
use axolithe_engines::llama::{Moment, Raison};
use axolithe_engines::reglages::ConfigLlm;
use axolithe_models::arbre;
use axolithe_models::bibliotheque::fichiers::{self, Bilan, Fichier};
use axolithe_models::bibliotheque::{self, Bibliotheque, Donnees, Llm};
use axolithe_models::dossiers::{DossiersModeles, Racines};
use axolithe_models::familles::Familles;
use axolithe_models::gguf::dflash;
use axolithe_models::gguf::nature::Fiche;
use axolithe_models::loras_llm::Lora;
use axolithe_models::origine::Marque;
use axolithe_models::reglages::{self as reglages_du_llm, Dflash};
use axolithe_models::reunis::Modele;
use axolithe_models::sources::{self, Licence, licences_par_workflow};
use axolithe_models::telechargements::{AbsentPour, DossierDe, Telechargements};
use axolithe_models::workflows::{self, Origine, Workflow};
use axolithe_store::reglages::{self, Cle};
use axum::Router;
use axum::extract::{Query, Request, State};
use axum::http::StatusCode;
use axum::routing::{get as route_get, post as route_post};
use serde_json::{Map, Value, json};

use crate::corps;
use crate::etat::Etat;
use crate::reponse::{Resultat, json};
use crate::routes::distants::tenir_le_chat;

pub(crate) mod loras;
pub(crate) mod preparer;

pub fn routes() -> Router<Etat> {
    Router::new()
        .route("/api/models", route_get(vue_des_llm))
        .route("/api/models/add", route_post(ajouter))
        .route("/api/models/locate", route_post(localiser))
        .route("/api/models/select", route_post(choisir))
        .route("/api/models/files", route_get(fichiers_du_llm))
        .route("/api/models/loras", route_get(loras::lister))
        .route("/api/models/loras/prepare", route_post(preparer::preparer))
        .route("/api/models/loras/prepare/cancel", route_post(preparer::arreter))
        .route("/api/models/remove", route_post(retirer))
        .route("/api/downloads", route_get(telechargement))
        .route("/api/downloads/start", route_post(commencer))
        .route("/api/downloads/cancel", route_post(arreter))
        .route("/api/downloads/token", route_post(jeton))
        .route("/api/model-licenses", route_get(licences))
}

/// Ce que le domaine des modèles tient pour toute la vie du serveur.
pub struct Modeles {
    pub familles: Arc<Familles>,
    /// Le dossier du moteur Python (`runner/`) : ses familles, ses workflows livrés, ses sources.
    pub moteur: PathBuf,
    /// Les dossiers des modèles, relus des réglages de la génération à chaque demande qui s'en sert.
    pub dossiers: Arc<RwLock<DossiersModeles>>,
    pub telechargements: Telechargements,
}

impl Modeles {
    /// Les familles, les dossiers et le registre du catalogue ; les sources du moteur à côté de la page
    /// (`<programme>/runner`). Un modèle dont les fichiers arrivent fait démarrer le moteur Python pour lui.
    pub fn new(
        catalogue: &crate::routes::catalogue::CatalogueServeur,
        coffre: Arc<dyn Coffre>,
        moteur_python: &axolithe_engines::python::MoteurPython,
        donnees: &Path,
    ) -> Self {
        let sources = sources::lire_catalogue(&catalogue.moteur.join("downloads.json"));
        let (lus, familles_lues) = (catalogue.dossiers.clone(), catalogue.familles.clone());
        let dossier_de: Arc<DossierDe> = Arc::new(move |famille: &str, role: &str| {
            let dossiers = lus.read().unwrap_or_else(std::sync::PoisonError::into_inner);
            dossiers.dossier_de(&familles_lues, famille, role)
        });
        let choisis = catalogue.dossiers.clone();
        let absent: Arc<AbsentPour> = Arc::new(move |cible: &Path| {
            let dossiers = choisis.read().unwrap_or_else(std::sync::PoisonError::into_inner);
            dossiers.absent_pour(cible)
        });
        let moteur = moteur_python.clone();
        let fin: Arc<dyn Fn() + Send + Sync> =
            Arc::new(move || crate::routes::catalogue::apres_un_telechargement(&moteur));
        Modeles {
            telechargements: Telechargements::new(sources, catalogue.registre_des_fichiers(), dossier_de, coffre)
                .avec_fin(fin)
                .avec_dossiers_choisis(absent)
                .avec_moteur(Arc::new(MoteurAPreparer(moteur_python.clone())))
                .avec_conversion(
                    crate::routes::conversion::convertisseur(moteur_python),
                    donnees.join("telechargement-conversion.json"),
                ),
            familles: catalogue.familles.clone(),
            moteur: catalogue.moteur.clone(),
            dossiers: catalogue.dossiers.clone(),
        }
    }
}

async fn config(etat: &Etat) -> Result<Value, Probleme> {
    Ok(crate::routes::moteurs::config(etat).await?.en_json())
}

/// Relit les dossiers des modèles des réglages de la génération ; rend le dossier des modèles.
async fn dossiers(etat: &Etat) -> Result<PathBuf, Probleme> {
    let generation = reglages::lire(&etat.base, Cle::Generation).await?;
    let mut dossiers = etat
        .modeles
        .dossiers
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    dossiers.racines = Racines::depuis_reglages(generation.as_ref());
    Ok(dossiers.dossier_des_modeles())
}

/// La bibliothèque de ce serveur : le dossier des modèles d'Axolithe, et `LLMs` de celui des réglages.
async fn la_bibliotheque(etat: &Etat) -> Result<Bibliotheque, Probleme> {
    let choisi = dossiers(etat).await?;
    Ok(Bibliotheque {
        dossier: etat.dossiers.modeles.clone(),
        autres: vec![choisi.join("LLMs")],
    })
}

async fn lire_donnees(etat: &Etat, bibliotheque: &Bibliotheque) -> Result<Donnees, Probleme> {
    let mut donnees = bibliotheque.lire(reglages::lire(&etat.base, Cle::Modeles).await?.as_ref())?;
    let config = super::moteurs::config(etat).await?;
    donnees.en_usage = (config.model_path, config.projector_path);
    Ok(donnees)
}

async fn ecrire_donnees(etat: &Etat, donnees: &Donnees) -> Result<(), Probleme> {
    reglages::ecrire(&etat.base, Cle::Modeles, &Bibliotheque::ecrire(donnees)).await
}

/// Au lancement : l'ancien défaut de la sortie maximale (4 096) devient automatique pour les LLM jamais réglés.
pub(crate) async fn sortie_d_origine(etat: &Etat) -> Result<(), Probleme> {
    let Some(mut config) = reglages::lire(&etat.base, Cle::Config).await? else {
        return Ok(());
    };
    let mut donnees = lire_donnees(etat, &la_bibliotheque(etat).await?).await?;
    let (bibliotheque, reglage) = axolithe_models::bibliotheque::origine::sortie_automatique(&mut donnees, &mut config);
    if bibliotheque {
        ecrire_donnees(etat, &donnees).await?;
    }
    if reglage {
        reglages::ecrire(&etat.base, Cle::Config, &config).await?;
    }
    Ok(())
}

/// Ce que la bibliothèque sait de chaque LLM ; rien quand elle ne se lit pas.
pub(crate) async fn llm_connus(etat: &Etat) -> Donnees {
    let lues = async { lire_donnees(etat, &la_bibliotheque(etat).await?).await };
    lues.await.unwrap_or_default()
}

/// Un fichier DFLASH ou un LoRA qui vient d'être choisi dans `llms` (id → valeurs) est fait pour son LLM, ou refusé avec sa
/// raison. Celui qui l'était déjà n'est pas revu : disparu, il n'empêche pas de régler le reste. `usage` : le LLM en usage, et
/// son modèle.
pub(crate) async fn verifier_les_choix(
    etat: &Etat,
    donnees: &Donnees,
    llms: &Map<String, Value>,
    usage: (&str, &str),
    avant: &Value,
) -> Result<(), Probleme> {
    for (id, valeurs) in llms {
        let choisi = valeurs
            .as_object()
            .map(reglages_du_llm::Options::relire)
            .unwrap_or_default();
        let deja = Bibliotheque::options(donnees, id, avant);
        let dflash = match choisi.dflash {
            Dflash::Choisi(chemin) if deja.dflash != Dflash::Choisi(chemin.clone()) => Some(chemin),
            Dflash::Choisi(_) | Dflash::Auto => None,
        };
        let neuf = |lora: &&Lora| !deja.loras.0.iter().any(|connu| connu.path == lora.path);
        let loras: Vec<String> = choisi
            .loras
            .0
            .iter()
            .filter(neuf)
            .map(|lora| lora.path.clone())
            .collect();
        if dflash.is_none() && loras.is_empty() {
            continue;
        }
        let modele = if id == usage.0 {
            usage.1.to_string()
        } else {
            un_llm(etat, &la_bibliotheque(etat).await?, donnees, id)
                .await?
                .ok_or_else(|| Probleme::new(Code::ModeleEnregistreIntrouvable))?
                .model_path
        };
        tokio::task::spawn_blocking(move || {
            let modele = Path::new(&modele);
            if let Some(chemin) = &dflash {
                dflash::convient(modele, Path::new(chemin))?;
            }
            loras::verifier(modele, &loras)
        })
        .await
        .map_err(Probleme::interne)??;
    }
    Ok(())
}

/// Le LLM `id`, enregistré ou trouvé.
async fn un_llm(
    etat: &Etat,
    bibliotheque: &Bibliotheque,
    donnees: &Donnees,
    id: &str,
) -> Result<Option<Llm>, Probleme> {
    if let Some(llm) = donnees.models.iter().find(|llm| llm.id == id) {
        return Ok(Some(llm.clone()));
    }
    let trouves = chercher(bibliotheque, donnees, &etat.modeles.familles).await?;
    Ok(trouves.detected.into_iter().find(|llm| llm.id == id))
}

/// Les valeurs à eux des LLM donnés (`models.remember` de `/api/settings`), `config` étant config.json d'avant.
pub(crate) async fn retenir_les_llm(etat: &Etat, entrees: &Value, config: &Value) -> Result<(), Probleme> {
    let bibliotheque = la_bibliotheque(etat).await?;
    let mut donnees = lire_donnees(etat, &bibliotheque).await?;
    let (change, _) = Bibliotheque::retenir(&mut donnees, entrees, config)?;
    if change {
        ecrire_donnees(etat, &donnees).await?;
    }
    Ok(())
}

/// Ce que `/api/bootstrap` montre : les LLM enregistrés, et une phrase quand leur liste ne se lit pas.
pub async fn llm_enregistres(etat: &Etat) -> (Vec<Llm>, String) {
    let lus = match la_bibliotheque(etat).await {
        Ok(bibliotheque) => lire_donnees(etat, &bibliotheque).await,
        Err(erreur) => Err(erreur),
    };
    match lus {
        Ok(donnees) => (donnees.models, String::new()),
        Err(erreur) => {
            tracing::error!("Liste des modèles illisible : {erreur}");
            (
                Vec::new(),
                "La liste de vos modèles enregistrés est illisible (models.json) : elle n’est pas affichée, et son \
                 fichier est laissé tel quel."
                    .into(),
            )
        }
    }
}

/// Le nom montré du LLM que config.json fait tourner (`bibliotheque::nom_en_usage`).
pub fn nom_du_llm(liste: &[Llm], config: &Value) -> String {
    let lu = |cle: &str| config.get(cle).and_then(Value::as_str).unwrap_or_default();
    bibliotheque::nom_en_usage(liste, lu("modelPath"), lu("projectorPath"))
}

/// Les LLM trouvés dans les dossiers des modèles ; aucun quand ils ne se lisent pas.
pub(crate) async fn llm_trouves(etat: &Etat, donnees: &Donnees) -> Vec<Llm> {
    let trouves = async { chercher(&la_bibliotheque(etat).await?, donnees, &etat.modeles.familles).await };
    trouves.await.map(|trouves| trouves.detected).unwrap_or_default()
}

/// Les modèles de langage livrés en dossier entier, que seul le Lab sait lire.
pub(crate) async fn llm_en_dossier(etat: &Etat) -> Vec<Modele> {
    let Ok(bibliotheque) = la_bibliotheque(etat).await else {
        return Vec::new();
    };
    let familles = etat.modeles.familles.clone();
    let lus = tokio::task::spawn_blocking(move || bibliotheque.en_dossier(&familles)).await;
    lus.unwrap_or_default()
}

/// La recherche lit les dossiers des modèles : hors du fil des demandes.
async fn chercher(
    bibliotheque: &Bibliotheque,
    donnees: &Donnees,
    familles: &Arc<Familles>,
) -> Result<bibliotheque::Trouves, Probleme> {
    let (bibliotheque, donnees, familles) = (bibliotheque.clone(), donnees.clone(), familles.clone());
    tokio::task::spawn_blocking(move || bibliotheque.chercher(&donnees, &familles))
        .await
        .map_err(Probleme::interne)
}

/// Les dossiers des devineurs : celui du dossier des modèles choisi, et celui d'Axolithe.
fn devineurs(etat: &Etat, choisi: &Path) -> Vec<PathBuf> {
    arbre::devineurs(&[choisi, &etat.dossiers.modeles])
}

/// Le petit modèle à part qui devine les mots de `chemin` : celui que l'utilisateur lui a choisi, sinon celui qui est trouvé à côté
/// de lui ou dans leurs dossiers.
pub(super) async fn devineur_de(etat: &Etat, chemin: &Path, llm: Option<&Llm>) -> Option<PathBuf> {
    let choisi = match llm {
        Some(llm) => Bibliotheque::options(&llm_connus(etat).await, &llm.id, &config(etat).await.ok()?).dflash,
        None => Dflash::Auto,
    };
    let (chemin, devineurs) = (chemin.to_path_buf(), devineurs(etat, &dossiers(etat).await.ok()?));
    let chercher = move || axolithe_models::gguf::dflash::sien(&chemin, &choisi, &devineurs);
    tokio::task::spawn_blocking(chercher).await.ok().flatten()
}

/// Le même, d'un modèle livré en dossier : son en-tête dirait `lui`, et personne n'a rien choisi pour lui, qui n'est pas dans la liste.
pub(super) async fn devineur_d_un_dossier(etat: &Etat, chemin: &Path, lui: Fiche) -> Option<PathBuf> {
    let (chemin, devineurs) = (chemin.to_path_buf(), devineurs(etat, &dossiers(etat).await.ok()?));
    let chercher = move || dflash::pour(&lui, &chemin, &devineurs);
    tokio::task::spawn_blocking(chercher).await.ok().flatten()
}

/// Les faits d'un LLM réglé ainsi, et où en est ce qui devine ses mots suivants. `cartes` : les siennes, si on les sait.
fn faits_du_llm(
    etat: &Etat,
    llm: &Llm,
    valeurs: &Value,
    moteur: &str,
    cartes: Option<Option<Vec<String>>>,
    devineurs: &[PathBuf],
) -> Option<axolithe_models::faits::FaitsLlm> {
    let chat = &etat.moteurs.chat;
    // Lues comme config.json : celles d'un LLM ont les mêmes clés.
    let regle: ConfigLlm = axolithe_engines::reglages::relire(Some(valeurs));
    let suit = chat.suit_ses_auteurs(&llm.model_path);
    let chemin = Path::new(&llm.model_path);
    let mut faits = axolithe_models::faits::faits(chemin, suit, &regle.options.dflash, devineurs)?;
    if let Some(devineur) = &mut faits.draft {
        let moment = Moment {
            modele: &llm.model_path,
            projecteur: &llm.projector_path,
            contexte: regle.context_size,
            couches_gpu: i64::from(regle.gpu_layers),
            moteur,
            mtp: regle.options.mtp,
            cartes,
        };
        chat.juger(&moment, devineur);
    }
    Some(faits)
}

/// Le LLM que config.json fait tourner, qu'il soit dans la liste ou non ; rien quand il n'y en a pas.
fn en_usage(liste: &[Llm], config: &Value) -> Option<Llm> {
    let lu = |cle: &str| config.get(cle).and_then(Value::as_str).unwrap_or_default().to_string();
    let (model_path, projector_path) = (lu("modelPath"), lu("projectorPath"));
    if model_path.is_empty() {
        return None;
    }
    let id = bibliotheque::identifiant(&model_path, &projector_path);
    let connu = liste.iter().find(|llm| llm.id == id).cloned();
    Some(connu.unwrap_or(Llm {
        id,
        name: String::new(),
        model_path,
        projector_path,
    }))
}

/// Les faits de chacun de ces LLM, par son identifiant. `reglages` : ses valeurs ; `actif` : celui en usage.
async fn faits_de(
    etat: &Etat,
    tous: Vec<Llm>,
    reglages: Map<String, Value>,
    (config, actif): (&Value, &str),
) -> Result<Map<String, Value>, Probleme> {
    let devineurs = devineurs(etat, &dossiers(etat).await?);
    let moteur = config.get("enginePath").and_then(Value::as_str).unwrap_or_default();
    let (etat, moteur, actif) = (etat.clone(), moteur.to_string(), actif.to_string());
    tokio::task::spawn_blocking(move || {
        // Le compte des cartes est celui du LLM en usage : celles d'un autre ne se savent pas.
        let siennes = etat.moteurs.cartes.du_chat();
        let siens = |llm: &Llm| {
            let cartes = siennes.as_ref().filter(|_| llm.id == actif);
            let cartes = cartes.map(|cartes| cartes.as_ref().map(|cartes| cartes.cards.clone()));
            let valeurs = reglages.get(&llm.id).unwrap_or(&Value::Null);
            json!(faits_du_llm(&etat, llm, valeurs, &moteur, cartes, &devineurs))
        };
        tous.iter().map(|llm| (llm.id.clone(), siens(llm))).collect()
    })
    .await
    .map_err(Probleme::interne)
}

/// Les faits du seul LLM en usage, tels que `GET /api/models` les dit : la page les montre dès son ouverture.
pub async fn faits_en_usage(etat: &Etat, config: &Value) -> Result<Map<String, Value>, Probleme> {
    let donnees = lire_donnees(etat, &la_bibliotheque(etat).await?).await?;
    let Some(llm) = en_usage(&donnees.models, config) else {
        return Ok(Map::new());
    };
    let valeurs = Bibliotheque::memoire(&donnees, &llm.id, config);
    let (id, reglages) = (llm.id.clone(), Map::from_iter([(llm.id.clone(), valeurs)]));
    faits_de(etat, vec![llm], reglages, (config, &id)).await
}

/// « Vos LLM » (Paramètres › Axolithe) : les LLM enregistrés et trouvés, ce que chacun a de lui (sa mémoire et son
/// calcul) et ce que son fichier dit, et où ils sont cherchés (`home` d'abord, montré dans « Ajouter un LLM »).
async fn vue_des_llm(State(etat): State<Etat>) -> Resultat {
    let bibliotheque = la_bibliotheque(&etat).await?;
    let choisi = dossiers(&etat).await?;
    let config = config(&etat).await?;
    let donnees = lire_donnees(&etat, &bibliotheque).await?;
    let trouves = chercher(&bibliotheque, &donnees, &etat.modeles.familles).await?;
    let lu = |cle: &str| config.get(cle).and_then(Value::as_str).unwrap_or_default().to_string();
    let (modele, projecteur) = (lu("modelPath"), lu("projectorPath"));
    let mut tous: Vec<Llm> = donnees.models.clone();
    for llm in &trouves.detected {
        if !tous.iter().any(|autre| autre.id == llm.id) {
            tous.push(llm.clone());
        }
    }
    let actif = bibliotheque::identifiant(&modele, &projecteur);
    let mut ids: Vec<String> = Vec::new();
    for id in tous.iter().map(|llm| llm.id.clone()).chain([actif.clone()]) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    if !tous.iter().any(|llm| llm.model_path == modele) {
        tous.extend(en_usage(&[], &config));
    }
    let reglages: Map<String, Value> = ids
        .iter()
        .map(|id| (id.clone(), Bibliotheque::memoire(&donnees, id, &config)))
        .collect();
    // Les cartes qui suffisent au LLM en usage : la page montre d'après elles ce qu'« Automatique » prend.
    let cartes = etat
        .moteurs
        .cartes
        .suffisants(super::moteurs::config(&etat).await?)
        .await;
    let faits = faits_de(&etat, tous, reglages.clone(), (&config, &actif)).await?;
    let maison = choisi.join("LLMs");
    Ok(json(
        StatusCode::OK,
        &json!({
            "models": donnees.models,
            "detected": trouves.detected,
            "errors": trouves.errors,
            "settings": reglages,
            "active": if modele.is_empty() { String::new() } else { actif },
            "facts": faits,
            "cards": cartes,
            "folders": {
                "home": maison.to_string_lossy(),
                "there": maison.is_dir(),
                "searched": bibliotheque.dossiers().iter().map(|dossier| dossier.to_string_lossy().into_owned()).collect::<Vec<_>>(),
            },
        }),
    ))
}

/// Les changements de la liste : jamais pendant une réponse, une création ou un modèle qui charge.
async fn tenir_le_modele(etat: &Etat) -> Result<axolithe_core::file::Place, Probleme> {
    let demande = Demande::new(
        Genre::ChargementModeleChat,
        &[(Lieu::ModeleChat, Acces::Seul), (Lieu::MoteurCreation, Acces::Partage)],
        false,
    );
    etat.file
        .prendre(demande, Politique::SiLibre)
        .await
        .map_err(|_| Probleme::new(Code::OperationEnCours))
}

async fn corps_objet(requete: Request) -> Result<Map<String, Value>, Probleme> {
    let (parties, corps) = requete.into_parts();
    corps::objet(&parties.headers, corps, corps::LIMITE).await
}

async fn ajouter(State(etat): State<Etat>, requete: Request) -> Resultat {
    let entree = corps_objet(requete).await?;
    let _place = tenir_le_modele(&etat).await?;
    let bibliotheque = la_bibliotheque(&etat).await?;
    let mut donnees = lire_donnees(&etat, &bibliotheque).await?;
    let (profil, change) = bibliotheque.ajouter(&mut donnees, &entree)?;
    if change {
        ecrire_donnees(&etat, &donnees).await?;
    }
    Ok(json(
        StatusCode::OK,
        &json!({ "profile": profil, "models": donnees.models }),
    ))
}

/// « Un fichier .gguf » (Ajouter un LLM) : le LLM de la liste tout de suite, ou celui déjà là (`known`).
async fn localiser(State(etat): State<Etat>, requete: Request) -> Resultat {
    let entree = corps_objet(requete).await?;
    let _place = tenir_le_modele(&etat).await?;
    let bibliotheque = la_bibliotheque(&etat).await?;
    let mut donnees = lire_donnees(&etat, &bibliotheque).await?;
    let chemin = entree.get("path").cloned().unwrap_or(Value::Null);
    let familles = etat.modeles.familles.clone();
    let (bibliotheque_lue, mut lues) = (bibliotheque.clone(), donnees.clone());
    let (profil, connu, change) = tokio::task::spawn_blocking(move || -> Result<_, Probleme> {
        let resultat = bibliotheque_lue.localiser(&mut lues, &chemin, &familles)?;
        Ok((resultat, lues))
    })
    .await
    .map_err(Probleme::interne)?
    .map(|(resultat, lues)| {
        donnees = lues;
        resultat
    })?;
    if change {
        ecrire_donnees(&etat, &donnees).await?;
    }
    Ok(json(
        StatusCode::OK,
        &json!({ "profile": profil, "known": connu, "models": donnees.models }),
    ))
}

/// Deux façons d'écrire le même chemin (`F:/a.gguf` et `F:\a.gguf`, et sous Windows les majuscules) : un seul fichier.
fn meme_chemin(un: &str, autre: &str) -> bool {
    let entier = |chemin: &str| {
        let absolu =
            std::path::absolute(chemin).map_or_else(|_| chemin.to_string(), |a| a.to_string_lossy().into_owned());
        if cfg!(windows) { absolu.to_lowercase() } else { absolu }
    };
    un == autre || (!un.is_empty() && !autre.is_empty() && entier(un) == entier(autre))
}

fn meme_paire(modele: &str, projecteur: &str, config: &Value) -> bool {
    let lu = |cle: &str| config.get(cle).and_then(Value::as_str).unwrap_or_default();
    meme_chemin(modele, lu("modelPath")) && meme_chemin(projecteur, lu("projectorPath"))
}

/// Les fichiers de `llm`, et ce que chacun devient si on les supprime. Les autres LLM : ceux de la liste, et celui que
/// config.json fait tourner s'il n'y est pas.
async fn ses_fichiers(
    etat: &Etat,
    bibliotheque: &Bibliotheque,
    donnees: &Donnees,
    llm: &Llm,
    config: &Value,
) -> Result<Vec<Fichier>, Probleme> {
    let mut autres = donnees.models.clone();
    autres.extend(chercher(bibliotheque, donnees, &etat.modeles.familles).await?.detected);
    let lu = |cle: &str| config.get(cle).and_then(Value::as_str).unwrap_or_default().to_string();
    let (modele, projecteur) = (lu("modelPath"), lu("projectorPath"));
    if !modele.is_empty() && !meme_paire(&llm.model_path, &llm.projector_path, config) {
        autres.push(Llm {
            id: bibliotheque::identifiant(&modele, &projecteur),
            name: bibliotheque::nom_en_usage(&donnees.models, &modele, &projecteur),
            model_path: modele,
            projector_path: projecteur,
        });
    }
    // Chacun une fois, sans lui.
    let mut vus = vec![llm.id.clone()];
    autres.retain(|autre| {
        let neuf = !vus.contains(&autre.id);
        vus.push(autre.id.clone());
        neuf
    });
    let avec_le_sien = |llm: Llm| {
        let sien = Bibliotheque::options(donnees, &llm.id, config).dflash;
        (llm, sien)
    };
    let autres: Vec<(Llm, Dflash)> = autres.into_iter().map(avec_le_sien).collect();
    let (llm, choisi) = avec_le_sien(llm.clone());
    let devineurs = devineurs(etat, &dossiers(etat).await?);
    tokio::task::spawn_blocking(move || fichiers::lister(&llm, &choisi, &autres, &devineurs))
        .await
        .map_err(Probleme::interne)
}

/// Ce que « Supprimer aussi ses fichiers » effacerait : la page le montre avant de demander.
async fn fichiers_du_llm(State(etat): State<Etat>, Query(question): Query<HashMap<String, String>>) -> Resultat {
    let id = question.get("id").map(String::as_str).unwrap_or_default();
    let bibliotheque = la_bibliotheque(&etat).await?;
    let donnees = lire_donnees(&etat, &bibliotheque).await?;
    let llm = un_llm(&etat, &bibliotheque, &donnees, id)
        .await?
        .ok_or_else(|| Probleme::new(Code::ModeleEnregistreIntrouvable))?;
    let siens = ses_fichiers(&etat, &bibliotheque, &donnees, &llm, &config(&etat).await?).await?;
    Ok(json(
        StatusCode::OK,
        &json!({ "id": llm.id, "bytes": fichiers::place(&siens), "files": siens }),
    ))
}

/// Efface les fichiers de `llm`, si `montres` est la liste d'aujourd'hui, telle que la page l'a montrée ; jamais d'un modèle
/// ouvert, ni sous une réponse ou une création.
async fn effacer_ses_fichiers(
    etat: &Etat,
    siens: Vec<Fichier>,
    montres: &Value,
    ouvert: bool,
) -> Result<Bilan, Probleme> {
    if super::moteurs::occupe(etat, &[Genre::ReponseChat, Genre::DemandeChat, Genre::Creation]) {
        return Err(Probleme::new(Code::OperationEnCours));
    }
    if ouvert {
        return Err(Probleme::new(Code::ModeleAArreter));
    }
    if *montres != json!(siens) {
        return Err(Probleme::new(Code::ModeleFichiersChanges));
    }
    tokio::task::spawn_blocking(move || fichiers::effacer(&siens))
        .await
        .map_err(Probleme::interne)?
}

/// Retire un LLM. Celui que config.json fait tourner : ses chemins sont vidés d'abord (rétablis si le retrait
/// échoue). `files` : la liste que la page a montrée (`/api/models/files`) ; ses fichiers partent avec lui.
async fn retirer(State(etat): State<Etat>, requete: Request) -> Resultat {
    let entree = corps_objet(requete).await?;
    let _place = tenir_le_modele(&etat).await?;
    let id = entree.get("id").cloned().unwrap_or(Value::Null);
    let bibliotheque = la_bibliotheque(&etat).await?;
    let mut donnees = lire_donnees(&etat, &bibliotheque).await?;
    let familles = etat.modeles.familles.clone();
    let avant = config(&etat).await?;
    let candidat = un_llm(&etat, &bibliotheque, &donnees, id.as_str().unwrap_or_default()).await?;
    let actif = candidat
        .as_ref()
        .is_some_and(|llm| meme_paire(&llm.model_path, &llm.projector_path, &avant));
    // Le retrait se prépare avant : un LLM trouvé dans un dossier ne s'y retrouve plus sans ses fichiers.
    let mut bilan = None;
    if let (Some(montres), Some(llm)) = (entree.get("files"), &candidat) {
        let siens = ses_fichiers(&etat, &bibliotheque, &donnees, llm, &avant).await?;
        let chat = &etat.moteurs.chat;
        let ouvert = actif && (chat.tourne() || !matches!(chat.etat_seul(), EtatModele::Stopped | EtatModele::Error));
        if !donnees.models.iter().any(|autre| autre.id == llm.id) {
            donnees.models.push(llm.clone());
        }
        bilan = Some(effacer_ses_fichiers(&etat, siens, montres, ouvert).await?);
    }
    let efface = bilan.is_some()
        && candidat
            .as_ref()
            .is_some_and(|llm| !Path::new(&llm.model_path).exists());
    let mut config = avant.clone();
    if actif {
        if let Value::Object(objet) = &mut config {
            objet.insert("modelPath".into(), json!(""));
            objet.insert("projectorPath".into(), json!(""));
        }
        reglages::ecrire(&etat.base, Cle::Config, &config).await?;
    }
    let (bibliotheque_lue, mut lues, familles_lues) = (bibliotheque.clone(), donnees.clone(), familles.clone());
    let retire =
        tokio::task::spawn_blocking(move || bibliotheque_lue.retirer(&mut lues, &id, &familles_lues).map(|_| lues))
            .await
            .map_err(Probleme::interne)?;
    match retire {
        Ok(lues) => {
            donnees = lues;
            if let Some(llm) = candidat.filter(|_| efface) {
                Bibliotheque::oublier(&mut donnees, &llm.id);
            }
        }
        Err(erreur) => {
            if actif {
                reglages::ecrire(&etat.base, Cle::Config, &avant).await?;
            }
            return Err(erreur.into());
        }
    }
    ecrire_donnees(&etat, &donnees).await?;
    // Celui qui tourne quitte la carte avec sa ligne : la question de la page l'a dit.
    if actif {
        etat.moteurs.chat.arreter().await;
    }
    let trouves = chercher(&bibliotheque, &donnees, &familles).await?;
    let mut reponse = json!({
        "models": donnees.models,
        "detected": trouves.detected,
        "errors": trouves.errors,
        "config": config,
        "modelName": nom_du_llm(&donnees.models, &config),
        "status": crate::routes::systeme::statut(&etat),
    });
    if let (Value::Object(reponse), Value::Object(bilan)) = (&mut reponse, json!(bilan)) {
        reponse.extend(bilan);
    }
    Ok(json(StatusCode::OK, &reponse))
}

/// Le LLM `choisi` devient celui du chat ; `reprend` : il reprend aussi le chat au modèle distant. Rend config.json, s'il a changé.
async fn prendre(
    etat: &Etat,
    donnees: &Donnees,
    choisi: &Llm,
    config: &Value,
    reprend: bool,
) -> Result<Option<Value>, Probleme> {
    let suivante = Bibliotheque::config_choisie(donnees, choisi, config);
    let change = serde_json::to_string(&suivante).ok() != serde_json::to_string(config).ok();
    if change {
        reglages::ecrire(&etat.base, Cle::Config, &suivante).await?;
    }
    if reprend && let Err(probleme) = etat.distants.modele.utiliser(None).await {
        if change {
            reglages::ecrire(&etat.base, Cle::Config, config).await?;
        }
        return Err(probleme);
    }
    if !change {
        return Ok(None);
    }
    let lu = |cle: &str| suivante.get(cle).and_then(Value::as_str).unwrap_or_default();
    if !meme_paire(lu("modelPath"), lu("projectorPath"), config) {
        etat.moteurs.chat.arreter_pour(Raison::AutreModele).await;
    }
    Ok(Some(suivante))
}

/// La `version` qu'une conversion a faite d'un `original` (rien : il n'est pas dans la liste) : ajoutée aux LLM avec sa `vision`
/// (vide : aucune) et ses réglages, tels que `marque` dit qu'elle est faite, et prise pour le chat.
pub(super) async fn prendre_une_version(
    etat: &Etat,
    original: Option<&Llm>,
    version: &Path,
    vision: String,
    marque: &Marque,
) -> Result<Llm, Probleme> {
    let _tenu = tenir_le_chat(etat, Code::OperationEnCours).await?;
    let bibliotheque = la_bibliotheque(etat).await?;
    let mut donnees = lire_donnees(etat, &bibliotheque).await?;
    let entree = json!({ "modelPath": version.to_string_lossy(), "projectorPath": vision });
    let (llm, _) = bibliotheque.ajouter(&mut donnees, entree.as_object().unwrap_or(&Map::new()))?;
    let config = config(etat).await?;
    let original = original.map(|original| original.id.as_str());
    let memoire = Bibliotheque::memoire_d_une_version(&donnees, original, marque.contexte, marque.devine);
    Bibliotheque::retenir(&mut donnees, &json!({ llm.id.as_str(): memoire }), &config)?;
    ecrire_donnees(etat, &donnees).await?;
    prendre(etat, &donnees, &llm, &config, true).await?;
    Ok(llm)
}

/// Le LLM local choisi : config.json prend ses chemins et sa mémoire (celle d'avant pour un LLM jamais réglé). Un autre
/// LLM qui tournait quitte la carte, comme quand un modèle distant est choisi : le choisi part au prochain message
/// (jusqu'ici, l'ancien restait chargé et répondait encore). `chat` : il reprend aussi le chat au modèle distant qui répond,
/// les deux ou rien.
async fn choisir(State(etat): State<Etat>, requete: Request) -> Resultat {
    let entree = corps_objet(requete).await?;
    let reprend = entree.get("chat") == Some(&Value::Bool(true));
    let _tenu = if reprend {
        (Some(tenir_le_chat(&etat, Code::OperationEnCours).await?), None)
    } else {
        (None, Some(tenir_le_modele(&etat).await?))
    };
    let bibliotheque = la_bibliotheque(&etat).await?;
    let donnees = lire_donnees(&etat, &bibliotheque).await?;
    let choisi = Bibliotheque::obtenir(&donnees, entree.get("id").unwrap_or(&Value::Null))?;
    let config = config(&etat).await?;
    let Some(suivante) = prendre(&etat, &donnees, &choisi, &config, reprend).await? else {
        return Ok(json(
            StatusCode::OK,
            &json!({ "config": config, "modelName": choisi.name, "status": crate::routes::systeme::statut(&etat) }),
        ));
    };
    Ok(json(
        StatusCode::OK,
        &json!({
            "config": suivante,
            "modelName": choisi.name,
            "status": crate::routes::systeme::statut(&etat),
            "warning": "",
        }),
    ))
}

fn coffre_bloquant<T: Send + 'static>(
    etat: &Etat,
    faire: impl FnOnce(&Telechargements) -> Result<T, Probleme> + Send + 'static,
) -> impl Future<Output = Result<T, Probleme>> {
    let etat = etat.clone();
    async move {
        tokio::task::spawn_blocking(move || faire(&etat.modeles.telechargements))
            .await
            .map_err(Probleme::interne)?
    }
}

/// Le téléchargement en cours, et si un jeton Hugging Face est gardé (jamais le jeton lui-même).
async fn telechargement(State(etat): State<Etat>) -> Resultat {
    let a_un_jeton = coffre_bloquant(&etat, Telechargements::a_un_jeton).await?;
    Ok(json(
        StatusCode::OK,
        &json!({ "job": etat.modeles.telechargements.etat(), "hasToken": a_un_jeton }),
    ))
}

/// Les workflows tels qu'ils sont écrits : ceux de l'utilisateur, puis ceux qu'Axolithe livre.
fn definitions(etat: &Etat) -> Result<Vec<(Origine, Workflow)>, Probleme> {
    let lues = workflows::definitions(
        &etat.modeles.moteur.join("workflows"),
        &etat.dossiers.workflows,
        &etat.modeles.familles,
    )?;
    for ecarte in &lues.ecartes {
        tracing::warn!("{ecarte}");
    }
    Ok(lues.liste)
}

/// Les fichiers d'un modèle livré : téléchargés en arrière-plan, suivis par `GET /api/downloads`. `accepted` : les
/// licences à conditions de ces fichiers ont été montrées, lues et confirmées ; l'accord est gardé (`accords`).
async fn commencer(State(etat): State<Etat>, requete: Request) -> Resultat {
    let entree = corps_objet(requete).await?;
    if etat.arret.est_annulee() {
        return Err(Probleme::new(Code::ApplicationFermeture).into());
    }
    dossiers(&etat).await?;
    let id = entree.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
    // Le workflow tel que le catalogue le liste, ou une version d'un modèle seule, de sa ligne dans « Modèles ».
    let listes = crate::routes::catalogue::liste_actuelle(&etat).await?;
    let liste = listes
        .into_iter()
        .find(|workflow| workflow.get("id").and_then(Value::as_str) == Some(id.as_str()));
    let (workflow, livre) = match liste {
        Some(liste) => {
            let livre = liste.get("builtin") == Some(&Value::Bool(true));
            let lu: Workflow = serde_json::from_value(liste).map_err(Probleme::interne)?;
            (lu, livre)
        }
        None => (
            crate::routes::catalogue::version_a_telecharger(&etat, &id)
                .await?
                .ok_or_else(|| Probleme::new(Code::TelechargementModeleIntrouvable))?,
            true,
        ),
    };
    let accepte = entree.get("accepted") == Some(&Value::Bool(true));
    if accepte {
        garder_l_accord(&etat, etat.modeles.telechargements.a_accepter(&workflow)).await?;
    }
    let etat_tache = etat
        .modeles
        .telechargements
        .commencer(&workflow, livre, accepte)
        .await?;
    Ok(json(StatusCode::OK, &etat_tache))
}

/// Ces licences ont été lues et acceptées, telles qu'elles sont écrites aujourd'hui.
async fn garder_l_accord(etat: &Etat, licences: Vec<Licence>) -> Result<(), Probleme> {
    if licences.is_empty() {
        return Ok(());
    }
    let date = axolithe_store::instants::maintenant();
    let gardes = reglages::changer(&etat.base, Cle::Licences, move |avant| {
        Ok(axolithe_models::accords::avec(avant, &licences, &date))
    })
    .await?;
    etat.modeles.telechargements.charger_les_accords(Some(&gardes));
    Ok(())
}

/// Au lancement : les licences déjà acceptées.
pub async fn au_lancement(etat: &Etat) {
    match reglages::lire(&etat.base, Cle::Licences).await {
        Ok(gardes) => etat.modeles.telechargements.charger_les_accords(gardes.as_ref()),
        Err(probleme) => tracing::warn!("licences acceptées : {probleme}"),
    }
}

async fn arreter(State(etat): State<Etat>) -> Resultat {
    etat.modeles.telechargements.arreter();
    Ok(json(StatusCode::OK, &etat.modeles.telechargements.etat()))
}

/// Le jeton Hugging Face, gardé dans le coffre du système ; vide, il est retiré.
async fn jeton(State(etat): State<Etat>, requete: Request) -> Resultat {
    let entree = corps_objet(requete).await?;
    let valeur = entree.get("token").cloned().unwrap_or(Value::Null);
    let garde = coffre_bloquant(&etat, move |telechargements| telechargements.garder_jeton(&valeur)).await?;
    Ok(json(StatusCode::OK, &json!({ "hasToken": garde })))
}

/// La licence de chaque modèle, ses fichiers là ou non : la ligne « Licence » de sa page dans les Paramètres.
async fn licences(State(etat): State<Etat>) -> Resultat {
    let lues = {
        let etat = etat.clone();
        tokio::task::spawn_blocking(move || definitions(&etat))
            .await
            .map_err(Probleme::interne)??
    };
    let workflows: Vec<&Workflow> = lues.iter().map(|(_, workflow)| workflow).collect();
    let licences = licences_par_workflow(&workflows, etat.modeles.telechargements.catalogue());
    Ok(json(StatusCode::OK, &licences))
}

/// Le moteur des créations d'une installation neuve, vu des téléchargements : préparé par le « Télécharger » du
/// premier modèle (le choix de l'utilisateur du 27/11, « d'un seul clic »), à la suite de ses fichiers.
struct MoteurAPreparer(axolithe_engines::python::MoteurPython);

impl axolithe_models::telechargements::PreparationDuMoteur for MoteurAPreparer {
    fn octets(&self) -> u64 {
        axolithe_engines::python::environnement::octets_a_telecharger(
            axolithe_engines::python::environnement::Systeme::courant().os,
        )
    }

    fn place(&self) -> (std::path::PathBuf, u64) {
        let os = axolithe_engines::python::environnement::Systeme::courant().os;
        (
            self.0.environnement().dossier().to_path_buf(),
            axolithe_engines::python::environnement::place_prise(os),
        )
    }

    fn a_preparer(&self) -> bool {
        self.octets() > 0 && self.0.pas_encore_prepare()
    }

    fn preparer(
        &self,
        annulation: axolithe_core::Annulation,
    ) -> axolithe_models::telechargements::Futur<Result<(), Probleme>> {
        let moteur = self.0.clone();
        Box::pin(async move {
            let reglages = moteur.reglages_actuels();
            let travail = async {
                if reglages.active {
                    moteur.demarrer().await.map(|_| ())
                } else {
                    moteur.environnement().assurer(reglages.prechauffage).await.map(|_| ())
                }
            };
            tokio::select! {
                fait = travail => fait,
                () = annulation.annulee() => {
                    moteur.environnement().annuler().await;
                    Err(Probleme::new(Code::OperationAnnulee))
                }
            }
        })
    }

    fn ce_qu_il_fait(&self) -> String {
        if self.0.environnement().statut().state == axolithe_engines::python::environnement::EtatPreparation::Installing
        {
            "Préparation du moteur".into()
        } else {
            "Démarrage du moteur".into()
        }
    }
}
