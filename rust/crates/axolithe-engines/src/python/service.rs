//! Le moteur Python tel que le reste d'Axolithe le voit (la part de lib/generation-service.mjs qui démarre, prépare
//! et ferme le moteur, et lib/first-launch.mjs) : préparer, créer, annuler, libérer, son état.
//!
//! Une création prend sa place dans la file de travail (`Genre::Creation` : sa carte et le moteur, seuls) et la
//! garde jusqu'à la réponse du moteur. Arrêtée, cette réponse ne part qu'une fois le moteur mort (`moteur`) : le
//! travail suivant ne commence donc jamais avant que la carte soit rendue.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use axolithe_core::file::{File, Lieu};
use axolithe_core::{Annulation, Code, Probleme};
use axolithe_machine::processus::Commande;
use axolithe_models::lab::chat::EnDossier;
use axolithe_models::origine;
use futures_util::future::BoxFuture;
use serde_json::{Map, Value, json};
use tokio::sync::{OnceCell, mpsc};

use super::chrono::Releve;
use super::environnement::{
    Environnement, EtatPreparation, OptionsEnvironnement, Os, Sortie, Systeme, bibliotheques_de_torch,
    dossier_ordinaire, environnement_verifie, variables,
};
use super::etat::{EtatMoteur, EtatMoteurCreation};
use super::materiel::{InterrogerNvidia, Materiel, materiel, nvidia_smi, selon_le_systeme};
use super::moteur::{Demarrage, Moteur, Options, OptionsDemande};
use super::protocole::Methode;

/// Ce que la mémoire vive garde de libre à côté du modèle de chat qui revient (les fichiers du moteur partent,
/// les moins récents d'abord, jusque-là) : 2 Gio, mesuré sur 32 Gio après une image de Krea 2.
pub const GARDER_A_COTE: u64 = 2 * 1024 * 1024 * 1024;

/// Les réglages de la génération qui touchent au moteur (`generation.json`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReglagesMoteur {
    /// La création est là : le moteur démarre avec Axolithe. Sinon son environnement ne sert qu'aux commandes à part (le Lab).
    pub active: bool,
    /// Le Python de l'utilisateur (Paramètres › Génération) ; rien : l'environnement privé.
    pub python: Option<PathBuf>,
    /// Le moteur importe ses bibliothèques en démarrant (`warmEngine`).
    pub prechauffage: bool,
}

impl Default for ReglagesMoteur {
    fn default() -> Self {
        ReglagesMoteur {
            active: true,
            python: None,
            prechauffage: true,
        }
    }
}

pub struct OptionsMoteurPython {
    /// Le dossier du programme, qui tient `runner/`.
    pub racine: PathBuf,
    /// Le dossier des données.
    pub donnees: PathBuf,
    /// Le dossier des créations.
    pub sorties: PathBuf,
    /// Les environnements d'une ancienne version (`<ancien dossier>/data/runtime`), pris tels quels s'ils sont les
    /// bons.
    pub anciens: Vec<PathBuf>,
    pub reglages: ReglagesMoteur,
    pub systeme: Systeme,
    /// Comment interroger `nvidia-smi` ; les essais en donnent un autre.
    pub nvidia: InterrogerNvidia,
    /// Le moteur lui-même (sa commande, ses délais) ; rien : le vrai.
    pub moteur: Option<Options>,
    /// L'environnement (son exécuteur, ses sources) ; rien : le vrai, dans le dossier choisi.
    pub environnement: Option<OptionsEnvironnement>,
    /// La carte donnée au moteur à son démarrage : ses variables (`CUDA_VISIBLE_DEVICES`…) et son nom
    /// (`axolithe_machine::affectation::Planificateur::generation`). Rien : il voit ce que CUDA lui montre.
    pub cartes: Option<Cartes>,
}

/// Les variables et le nom de la carte du moteur, demandés à chaque démarrage (le choix peut avoir changé).
pub type Cartes = Arc<dyn Fn() -> BoxFuture<'static, (Vec<(String, String)>, Option<String>)> + Send + Sync>;

impl OptionsMoteurPython {
    pub fn new(racine: PathBuf, donnees: PathBuf, sorties: PathBuf) -> Self {
        OptionsMoteurPython {
            racine,
            donnees,
            sorties,
            anciens: Vec::new(),
            reglages: ReglagesMoteur::default(),
            systeme: Systeme::courant(),
            nvidia: nvidia_smi(),
            moteur: None,
            environnement: None,
            cartes: None,
        }
    }
}

