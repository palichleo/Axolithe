//! Ce qui devine les mots suivants : la tête MTP du modèle, ou un devineur à part (fichier DFLASH, tête MTP) posé à côté de
//! lui ou dans leur dossier. Ce que son moteur sait en faire, les arguments qu'il reçoit, et la place que cela prend. Quand
//! s'en servir : `devine.rs`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axolithe_core::Code;
use axolithe_models::gguf::nature::fiche;
use axolithe_models::gguf::{Disposition, dflash, mtp};
use axolithe_models::reglages::Dflash;
use serde_json::json;

use super::sonde::Aide;
use super::{Moteur, places};

/// Les dossiers des devineurs, relus à chaque ouverture : celui des modèles se change dans les Paramètres.
pub type DossiersDevineurs = Arc<dyn Fn() -> Vec<PathBuf> + Send + Sync>;

impl Moteur {
    /// Le modèle de chat, qui cherche aussi ses devineurs dans ces dossiers.
    pub fn avec_les_devineurs(self: Arc<Self>, dossiers: DossiersDevineurs) -> Arc<Self> {
        let _ = self.devineurs.set(dossiers);
        self
    }

    pub(super) fn dossiers_des_devineurs(&self) -> Vec<PathBuf> {
        self.devineurs.get().map_or_else(Vec::new, |dossiers| dossiers())
    }
}

/// Les mots devinés d'un coup : plus, et les essais ratés coûtent plus que les bons ne rapportent (mesuré le 21/12).
const MOTS_DEVINES: &str = "2";
/// Avec un fichier DFLASH, et comment ils sont tirés : le plus rapide mesuré le 24/12 (conversation, code, long document).
const MOTS_DFLASH: &str = "7";
const TIRAGE_DFLASH: &str = "probabilistic";

pub(super) struct Devineur {
    /// Ce que llama-server reçoit pour s'en servir.
    pub args: Vec<String>,
    /// Ce qu'il prend en plus du modèle, en octets, puis pour chaque place de plus.
    prise: f64,
    par_place: f64,
    /// Un devineur à part : sa clé dans les constats, avec ce moteur, quels que soient les réglages.
    pub fichier: Option<String>,
}

impl Devineur {
    /// Ce qu'il prend en plus du modèle, avec tant de places.
    pub fn prise(&self, places: u16) -> f64 {
        self.prise + self.par_place * f64::from(places - 1)
    }

    /// Ce moteur sait-il s'en servir, tel qu'il lui serait demandé ?
    pub fn su_de(&self, aide: &Aide) -> bool {
        self.args.chunks(2).all(|demande| {
            let option = demande[0].as_str();
            if ["--spec-type", "--spec-draft-sampling"].contains(&option) {
                demande[1].split(',').all(|valeur| aide.connait_valeur(option, valeur))
            } else {
                aide.connait(option)
            }
        })
    }
}

/// La clé d'un devineur à part dans les constats, avec ce moteur (« dflash » aussi pour une tête MTP : le mot des clés déjà
/// écrites).
pub(super) fn cle_dflash(fichier: &str, octets: u64, moteur: &str) -> String {
    json!(["dflash", fichier, octets, moteur]).to_string()
}

/// Le devineur à part de ce modèle (`choisi`, sinon celui qui est trouvé), entier, prêt à deviner ses mots à ce contexte.
pub(super) fn a_part(
    modele: &Path,
    choisi: &Dflash,
    devineurs: &[PathBuf],
    moteur: &str,
    contexte: u32,
) -> Option<Devineur> {
    let fichier = dflash::sien(modele, choisi, devineurs)?;
    let (genre, mots, tirage): (_, _, &[&str]) = if fiche(&fichier).tete {
        ("draft-mtp", MOTS_DEVINES, &[])
    } else {
        ("draft-dflash2", MOTS_DFLASH, &["--spec-draft-sampling", TIRAGE_DFLASH])
    };
    let prise = |places| dflash::octets(&fichier, places::total(contexte, places), places);
    let (prise, a_deux) = (prise(1)?, prise(2)?);
    let octets = std::fs::metadata(&fichier).ok()?.len();
    let fichier = fichier.to_string_lossy().into_owned();
    let args = [
        "--spec-type",
        genre,
        "--spec-draft-model",
        &fichier,
        "--spec-draft-n-max",
        mots,
    ];
    Some(Devineur {
        fichier: Some(cle_dflash(&fichier, octets, moteur)),
        args: args.iter().chain(tirage).map(|arg| (*arg).to_string()).collect(),
        prise,
        par_place: a_deux - prise,
    })
}

/// La tête MTP du modèle, si son moteur sait s'en servir ; sinon, pourquoi il est lancé sans.
pub(super) fn tete_mtp(
    disposition: Option<&Disposition>,
    aide: Option<&Aide>,
    contexte: u32,
) -> (Option<Devineur>, Option<Code>) {
    let Some(disposition) = disposition.filter(|disposition| mtp::present(disposition)) else {
        return (None, Some(Code::MoteurMtpAbsent));
    };
    let connait = |genre| aide.is_some_and(|aide| aide.connait_valeur("--spec-type", genre));
    if !connait("draft-mtp") {
        return (None, Some(Code::MoteurMtpInconnu));
    }
    // Avec elle, les suites déjà écrites sont reprises : mesuré le 21/12, trois fois plus vite quand il recopie.
    let genre = if connait("ngram-mod") {
        "ngram-mod,draft-mtp"
    } else {
        "draft-mtp"
    };
    let prise = |places| mtp::octets(disposition, places::total(contexte, places));
    let devineur = Devineur {
        args: ["--spec-type", genre, "--spec-draft-n-max", MOTS_DEVINES]
            .map(String::from)
            .to_vec(),
        prise: prise(1),
        par_place: prise(2) - prise(1),
        fichier: None,
    };
    (Some(devineur), None)
}
