//! La fabrique (`runner/factory`) : les cartes NVIDIA étudient un modèle de chat, en écrivent les versions, et leur font apprendre ce que
//! répondait leur original, par le Python du moteur, chaque fois dans une commande à part. Elle dit ce qu'elle fait à mesure, une ligne de JSON à la fois. Arrêtée, même de force, la même commande reprend
//! où elle en était : ses fichiers notent ce qui est fait. Quand elle rate, elle dit ce qui a manqué, et personne d'autre ne fait son travail
//! à sa place : ce serait des heures au processeur.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use axolithe_core::{Annulation, Code, Probleme};
use axolithe_machine::processus::Commande;
use axolithe_models::conversion::{Apprentissage, MARGE};
use axolithe_models::lab::chat::fiche::{Jugee, Mesure, Sans};
use axolithe_models::lab::chat::notes::Essai;
use axolithe_models::lab::chat::notes::cloches::Cloche;
use axolithe_models::lab::chat::notes::entieres::Types;
use axolithe_models::lab::chat::notes::recette::recette;
use axolithe_models::lab::chat::{EnDossier, Refus};
use futures_util::future::BoxFuture;
use futures_util::stream::{self, Stream};
use futures_util::{FutureExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::watch;

use super::MoteurPython;
use crate::llama::atelier::{AEcrire, Dire, Ecrivain};
use crate::outils::{Fin, suivre_en_demandant};

/// Ce qu'elle lit : un modèle livré en dossier, que le convertisseur de llama.cpp décrit ; ou un fichier du moteur, le premier de ses
/// morceaux.
#[derive(Debug, Clone)]
pub enum Source {
    Dossier(EnDossier),
    Fichier(PathBuf),
}

/// Ce qu'elle vient de faire.
#[derive(Debug, Clone, PartialEq)]
pub enum Fait {
    /// Un tenseur est écrit, à ce type.
    Ecrit(String, String),
    /// Tant de morceaux de nos textes sont lus, sur tant.
    Lu(usize, usize),
    /// Ce que chaque type change à un tenseur est su ; la cloche de ses poids, en passant.
    Juge(String, Option<Cloche>),
    /// Ce que la réponse en sent est su.
    Sonde(Essai),
    /// Des versions entières ont lu tant de morceaux, sur tant.
    Entieres(usize, usize),
    /// La version, écrite, apprend de ce que répond son original.
    Apprend(Apprentissage),
    /// Elle a répondu à tant de morceaux de ceux qui la jugent.
    Compare(usize),
    /// Elle n'a pas pu apprendre.
    Sans(Sans),
    /// Elle est faite : ce qu'elle change aux réponses de son original, et ce qu'elle a gagné à apprendre de lui.
    Compte(Jugee),
    /// Elle ne peut pas travailler avec ce moteur (`runner.factory.engine.Unknown`) : elle n'a rien commencé.
    Refuse(Refus),
    /// Elle s'arrête : ceci a manqué.
    Manque(Manque),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Manque {
    Memoire,
    Disque,
}

/// Ce qui se dit quand un de ses travaux s'arrête : la mémoire a manqué, le disque, ou autre chose.
struct Dits {
    memoire: Code,
    disque: Code,
    autre: Code,
}

const ETUDE: Dits = Dits {
    memoire: Code::LabEtudeMemoire,
    disque: Code::LabEtudeDisque,
    autre: Code::LabEtudeRatee,
};
const ECRITURE: Dits = Dits {
    memoire: Code::LabEcritureMemoire,
    disque: Code::LabEcritureDisque,
    autre: Code::LabEcritureRatee,
};

const LECON: Dits = Dits {
    memoire: Code::LabLeconMemoire,
    disque: Code::LabLeconRatee,
    autre: Code::LabLeconRatee,
};

/// Combien de fois elle est relancée quand la mémoire a manqué. Elle s'y est déjà reprise d'elle-même (`runner.factory.room.again`) ; mais un
/// PyTorch à qui une carte a refusé de la place ne s'en remet pas toujours, et un programme neuf reprend où l'autre en était.
const RELANCES: usize = 2;

/// Ce qu'elle laisse libre sur le disque où elle écrit : la moitié de ce qui a été gardé avant de commencer. L'autre est pour ce que
/// d'autres programmes y écrivent pendant ce temps.
pub const GARDE: u64 = MARGE / 2;

/// Une version à écrire (`runner.factory.assembly.Plan`).
#[derive(Debug, Clone, Default, Serialize)]
pub struct Plan {
    /// Chaque tenseur, et son type ; un qui n'y est pas garde le sien.
    pub types: BTreeMap<String, String>,
    /// Ce que le fichier dira de lui-même : la clé, la sorte (`int`, `str`, `bool`), la valeur.
    pub marks: Vec<(String, &'static str, Value)>,
    /// Ce que nos textes ont appris : le fichier de `llama-imatrix`, ou celui d'une étude d'ici.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heard: Option<PathBuf>,
    /// Avec elle, ce qui s'ajoute à ses corrélations (`Recette::nettoyage`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cleaned: Option<[f64; 2]>,
    /// Les octets qui restent libres sur son disque.
    pub spared: u64,
}

/// Ce qu'une version écrite a à apprendre de son original (`runner.factory.tuning.tuner.Asked`).
#[derive(Debug, Clone, Serialize)]
pub struct Lecon {
    /// Le dossier du moteur avec lequel elle apprend, et répond.
    pub engine: PathBuf,
    /// Ce que son original a répondu à nos textes (`Gardes::lecons`) ; rien : elle se compare seulement à lui.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lessons: Option<PathBuf>,
    /// De quoi la comparer à lui, quand il a répondu lui-même.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub judged: Option<Comparaison>,
}

/// Ce qui se dit d'une version pendant qu'elle apprend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Avancee<'a> {
    /// Où elle en est.
    Apprend(&'a Apprentissage),
    /// Elle répond à côté de son original.
    Comparee,
}

/// Des textes de la même sorte.
#[derive(Debug, Clone, Serialize)]
pub struct Textes {
    pub kind: String,
    pub path: PathBuf,
    /// Ce qu'ils comptent parmi tous, quelle que soit leur longueur.
    pub share: f64,
}

impl Textes {
    /// Écrit ces textes, un fichier par sorte, à côté de `ici`.
    pub async fn poser(ici: &Path, sortes: Vec<(&'static str, String)>) -> Result<Vec<Textes>, Probleme> {
        let mut poses = Vec::new();
        for (sorte, texte) in sortes {
            let path = ici.with_extension(sorte);
            tokio::fs::write(&path, texte).await.map_err(Probleme::interne)?;
            poses.push(Textes {
                kind: sorte.to_string(),
                path,
                share: recette().parts.get(sorte).copied().unwrap_or_default(),
            });
        }
        Ok(poses)
    }
}

/// Les textes qui jugent les versions, et où vont les réponses de l'original.
#[derive(Debug, Clone, Serialize)]
pub struct Juges {
    pub texts: Vec<Textes>,
    pub answers: PathBuf,
}

/// Une version à comparer à son original (`runner.factory.comparing.beside`).
#[derive(Debug, Clone, Serialize)]
pub struct Comparaison {
    pub engine: PathBuf,
    pub length: usize,
    #[serde(flatten)]
    pub juges: Juges,
}

/// Ce qu'une version fait des réponses de son original, sur une sorte de texte.
#[derive(Deserialize)]
struct Compte {
    tokens: u64,
    same: u64,
    sure: u64,
    lost: u64,
    gap: f64,
}

impl From<Compte> for Mesure {
    fn from(compte: Compte) -> Mesure {
        Mesure {
            ecart: compte.gap,
            tokens: compte.tokens,
            identiques: compte.same,
            surs: compte.sure,
            perdus: compte.lost,
        }
    }
}

/// Une étude (`runner.factory.study.Asked`).
#[derive(Debug, Clone, Serialize)]
pub struct Etude {
    /// Le dossier du moteur, et la version du modèle qu'il lit : entière sur la carte `card` quand elle y tient.
    pub engine: PathBuf,
    pub model: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<usize>,
    pub texts: Vec<Textes>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub judged: Option<Juges>,
    /// Les tokens d'un morceau, et les premiers de chacun, qui ne disent rien des réponses.
    pub length: usize,
    pub unsettled: usize,
    /// Ceux dont le type se choisit : aucun autre n'est essayé. Parmi eux, ceux qui attendent sur le disque se mesurent à part.
    pub tensors: Vec<String>,
    pub apart: Vec<String>,
    /// Une fois su ce que coûte chacun, les versions à lire d'un coup (`notes::entieres::a_lire`).
    pub versions: BTreeMap<String, Types>,
    /// Comme le plan des versions à venir (`Plan::cleaned`) : ce que l'arrondi fin y gagne se mesure ainsi réglé.
    pub cleaned: [f64; 2],
    /// Où écrire ce qu'entend chaque matrice, ce que l'outil du moteur en lit, et ce qui est trouvé.
    pub heard: PathBuf,
    pub notes: PathBuf,
    pub found: PathBuf,
    /// Et ce qu'il a répondu, pour ses versions à venir.
    pub lessons: PathBuf,
    /// Seulement ce qu'entend chaque matrice : le reste est su.
    pub only_heard: bool,
    /// Les octets qui restent libres sur leur disque (`Plan::spared`).
    pub spared: u64,
}

/// Une ligne de la fabrique : tout ce qui s'est fait depuis la précédente. D'un tenseur jugé, l'écart type de ses poids et ses
/// colonnes ; d'un sondé, son type le plus léger et ce que la réponse y perd.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Ligne {
    written: Vec<(String, String)>,
    read: Vec<(usize, usize)>,
    judged: Vec<(String, f64, Vec<f64>)>,
    probed: Vec<(String, String, f64)>,
    whole: Vec<(usize, usize)>,
    learnt: Vec<Apprentissage>,
    unlearnt: Vec<(String, String)>,
    compared: Vec<(usize, usize)>,
    unknown: Vec<String>,
    short: Vec<String>,
    took: Bilan,
}

/// La dernière ligne : le temps de chaque travail, ce qu'a gagné la version en apprenant, et ce qu'a compté la comparaison.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Bilan {
    learnt: Option<f64>,
    compared: BTreeMap<String, Compte>,
}

/// Ce qu'une de ses lignes dit ; rien d'une autre (celles du convertisseur, un avertissement).
fn lire(ligne: &str) -> Vec<Fait> {
    let Ok(dite) = serde_json::from_str::<Ligne>(ligne) else {
        return Vec::new();
    };
    let ecrits = dite.written.into_iter().map(|(nom, genre)| Fait::Ecrit(nom, genre));
    let lus = dite.read.into_iter().map(|(lus, tous)| Fait::Lu(lus, tous));
    let juges = dite.judged.into_iter();
    let juges = juges.map(|(nom, ecart, colonnes)| Fait::Juge(nom, Cloche::de(ecart, &colonnes)));
    let sondes = dite
        .probed
        .into_iter()
        .map(|(tenseur, genre, ecart)| Fait::Sonde(Essai { tenseur, genre, ecart }));
    let entieres = dite.whole.into_iter().map(|(lus, tous)| Fait::Entieres(lus, tous));
    // (Chaque fois tout ce qui en est su : la dernière suffit.)
    let appris = dite.learnt.into_iter().next_back().map(Fait::Apprend);
    let compares = dite.compared.into_iter().map(|(lus, _)| Fait::Compare(lus));
    let comptes = dite
        .took
        .compared
        .into_iter()
        .map(|(sorte, compte)| (sorte, compte.into()));
    let jugee = Jugee {
        mesure: comptes.collect(),
        appris: dite.took.learnt,
        sans: None,
    };
    let compte = (jugee != Jugee::default()).then_some(Fait::Compte(jugee));
    ecrits
        .chain(lus)
        .chain(juges)
        .chain(sondes)
        .chain(entieres)
        .chain(appris)
        .chain(dite.unlearnt.iter().map(|(pourquoi, _)| match pourquoi.as_str() {
            "memory" => Fait::Sans(Sans::Memoire),
            "engine" => Fait::Sans(Sans::Moteur),
            _ => Fait::Sans(Sans::Rate),
        }))
        .chain(compares)
        .chain(compte)
        .chain(dite.unknown.iter().map(|dit| match dit.as_str() {
            "sans CUDA" => Fait::Refuse(Refus::SansCuda),
            _ => Fait::Refuse(Refus::Inconnu),
        }))
        .chain(dite.short.iter().map(|quoi| match quoi.as_str() {
            "disk" => Fait::Manque(Manque::Disque),
            _ => Fait::Manque(Manque::Memoire),
        }))
        .collect()
}

/// Ce qui va au journal : une matrice que le plan ne nommait pas, et le type qu'elle a pris ; les tokens que chaque expert a entendus ; le
/// plancher de la sonde ; pourquoi une version n'a pas pu apprendre, ou répondre ; ce qui a manqué ; et le bilan, à la fin.
fn a_noter(ligne: &str) -> bool {
    [
        "unnamed",
        "experts",
        "floor",
        "unlearnt",
        "uncounted",
        "unknown",
        "short",
        "took",
    ]
    .iter()
    .any(|quoi| ligne.contains(&format!("\"{quoi}\": ")))
}

/// L'étude, ou l'écriture, d'un modèle par les cartes.
#[derive(Clone)]
pub struct Fabrique {
    python: MoteurPython,
    source: Source,
}

impl Fabrique {
    pub fn new(python: MoteurPython, source: Source) -> Fabrique {
        Fabrique { python, source }
    }

    /// Le nom du modèle, tel que l'utilisateur le voit : son dossier, ou son fichier.
    fn nom(&self) -> String {
        let (Source::Fichier(lui) | Source::Dossier(EnDossier { dossier: lui, .. })) = &self.source;
        lui.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }

    /// Ce qui se dit d'une étude arrêtée pendant que s'écrit la version légère qui l'aurait lue.
    pub fn dit_de_l_etude(&self, probleme: Probleme) -> Probleme {
        let dits = [
            (ECRITURE.memoire, ETUDE.memoire),
            (ECRITURE.disque, ETUDE.disque),
            (ECRITURE.autre, ETUDE.autre),
        ];
        match dits.into_iter().find(|(ecriture, _)| *ecriture == probleme.code) {
            Some((_, code)) => Probleme::new(code).avec("fichier", self.nom()).cause(probleme),
            None => probleme,
        }
    }

    /// Étudie le modèle : ce qui est trouvé est dans les fichiers de la demande. `voulue` : où la poser, que la commande lit.
    pub async fn etudier(
        &self,
        (demande, voulue): (&Etude, &Path),
        annulation: &Annulation,
        dire: impl FnMut(Fait),
    ) -> Result<(), Probleme> {
        poser(demande, voulue)?;
        // (Le convertisseur écrit son en-tête à côté, puis l'efface.)
        let entete = voulue.with_extension("entete");
        self.lancer(&entete, ("--study", voulue, &ETUDE), (annulation, None), dire)
            .await
    }

    /// Fait apprendre cette version, `Source::Fichier`, de ce que répondait son original : ce qu'elle y a gagné, ou pourquoi elle ne l'a pas
    /// pu, et ce qu'elle change à ses réponses. Quoi qu'il arrive, elle est au moins aussi bonne qu'avant : son fichier n'est touché qu'à la
    /// fin, et seulement si elle y gagne. `voulue` : où poser la demande, que la commande lit.
    pub async fn apprendre(
        &self,
        (demande, voulue): (&Lecon, &Path),
        jusqua: watch::Receiver<Option<u32>>,
        annulation: &Annulation,
        dire: &(dyn Fn(Avancee<'_>) + Send + Sync),
    ) -> Jugee {
        let (mut jugee, mut sans) = (Jugee::default(), None);
        let suivre = |fait: Fait| match fait {
            Fait::Apprend(ou) => dire(Avancee::Apprend(&ou)),
            Fait::Compare(_) => dire(Avancee::Comparee),
            Fait::Compte(comptee) => jugee = comptee,
            Fait::Sans(pourquoi) => sans = Some(pourquoi),
            Fait::Ecrit(..)
            | Fait::Lu(..)
            | Fait::Juge(..)
            | Fait::Sonde(_)
            | Fait::Entieres(..)
            | Fait::Refuse(_)
            | Fait::Manque(_) => {}
        };
        let lancee = match poser(demande, voulue) {
            Ok(()) => {
                let suivi = (annulation, Some(jusqua));
                self.lancer(voulue, ("--learn", voulue, &LECON), suivi, suivre).await
            }
            Err(probleme) => Err(probleme),
        };
        let textes = demande.judged.iter().flat_map(|comparaison| &comparaison.juges.texts);
        for passager in textes.map(|un| un.path.as_path()).chain([voulue]) {
            let _ = std::fs::remove_file(passager);
        }
        if let Err(probleme) = lancee {
            tracing::warn!("fabrique, une version n'a pas pu apprendre : {probleme}");
            sans = Some(Sans::apres(probleme.code, annulation.est_annulee()));
        }
        Jugee { sans, ..jugee }
    }

    fn commande(&self, sortie: &Path, (quoi, demande): (&str, &Path)) -> Option<Commande> {
        let (module, mut arguments): (&str, Vec<OsString>) = match &self.source {
            Source::Dossier(EnDossier { dossier, morceaux }) => {
                let noms = morceaux.iter().map(|un| un.strip_prefix(dossier).unwrap_or(un).into());
                let mut arguments = vec![dossier.into(), sortie.into(), "-".into()];
                arguments.extend(noms);
                ("runner.to_gguf", arguments)
            }
            Source::Fichier(fichier) if quoi != "--plan" => ("runner.factory", vec![fichier.into()]),
            Source::Fichier(fichier) => ("runner.factory", vec![fichier.into(), sortie.into()]),
        };
        arguments.extend([quoi.into(), demande.into()]);
        // (Les cartes dans l'ordre de leurs ports, celui où l'application les compte : `Etude::card`.)
        let commande = self.python.commande(module, arguments)?;
        Some(commande.variable("CUDA_DEVICE_ORDER", "PCI_BUS_ID"))
    }

    async fn lancer(
        &self,
        sortie: &Path,
        demande: (&str, &Path, &Dits),
        (annulation, jusqua): (&Annulation, Option<watch::Receiver<Option<u32>>>),
        mut dire: impl FnMut(Fait),
    ) -> Result<(), Probleme> {
        let (_, _, dits) = demande;
        for _ in 0..RELANCES {
            let suivi = (annulation, jusqua.clone());
            match self.lancer_une_fois(sortie, demande, suivi, &mut dire).await {
                Err(probleme) if probleme.code == dits.memoire && !annulation.est_annulee() => {
                    tracing::warn!("fabrique, la même commande reprend où elle en était : {probleme}");
                }
                fini => return fini,
            }
        }
        self.lancer_une_fois(sortie, demande, (annulation, jusqua), dire).await
    }

    async fn lancer_une_fois(
        &self,
        sortie: &Path,
        (quoi, demande, dits): (&str, &Path, &Dits),
        (annulation, jusqua): (&Annulation, Option<watch::Receiver<Option<u32>>>),
        mut dire: impl FnMut(Fait),
    ) -> Result<(), Probleme> {
        let commande = self.commande(sortie, (quoi, demande));
        let commande = commande.ok_or_else(|| Probleme::new(Code::ConversionSansMoteur))?;
        let (mut refus, mut manque) = (None, None);
        let lire = |ligne: &str| {
            if a_noter(ligne) {
                tracing::info!("fabrique : {ligne}");
            }
            for fait in lire(ligne) {
                if let Fait::Refuse(sien) = fait {
                    refus = Some(sien);
                } else if let Fait::Manque(quoi) = fait {
                    manque = Some(quoi);
                }
                dire(fait);
            }
        };
        let demandes = stream::iter(jusqua).flat_map(demandes_d_arret);
        let Fin::Ratee(mots) = suivre_en_demandant(commande.avec_entree(), annulation, demandes, lire).await? else {
            return Ok(());
        };
        let code = match (refus, manque) {
            // (Un autre moteur, ou un autre Axolithe, saura peut-être : c'est à qui appelle de s'en souvenir.)
            (Some(Refus::Inconnu), _) => Code::LabOutilMoteur,
            (Some(Refus::SansCuda), _) => Code::LabOutilSansCuda,
            (None, Some(Manque::Memoire)) => dits.memoire,
            (None, Some(Manque::Disque)) => dits.disque,
            // Tombée net, elle n'a rien pu dire : ses derniers mots.
            (None, None) if memoire_pleine(&mots) => dits.memoire,
            (None, None) => dits.autre,
        };
        Err(Probleme::new(code).avec("fichier", self.nom()).cause(mots))
    }
}

/// À chaque fois que l'utilisateur dit à quel pas la version cessera d'apprendre, ce que la fabrique en lit (`runner.factory.orders`).
fn demandes_d_arret(jusqua: watch::Receiver<Option<u32>>) -> impl Stream<Item = String> {
    Box::pin(stream::unfold(jusqua, async |mut jusqua| {
        jusqua.changed().await.ok()?;
        let pas = *jusqua.borrow_and_update();
        Some((json!({ "learn_until": pas }).to_string(), jusqua))
    }))
}

/// Une marque comme l'outil du moteur la prend, « int:8 », dite à la fabrique : la clé, la sorte, la valeur.
fn marque((cle, dite): &(&'static str, String)) -> (String, &'static str, Value) {
    let (sorte, valeur) = dite.split_once(':').unwrap_or(("str", dite));
    match (sorte, valeur.parse::<u64>(), valeur.parse::<bool>()) {
        ("int", Ok(nombre), _) => ((*cle).into(), "int", nombre.into()),
        ("bool", _, Ok(vrai)) => ((*cle).into(), "bool", vrai.into()),
        _ => ((*cle).into(), "str", valeur.into()),
    }
}

impl Ecrivain for Fabrique {
    fn ecrire<'a>(
        &'a self,
        demande: &'a AEcrire<'a>,
        annulation: &'a Annulation,
        dire: Dire<'a>,
    ) -> BoxFuture<'a, Result<(), Probleme>> {
        async move {
            let numero = demande.ensemble.numero.into();
            let mut marks = vec![("general.file_type".to_string(), "int", numero)];
            marks.extend(demande.marques.iter().map(marque));
            let plan = Plan {
                types: demande.types.iter().cloned().collect(),
                marks,
                notes: demande
                    .importance
                    .filter(|_| demande.entendu.is_none())
                    .map(Path::to_path_buf),
                heard: demande.entendu.map(Path::to_path_buf),
                cleaned: demande.entendu.map(|_| recette().nettoyage),
                spared: GARDE,
            };
            let ici = demande.liste.with_extension("json");
            poser(&plan, &ici)?;
            let suivre = |fait: Fait| {
                if let Fait::Ecrit(nom, genre) = fait {
                    dire(&nom, &genre);
                }
            };
            let plan_dit = ("--plan", ici.as_path(), &ECRITURE);
            let ecrite = self.lancer(demande.sortie, plan_dit, (annulation, None), suivre).await;
            // (Une reprise récrit son plan.)
            let _ = std::fs::remove_file(&ici);
            ecrite
        }
        .boxed()
    }
}

/// Ces mots, les derniers d'un programme, disent que la mémoire a manqué.
pub fn memoire_pleine(mots: &str) -> bool {
    let bas = mots.to_ascii_lowercase();
    let dits = [
        "out of memory",
        "not enough memory",
        "failed to allocate",
        "unable to allocate",
        "bad_alloc",
    ];
    dits.iter().any(|dit| bas.contains(dit))
}

/// Ce que la commande lira.
fn poser(demande: &impl Serialize, ici: &Path) -> Result<(), Probleme> {
    if let Some(dossier) = ici.parent() {
        std::fs::create_dir_all(dossier).map_err(Probleme::interne)?;
    }
    let dite = serde_json::to_vec(demande).map_err(Probleme::interne)?;
    axolithe_core::fichiers::ecrire_entier(ici, &dite).map_err(Probleme::interne)
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn ce_que_la_fabrique_dit_se_lit_dans_l_ordre() {
        let dite = r#"{"written": [["a.weight", "q4_k"], ["b.weight", "bf16"]], "read": [[3, 97]], "judged": [["c.weight", 0.0, []]],
            "probed": [["c.weight", "q2_k", 0.002]]}"#;
        let ecrit = |nom: &str, genre: &str| Fait::Ecrit(nom.into(), genre.into());
        let attendus = [
            ecrit("a.weight", "q4_k"),
            ecrit("b.weight", "bf16"),
            Fait::Lu(3, 97),
            Fait::Juge("c.weight".into(), None),
            Fait::Sonde(Essai {
                tenseur: "c.weight".into(),
                genre: "q2_k".into(),
                ecart: 0.002,
            }),
        ];
        assert_eq!(lire(dite), attendus);
        // Écrite, elle apprend, puis elle répond.
        let appris = lire(
            r#"{"compared": [[4, 138]], "learnt": [
                {"step": 1, "most": 80, "pace": 2.0, "gains": [[0, 0.0]], "coming": [], "ends": 60},
                {"step": 20, "most": 80, "pace": 1.5, "gains": [[0, 0.0], [20, 0.05]], "coming": [[60, 0.07]], "ends": 60}]}"#,
        );
        let ou = Apprentissage {
            step: 20,
            most: 80,
            pace: 1.5,
            gains: vec![(0, 0.0), (20, 0.05)],
            coming: vec![(60, 0.07)],
            ends: 60,
            until: None,
        };
        assert_eq!(appris, [Fait::Apprend(ou), Fait::Compare(4)]);
        for (pourquoi, sans) in [
            ("memory", Sans::Memoire),
            ("engine", Sans::Moteur),
            ("else", Sans::Rate),
        ] {
            let dite = json!({ "unlearnt": [[pourquoi, "ses mots"]] }).to_string();
            assert_eq!(lire(&dite), [Fait::Sans(sans)]);
        }
        let faite = lire(
            r#"{"took": {"learnt": 0.07, "compared": {"fr": {"tokens": 9, "same": 8, "sure": 5, "lost": 1, "gap": 0.1}}}}"#,
        );
        assert!(
            matches!(&faite[..], [Fait::Compte(Jugee { mesure, appris: Some(appris), .. })] if mesure["fr"].perdus == 1 && *appris == 0.07)
        );
        // Ce que le convertisseur écrit à côté, et le bilan de la fin.
        for autre in [
            "INFO:gguf:blk.0",
            r#"{"vision": false}"#,
            r#"{"took": {"all": 3.2}}"#,
            r#"{"made": ["D:/m.gguf"]}"#,
            "",
            "[1",
        ] {
            assert_eq!(lire(autre), [], "{autre}");
        }
        assert!(a_noter(r#"{"unnamed": [["a.weight", "q8_0"]]}"#) && !a_noter(r#"{"read": [[1, 2]]}"#));
        // Pourquoi elle s'arrête, et ce qu'elle avait fini.
        for (dit, attendu) in [
            (r#"{"unknown": ["sans CUDA"]}"#, Fait::Refuse(Refus::SansCuda)),
            (
                r#"{"unknown": ["ggml_tensor : 376 octets"]}"#,
                Fait::Refuse(Refus::Inconnu),
            ),
            (r#"{"short": ["disk"]}"#, Fait::Manque(Manque::Disque)),
            (r#"{"short": ["memory"]}"#, Fait::Manque(Manque::Memoire)),
        ] {
            assert_eq!(lire(dit), [attendu], "{dit}");
        }
        assert!(memoire_pleine("RuntimeError: CUDA error: out of memory") && !memoire_pleine("GGML_ASSERT"));
    }

    #[tokio::test]
    async fn le_pas_ou_elle_cesse_d_apprendre_se_dit_a_chaque_fois_qu_il_change() {
        let (dire, jusqua) = watch::channel(None);
        let mut demandes = demandes_d_arret(jusqua);
        for (pas, dite) in [(Some(40), r#"{"learn_until":40}"#), (None, r#"{"learn_until":null}"#)] {
            dire.send_replace(pas);
            assert_eq!(demandes.next().await.as_deref(), Some(dite));
        }
        drop(dire);
        assert_eq!(demandes.next().await, None);
    }

    #[test]
    fn une_marque_se_dit_aux_deux_ecrivains() {
        let dites = [
            ("n", "int:8"),
            ("s", "str:le 3:4"),
            ("b", "bool:true"),
            ("t", "sans sorte"),
        ];
        let lues = dites.map(|(cle, dite)| marque(&(cle, dite.to_string())));
        let attendues: [(&str, &str, Value); 4] = [
            ("n", "int", 8.into()),
            ("s", "str", "le 3:4".into()),
            ("b", "bool", true.into()),
            ("t", "str", "sans sorte".into()),
        ];
        assert_eq!(
            lues,
            attendues.map(|(cle, sorte, valeur)| (cle.to_string(), sorte, valeur))
        );
    }

    #[test]
    fn un_plan_ne_dit_que_ce_qu_il_sait() {
        let plan = Plan {
            types: [("a.weight".to_string(), "q4_K".to_string())].into(),
            marks: vec![("general.file_type".into(), "int", 15.into())],
            heard: Some("D:/lab/etude.heard".into()),
            ..Plan::default()
        };
        let dite = serde_json::to_value(&plan).unwrap();
        let attendue = serde_json::json!({
            "types": { "a.weight": "q4_K" },
            "marks": [["general.file_type", "int", 15]],
            "heard": "D:/lab/etude.heard",
            "spared": 0,
        });
        assert_eq!(dite, attendue);
    }
}