struct Interieur {
    options: OptionsMoteurPython,
    moteur: Moteur,
    environnement: Environnement,
    file: Arc<File>,
    reglages: Mutex<ReglagesMoteur>,
    materiel: OnceCell<Materiel>,
    fermeture: AtomicBool,
    /// Jamais préparé ici : ce que « Télécharger » d'un modèle apporte avec lui.
    pas_prepare: AtomicBool,
    /// Un démarrage à la fois.
    demarrage: tokio::sync::Mutex<()>,
    /// Il vient de passer sur une autre carte : ses bibliothèques se relisent encore, sa première vérification a plus de
    /// temps.
    tout_neuf: AtomicBool,
    /// Il passe sur une autre carte, une seconde ou deux : ce qu'il savait faire juste avant, que `etat` dit encore.
    en_chemin: Mutex<Option<Map<String, Value>>>,
}

/// Le temps qu'il passe sur une autre carte.
struct EnChemin<'a>(&'a Interieur);

impl<'a> EnChemin<'a> {
    fn partir(service: &'a Interieur) -> Self {
        *service.en_chemin.lock().unwrap_or_else(PoisonError::into_inner) = Some(service.moteur.etat().capabilities);
        EnChemin(service)
    }
}

impl Drop for EnChemin<'_> {
    fn drop(&mut self) {
        *self.0.en_chemin.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

/// Le temps laissé à la première vérification d'un moteur qui vient de changer de carte. Une minute n'a pas suffi pendant
/// que d'autres programmes occupaient le disque.
const PREMIERE_VERIFICATION: Duration = Duration::from_secs(180);
/// Le temps donné au moteur pour dire où faire une création : au-delà, elle se fait comme toujours.
const REPONSE: Duration = Duration::from_secs(1);

/// Le moteur Python des créations, avec son environnement. Se clone.
#[derive(Clone)]
pub struct MoteurPython(Arc<Interieur>);

/// Ce qu'une version dira de son original (`origine`), lu hors du fil des demandes.
async fn dire_l_original(
    fichiers: Vec<PathBuf>,
    lire: impl FnOnce(&[PathBuf]) -> std::io::Result<String> + Send + 'static,
) -> Result<String, Probleme> {
    let lue = tokio::task::spawn_blocking(move || lire(&fichiers)).await;
    lue.map_err(Probleme::interne)?.map_err(Probleme::interne)
}

impl MoteurPython {
    /// `file` : la file de travail du serveur, où une création prend sa place.
    pub fn new(options: OptionsMoteurPython, file: Arc<File>) -> Self {
        let moteur = Moteur::new(
            options
                .moteur
                .clone()
                .unwrap_or_else(|| Options::new(options.racine.clone())),
        );
        let environnement = Environnement::new(options.environnement.clone().unwrap_or_else(|| {
            // Le dossier de cette version ; à défaut, celui d'une ancienne version vérifié pour les mêmes
            // bibliothèques, pris à sa place.
            let neuf = options.donnees.join("runtime");
            let candidats: Vec<PathBuf> = std::iter::once(neuf.clone())
                .chain(options.anciens.iter().cloned())
                .collect();
            let dossier =
                environnement_verifie(&candidats, &options.racine.join("runner"), options.systeme.os).unwrap_or(neuf);
            let mut environnement = OptionsEnvironnement::new(options.racine.clone(), dossier);
            environnement.systeme = options.systeme;
            environnement
        }));
        let service = MoteurPython(Arc::new(Interieur {
            reglages: Mutex::new(options.reglages.clone()),
            options,
            moteur,
            environnement,
            file,
            materiel: OnceCell::new(),
            fermeture: AtomicBool::new(false),
            pas_prepare: AtomicBool::new(false),
            demarrage: tokio::sync::Mutex::new(()),
            tout_neuf: AtomicBool::new(false),
            en_chemin: Mutex::new(None),
        }));
        service.surveiller_les_bibliotheques();
        service
    }

    pub fn moteur(&self) -> &Moteur {
        &self.0.moteur
    }

    /// Un démarrage est en cours (son environnement préparé, ou le moteur lancé) : sa carte est déjà lue.
    pub fn demarre(&self) -> bool {
        self.0.demarrage.try_lock().is_err()
    }

    pub fn environnement(&self) -> &Environnement {
        &self.0.environnement
    }

    fn reglages(&self) -> MutexGuard<'_, ReglagesMoteur> {
        self.0.reglages.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn reglages_actuels(&self) -> ReglagesMoteur {
        self.reglages().clone()
    }

    /// Les réglages ont changé (étape 5 : `generation.save`) : un autre Python arrête ce qui tourne.
    pub async fn regler(&self, reglages: ReglagesMoteur) {
        let ancien = std::mem::replace(&mut *self.reglages(), reglages.clone());
        if ancien.python != reglages.python {
            self.0.environnement.annuler().await;
            self.0.moteur.fermer().await;
        }
    }

    /// La création arrive, ou s'en va : le moteur s'arrête alors. Une préparation continue, le Lab l'a peut-être demandée.
    pub async fn servir_la_creation(&self, active: bool) {
        let avant = std::mem::replace(&mut self.reglages().active, active);
        if avant && !active {
            self.0.moteur.fermer().await;
        }
    }

    /// Le matériel de cette machine, lu une fois ; `nvidia-smi` qui n'a pas répondu à temps sera redemandé.
    pub async fn materiel(&self) -> Materiel {
        let lu = self
            .0
            .materiel
            .get_or_try_init(|| async { materiel(self.0.options.systeme, &self.0.options.nvidia).await.ok_or(()) });
        lu.await
            .copied()
            .unwrap_or(Materiel::Impossible(Code::CreationLocaleSansNvidia))
    }

    /// Ce qu'on sait du matériel sans attendre : le système, puis ce que `nvidia-smi` a dit s'il l'a déjà dit.
    fn materiel_connu(&self) -> Materiel {
        if let Some(dit) = selon_le_systeme(self.0.options.systeme) {
            return dit;
        }
        self.0.materiel.get().copied().unwrap_or(Materiel::Possible)
    }

    /// Pourquoi rien ne se crée sur cette machine. Un Python de l'utilisateur passe outre : il est ce qu'il a choisi.
    pub fn impossible(&self) -> Option<Code> {
        match (self.materiel_connu(), self.reglages().python.is_some()) {
            (Materiel::Impossible(code), false) => Some(code),
            (Materiel::Impossible(_) | Materiel::Possible, true) | (Materiel::Possible, false) => None,
        }
    }

    /// L'état que `/api/status` donne (`runner`) : celui de la préparation pendant qu'elle tourne ou après son
    /// échec, sinon celui du moteur ; sur une machine qui ne peut pas créer, pourquoi. Pendant qu'il passe sur une autre
    /// carte, il revient : ce qu'il savait faire reste offert, sinon une réponse qui commence à ce moment-là part sans
    /// aucun outil de création (vu le 23/12).
    pub fn etat(&self) -> EtatMoteurCreation {
        let mut moteur = self.0.moteur.etat();
        let en_chemin = self.0.en_chemin.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if let Some(capacites) = en_chemin.filter(|_| moteur.state != EtatMoteur::Ready) {
            // Fermé exprès : ce n'est pas une panne.
            moteur.error.clear();
            moteur.capabilities = capacites;
            moteur.recovering = true;
        }
        if let Some(code) = self.impossible() {
            return EtatMoteurCreation {
                state: EtatMoteur::Unavailable,
                error: Probleme::new(code).texte(),
                ..moteur
            };
        }
        let preparation = self.0.environnement.statut();
        match (self.reglages().python.is_some(), preparation.state) {
            (false, EtatPreparation::Installing) => EtatMoteurCreation {
                state: EtatMoteur::Installing,
                error: preparation.error,
                progress: Some(preparation.progress),
                ..moteur
            },
            (false, EtatPreparation::Error) => EtatMoteurCreation {
                state: EtatMoteur::Unavailable,
                error: preparation.error,
                progress: Some(preparation.progress),
                ..moteur
            },
            (true, _) | (false, EtatPreparation::Idle | EtatPreparation::Ready) => moteur,
        }
    }

    /// Jamais préparé ici (une installation neuve, ou une préparation arrêtée en chemin) : ce qu'un modèle qui
    /// l'attend dit. Faux avec un Python de l'utilisateur, pendant une préparation, ou le moteur prêt.
    pub fn pas_encore_prepare(&self) -> bool {
        let pas_prepare = self.reglages().python.is_none()
            && !self.0.fermeture.load(Ordering::SeqCst)
            && self.0.moteur.etat().state != EtatMoteur::Ready
            && self.0.environnement.statut().state != EtatPreparation::Installing
            && !self.0.environnement.prepare();
        self.0.pas_prepare.store(pas_prepare, Ordering::SeqCst);
        pas_prepare
    }

    /// Démarre le moteur : son environnement préparé s'il le faut, ses réglages écrits, puis lancé.
    pub async fn demarrer(&self) -> Result<EtatMoteurCreation, Probleme> {
        self.demarrer_depuis(Instant::now()).await
    }

    /// Le même, demandé à `depart` : ce qui s'est lu depuis compte dans ce que le journal dit de ce démarrage.
    async fn demarrer_depuis(&self, depart: Instant) -> Result<EtatMoteurCreation, Probleme> {
        if self.0.fermeture.load(Ordering::SeqCst) {
            return Err(Probleme::new(Code::MoteurGenerationFerme));
        }
        if let Materiel::Impossible(code) = self.materiel().await
            && self.reglages().python.is_none()
        {
            return Err(Probleme::new(code));
        }
        let lu = depart.elapsed();
        let _un_a_la_fois = self.0.demarrage.lock().await;
        if self.0.moteur.etat().state == EtatMoteur::Ready {
            return Ok(self.0.moteur.etat());
        }
        let mut releve = Releve::new(depart, lu);
        let reglages = self.reglages().clone();
        let donnees = &self.0.options.donnees;
        let dossier = self.0.environnement.dossier().to_path_buf();
        std::fs::create_dir_all(donnees).map_err(Probleme::interne)?;
        std::fs::create_dir_all(&self.0.options.sorties).map_err(Probleme::interne)?;
        if reglages.python.is_none() {
            dossier_ordinaire(&dossier.join("tmp"), true)?;
        }
        let configuration = donnees.join("runner-config.json");
        let contenu = json!({
            "cacheRoot": donnees.join("generation-cache"),
            "outputRoot": self.0.options.sorties,
            // Le manifeste de chaque création (son travail entier, pour la refaire) à part : le dossier des créations
            // ne tient qu'elles.
            "manifestRoot": donnees.join("output-manifests"),
            // Ses bibliothèques importées au démarrage, pas à sa première création (runner/warm.py).
            "warm": reglages.prechauffage,
        });
        ecrire_prive(&configuration, contenu.to_string().as_bytes()).map_err(Probleme::interne)?;
        if self.0.fermeture.load(Ordering::SeqCst) {
            return Err(Probleme::new(Code::MoteurGenerationFerme));
        }
        // Un moteur qui importe ses bibliothèques en démarrant est leur vérification : celle faite dans un processus
        // à part est sautée tant que rien n'a changé.
        let python = match &reglages.python {
            Some(python) => python.clone(),
            None => {
                releve.preparation = Some(self.0.environnement.clone());
                self.0.environnement.assurer(reglages.prechauffage).await?
            }
        };
        self.0.pas_prepare.store(false, Ordering::SeqCst);
        if self.0.fermeture.load(Ordering::SeqCst) {
            return Err(Probleme::new(Code::MoteurGenerationFerme));
        }
        releve.chrono.entrer("choix de la carte");
        let (de_la_carte, carte) = match &self.0.options.cartes {
            Some(cartes) => cartes().await,
            None => Default::default(),
        };
        let variables = variables(&dossier)
            .into_iter()
            .map(|(nom, valeur)| (nom.into(), valeur))
            .chain(de_la_carte.into_iter().map(|(nom, valeur)| (nom.into(), valeur.into())))
            .collect();
        releve.chrono.entrer("lancement");
        let demarre = self
            .0
            .moteur
            .demarrer(Demarrage {
                python: Some(python),
                configuration,
                variables,
                carte,
            })
            .await;
        releve.reussi = demarre.is_ok();
        if releve.reussi {
            releve.chrono.finir();
        }
        demarre
    }

    /// Une autre carte choisie pour la génération (`applyCards`) : le moteur démarré qui ne fait rien redémarre
    /// aussitôt sur elle, la création suivante le trouve chaud. Occupé, il garde sa carte : le démarrage suivant prend
    /// la nouvelle. Ce qu'il fait n'est jamais coupé. Vrai quand il a redémarré.
    pub async fn changer_de_carte(&self) -> bool {
        let Some(cartes) = &self.0.options.cartes else {
            return false;
        };
        let libre = || {
            let etat = self.0.moteur.etat();
            etat.state == EtatMoteur::Ready
                && !etat.busy
                && self.reglages().active
                && !self.0.fermeture.load(Ordering::SeqCst)
                && !self
                    .0
                    .file
                    .vue()
                    .iter()
                    .any(|vue| vue.lieux.contains(&Lieu::MoteurCreation))
        };
        if !libre() {
            return false;
        }
        let (_, carte) = cartes().await;
        // Demandé entre-temps : ce qu'il fait n'est jamais coupé.
        if carte == self.0.moteur.instantane().carte || !libre() {
            return false;
        }
        if let Err(probleme) = self.redemarrer().await {
            tracing::warn!("moteur Python sur sa nouvelle carte : {probleme}");
        }
        true
    }

    /// Sous la place d'une création, qui le tient seul : le moteur prêt passe sur la carte qu'elle prend, redémarré s'il
    /// est sur une autre (1,3 s mesuré, et ses bibliothèques relues en arrière-plan). Vrai quand il a redémarré.
    pub async fn prendre_sa_carte(&self) -> Result<bool, Probleme> {
        let Some(cartes) = &self.0.options.cartes else {
            return Ok(false);
        };
        let pret = || {
            let etat = self.0.moteur.etat();
            etat.state == EtatMoteur::Ready && !etat.busy
        };
        if !pret() || cartes().await.1 == self.0.moteur.instantane().carte || !pret() {
            return Ok(false);
        }
        self.redemarrer().await.map(|_| true)
    }

    async fn redemarrer(&self) -> Result<EtatMoteurCreation, Probleme> {
        let depart = Instant::now();
        let _en_chemin = EnChemin::partir(&self.0);
        self.0.moteur.fermer().await;
        self.0.tout_neuf.store(true, Ordering::SeqCst);
        let etat = self.demarrer().await?;
        tracing::info!(
            "moteur des créations passé sur une autre carte en {} ms",
            depart.elapsed().as_millis()
        );
        Ok(etat)
    }

    /// Démarrer ferait demander Visual C++ à Windows : aucun départ sans geste de l'utilisateur ne le fait, la création
    /// suivante le fera. (Un Python choisi par l'utilisateur n'est pas concerné.)
    pub fn demanderait_windows(&self) -> bool {
        let options = self.0.environnement.options();
        self.reglages().python.is_none()
            && options.systeme.os == Os::Windows
            && options
                .visual_cpp
                .pour(&bibliotheques_de_torch(&options.dossier))
                .manque()
    }

    /// Au lancement : le moteur démarre avec l'application si son environnement est là (ou un Python de
    /// l'utilisateur) ; une installation neuve ne télécharge rien tant qu'on ne le demande pas.
    pub async fn au_lancement(&self) {
        let depart = Instant::now();
        let reglages = self.reglages().clone();
        let pret = reglages.python.is_some() || self.0.environnement.existe().unwrap_or(false);
        if self.0.fermeture.load(Ordering::SeqCst) || !pret || self.impossible().is_some() || self.demanderait_windows()
        {
            return;
        }
        if let Materiel::Impossible(_) = self.materiel().await
            && reglages.python.is_none()
        {
            return;
        }
        let fait = if reglages.active {
            self.demarrer_depuis(depart).await.map(|_| ())
        } else if reglages.python.is_none() {
            self.0.environnement.assurer(false).await.map(|_| ())
        } else {
            Ok(())
        };
        if let Err(probleme) = fait {
            tracing::warn!("moteur Python : {probleme}");
        }
    }

    /// `generate`, sous la place qu'un travail de la création tient déjà (sa carte et le moteur) : le moteur démarré
    /// s'il ne l'est pas. Arrêtée (`arret` de la file ou `annulation` de l'appelant), la réponse ne vient qu'une fois le
    /// moteur mort.
    pub async fn generer(
        &self,
        travail: Value,
        arret_de_la_file: Option<Annulation>,
        annulation: Option<Annulation>,
        progression: Option<mpsc::UnboundedSender<Value>>,
    ) -> Result<Value, Probleme> {
        // L'arrêt vient de l'appelant ou de la file (l'arrêt de l'application) : un seul signal pour le moteur.
        let arret = Annulation::new();
        let relais = tokio::spawn({
            let (arret, depuis_la_file, depuis_l_appelant) =
                (arret.clone(), arret_de_la_file.unwrap_or_default(), annulation);
            async move {
                match depuis_l_appelant {
                    Some(appelant) => tokio::select! {
                        () = depuis_la_file.annulee() => {}
                        () = appelant.annulee() => {}
                    },
                    None => depuis_la_file.annulee().await,
                }
                arret.annuler();
            }
        });
        let resultat = async {
            if arret.est_annulee() {
                return Err(Probleme::new(Code::GenerationArretee));
            }
            if self.0.moteur.etat().state != EtatMoteur::Ready {
                tokio::select! {
                    demarre = self.demarrer() => { demarre?; }
                    () = arret.annulee() => return Err(Probleme::new(Code::GenerationArretee)),
                }
            }
            self.0
                .moteur
                .demander(
                    Methode::Generate,
                    travail,
                    OptionsDemande {
                        annulation: Some(arret.clone()),
                        progression,
                        delai: None,
                    },
                )
                .await
        }
        .await;
        relais.abort();
        resultat
    }

    /// Les vérifications d'une création faites sans la carte (`preflight`), avant que le modèle de chat ne parte.
    pub async fn verifier(&self, travail: Value, annulation: Option<Annulation>) -> Result<Value, Probleme> {
        if self.0.moteur.etat().state != EtatMoteur::Ready {
            self.demarrer().await?;
        }
        let delai = (self.0.tout_neuf.load(Ordering::SeqCst)).then_some(PREMIERE_VERIFICATION);
        let vu = self
            .0
            .moteur
            .demander(
                Methode::Preflight,
                travail,
                OptionsDemande {
                    annulation,
                    delai,
                    ..OptionsDemande::default()
                },
            )
            .await;
        if vu.is_ok() {
            self.0.tout_neuf.store(false, Ordering::SeqCst);
        }
        vu
    }

    /// Où faire cette création, le modèle de chat ouvert (`place`, runner/beside.py) : il calcule, sans toucher à une
    /// carte. Rien d'un moteur qui n'est pas prêt, qui ne sait pas ou qui tarde (`REPONSE`) : comme toujours.
    pub async fn placer(&self, demande: Value) -> Option<Value> {
        let etat = self.0.moteur.etat();
        if etat.state != EtatMoteur::Ready || etat.busy {
            return None;
        }
        let demandee = self
            .0
            .moteur
            .demander(Methode::Place, demande, OptionsDemande::default());
        match tokio::time::timeout(REPONSE, demandee).await {
            Ok(Ok(reponse)) => Some(reponse),
            Ok(Err(probleme)) => {
                tracing::warn!("place d'une création à côté du modèle de chat : {probleme}");
                None
            }
            Err(_) => None,
        }
    }

    /// Ce qu'une famille prend de ces LoRA (`loras`, runner/models/adapters/library.py), d'après leurs en-têtes : `{ chemin:
    /// { reason, about } | { madeFor } | {} }`. Rien d'un moteur qui n'est pas prêt, ou qui travaille : redemandé plus tard.
    pub async fn juger_les_loras(&self, demande: Value) -> Option<Value> {
        let etat = self.0.moteur.etat();
        if etat.state != EtatMoteur::Ready || etat.busy {
            return None;
        }
        let jugee = self
            .0
            .moteur
            .demander(Methode::Loras, demande, OptionsDemande::default());
        jugee
            .await
            .inspect_err(|probleme| tracing::warn!("LoRA d'une famille : {probleme}"))
            .ok()
    }

    /// La carte rendue ; avec `reserve` (octets : le modèle de chat qui revient), les fichiers gardés en mémoire
    /// vive partent jusqu'à lui laisser sa place et 2 Gio à côté.
    pub async fn liberer(&self, reserve: Option<u64>, delai: Option<Duration>) -> Result<Value, Probleme> {
        let garder = reserve
            .filter(|octets| *octets > 0)
            .map(|octets| GARDER_A_COTE + octets);
        self.0.moteur.liberer(garder, delai).await
    }

    /// Les modèles gardés en mémoire vive et sur la carte entre deux créations, rendus.
    pub async fn decharger(&self) -> Result<Value, Probleme> {
        self.0.moteur.decharger().await
    }

    /// La scène d'une image pour la maquette du Studio (`make_scene`, runner/scene.py, sur le processeur) : trois
    /// minutes au plus. Le moteur pas prêt : refusé (503), il n'est pas démarré pour elle.
    pub async fn faire_scene(&self, params: Value) -> Result<Value, Probleme> {
        if self.0.moteur.etat().state != EtatMoteur::Ready {
            return Err(Probleme::new(Code::MaquetteMoteur));
        }
        self.0
            .moteur
            .demander(
                Methode::MakeScene,
                params,
                OptionsDemande {
                    delai: Some(Duration::from_secs(180)),
                    ..OptionsDemande::default()
                },
            )
            .await
    }

    /// Les images d'une maquette écrites en vidéo (runner/video/guide.py) par le Python du moteur, dans une commande
    /// à part, sur le processeur ; l'environnement pris tel qu'il est (jamais préparé pour elle).
    pub async fn encoder_guide(&self, images: &Path, sortie: &Path, annulation: Annulation) -> Result<(), Probleme> {
        let arguments = [images.as_os_str(), sortie.as_os_str()];
        self.a_part("runner.video.guide", &arguments, Code::MaquetteSansMoteur, annulation)
            .await
            .map(|_| ())
    }

    /// Un modèle que le moteur ne lit pas, réécrit en INT8 dans `sortie` (runner/convert.py), tous ses morceaux ensemble : dans
    /// une commande à part, sur le processeur, la carte laissée à qui la tient.
    pub async fn convertir(&self, sources: &[PathBuf], sortie: &Path, annulation: Annulation) -> Result<(), Probleme> {
        // Un morceau rangé à côté du premier se dit par son seul nom : cent chemins entiers feraient une commande trop longue.
        let dossier = sources.first().and_then(|premier| premier.parent());
        let court = |source: &'_ PathBuf| {
            dossier
                .and_then(|dossier| source.strip_prefix(dossier).ok())
                .map(Path::to_path_buf)
        };
        let suite: Vec<PathBuf> = sources
            .iter()
            .skip(1)
            .map(|source| court(source).unwrap_or(source.clone()))
            .collect();
        let premier = sources.first().map(|premier| premier.as_os_str());
        let mut arguments: Vec<&OsStr> = premier
            .into_iter()
            .chain(suite.iter().map(|un| un.as_os_str()))
            .collect();
        arguments.extend([sortie.as_os_str(), "--device".as_ref(), "cpu".as_ref()]);
        // La version saura de quel original elle vient, et tel qu'il est maintenant.
        let preuve = dire_l_original(sources.to_vec(), origine::preuve).await?;
        arguments.extend([OsStr::new("--print"), preuve.as_ref()]);
        self.a_part("runner.convert", &arguments, Code::ConversionSansMoteur, annulation)
            .await
            .map(|_| ())
    }

    /// Un modèle de chat livré en dossier, écrit en GGUF par le convertisseur de llama.cpp (runner/to_gguf.py) : lui dans `modele`,
    /// ce qui lui fait voir les images dans `vision` ; rien : cette part ne s'écrit pas. `creux` : leurs en-têtes seulement. Rend
    /// s'il voit.
    pub async fn en_gguf(
        &self,
        de: &EnDossier,
        modele: Option<&Path>,
        vision: Option<&Path>,
        creux: bool,
        annulation: Annulation,
    ) -> Result<bool, Probleme> {
        let vers = |chemin: Option<&Path>| chemin.map_or(OsString::from("-"), OsString::from);
        let (modele, vision) = (vers(modele), vers(vision));
        let noms = de
            .morceaux
            .iter()
            .map(|un| un.strip_prefix(&de.dossier).unwrap_or(un).as_os_str());
        let mut arguments: Vec<&OsStr> = vec![de.dossier.as_os_str(), &modele, &vision];
        arguments.extend(noms);
        arguments.extend(creux.then_some(OsStr::new("--outline")));
        let empreinte = dire_l_original(de.morceaux.clone(), origine::empreinte).await?;
        arguments.extend([OsStr::new("--print"), empreinte.as_ref()]);
        let dit = self
            .a_part("runner.to_gguf", &arguments, Code::ConversionSansMoteur, annulation)
            .await?;
        if let Some(ligne) = dit.sortie.lines().find(|ligne| ligne.starts_with("Sa vision")) {
            tracing::warn!("{} : {ligne}", de.dossier.display());
        }
        let derniere = dit.sortie.lines().last().unwrap_or_default();
        let lu: Value = serde_json::from_str(derniere).map_err(Probleme::interne)?;
        Ok(lu.get("vision") == Some(&Value::Bool(true)))
    }

    /// Une commande à part, prête à partir, à suivre pendant qu'elle travaille ; rien sans Python.
    pub(super) fn commande(&self, module: &str, dits: Vec<OsString>) -> Option<Commande> {
        let commande = Commande::new(self.interprete()?)
            .arguments(["-s", "-m", module])
            .arguments(dits)
            .dossier(&self.0.options.racine)
            .priorite_basse();
        let siennes = variables(self.0.environnement.dossier()).into_iter();
        Some(siennes.fold(commande, |commande, (nom, valeur)| commande.variable(nom, valeur)))
    }

    /// Un Python est là pour une commande à part : c'est lui qui fait travailler les cartes sur un modèle de chat (`super::fabrique`).
    pub fn a_un_python(&self) -> bool {
        self.interprete().is_some()
    }

    fn interprete(&self) -> Option<PathBuf> {
        self.reglages().python.clone().or_else(|| {
            self.0
                .environnement
                .existe()
                .unwrap_or(false)
                .then(|| self.0.environnement.interprete())
        })
    }

    pub(super) async fn a_part(
        &self,
        module: &str,
        dits: &[&OsStr],
        sans: Code,
        annulation: Annulation,
    ) -> Result<Sortie, Probleme> {
        let Some(python) = self.interprete() else {
            return Err(Probleme::new(sans));
        };
        let mut arguments: Vec<OsString> = vec!["-s".into(), "-m".into(), module.into()];
        arguments.extend(dits.iter().map(|dit| dit.to_os_string()));
        super::environnement::executer(super::environnement::Appel {
            programme: python,
            arguments,
            dossier: self.0.options.racine.clone(),
            variables: variables(self.0.environnement.dossier()),
            annulation,
            en_fond: true,
        })
        .await
    }

    /// Le moteur n'a pas pu importer une de ses bibliothèques. Si ce démarrage avait pris l'environnement pour
    /// vérifié sans le vérifier, cette confiance est retirée et le moteur relancé : le démarrage vérifie alors, et
    /// dit ce qu'il trouve. Un environnement vérifié à ce démarrage est laissé : l'échec est celui de la création.
    fn surveiller_les_bibliotheques(&self) {
        let mut dites = self.0.moteur.bibliotheques();
        let service = Arc::downgrade(&self.0);
        tokio::spawn(async move {
            while let Ok(mots) = dites.recv().await {
                let Some(interieur) = service.upgrade() else { return };
                let service = MoteurPython(interieur);
                tracing::warn!("moteur Python, bibliothèque : {mots}");
                if service.0.fermeture.load(Ordering::SeqCst)
                    || service.reglages().python.is_some()
                    || service.demanderait_windows()
                    || !service.0.environnement.mefiance()
                {
                    continue;
                }
                {
                    let _demarrage_fini = service.0.demarrage.lock().await;
                }
                service.0.moteur.fermer().await;
                if let Err(probleme) = service.demarrer().await {
                    tracing::warn!("moteur Python relancé : {probleme}");
                }
            }
        });
    }

    /// Le moteur fermé et la préparation arrêtée ; plus rien ne démarre.
    pub async fn fermer(&self) {
        self.0.fermeture.store(true, Ordering::SeqCst);
        self.0.environnement.fermer().await;
        self.0.moteur.fermer().await;
    }
}

/// Écrit un fichier lisible par l'utilisateur seul (sous Linux et Mac), en entier ou pas du tout.
fn ecrire_prive(chemin: &Path, octets: &[u8]) -> std::io::Result<()> {
    axolithe_core::fichiers::ecrire_entier(chemin, octets)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(chemin, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}
