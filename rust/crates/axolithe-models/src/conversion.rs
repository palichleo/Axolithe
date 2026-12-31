//! La conversion d'un modèle que le moteur ne lit pas tel quel : un GGUF déplié et réécrit en INT8
//! (`runner/convert.py`), ou un modèle de chat réécrit par llama.cpp (`lab::chat`), dans un fichier à côté de l'original. Une à
//! la fois.
//!
//! - L'original n'est que lu, et aucun fichier n'est remplacé.
//! - La place est vérifiée avant, avec 2 Gio laissés libres.
//! - Le fichier s'écrit sous `<nom>.conversion` et ne prend son nom qu'entier et relu : arrêtée ou ratée, elle ne laisse
//!   rien. Un modèle en deux fichiers prend ses deux noms ensemble.
//! - Axolithe fermé ou coupé au milieu : les fichiers commencés sont notés avant d'être écrits, le lancement suivant les efface. Sauf une
//!   version que les cartes écrivaient : la même demande la reprend où elle en était (`commencee`). Personne ne la refait : elle
//!   s'efface au lancement d'après, ou dès qu'une autre commence. De même quand elle rate : ce qui est écrit reste à reprendre.
//! - Ce qui est sur un disque débranché attend son retour pour s'effacer.
//! - Une version d'un modèle de chat a son nom dès qu'elle est écrite ; elle apprend ensuite de son original (`Suite`), et peut l'apprendre
//!   de nouveau quand on veut (`faire_apprendre`). Quoi qu'il arrive à la leçon, la version reste.

mod apprentissage;
mod attendue;
pub(crate) mod en_passage;
mod restes;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use axolithe_core::cadence::{Cadence, Quand};
use axolithe_core::{Annulation, Code, Probleme};
use serde::Serialize;
use serde_json::Value;
use tokio::sync::watch;

pub use self::apprentissage::Apprentissage;
use self::restes::{
    EN_COURS, PASSAGE, a_noter, avec_suffixe, effacer, effacer_de, effacer_les_restes, en_cours, notees, noter,
};
pub use self::restes::{commencee, en_ecriture, notes_de, oublier, passager};
use crate::bibliotheque::{self, fichiers::Garde};
use crate::fichiers::decrire;
use crate::lab::chat::disques::{joignable, ranger};
use crate::origine;
use crate::reunis;
use crate::telechargements::{EtatTache, Futur, PlaceDe, octets_lisibles};

/// La place laissée libre sur le disque après une conversion.
pub const MARGE: u64 = 2 * 1024 * 1024 * 1024;
/// En dessous, un échec d'écriture est celui d'un disque plein.
const PLEIN: u64 = 64 * 1024 * 1024;
/// Entre deux lectures de ce qui est écrit.
const PAS: Duration = Duration::from_millis(500);
/// Un fichier à convertir, celui qu'il donne, et ce qu'il prendra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub de: PathBuf,
    /// Les autres morceaux du même modèle, quand il en a.
    pub suite: Vec<PathBuf>,
    pub vers: PathBuf,
    pub octets: u64,
    /// Ce qu'il faut d'abord écrire, puis effacer ; rien quand il s'écrit d'un coup.
    pub passage: Option<Passage>,
}

/// Un fichier qui ne fait que passer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    pub octets: u64,
    /// Le dossier d'un autre disque, quand celui de la version n'a pas la place des deux ; sinon il est à côté d'elle.
    pub ailleurs: Option<PathBuf>,
}

impl Passage {
    /// Où il s'écrit, pour faire `vers`.
    pub fn chemin(&self, vers: &Path) -> PathBuf {
        let ici = avec_suffixe(vers, EN_COURS);
        let dossier = self.ailleurs.as_deref().or(vers.parent());
        let nom = avec_suffixe(&ici, PASSAGE);
        dossier.map_or_else(
            || nom.clone(),
            |dossier| dossier.join(nom.file_name().unwrap_or_default()),
        )
    }
}

impl Piece {
    /// Tout ce qu'elle écrit.
    fn ecrit(&self) -> u64 {
        let passage = self.passage.as_ref().map_or(0, |passage| passage.octets);
        self.octets.saturating_add(passage)
    }

