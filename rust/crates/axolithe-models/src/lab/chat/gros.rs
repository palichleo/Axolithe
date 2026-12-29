//! Les gros fichiers qu'une étude écrit, où que ce soit : leurs chemins se notent d'abord, à côté de ce qu'on sait du modèle. Ils ne
//! bougent pas, et s'effacent toujours : au pire au lancement suivant, ou quand revient le disque débranché où ils sont restés.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::disques::{joignable, ranger};

/// Ceux dont le disque n'est plus là.
const ABSENTS: &str = "absents.json";

pub fn noter(note: &Path, siens: &[PathBuf]) -> io::Result<()> {
    axolithe_core::fichiers::ecrire_entier(note, &serde_json::to_vec(siens)?)
}

/// Les chemins notés là.
pub fn notes(note: &Path) -> Vec<PathBuf> {
    serde_json::from_slice(&fs::read(note).unwrap_or_default()).unwrap_or_default()
}

/// Efface ceux-là, dans l'ordre ; faux dès que l'un d'eux résiste.
fn effacer_ceux(siens: &[PathBuf]) -> bool {
    for chemin in siens {
        let _ = fs::remove_file(chemin);
        if chemin.exists() {
            return false;
        }
    }
    siens.iter().filter_map(|chemin| chemin.parent()).for_each(ranger);
    true
}

/// Efface les fichiers de cette note, puis elle. Faux si l'un d'eux résiste : elle reste, et dira encore où ils sont. Ceux d'un disque
/// débranché attendent son retour dans `lab`.
pub fn effacer(note: &Path, lab: &Path) -> bool {
    let (la, loin): (Vec<PathBuf>, Vec<PathBuf>) = notes(note).into_iter().partition(|chemin| joignable(chemin));
    if !effacer_ceux(&la) {
        return false;
    }
    if !loin.is_empty() {
        let mut absents = notes(&lab.join(ABSENTS));
        absents.extend(loin);
        absents.sort();
        absents.dedup();
        if let Err(erreur) = noter(&lab.join(ABSENTS), &absents) {
            tracing::warn!("lab, fichiers d'un disque débranché pas notés : {erreur}");
            return false;
        }
    }
    let _ = fs::remove_file(note);
    true
}

/// Au lancement : ceux dont le disque est revenu s'effacent.
pub fn effacer_les_absents(lab: &Path) {
    let note = lab.join(ABSENTS);
    let absents = notes(&note);
    if absents.is_empty() {
        return;
    }
    let restent = |chemin: &PathBuf| !joignable(chemin) || !effacer_ceux(std::slice::from_ref(chemin));
    let restent: Vec<PathBuf> = absents.into_iter().filter(restent).collect();
    let fait = if restent.is_empty() {
        fs::remove_file(&note)
    } else {
        noter(&note, &restent)
    };
    if let Err(erreur) = fait {
        tracing::warn!("lab, {} : {erreur}", note.display());
    }
}
