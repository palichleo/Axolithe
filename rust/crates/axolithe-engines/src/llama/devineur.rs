//! Ce qui devine les mots suivants : la tête MTP du modèle, ou un devineur à part (fichier DFLASH, tête MTP) posé à côté de
//! lui ou dans leur dossier. Ce que son moteur sait en faire, les arguments qu'il reçoit, et la place que cela prend. Quand
//! s'en servir : `devine.rs`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axolithe_core::Code;
use axolithe_models::gguf::mtp::Garde;
use axolithe_models::gguf::nature::fiche;
use axolithe_models::gguf::{Disposition, dflash, mtp};
use axolithe_models::reglages::Dflash;
use serde_json::json;

use super::arguments::UN_EXEMPLAIRE;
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
/// Ce que reçoit un moteur qui sait garder la mémoire d'une tête comme celle de son modèle (`arguments::HUIT_BITS`).
const TETE_EN_HUIT: [&str; 4] = ["--spec-draft-type-k", "q8_0", "--spec-draft-type-v", "q8_0"];
/// L'option de `UN_EXEMPLAIRE`, pour les calculs d'un devineur à part.
const DU_DEVINEUR: &str = "--spec-draft-override-tensor";
/// Avec un fichier DFLASH, et comment ils sont tirés : le plus rapide mesuré le 24/12 (conversation, code, long document).
const MOTS_DFLASH: &str = "7";
const TIRAGE_DFLASH: &str = "probabilistic";

pub(super) struct Devineur {
    /// Ce que llama-server reçoit pour s'en servir (`arguments`).
    args: Vec<String>,
    /// Ce qu'il prend en plus du modèle, en octets, puis pour chaque place de plus.
    prise: f64,
    par_place: f64,
    /// Un devineur à part : sa clé dans les constats, avec ce moteur, quels que soient les réglages.
    pub fichier: Option<String>,
    /// Le même, sa mémoire en 16 bits ; rien : elle y est déjà.
    en_seize: Option<Box<Devineur>>,
}

/// Comment ce moteur gardera la mémoire d'une tête MTP : en 8 bits comme celle de son modèle, quand il sait le faire. `seize` : ce modèle
/// garde la sienne en 16.
pub fn garde_d_une_tete(aide: Option<&Aide>, seize: bool) -> Garde {
    let sait = |aide: &Aide| TETE_EN_HUIT.iter().step_by(2).all(|option| aide.connait(option));
    match aide.is_some_and(sait) && !seize {
        true => Garde::Huit,
        false => Garde::Seize,
    }
}

impl Devineur {
    /// Son moteur n'ouvre pas ce modèle avec un contexte en 8 bits : le sien n'y est pas non plus.
    pub fn en_seize(mut self) -> Self {
        self.en_seize.take().map_or(self, |seize| *seize)
    }

    /// Ce qu'il prend en plus du modèle, avec tant de places.
    pub fn prise(&self, places: u16) -> f64 {
        self.prise + self.par_place * f64::from(places - 1)
    }

    /// Ce que llama-server reçoit pour s'en servir, sur tant de cartes. À plusieurs, son modèle et lui calculent en un seul exemplaire, dans les
    /// mêmes tampons. `ajuste` : llama.cpp place lui-même le modèle, et n'y toucherait plus s'il recevait un déplacement ; ses calculs restent
    /// enchaînés (`profils::tete_dense` compte alors les tampons de ce qui devine).
    pub fn arguments(&self, cartes: usize, ajuste: bool) -> Vec<String> {
        let un_exemplaire = |option: &str| [option, UN_EXEMPLAIRE[1]].map(String::from);
        let du_modele = (cartes > 1 && !ajuste).then(|| un_exemplaire(UN_EXEMPLAIRE[0]));
        let le_sien = (cartes > 1 && self.fichier.is_some()).then(|| un_exemplaire(DU_DEVINEUR));
        let args = self.args.iter().cloned();
        args.chain(du_modele.into_iter().chain(le_sien).flatten()).collect()
    }

    /// Ce moteur sait-il s'en servir, tel qu'il lui serait demandé ?
    pub fn su_de(&self, aide: &Aide) -> bool {
        self.arguments(2, false).chunks(2).all(|demande| {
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
        en_seize: None,
    })
}

/// La tête MTP du modèle, si son moteur sait s'en servir ; sinon, pourquoi il est lancé sans. `seize` : il garde son contexte en 16 bits.
pub(super) fn tete_mtp(
    disposition: Option<&Disposition>,
    aide: Option<&Aide>,
    contexte: u32,
    seize: bool,
) -> (Option<Devineur>, Option<Code>) {
    let Some(disposition) = disposition.filter(|disposition| mtp::present(disposition)) else {
        return (None, Some(Code::MoteurMtpAbsent));
    };
    let connait = |genre| aide.is_some_and(|aide| aide.connait_valeur("--spec-type", genre));
    if !connait("draft-mtp") || !aide.is_some_and(|aide| aide.connait(UN_EXEMPLAIRE[0])) {
        return (None, Some(Code::MoteurMtpInconnu));
    }
    // Avec elle, les suites déjà écrites sont reprises : mesuré le 21/12, trois fois plus vite quand il recopie.
    let genre = if connait("ngram-mod") {
        "ngram-mod,draft-mtp"
    } else {
        "draft-mtp"
    };
    let faire = |garde: Garde| {
        let prise = |places| mtp::octets(disposition, places::total(contexte, places), garde);
        let huit = TETE_EN_HUIT.iter().filter(|_| garde == Garde::Huit);
        let args = ["--spec-type", genre, "--spec-draft-n-max", MOTS_DEVINES];
        Devineur {
            args: args.iter().chain(huit).map(|arg| (*arg).to_string()).collect(),
            prise: prise(1),
            par_place: prise(2) - prise(1),
            fichier: None,
            en_seize: None,
        }
    };
    let garde = garde_d_une_tete(aide, seize);
    let devineur = Devineur {
        en_seize: (garde != Garde::Seize).then(|| Box::new(faire(Garde::Seize))),
        ..faire(garde)
    };
    (Some(devineur), None)
}
