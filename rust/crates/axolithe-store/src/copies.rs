//! Les copies de la base (`axolithe.sqlite`), et elles seules : les images, les vidéos et les sons restent des fichiers, jamais
//! copiés. Un dossier (`sauvegardes/`, ou celui que l'utilisateur choisit), et un seul endroit, ici, qui décide lesquelles restent.
//!
//! - `garde` : lesquelles restent. Trois au plus : la dernière, une de la semaine, une du mois.
//! - `soin` : une copie par jour où l'on s'est servi d'Axolithe, faite au calme ; celles d'avant une mise à jour ou un changement
//!   de format entrent dans la même règle.
//! - `effacer` : ce qui s'efface pour de bon s'efface aussi dans chaque copie, par le même code (`gestes`), tout de suite.
//! - `retour` : revenir à une copie ; ce qui a été écrit depuis devient une copie d'abord.
//! - `ailleurs` : un autre dossier, sur un autre disque. Débranché, les copies se font ici.
//! - `fichier` : un fichier de copie, compressé (gzip), relu en entier après coup : ce qu'on ne sait pas rouvrir ne compte pas.
//! - `registre` (`sauvegardes/copies.json`) : ce qui reste à effacer dans chaque copie, celles d'un disque absent comprises. Des
//!   identifiants, jamais un mot de l'utilisateur.

mod ailleurs;
mod effacer;
mod fichier;
mod garde;
mod gestes;
mod lieu;
mod registre;
mod retour;
mod soin;
mod vue;

pub use ailleurs::{a_dire, choisir, retirer_celles_d_ailleurs};
pub(crate) use effacer::confier;
pub use effacer::{rattraper, reveil, reveiller};
pub use fichier::Rate;
pub use gestes::Geste;
pub(crate) use lieu::avant_le_format;
pub use lieu::{AVANT, STATUT, a_l_essai, avant, sauvegardes};
pub use registre::gardees_a_cote;
pub use retour::{annuler, finir_au_lancement, preparer};
pub use soin::{Moyens, entretenir};
pub use vue::{Vue, voir};

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Un seul soin des copies à la fois : la copie du jour, un effacement, un retour.
fn seul() -> MutexGuard<'static, ()> {
    static SOIN: Mutex<()> = Mutex::new(());
    SOIN.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
pub(crate) mod essais;
