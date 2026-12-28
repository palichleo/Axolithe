//! Ce qui est à la conversation hors de son dossier : les sorties qu'Axolithe garde pour elle, et ce qu'elle a écrit
//! dans les travaux. Le relire ne se demande pas ; y écrire se juge comme ailleurs.

use std::fmt::Debug;
use std::path::{Path, PathBuf};

use super::{est_dans, plus_proche_reel};

/// Un endroit, ou des endroits, qu'Axolithe remplit pour une conversation.
pub trait Sien: Debug + Send + Sync {
    /// `reel`, un chemin dont les liens sont suivis, en est-il ?
    fn tient(&self, reel: &Path) -> bool;
}

/// Un dossier entier.
impl Sien for PathBuf {
    fn tient(&self, reel: &Path) -> bool {
        est_dans(reel, &plus_proche_reel(self))
    }
}