    /// La place qu'il lui faut sur le disque de la version.
    fn prend(&self) -> u64 {
        match &self.passage {
            Some(Passage { ailleurs: Some(_), .. }) => self.octets,
            Some(_) | None => self.ecrit(),
        }
    }

    /// Le fichier pas encore entier, celui que le moteur écrit d'abord à côté de lui, et celui de passage.
    fn en_cours(&self) -> [PathBuf; 3] {
        let [part, passage, ici] = en_cours(&self.vers);
        let sien = self.passage.as_ref().map(|passage| passage.chemin(&self.vers));
        [part, sien.unwrap_or(passage), ici]
    }
}

/// Écrit un fichier d'après ceux d'un modèle, le premier d'abord ; arrêté si on l'annule. Ce qu'il écrit porte `.part` tant qu'il n'est pas entier :
/// l'avancée y est lue. Rend le nom que prend le fichier quand il fallait l'écrire pour le savoir ; rien : celui de sa pièce.
pub type Convertisseur =
    dyn Fn(Vec<PathBuf>, PathBuf, Annulation) -> Futur<Result<Option<PathBuf>, Probleme>> + Send + Sync;

/// Ce qui suit une version une fois qu'elle a son nom : ce qu'elle apprend de son original ; arrêté si on l'annule. Rien n'y rate pour elle :
/// elle est au moins aussi bonne qu'avant.
pub type Suite = dyn Fn(PathBuf, Annulation) -> Futur<()> + Send + Sync;

/// Où en est la conversion, tel que la page le lit.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Etat {
    pub state: EtatTache,
    /// Le fichier converti (son chemin), et celui qu'il donne.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// D'un modèle de chat : la taille, en Go, et le contexte pour lesquels il s'écrit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub go: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<u32>,
    /// Et si ce qui devine ses mots suivants garde sa place à côté de lui.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guess: Option<bool>,
    pub written: u64,
    pub total: u64,
    /// Ce qui reste, en secondes, d'après ce qui est déjà écrit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining: Option<u64>,
    /// Ce qu'elle attend pour commencer : les cartes, qu'un autre tient.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Les parties écrites, quand qui les écrit les dit ; sur le fil, celles d'après le dernier message.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Partie>,
    /// D'un modèle de chat, une fois écrit : ce qu'il apprend de son original.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub learning: Option<Apprentissage>,
    pub error: String,
}

/// Une partie d'un modèle de chat, écrite à ce type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Partie {
    pub layer: Option<usize>,
    pub part: String,
    #[serde(rename = "type")]
    pub genre: String,
}

impl Etat {
    /// De ce fichier à celui-là : tant d'octets sont écrits, sur tant.
    fn en_route((de, vers): (&Path, &Path), visee: Option<Visee>, (written, total): (u64, u64)) -> Self {
        Etat {
            state: EtatTache::Running,
            path: Some(de.to_string_lossy().into_owned()),
            target: Some(vers.to_string_lossy().into_owned()),
            go: visee.map(|visee| visee.go),
            context: visee.map(|visee| visee.contexte),
            guess: visee.map(|visee| visee.devine),
            written,
            total,
            ..Etat::repos()
        }
    }

    fn repos() -> Self {
        Etat {
            state: EtatTache::Idle,
            path: None,
            target: None,
            go: None,
            context: None,
            guess: None,
            written: 0,
            total: 0,
            remaining: None,
            why: None,
            parts: Vec::new(),
            learning: None,
            error: String::new(),
        }
    }
}

/// Ce qui est converti : chacun a sa vitesse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sorte {
    Creation,
    Chat,
    /// Un modèle de chat livré en dossier, écrit deux fois.
    Dossier,
    /// Un modèle de chat, d'où qu'il vienne, écrit par les cartes.
    Cartes,
}

struct Tache {
    etat: Etat,
    annulation: Option<Annulation>,
    fin: Option<tokio::task::JoinHandle<()>>,
    /// Pourquoi la dernière a raté, pour qui l'attend (`attendue`).
    echec: Option<Probleme>,
    /// Axolithe se ferme : ce que les cartes ont écrit reste, pour la fois suivante.
    ferme: bool,
    /// Quelque chose a changé que la page ne sait pas ; et les parties qu'elle a déjà.
    a_dire: bool,
    dites: usize,
}

