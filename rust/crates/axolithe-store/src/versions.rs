//! Ce que les versions d'une conversation ont en commun, celles de ses maquettes (`apercus`) et celles de ses feuilles de calcul
//! (`feuilles`) : un dossier à côté de ses pièces jointes, un numéro qui ne ressert jamais, une fiche par version. Elles partent
//! avec ce dossier.

use std::fs::{self, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use axolithe_core::Probleme;
use serde_json::Value;

use crate::conversations::{self, verifier_id};

/// Le dernier numéro donné, quand une version en est partie : il ne resservira pas, la fenêtre garde ce qu'elle a vu par son numéro.
const DERNIER: &str = "dernier";

/// Une version de plus à la fois : deux agents peuvent travailler dans la même conversation.
pub(crate) static GARDE: Mutex<()> = Mutex::new(());

/// Le dossier `nom` de `conversation`, dont l'identifiant est vérifié : aucun chemin ne sort de l'historique.
pub(crate) fn dossier(historique: &Path, conversation: &str, nom: &str) -> Result<PathBuf, Probleme> {
    let id = verifier_id(Some(&Value::String(conversation.to_string())))?;
    Ok(conversations::dossier(historique, &id).join(nom))
}

/// Un fichier ordinaire, jamais un lien, lu en entier s'il tient dans `max`.
pub(crate) fn lire_ordinaire(chemin: &Path, max: usize) -> io::Result<Vec<u8>> {
    let info = fs::symlink_metadata(chemin)?;
    if !info.is_file() {
        return Err(io::Error::other("pas un fichier ordinaire"));
    }
    let mut octets = Vec::new();
    fs::File::open(chemin)?.take(max as u64 + 1).read_to_end(&mut octets)?;
    if octets.len() > max {
        return Err(io::Error::from(io::ErrorKind::FileTooLarge));
    }
    Ok(octets)
}

/// Un fichier neuf ; déjà là, il n'est pas touché (`AlreadyExists`).
pub(crate) fn creer(chemin: &Path, octets: &[u8]) -> io::Result<()> {
    let mut fichier = OpenOptions::new().write(true).create_new(true).open(chemin)?;
    fichier.write_all(octets)
}

/// Les fiches (`N.json`) d'un dossier de versions, de `max` octets au plus chacune ; aucune quand il n'existe pas.
pub(crate) fn fiches(dossier: &Path, max: usize) -> Result<Vec<Value>, Probleme> {
    let entrees = match fs::read_dir(dossier) {
        Ok(entrees) => entrees,
        Err(erreur) if erreur.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(erreur) => return Err(Probleme::interne(erreur)),
    };
    Ok(entrees
        .flatten()
        .filter(|entree| entree.path().extension().is_some_and(|extension| extension == "json"))
        .filter_map(|entree| lire_ordinaire(&entree.path(), max).ok())
        .filter_map(|octets| axolithe_core::json::lire(&octets).ok())
        .collect())
}

/// Le numéro d'une version neuve ; `derniere` : le plus grand de celles qui sont là.
pub(crate) fn numero_suivant(dossier: &Path, derniere: u32) -> u32 {
    let retiree = fs::read_to_string(dossier.join(DERNIER)).ok();
    let retiree = retiree.and_then(|numero| numero.parse().ok()).unwrap_or(0);
    derniere.max(retiree) + 1
}

/// Une version de ce numéro s'en va : il ne resservira pas.
pub(crate) fn retenir_le_dernier(dossier: &Path, numero: u32) -> Result<(), Probleme> {
    fs::write(dossier.join(DERNIER), numero.to_string()).map_err(Probleme::interne)
}
