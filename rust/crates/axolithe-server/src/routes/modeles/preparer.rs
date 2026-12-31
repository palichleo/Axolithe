//! Un LoRA publié (`axolithe_models::loras_llm::livre`) choisi pour un LLM : préparé une fois, en fond, puis ajouté à ses réglages
//! comme s'il venait d'être choisi, la page partie ou non. Ce qui lui manque (le moteur, la description de son modèle) ne se
//! prend que sur un clic ; rien ne sort d'ici sans cela.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use axolithe_core::evenements::Genre as Evenement;
use axolithe_core::file::{Acces, Demande, Genre, Lieu, Politique};
use axolithe_core::{Annulation, Code, Probleme, disque};
use axolithe_engines::python::lora::Prepare;
use axolithe_models::bibliotheque::Bibliotheque;
use axolithe_models::loras_llm::description::{Page, Rangements, descriptions};
use axolithe_models::loras_llm::{Base, Livre, Loras};
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use serde_json::{Map, Value, json};

use super::loras::{Sien, appliquer};
use super::{dossiers, llm_connus, meme_chemin};
use crate::corps;
use crate::etat::Etat;
use crate::reponse::{Resultat, json};
use crate::routes::moteurs;

mod suivies;

pub use suivies::Preparations;
use suivies::{Besoin, Ou, Qui, Suivie, Vue, etat_de, verrou};

/// Entre deux lectures de ce qui est écrit.
const PAS: Duration = Duration::from_millis(500);

/// Ce que l'utilisateur vient d'accorder.
#[derive(Debug, Clone, Copy, Default)]
struct Accords {
    moteur: bool,
    description: bool,
}

fn dire(etat: &Etat, llm: &str, loras: Option<&Loras>) {
    let mut dit = json!({ "llm": llm, "preparing": etat.loras.vues(llm) });
    if let Some(loras) = loras {
        dit["loras"] = json!(loras);
    }
    etat.fil.publier(Evenement::Loras, dit);
}

/// `POST /api/models/loras/prepare` `{id, path, install?, download?}` : `{ ready }` quand ce fichier se choisit tel quel (un GGUF,
/// ou un LoRA déjà préparé) ; sinon sa préparation commence, et `{ preparing }`. `install`, `download` : le moteur, la description
/// de son modèle, que l'utilisateur accepte de prendre.
pub(super) async fn preparer(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let demande = corps::objet(&entetes, corps, corps::LIMITE).await?;
    let (id, chemin) = lus(&demande);
    let Some(livre) = Livre::de(Path::new(&chemin)) else {
        return Ok(json(StatusCode::OK, &json!({ "ready": chemin })));
    };
    let Some(sien) = Sien::lire(&etat, &id).await? else {
        return Err(Probleme::new(Code::ModeleEnregistreIntrouvable).into());
    };
    let (suivi, modele, voulu) = (etat.clone(), sien.modele.clone(), livre.clone());
    let pret = hors_du_fil(move || {
        let (lu, base) = (voulu.lire()?, Base::lire(&modele)?);
        voulu.convient(&lu, &base)?;
        let pret = voulu.pret(&suivi.loras.atelier.secours);
        pret.map(|pret| base.accepte(&pret).map(|_| pret)).transpose()
    })
    .await?;
    let qui = Qui {
        llm: id,
        livre,
        numero: None,
    };
    if let Some(pret) = pret {
        etat.loras.lacher(&qui);
        return Ok(json(StatusCode::OK, &json!({ "ready": pret.to_string_lossy() })));
    }
    let oui = |cle: &str| demande.get(cle) == Some(&Value::Bool(true));
    let accords = Accords {
        moteur: oui("install"),
        description: oui("download"),
    };
    commencer(&etat, &qui, sien.modele, None, accords);
    Ok(json(
        StatusCode::ACCEPTED,
        &json!({ "preparing": etat.loras.vues(&qui.llm) }),
    ))
}