/// Un modèle de chat à écrire : pour cette taille, en Go, et ce contexte ; `devine` : avec la place de ce qui devine ses mots suivants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Visee {
    pub go: u64,
    pub contexte: u32,
    pub devine: bool,
}

/// Les conversions : une à la fois.
pub struct Conversions(Arc<Interieur>);

struct Interieur {
    tache: Mutex<Tache>,
    convertir: Arc<Convertisseur>,
    place: Arc<PlaceDe>,
    /// À quel pas l'utilisateur veut que la version cesse d'apprendre (`Apprentissage::until`), pour qui la fait.
    jusqua: watch::Sender<Option<u32>>,
    /// Dit l'état à la page, au rythme de `cadence`.
    dire: Box<dyn Fn(&Etat) + Send + Sync>,
    cadence: Cadence,
    /// Où sont notés les fichiers commencés.
    note: PathBuf,
    /// Où est gardée la vitesse de la dernière conversion, pour dire le temps de la suivante (le Lab).
    vitesse: OnceLock<PathBuf>,
}

/// Le fichier que donnera `source` : à côté de lui, son nom, puis son format. Un morceau donne celui de son modèle. Jamais celui
/// qu'un autre original a donné : il prend alors le nom suivant.
pub fn cible(source: &Path) -> PathBuf {
    let (premier, nom) = match reunis::morceau(source) {
        true => reunis::identite(source),
        false => {
            let nom = source.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            (source.to_path_buf(), nom)
        }
    };
    let voulue = source.with_file_name(format!("{}-int8.safetensors", reunis::en_fichier(&nom)));
    origine::place(voulue, |faite| !origine::d_un_autre(faite, &premier))
}

/// La place qu'une conversion demande sur le disque : ce qu'elle écrit, la marge, et ce qu'un téléchargement doit encore.
pub fn place_voulue(total: u64, reserve: u64) -> u64 {
    total.saturating_add(MARGE).saturating_add(reserve)
}

impl Conversions {
    pub fn new(
        convertir: Arc<Convertisseur>,
        place: Arc<PlaceDe>,
        note: PathBuf,
        dire: impl Fn(&Etat) + Send + Sync + 'static,
    ) -> Self {
        Conversions(Arc::new(Interieur {
            tache: Mutex::new(Tache {
                etat: Etat::repos(),
                annulation: None,
                fin: None,
                echec: None,
                ferme: false,
                a_dire: false,
                dites: 0,
            }),
            convertir,
            place,
            jusqua: watch::Sender::new(None),
            dire: Box::new(dire),
            cadence: Cadence::default(),
            note,
            vitesse: OnceLock::new(),
        }))
    }

    /// La vitesse de chaque conversion réussie, gardée dans `fichier`.
    pub fn avec_vitesse(self, fichier: PathBuf) -> Self {
        let _ = self.0.vitesse.set(fichier);
        self
    }

    pub fn etat(&self) -> Etat {
        self.0.verrou().etat.clone()
    }

    /// La vitesse d'écriture de la dernière conversion d'un modèle de création réussie ici, en octets par seconde ; rien avant la
    /// première.
    pub fn vitesse(&self) -> Option<f64> {
        self.vitesse_de(Sorte::Creation)
    }

    /// La même, pour ce genre de modèle.
    pub fn vitesse_de(&self, sorte: Sorte) -> Option<f64> {
        let texte = fs::read(self.0.vitesse_dans(sorte)?).ok()?;
        serde_json::from_slice::<f64>(&texte)
            .ok()
            .filter(|vitesse| *vitesse > 0.0)
    }

    /// Au lancement : ce qu'une conversion coupée avec Axolithe a laissé, effacé. Une version que les cartes sauront reprendre attend
    /// qu'on la redemande, jusqu'au lancement suivant.
    pub fn nettoyer(&self) {
        let (note, attente, absents) = (&self.0.note, self.0.attente(), self.0.absents());
        let oubliees = notees(&attente);
        let toutes = [oubliees.clone(), notees(note), notees(&absents)].concat();
        let (la, loin): (Vec<PathBuf>, Vec<PathBuf>) = toutes.into_iter().partition(|vers| joignable(vers));
        let reprise = |vers: &PathBuf| !oubliees.contains(vers) && commencee(vers) > 0;
        let (gardees, mut resistent): (Vec<PathBuf>, Vec<PathBuf>) = la.into_iter().partition(reprise);
        resistent.retain(|vers| !effacer_de(vers));
        for (fichier, versions) in [(&attente, gardees), (note, resistent), (&absents, loin)] {
            if let Err(erreur) = noter(fichier, &versions) {
                tracing::warn!("conversion, {} : {erreur}", fichier.display());
            }
        }
    }

