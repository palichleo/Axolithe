//! Ce qu'une conversion écrit avant d'avoir fini, et ce qui en reste quand elle s'arrête : effacé, ou gardé pour reprendre.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use super::{PAS, Piece};
use crate::lab::chat::disques::ranger;

pub(super) fn avec_suffixe(chemin: &Path, suffixe: &str) -> PathBuf {
    let mut nom: OsString = chemin.as_os_str().to_os_string();
    nom.push(suffixe);
    PathBuf::from(nom)
}

/// Ce qu'une conversion coupée a pu laisser à côté de cette version.
pub(super) fn en_cours(vers: &Path) -> [PathBuf; 3] {
    let ici = avec_suffixe(vers, EN_COURS);
    [avec_suffixe(&ici, ".part"), avec_suffixe(&ici, PASSAGE), ici]
}

/// Ce nom est celui d'un fichier qu'une conversion n'a pas fini d'écrire, ou qu'elle note à côté.
pub fn passager(nom: &str) -> bool {
    nom.contains(EN_COURS)
}

/// Ce que la fabrique note à côté de ce qu'elle écrit, le temps de l'écrire (`runner/factory/output.py`, `runner/to_gguf.py`).
pub fn notes_de(part: &Path) -> [PathBuf; 2] {
    [avec_suffixe(part, ".journal"), avec_suffixe(part, ".head")]
}

/// Ce que les cartes ont écrit de cette version avant d'être coupées, et qu'elles sauront reprendre ; zéro sinon.
pub fn commencee(vers: &Path) -> u64 {
    let [part, ..] = en_cours(vers);
    let [journal, _] = notes_de(&part);
    if !journal.is_file() {
        return 0;
    }
    fs::metadata(&part).map_or(0, |infos| infos.len())
}

/// Les fichiers que les cartes ont commencés dans ce dossier, et qu'elles sauront reprendre.
pub fn en_ecriture(dossier: &Path) -> impl Iterator<Item = PathBuf> {
    let entrees = fs::read_dir(dossier).into_iter().flatten().flatten();
    let parts = entrees.map(|entree| entree.path()).filter(|chemin| {
        let nom = chemin.file_name().unwrap_or_default().to_string_lossy();
        nom.ends_with(&format!("{EN_COURS}.part"))
    });
    parts.filter(|part| notes_de(part)[0].is_file())
}

/// Un autre écrira ce fichier : rien n'y est plus à reprendre.
pub fn oublier(part: &Path) {
    for note in notes_de(part) {
        effacer(&note);
    }
}

/// Ce qui est noté là : des versions commencées.
pub(super) fn notees(fichier: &Path) -> Vec<PathBuf> {
    let texte = fs::read(fichier).unwrap_or_default();
    serde_json::from_slice(&texte).unwrap_or_default()
}

/// Note ces versions-là ; aucune : plus de note.
pub(super) fn noter(fichier: &Path, versions: &[PathBuf]) -> std::io::Result<()> {
    if versions.is_empty() {
        effacer(fichier);
        return Ok(());
    }
    axolithe_core::fichiers::ecrire_entier(fichier, &serde_json::to_vec(versions)?)
}

/// Ce qui est noté d'une conversion avant de commencer, pour l'effacer au lancement suivant : ses versions, et ce qui passe sur un
/// autre disque.
pub(super) fn a_noter(pieces: &[Piece]) -> Vec<PathBuf> {
    let ailleurs = pieces.iter().filter_map(|piece| {
        let passage = piece.passage.as_ref().filter(|passage| passage.ailleurs.is_some())?;
        Some(passage.chemin(&piece.vers))
    });
    pieces.iter().map(|piece| piece.vers.clone()).chain(ailleurs).collect()
}

/// Les fichiers à effacer d'après ce qui est noté. Une version, elle, ne s'efface jamais.
pub(super) fn restes(note: &Path) -> Vec<PathBuf> {
    if note.to_string_lossy().ends_with(&format!("{EN_COURS}{PASSAGE}")) {
        return vec![note.to_path_buf()];
    }
    let siens = en_cours(note);
    notes_de(&siens[0]).into_iter().chain(siens).collect()
}

/// Efface ce fichier ; faux s'il résiste.
pub(super) fn effacer(chemin: &Path) -> bool {
    match fs::remove_file(chemin) {
        Err(erreur) if erreur.kind() != std::io::ErrorKind::NotFound => {
            tracing::warn!("conversion, {} : {erreur}", chemin.display());
            false
        }
        Ok(()) | Err(_) => true,
    }
}

/// Efface ce qui est resté d'une version notée ; faux si quelque chose résiste. Tout est essayé.
pub(super) fn effacer_de(note: &Path) -> bool {
    if restes(note).iter().filter(|chemin| !effacer(chemin)).count() > 0 {
        return false;
    }
    note.parent().into_iter().for_each(ranger);
    true
}

/// Efface ce qu'une conversion a commencé ; faux s'il en reste. Sous Windows, un programme tout juste arrêté tient encore son fichier
/// un instant : on insiste (vu le 27/12, 9 Go restés sur le disque après un arrêt).
pub(super) async fn effacer_les_restes(pieces: &[Piece]) -> bool {
    let siens = |piece: &Piece| {
        let siens = piece.en_cours();
        notes_de(&siens[0]).into_iter().chain(siens)
    };
    let mut restes: Vec<PathBuf> = pieces.iter().flat_map(siens).collect();
    for _ in 0..PATIENCE {
        restes.retain(|chemin| chemin.exists() && fs::remove_file(chemin).is_err());
        if restes.is_empty() {
            return true;
        }
        tokio::time::sleep(PAS).await;
    }
    restes.iter().filter(|chemin| !effacer(chemin)).count() == 0
}

/// Les essais d'effacer un fichier encore tenu : dix secondes.
pub(super) const PATIENCE: usize = 20;

/// Ce que porte un fichier pas encore entier, et ce qui ne fait que passer.
pub(super) const EN_COURS: &str = ".conversion";

pub(super) const PASSAGE: &str = ".passage";