/// `POST /api/models/loras/prepare/cancel` `{id, path}` : elle s'arrête et sa ligne s'en va ; rien n'en reste sur le disque.
pub(super) async fn arreter(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let demande = corps::objet(&entetes, corps, corps::LIMITE).await?;
    let (llm, chemin) = lus(&demande);
    if let Some(livre) = Livre::de(Path::new(&chemin)) {
        if let Some(alors) = etat_de(&livre) {
            verrou(&etat.loras.laissees).insert(alors);
        }
        etat.loras.lacher(&Qui {
            llm: llm.clone(),
            livre,
            numero: None,
        });
        dire(&etat, &llm, None);
    }
    Ok(json(StatusCode::OK, &json!({ "preparing": etat.loras.vues(&llm) })))
}

fn lus(demande: &Map<String, Value>) -> (String, String) {
    let lu = |cle: &str| demande.get(cle).and_then(Value::as_str).unwrap_or_default().to_string();
    (lu("id"), lu("path"))
}

async fn hors_du_fil<T: Send + 'static>(
    travail: impl FnOnce() -> Result<T, Probleme> + Send + 'static,
) -> Result<T, Probleme> {
    tokio::task::spawn_blocking(travail).await.map_err(Probleme::interne)?
}

/// Ceux de ce LLM dont l'original a changé depuis leur préparation, refaits en fond ; ils servent tels quels d'ici là.
pub(super) fn refaire(etat: &Etat, llm: &str, modele: &Path, loras: &Loras) {
    for lora in &loras.0 {
        let chemin = Path::new(&lora.path);
        let Some(livre) = Livre::d_ou_vient(chemin).filter(|livre| !livre.est_a_jour(chemin)) else {
            continue;
        };
        let laissee = etat_de(&livre).is_some_and(|alors| verrou(&etat.loras.laissees).contains(&alors));
        let qui = Qui {
            llm: llm.to_string(),
            livre,
            numero: None,
        };
        // (Une fois : ratée, elle attend qu'on la redemande.)
        if !laissee && !etat.loras.changer(&qui, |_| {}) {
            commencer(
                etat,
                &qui,
                modele.to_path_buf(),
                Some(lora.path.clone()),
                Accords::default(),
            );
        }
    }
}

/// Au lancement : ce qu'une coupure a laissé s'en va, et le LLM du chat retrouve ses LoRA tels qu'ils sont publiés aujourd'hui.
pub(crate) fn au_lancement(etat: &Etat) {
    etat.loras.atelier.nettoyer();
    let etat = etat.clone();
    tokio::spawn(async move {
        let config = match moteurs::config(&etat).await {
            Ok(config) if !config.model_path.is_empty() => config,
            Ok(_) | Err(_) => return,
        };
        let id = axolithe_models::bibliotheque::identifiant(&config.model_path, &config.projector_path);
        let _ = tokio::task::spawn_blocking(move || {
            refaire(&etat, &id, Path::new(&config.model_path), &config.options.loras);
        })
        .await;
    });
}

/// Suit celle-ci, sauf si elle avance déjà.
fn commencer(etat: &Etat, qui: &Qui, modele: PathBuf, remplace: Option<String>, accords: Accords) {
    static NUMEROS: AtomicU64 = AtomicU64::new(1);
    let (annulation, numero) = (Annulation::new(), NUMEROS.fetch_add(1, Ordering::Relaxed));
    {
        let mut suivies = verrou(&etat.loras.suivies);
        if suivies
            .iter()
            .any(|suivie| qui.est(suivie) && suivie.vue.state != Ou::Error)
        {
            return;
        }
        let place = suivies.iter().position(|suivie| qui.est(suivie));
        let avant = place.map(|place| suivies.remove(place));
        let neuve = Suivie {
            numero,
            vue: Vue {
                llm: qui.llm.clone(),
                path: qui.livre.poids.to_string_lossy().into_owned(),
                name: qui.livre.nom.clone(),
                state: if accords.moteur { Ou::Installing } else { Ou::Running },
                written: 0,
                total: 0,
                reason: String::new(),
                need: None,
                replaces: remplace.or_else(|| avant?.vue.replaces),
            },
            annulation: annulation.clone(),
        };
        let place = place.unwrap_or(suivies.len());
        suivies.insert(place, neuve);
    }
    dire(etat, &qui.llm, None);
    let etat = etat.clone();
    let qui = Qui {
        numero: Some(numero),
        ..qui.clone()
    };
    tokio::spawn(async move {
        let fait = faire(&etat, &qui, &modele, accords, &annulation).await;
        finir(&etat, &qui, &modele, fait, (accords, &annulation)).await;
    });
}