    /// Commence. `reserve` : ce qu'un téléchargement en cours a encore à écrire sur le même disque.
    pub fn commencer(&self, pieces: Vec<Piece>, reserve: u64) -> Result<Etat, Probleme> {
        self.lancer(
            (Sorte::Creation, None),
            pieces,
            reserve,
            (self.0.convertir.clone(), None),
        )
    }

    /// Commence celle d'un modèle de chat, que `convertir` écrit ; puis la `suite` de cette version, quand elle en a une.
    pub fn commencer_un_chat(
        &self,
        (sorte, visee): (Sorte, Visee),
        pieces: Vec<Piece>,
        reserve: u64,
        (convertir, suite): (Arc<Convertisseur>, Option<Arc<Suite>>),
    ) -> Result<Etat, Probleme> {
        self.lancer((sorte, Some(visee)), pieces, reserve, (convertir, suite))
    }

    /// Une version déjà faite de `original` apprend de lui, pour la première fois ou encore. `pourquoi` : ce qui se dit en attendant.
    pub fn faire_apprendre(
        &self,
        (original, version): (&Path, &Path),
        visee: Visee,
        (suite, pourquoi): (Arc<Suite>, String),
    ) -> Result<Etat, Probleme> {
        let pese = fs::metadata(version).map_err(Probleme::interne)?.len();
        let tache = self.0.verrou();
        if tache.etat.state == EtatTache::Running {
            return Err(Probleme::new(Code::ConversionEnCours));
        }
        let etat = Etat {
            why: Some(pourquoi),
            ..Etat::en_route((original, version), Some(visee), (pese, pese))
        };
        let (interieur, version) = (self.0.clone(), version.to_path_buf());
        Ok(self.0.partir(tache, etat, |annulation| async move {
            suite(version.clone(), annulation).await;
            interieur.finir(Ok(vec![version]), false);
        }))
    }

    fn lancer(
        &self,
        (sorte, visee): (Sorte, Option<Visee>),
        pieces: Vec<Piece>,
        reserve: u64,
        (convertir, suite): (Arc<Convertisseur>, Option<Arc<Suite>>),
    ) -> Result<Etat, Probleme> {
        let tache = self.0.verrou();
        if tache.etat.state == EtatTache::Running {
            return Err(Probleme::new(Code::ConversionEnCours));
        }
        let Some(premiere) = pieces.first() else {
            return Err(Probleme::new(Code::ConversionInutile));
        };
        // Deux pièces au même endroit : la seconde effacerait la première.
        let prise = |rang: usize, piece: &Piece| pieces.iter().take(rang).any(|autre| autre.vers == piece.vers);
        let mut rangees = pieces.iter().enumerate();
        if let Some((_, deja)) = rangees.find(|(rang, piece)| piece.vers.exists() || prise(*rang, piece)) {
            return Err(Probleme::new(Code::ConversionDejaFaite).avec("fichier", nom(&deja.vers)));
        }
        // Une version commencée avant qu'Axolithe ne se ferme se reprend ; une autre demandée, elle s'efface.
        let siennes = |vers: &PathBuf| sorte == Sorte::Cartes && pieces.iter().any(|piece| piece.vers == *vers);
        let mut attendaient = notees(&self.0.attente());
        attendaient.retain(|vers| !siennes(vers));
        for vers in &attendaient {
            effacer_de(vers);
        }
        let deja: u64 = pieces.iter().map(|piece| commencee(&piece.vers)).sum();
        let total: u64 = pieces.iter().map(Piece::ecrit).sum();
        let ici: u64 = pieces.iter().map(Piece::prend).sum::<u64>().saturating_sub(deja);
        let dossier = premiere.vers.parent().unwrap_or(&premiere.vers);
        let libre = (self.0.place)(dossier).map_err(Probleme::interne)?.libre;
        let voulu = place_voulue(ici, reserve);
        if libre < voulu {
            return Err(Probleme::new(Code::ConversionPlace)
                .avec("dossier", dossier.to_string_lossy())
                .avec("voulu", octets_lisibles(voulu))
                .avec("libre", octets_lisibles(libre)));
        }
        // Ce qui résistait au lancement part peut-être maintenant ; sinon il reste noté, à côté d'elle.
        let siens = a_noter(&pieces);
        let mut restent = notees(&self.0.note);
        restent.retain(|vers| !siens.contains(vers) && !effacer_de(vers));
        noter(&self.0.note, &[siens, restent].concat()).map_err(Probleme::interne)?;
        effacer(&self.0.attente());
        let etat = Etat::en_route((&premiere.de, &premiere.vers), visee, (deja, total));
        let interieur = self.0.clone();
        Ok(self.0.partir(tache, etat, |annulation| async move {
            let travail = (&*convertir, suite.as_deref());
            interieur.faire(sorte, (pieces, deja), travail, annulation).await;
        }))
    }

