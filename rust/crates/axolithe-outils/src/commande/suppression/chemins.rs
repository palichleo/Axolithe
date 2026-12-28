//! Un nom que `git checkout` prendrait pour des fichiers plutôt que pour une branche : il est là où git tourne.

use std::fs;
use std::path::{Path, PathBuf};

use crate::commande::lecture::{depot, dossiers};
use crate::workspace::serveur;

/// Où mène `vers` depuis `dossier` ; rien quand on ne le sait pas, ou sur un serveur du réseau, pas joint avant l'accord.
pub(super) fn mene(dossier: Option<&Path>, vers: &str) -> Option<PathBuf> {
    let dossier = dossier?;
    dossiers::joindre(dossier, vers).filter(|chemin| !ailleurs(chemin, dossier))
}

/// `git checkout nom`, lancé dans `dossier`, peut-il remplacer des fichiers ? `.` et un motif (aucune branche n'en porte), ou
/// ce qui est là sans être une révision, que git préfère au fichier du même nom. `dossier` inconnu : rien ne se lit.
pub(super) fn en_designe(dossier: Option<&Path>, nom: &str) -> bool {
    nom == "."
        || nom.contains(['*', '?', '[', ':'])
        || mene(dossier, nom).is_some_and(|chemin| chemin.symlink_metadata().is_ok())
            && !dossier.is_some_and(|dossier| est_une_revision(dossier, nom))
}

/// Une branche, une étiquette ou une branche distante du dépôt de `dossier` s'appelle-t-elle `nom` ?
fn est_une_revision(dossier: &Path, nom: &str) -> bool {
    // Aucun nom de révision ne finit par `/` : c'est un chemin, que Windows lirait ici comme la référence sans lui.
    if nom.ends_with(['/', '\\']) {
        return false;
    }
    let Some(racine) = dossier.ancestors().find(|racine| racine.join(".git").exists()) else {
        return false;
    };
    let git = racine.join(".git");
    let git = depot::nomme_par(&git, racine).unwrap_or(git);
    if ailleurs(&git, racine) {
        return false;
    }
    let commun = depot::commun(&git);
    if ailleurs(&commun, racine) {
        return false;
    }
    let empaquetees = fs::read_to_string(commun.join("packed-refs")).unwrap_or_default();
    ["heads", "tags", "remotes"].iter().any(|genre| {
        let reference = format!("refs/{genre}/{nom}");
        let mut lignes = empaquetees.lines().filter_map(|ligne| ligne.split_once(' '));
        commun.join(&reference).is_file() || lignes.any(|(_, nommee)| nommee == reference)
    })
}

/// Sur un autre serveur que `depuis` : le lire serait déjà le joindre.
fn ailleurs(chemin: &Path, depuis: &Path) -> bool {
    serveur(chemin).is_some() && serveur(chemin) != serveur(depuis)
}