/// Jusqu'au GGUF, vérifié et à sa place.
async fn faire(
    etat: &Etat,
    qui: &Qui,
    modele: &Path,
    accords: Accords,
    annulation: &Annulation,
) -> Result<PathBuf, Probleme> {
    let python = &etat.moteur_python;
    if !python.a_un_python() {
        python.materiel().await;
        // (Ses raisons parlent d'images et de vidéos : ici, il ne s'agit que de lui.)
        if python.impossible().is_some() {
            return Err(Probleme::new(Code::LlmLoraMoteurImpossible));
        }
        if !accords.moteur {
            return Err(Probleme::new(Code::LlmLoraSansMoteur));
        }
        tokio::select! {
            pret = python.demarrer() => { pret?; }
            () = annulation.annulee() => return Err(Probleme::new(Code::OperationAnnulee)),
        }
        etat.loras.changer(qui, |vue| vue.state = Ou::Running);
        dire(etat, &qui.llm, None);
    }
    let demande = Demande::new(Genre::PreparationLora, &[(Lieu::Processeur, Acces::Seul)], true);
    let place = tokio::select! {
        prise = etat.file.prendre(demande, Politique::Attendre) => {
            prise.map_err(|_| Probleme::new(Code::ApplicationFermeture))?
        }
        () = annulation.annulee() => return Err(Probleme::new(Code::OperationAnnulee)),
    };
    let (livre, chemin) = (qui.livre.clone(), modele.to_path_buf());
    let (lu, base) = hors_du_fil(move || Ok((livre.lire()?, Base::lire(&chemin)?))).await?;
    let page = Page::de(&lu);
    if let Some(page) = page.as_ref().filter(|_| accords.description) {
        let dossier = page.dossier(&etat.loras.atelier);
        let telechargements = &etat.modeles.telechargements;
        telechargements
            .prendre_la_description(page, &dossier, annulation)
            .await?;
    }
    let sans_description = || match &page {
        Some(page) => Probleme::new(Code::LlmLoraSansDescription).avec("page", &page.depot),
        None => Probleme::new(Code::LlmLoraDescriptionAPoser),
    };
    let ranges = la_ou_sont_les_modeles(etat, modele).await?;
    let (livre, atelier) = (qui.livre.clone(), etat.loras.atelier.clone());
    let (lu, base, trouvees) = hors_du_fil(move || {
        let trouvees = descriptions((&livre, &lu), &base, &ranges, &atelier);
        Ok((lu, base, trouvees))
    })
    .await?;
    if trouvees.siennes.is_empty() && trouvees.autres.is_empty() {
        return Err(sans_description());
    }
    let (livre, atelier, octets) = (qui.livre.clone(), etat.loras.atelier.clone(), lu.octets);
    let chantier = hors_du_fil(move || atelier.commencer(&livre, octets, &disque::place)).await?;
    let ecriture = python.preparer_un_lora(&qui.livre, &chantier, &base, &trouvees, annulation.clone());
    let avancer = async {
        loop {
            tokio::time::sleep(PAS).await;
            let ecrit = chantier.ecrit().min(octets);
            if ecrit > 0
                && etat
                    .loras
                    .changer(qui, |vue| (vue.written, vue.total) = (ecrit, octets))
            {
                dire(etat, &qui.llm, None);
            }
        }
    };
    // (Axolithe se ferme : la file le dit, et l'écriture s'arrête d'elle-même.)
    let ceder = async {
        place.annulation().annulee().await;
        annulation.annuler();
        std::future::pending::<()>().await;
    };
    let dit = tokio::select! {
        fini = ecriture => fini?,
        () = avancer => return Err(Probleme::new(Code::OperationAnnulee)),
        () = ceder => return Err(Probleme::new(Code::OperationAnnulee)),
    };
    match dit {
        Prepare::Ecrit => hors_du_fil(move || chantier.finir(&base)).await,
        Prepare::SansDescription => Err(sans_description()),
        Prepare::PourUnAutre(architecture) => Err(qui.livre.d_un_autre(&lu, &architecture)),
        Prepare::APart(partie) => Err(Probleme::new(Code::LlmLoraAPart)
            .avec("nom", &qui.livre.nom)
            .avec("tenseur", partie)),
    }
}