    /// Celle qui tourne attend quelque chose, ou ne l'attend plus.
    pub fn faire_attendre(&self, quoi: Option<String>) {
        self.0.changer(|etat| etat.why = quoi);
    }

    /// Une partie de plus est écrite.
    pub fn ecrite(&self, partie: Partie) {
        self.0.changer(|etat| etat.parts.push(partie));
    }

    /// Elle apprend : où elle en est.
    pub fn apprend(&self, ou: Apprentissage) {
        self.0.changer(|etat| {
            let until = *self.0.jusqua.borrow();
            (etat.why, etat.learning) = (None, Some(Apprentissage { until, ..ou }));
        });
    }

    /// Elle cessera d'apprendre à ce pas, tout de suite s'il est passé, et gardera ce qu'elle a appris ; rien : quand elle n'aura presque plus rien
    /// à y gagner. Sans effet quand elle n'apprend pas.
    pub fn apprendre_jusqu_a(&self, pas: Option<u32>) {
        self.0.changer(|etat| {
            if let Some(ou) = etat.learning.as_mut().filter(|_| etat.state == EtatTache::Running) {
                ou.until = pas;
                self.0.jusqua.send_replace(pas);
            }
        });
    }

    /// Ce que l'utilisateur en veut, à mesure qu'il le dit.
    pub fn jusqua(&self) -> watch::Receiver<Option<u32>> {
        self.0.jusqua.subscribe()
    }

    pub fn arreter(&self) {
        if let Some(annulation) = &self.0.verrou().annulation {
            annulation.annuler();
        }
    }

    /// Axolithe se ferme : celle qui tourne s'arrête. Ce que les cartes en ont écrit reste, pour la fois suivante.
    pub async fn fermer(&self) {
        self.0.verrou().ferme = true;
        self.arreter();
        self.attendre().await;
    }

    /// Attend la fin de celle qui tourne.
    async fn attendre(&self) {
        let fin = self.0.verrou().fin.take();
        if let Some(fin) = fin {
            let _ = fin.await;
        }
    }
}

