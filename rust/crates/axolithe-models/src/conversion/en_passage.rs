//! Un petit fichier qui s'écrit à côté du sien, le temps d'être entier : la même règle que pour une conversion (`restes`), pour
//! qui n'en fait qu'un à la fois. Noté avant d'exister, il s'efface au lancement suivant s'il en reste.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::restes;

/// Où écrire `vers` d'ici là.
pub(crate) fn chemin(vers: &Path) -> PathBuf {
    let [.., ici] = restes::en_cours(vers);
    ici
}

/// `vers` se commence.
pub(crate) fn noter(note: &Path, vers: &Path) -> io::Result<()> {
    if let Some(dossier) = note.parent() {
        fs::create_dir_all(dossier)?;
    }
    let mut tous = restes::notees(note);
    if !tous.iter().any(|connu| connu == vers) {
        tous.push(vers.to_path_buf());
    }
    restes::noter(note, &tous)
}

/// Ce qui est commencé de `vers` s'en va, et sa note avec ; ce qui résiste reste noté.
pub(crate) fn effacer(note: &Path, vers: &Path) {
    effacer_ceux(note, |note| note == vers);
}

/// Tout ce qui est noté s'en va.
pub(crate) fn effacer_les_restes(note: &Path) {
    effacer_ceux(note, |_| true);
}

fn effacer_ceux(note: &Path, voulu: impl Fn(&Path) -> bool) {
    let mut tous = restes::notees(note);
    tous.retain(|vers| !voulu(vers) || !restes::effacer_de(vers));
    if let Err(erreur) = restes::noter(note, &tous) {
        tracing::warn!("fichier de passage, {} : {erreur}", note.display());
    }
}