/// Les dossiers où un modèle peut être rangé avec sa description : ceux des modèles, fouillés en entier, et celui de chaque LLM de la
/// liste, pour lui seul (un modèle posé à la racine d'un disque ne fait pas lire tout le disque).
async fn la_ou_sont_les_modeles(etat: &Etat, choisi: &Path) -> Result<Rangements, Probleme> {
    let mut entiers = vec![dossiers(etat).await?, etat.dossiers.modeles.clone()];
    entiers.dedup();
    let connus = llm_connus(etat).await;
    let siens = connus.models.iter().map(|llm| Path::new(&llm.model_path));
    let seuls = std::iter::once(choisi).chain(siens).filter_map(Path::parent);
    Ok(Rangements {
        seuls: seuls.map(Path::to_path_buf).collect(),
        entiers,
    })
}

/// Prêt, il rejoint les réglages de son LLM ; sinon sa ligne dit pourquoi, et ce qui le débloque.
async fn finir(
    etat: &Etat,
    qui: &Qui,
    modele: &Path,
    fait: Result<PathBuf, Probleme>,
    (accords, annulation): (Accords, &Annulation),
) {
    // Arrêtée, sa ligne est déjà partie.
    if annulation.est_annulee() {
        return etat.loras.lacher(qui);
    }
    let ajoute = match fait {
        Ok(pret) => ajouter(etat, &qui.llm, &pret).await,
        Err(probleme) => Err(probleme),
    };
    let probleme = match ajoute {
        Ok(loras) => {
            etat.loras.lacher(qui);
            return dire(etat, &qui.llm, Some(&loras));
        }
        Err(probleme) => probleme,
    };
    tracing::warn!("LoRA de LLM, {} : {probleme}", qui.livre.poids.display());
    // Ce qui vient de lui se retient, pour le dire dans la liste ; ce qui manque, ou la place du disque, peut venir.
    let de_lui = probleme.code.statut() == StatusCode::BAD_REQUEST && probleme.code.cle().starts_with("llm-lora-");
    if de_lui && let Some(alors) = etat_de(&qui.livre) {
        let cle = (qui.livre.poids.clone(), modele.to_path_buf());
        verrou(&etat.loras.refusees).insert(cle, (alors, probleme.texte()));
    }
    let dit = |code: Code| probleme.code == code;
    let need = if de_lui || dit(Code::LlmLoraMoteurImpossible) {
        None
    } else if dit(Code::LlmLoraSansMoteur) || (accords.moteur && !etat.moteur_python.a_un_python()) {
        Some(Besoin::Engine)
    } else if dit(Code::LlmLoraSansDescription) || accords.description {
        Some(Besoin::Description)
    } else {
        Some(Besoin::Retry)
    };
    etat.loras.changer(qui, |vue| {
        (vue.state, vue.reason, vue.need) = (Ou::Error, probleme.texte(), need);
    });
    dire(etat, &qui.llm, None);
}

/// Ce LoRA est de ceux de ce LLM : ajouté à la suite, ou refait à la même place. Rend les siens.
async fn ajouter(etat: &Etat, llm: &str, pret: &Path) -> Result<Loras, Probleme> {
    let Some(sien) = Sien::lire(etat, llm).await? else {
        return Err(Probleme::new(Code::ModeleEnregistreIntrouvable));
    };
    let chemin = pret.to_string_lossy();
    if sien.loras.0.iter().any(|lora| meme_chemin(&lora.path, &chemin)) {
        tokio::spawn(appliquer(etat.clone()));
        return Ok(sien.loras);
    }
    let mut loras = json!(sien.loras);
    if let Some(liste) = loras.as_array_mut() {
        liste.push(json!({ "path": chemin }));
    }
    let demande = json!({ "llms": { llm: { "loras": loras } } });
    if let Some(demande) = demande.as_object() {
        moteurs::regler(etat, demande).await?;
    }
    let connus = llm_connus(etat).await;
    Ok(Bibliotheque::options(&connus, llm, &super::config(etat).await?).loras)
}