fn nom(chemin: &Path) -> String {
    chemin
        .file_name()
        .map(|nom| nom.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl Interieur {
    fn verrou(&self) -> MutexGuard<'_, Tache> {
        self.tache.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ce travail commence, d'où part cet état ; rend ce qui en est dit tout de suite.
    fn partir<F: Future<Output = ()> + Send + 'static>(
        &self,
        mut tache: MutexGuard<'_, Tache>,
        etat: Etat,
        travail: impl FnOnce(Annulation) -> F,
    ) -> Etat {
        tache.etat = etat.clone();
        (tache.a_dire, tache.dites) = (false, 0);
        self.jusqua.send_replace(None);
        let annulation = Annulation::new();
        tache.annulation = Some(annulation.clone());
        tache.fin = Some(tokio::spawn(travail(annulation)));
        drop(tache);
        (self.dire)(&etat);
        etat
    }

    fn changer(self: &Arc<Self>, changer: impl FnOnce(&mut Etat)) {
        let pressant = {
            let mut tache = self.verrou();
            let avant = tache.etat.clone();
            changer(&mut tache.etat);
            if tache.etat == avant {
                return;
            }
            tache.a_dire = true;
            (tache.etat.state, &tache.etat.why) != (avant.state, &avant.why)
        };
        match self.cadence.demander(pressant) {
            Quand::Maintenant => self.publier(),
            Quand::Dans(attente) => {
                let ici = self.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(attente).await;
                    ici.cadence.echoir();
                    ici.publier();
                });
            }
            Quand::Deja => {}
        }
    }

    /// Dit ce que la page ne sait pas encore : elle a déjà les premières parties.
    fn publier(&self) {
        let etat = {
            let mut tache = self.verrou();
            if !std::mem::take(&mut tache.a_dire) {
                return;
            }
            let toutes = tache.etat.parts.len();
            let dites = std::mem::replace(&mut tache.dites, toutes);
            Etat {
                parts: tache.etat.parts.get(dites..).unwrap_or_default().to_vec(),
                ..tache.etat.clone()
            }
        };
        (self.dire)(&etat);
    }

    /// Où est notée une version commencée que personne n'a encore redemandée.
    fn attente(&self) -> PathBuf {
        self.note.with_extension("attente.json")
    }

    /// Celle-ci n'a plus rien à effacer ; ce qui résiste d'une autre reste noté.
    fn ne_plus_noter(&self, pieces: &[Piece]) {
        let siens = a_noter(pieces);
        let autres = notees(&self.note).into_iter().filter(|vers| !siens.contains(vers));
        if let Err(erreur) = noter(&self.note, &autres.collect::<Vec<_>>()) {
            tracing::warn!("conversion, {} : {erreur}", self.note.display());
        }
    }

    /// Où est noté ce qui est resté sur un disque débranché.
    fn absents(&self) -> PathBuf {
        self.note.with_extension("absents.json")
    }

    /// Où est gardée la vitesse de ce genre de modèle.
    fn vitesse_dans(&self, sorte: Sorte) -> Option<PathBuf> {
        let fichier = self.vitesse.get()?;
        Some(match sorte {
            Sorte::Creation => fichier.clone(),
            Sorte::Chat => fichier.with_extension("chat.json"),
            Sorte::Dossier => fichier.with_extension("dossier.json"),
            Sorte::Cartes => fichier.with_extension("cartes.json"),
        })
    }

    /// `deja` : ce qui en est déjà écrit, d'une fois précédente.
    async fn faire(
        self: &Arc<Self>,
        sorte: Sorte,
        (pieces, deja): (Vec<Piece>, u64),
        (convertir, suite): (&Convertisseur, Option<&Suite>),
        annulation: Annulation,
    ) {
        let debut = Instant::now();
        if sorte != Sorte::Cartes {
            // Seules les cartes savent reprendre ce qu'elles ont commencé.
            pieces.iter().for_each(|piece| oublier(&piece.en_cours()[0]));
        }
        let ecrit = self.ecrire(&pieces, convertir, &annulation).await;
        let fait = ecrit.and_then(|noms| poser(&pieces, &noms).map(|()| noms));
        let secondes = debut.elapsed().as_secs_f64();
        // Ce que les cartes en ont écrit reste, sauf quand l'utilisateur l'arrête : la même demande reprendra là.
        let ferme = self.verrou().ferme;
        let reprendra = fait.is_err()
            && sorte == Sorte::Cartes
            && (ferme || !annulation.est_annulee())
            && pieces.iter().any(|piece| commencee(&piece.vers) > 0);
        if reprendra && !ferme {
            // (Une autre version demandée, ou le lancement suivant, l'effacera.)
            match noter(&self.attente(), &a_noter(&pieces)) {
                Ok(()) => self.ne_plus_noter(&pieces),
                Err(erreur) => tracing::warn!("conversion, version ratée pas notée : {erreur}"),
            }
        }
        // Un reste qui résiste garde sa note : le prochain lancement l'effacera.
        if !reprendra && effacer_les_restes(&pieces).await {
            self.ne_plus_noter(&pieces);
            let ailleurs = pieces
                .iter()
                .filter_map(|piece| piece.passage.as_ref()?.ailleurs.as_deref());
            ailleurs.for_each(ranger);
        }
        // (Reprise, elle n'a pas tout écrit : sa vitesse ne dirait rien.)
        if let Some(fichier) = self.vitesse_dans(sorte)
            && fait.is_ok()
            && deja == 0
            && secondes > 0.0
        {
            let ecrit: u64 = pieces.iter().map(Piece::ecrit).sum();
            let vitesse = (ecrit as f64 / secondes).to_string();
            if let Err(erreur) = axolithe_core::fichiers::ecrire_entier(&fichier, vitesse.as_bytes()) {
                tracing::warn!("conversion, vitesse non notée : {erreur}");
            }
        }
        if let (Ok(noms), Some(suite)) = (&fait, suite)
            && let Some(version) = noms.first()
        {
            self.changer(|etat| {
                (etat.remaining, etat.written) = (None, etat.total);
                etat.target = Some(version.to_string_lossy().into_owned());
            });
            suite(version.clone(), annulation.clone()).await;
        }
        self.finir(fait, annulation.est_annulee());
    }

    /// Dit comment c'est fini ; `annulee` : raté, c'est l'utilisateur qui l'a arrêté.
    fn finir(self: &Arc<Self>, fait: Result<Vec<PathBuf>, Probleme>, annulee: bool) {
        self.verrou().echec = fait.as_ref().err().cloned();
        self.changer(|etat| {
            (etat.remaining, etat.why) = (None, None);
            match fait {
                Ok(noms) => {
                    etat.state = EtatTache::Done;
                    etat.target = noms.first().map(|vers| vers.to_string_lossy().into_owned());
                    etat.written = etat.total;
                }
                Err(_) if annulee => etat.state = EtatTache::Cancelled,
                Err(probleme) => {
                    tracing::warn!("conversion : {probleme}");
                    etat.state = EtatTache::Error;
                    etat.error = probleme.texte();
                }
            }
        });
    }

    async fn ecrire(
        self: &Arc<Self>,
        pieces: &[Piece],
        convertir: &Convertisseur,
        annulation: &Annulation,
    ) -> Result<Vec<PathBuf>, Probleme> {
        let (mut avant, mut noms) = (0, Vec::new());
        // La première est écrite la dernière : c'est la version, que les cartes savent reprendre. Coupée, elle est ainsi celle qui restait.
        for piece in pieces.iter().rev() {
            let [part, passage, ici] = piece.en_cours();
            // Un reste du même nom : le moteur refuserait d'écrire dessus.
            effacer(&ici);
            let siens = std::iter::once(&piece.de).chain(&piece.suite).cloned().collect();
            let mut travail = convertir(siens, ici.clone(), annulation.clone());
            // Ce qui reste se compte depuis le premier octet de cette pièce : avant, qui l'écrit se prépare, et n'en dit rien.
            let mut premier: Option<(Instant, u64)> = None;
            self.changer(|etat| etat.remaining = None);
            let nomme = loop {
                tokio::select! {
                    fini = &mut travail => break fini.map_err(|probleme| self.dite(probleme, piece))?,
                    () = tokio::time::sleep(PAS) => {
                        let pese = |chemin: &Path, au_plus: u64| {
                            fs::metadata(chemin).map_or(0, |infos| infos.len()).min(au_plus)
                        };
                        let ecrit = pese(&part, piece.octets) + pese(&passage, piece.ecrit() - piece.octets);
                        self.changer(|etat| {
                            let deja = etat.written;
                            etat.written = deja.max(avant + ecrit);
                            if etat.written > deja && premier.is_none() {
                                premier = Some((Instant::now(), etat.written));
                            }
                            let reste = etat.total.saturating_sub(etat.written) as f64;
                            etat.remaining = premier.and_then(|(quand, combien)| {
                                let neufs = (etat.written - combien) as f64;
                                (neufs > 0.0).then(|| (quand.elapsed().as_secs_f64() * reste / neufs).ceil() as u64)
                            });
                        });
                    }
                }
            };
            if annulation.est_annulee() {
                return Err(Probleme::new(Code::OperationAnnulee));
            }
            verifier(&ici, piece)?;
            effacer(&passage);
            avant += piece.ecrit();
            noms.push(nomme.unwrap_or_else(|| piece.vers.clone()));
            self.changer(|etat| etat.written = etat.written.max(avant));
        }
        noms.reverse();
        Ok(noms)
    }
}

impl Interieur {
    /// Un échec du moteur : sa phrase quand il en dit une, le disque plein, sinon l'échec seul et sa cause au journal.
    fn dite(&self, probleme: Probleme, piece: &Piece) -> Probleme {
        let plein = piece
            .vers
            .parent()
            .and_then(|dossier| (self.place)(dossier).ok())
            .is_some_and(|place| place.libre < PLEIN);
        if plein {
            return Probleme::new(Code::DisquePlein).avec("nom", nom(&piece.vers));
        }
        if probleme.texte().contains("Traceback") {
            return Probleme::new(Code::ConversionRatee)
                .avec("fichier", nom(&piece.de))
                .cause(probleme.texte());
        }
        probleme
    }
}

/// Efface les originaux dont la version convertie est là (`chemins`), tous leurs morceaux avec eux, et rend la place libérée. Rien
/// n'est effacé si la version de l'un d'eux ne vient pas de lui à coup sûr (`origine`).
pub fn effacer_originaux(chemins: &[PathBuf]) -> Result<u64, Probleme> {
    let mut tous = Vec::new();
    for chemin in chemins {
        let (version, siens) = (cible(chemin), reunis::de(chemin).fichiers);
        if !version.is_file() {
            return Err(Probleme::new(Code::ConversionOriginalGarde).avec("fichier", nom(chemin)));
        }
        if !origine::vient_de(&version, &siens) {
            return Err(origine::doute(&version, chemin));
        }
        tous.extend(siens);
    }
    effacer_tous(&tous)
}

/// Efface ces fichiers, dont une version vérifiée est là. Aucun si l'un d'eux est un lien, a un autre nom ailleurs (la place ne serait pas
/// rendue), ou ne se laisse pas effacer : la moitié d'un modèle ne sert à rien.
pub fn effacer_tous(chemins: &[PathBuf]) -> Result<u64, Probleme> {
    let seul = |chemin: &PathBuf| bibliotheque::fichiers::seul(chemin);
    let fichiers: Vec<_> = chemins.iter().map(seul).collect();
    if let Some(retenu) = fichiers.iter().find(|fichier| fichier.keep != Garde::Aucune) {
        return Err(Probleme::new(Code::ConversionOriginalGarde).avec("fichier", &retenu.name));
    }
    fichiers
        .iter()
        .try_for_each(bibliotheque::fichiers::se_laisse_effacer)?;
    let bilan = bibliotheque::fichiers::effacer(&fichiers)?;
    // (Pris par un autre programme dans l'instant qui suit : il en reste, et c'est dit.)
    match bilan.left.first() {
        Some(reste) => Err(Probleme::new(Code::OriginalPasEntier).avec("cause", &reste.error)),
        None => Ok(bilan.freed),
    }
}

/// Le fichier écrit se lit, tient ce qu'il doit tenir, et il est vraiment sur le disque.
fn verifier(ici: &Path, piece: &Piece) -> Result<(), Probleme> {
    let rate = || Probleme::new(Code::ConversionRatee).avec("fichier", nom(&piece.de));
    let taille = fs::metadata(ici).map_err(|erreur| rate().cause(erreur))?.len();
    let decrit = decrire(ici, false).map_err(|refus| rate().cause(refus.0))?;
    let genre = piece.vers.extension().and_then(|genre| genre.to_str());
    if taille < piece.octets || decrit.get("container").and_then(Value::as_str) != genre {
        return Err(rate());
    }
    fs::OpenOptions::new()
        .write(true)
        .open(ici)
        .and_then(|fichier| fichier.sync_all())
        .map_err(|erreur| rate().cause(erreur))
}

/// Chaque fichier entier prend son nom ; un nom pris entre-temps n'est jamais remplacé, et rien n'est posé à moitié.
fn poser(pieces: &[Piece], noms: &[PathBuf]) -> Result<(), Probleme> {
    let mut poses: Vec<&Path> = Vec::new();
    for (piece, vers) in pieces.iter().zip(noms) {
        let [.., ici] = en_cours(&piece.vers);
        let fait = if vers.exists() {
            Err(Probleme::new(Code::ConversionDejaFaite).avec("fichier", nom(vers)))
        } else {
            fs::rename(&ici, vers).map_err(Probleme::interne)
        };
        if let Err(probleme) = fait {
            for chemin in poses {
                effacer(chemin);
            }
            return Err(probleme);
        }
        poses.push(vers);
    }
    Ok(())
}

#[cfg(test)]
mod essais;
