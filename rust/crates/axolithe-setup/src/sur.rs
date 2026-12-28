//! Ce qui garde l'installeur de tout écrire ou effacer hors de chez lui : un nom de fichier d'un paquet n'est
//! jamais un chemin où écrire (lib/update-archive.mjs `safePath`), et rien ne passe à travers un lien symbolique
//! ou une jonction (lib/update-files.mjs `plainFolder`, `plainTree`).

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

/// Un chemin relatif d'un paquet, `a/b/c`, sûr sur les trois systèmes : ni absolu, ni `..`, ni `.`, ni partie
/// vide, ni caractère de contrôle, ni `\` ou `:`, ni nom réservé de Windows, ni partie finie par un point ou une
/// espace (Windows les retire en silence : deux noms différents donneraient le même fichier).
pub fn chemin_relatif(nom: &str) -> Option<Vec<&str>> {
    if nom.is_empty() || nom.len() > 1000 || nom.starts_with('/') {
        return None;
    }
    if nom.chars().any(|c| c == '\\' || c == ':' || c.is_control()) {
        return None;
    }
    let parties: Vec<&str> = nom.split('/').collect();
    let reserve = |partie: &str| {
        let base = partie.split('.').next().unwrap_or_default().to_ascii_lowercase();
        matches!(base.as_str(), "con" | "prn" | "aux" | "nul")
            || ((base.starts_with("com") || base.starts_with("lpt"))
                && base.len() == 4
                && base.as_bytes().get(3).is_some_and(|o| (b'1'..=b'9').contains(o)))
    };
    let mauvaise = |partie: &&str| {
        partie.is_empty()
            || *partie == "."
            || *partie == ".."
            || partie.ends_with('.')
            || partie.ends_with(' ')
            || reserve(partie)
    };
    if parties.iter().any(mauvaise) {
        return None;
    }
    Some(parties)
}

/// `racine` suivie du chemin relatif sûr `nom`.
pub fn sous(racine: &Path, nom: &str) -> Option<PathBuf> {
    let parties = chemin_relatif(nom)?;
    let mut chemin = racine.to_path_buf();
    for partie in parties {
        chemin.push(partie);
    }
    Some(chemin)
}

/// Ce qui mène ailleurs, jamais traversé : un lien symbolique, une jonction, un disque monté dans un dossier. Les autres
/// points d'analyse de Windows (un fichier que OneDrive tient) sont le fichier lui-même.
pub fn est_un_lien(info: &fs::Metadata) -> bool {
    info.file_type().is_symlink()
}

fn refus(chemin: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("{} : un lien, jamais traversé", chemin.display()),
    )
}

/// `chemin` et chacun de ses dossiers à partir de `depuis` (exclu) ne sont pas des liens. Ce qui n'existe pas
/// encore est sûr.
pub fn sans_lien_depuis(depuis: &Path, chemin: &Path) -> io::Result<()> {
    let reste = chemin.strip_prefix(depuis).map_err(|_| refus(chemin))?;
    let mut ici = depuis.to_path_buf();
    for partie in reste.components() {
        match partie {
            Component::Normal(nom) => ici.push(nom),
            Component::CurDir => continue,
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return Err(refus(chemin)),
        }
        match fs::symlink_metadata(&ici) {
            Ok(info) if est_un_lien(&info) => return Err(refus(&ici)),
            Ok(_) => {}
            Err(erreur) if erreur.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(erreur) => return Err(erreur),
        }
    }
    Ok(())
}

/// Le dossier lui-même n'est pas un lien (son contenu est vu par `effacer_dossier`).
pub fn dossier_ordinaire(chemin: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(chemin) {
        Ok(info) if est_un_lien(&info) => Err(refus(chemin)),
        Ok(info) => Ok(info.is_dir()),
        Err(erreur) if erreur.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(erreur) => Err(erreur),
    }
}

/// Si un dossier (ou le plus proche qui existe au-dessus de lui) se laisse écrire : `C:\\Program Files` ne s'écrit pas
/// sans droits d'administrateur, et l'installeur n'en demande jamais.
pub fn inscriptible(dossier: &Path) -> bool {
    let Some(existant) = dossier.ancestors().find(|d| d.is_dir()) else {
        return false;
    };
    let essai = existant.join(format!(".axolithe-essai-{}", std::process::id()));
    let ecrit = fs::write(&essai, b"").is_ok();
    let _ = fs::remove_file(&essai);
    ecrit
}

/// Efface `dossier` et ce qu'il contient, sans jamais suivre un lien : un lien trouvé dedans est retiré lui-même,
/// ce qu'il vise reste. `dossier` lui-même ne doit pas être un lien. Rend le nombre d'octets libérés.
/// Un fichier tenu par un autre programme n'arrête rien : tout le reste part, puis son refus est rendu.
pub fn effacer_dossier(dossier: &Path) -> io::Result<u64> {
    if !dossier_ordinaire(dossier)? {
        return Ok(0);
    }
    let mut refus = Vec::new();
    let octets = effacer_dedans(dossier, &mut refus);
    match refus.into_iter().next() {
        Some((_, erreur)) => Err(erreur),
        None => Ok(octets),
    }
}

/// Ce qui n'a pas pu partir, et pourquoi.
pub type Refus = (PathBuf, io::Error);

/// Efface `chemin`, un fichier ou un dossier, comme `effacer_dossier` ; rend chaque fichier resté.
pub fn effacer(chemin: &Path) -> Vec<Refus> {
    let mut refus = Vec::new();
    match dossier_ordinaire(chemin) {
        Ok(true) => {
            effacer_dedans(chemin, &mut refus);
        }
        Ok(false) => refus.extend(
            retirer_fichier(chemin)
                .err()
                .map(|erreur| (chemin.to_path_buf(), erreur)),
        ),
        Err(erreur) => refus.push((chemin.to_path_buf(), erreur)),
    }
    refus
}

fn effacer_dedans(dossier: &Path, refus: &mut Vec<Refus>) -> u64 {
    let entrees = match fs::read_dir(dossier) {
        Ok(entrees) => entrees,
        Err(erreur) => {
            refus.push((dossier.to_path_buf(), erreur));
            return 0;
        }
    };
    let avant = refus.len();
    let mut octets = 0;
    for entree in entrees {
        let (chemin, parti) = match entree {
            Ok(entree) => {
                let chemin = entree.path();
                let parti = fs::symlink_metadata(&chemin).and_then(|info| {
                    if est_un_lien(&info) {
                        retirer_le_lien(&chemin, &info).map(|()| 0)
                    } else if info.is_dir() {
                        Ok(effacer_dedans(&chemin, refus))
                    } else {
                        retirer_fichier(&chemin).map(|()| info.len())
                    }
                });
                (chemin, parti)
            }
            Err(erreur) => (dossier.to_path_buf(), Err(erreur)),
        };
        match parti {
            Ok(partis) => octets += partis,
            Err(erreur) => refus.push((chemin, erreur)),
        }
    }
    // Il n'est pas vide : ce qui y reste est déjà dit.
    if refus.len() == avant
        && let Err(erreur) = retirer_dossier_vide(dossier)
    {
        refus.push((dossier.to_path_buf(), erreur));
    }
    octets
}

/// Un lien vers un dossier se retire comme un dossier sous Windows (une jonction aussi), comme un fichier ailleurs :
/// dans les deux cas, seul le lien part.
fn retirer_le_lien(chemin: &Path, info: &fs::Metadata) -> io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
        if info.file_attributes() & FILE_ATTRIBUTE_DIRECTORY != 0 {
            return fs::remove_dir(chemin);
        }
        fs::remove_file(chemin)
    }
    #[cfg(not(windows))]
    {
        let _ = info;
        fs::remove_file(chemin)
    }
}

/// Un fichier en lecture seule (Windows refuse alors de l'effacer) est d'abord rendu inscriptible.
pub fn retirer_fichier(chemin: &Path) -> io::Result<()> {
    match fs::remove_file(chemin) {
        Ok(()) => Ok(()),
        Err(erreur) if erreur.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(erreur) if erreur.kind() == io::ErrorKind::PermissionDenied => {
            let mut droits = fs::metadata(chemin)?.permissions();
            if !droits.readonly() {
                return Err(erreur);
            }
            #[allow(
                clippy::permissions_set_readonly_false,
                reason = "un fichier qu'on efface : le rendre inscriptible ne l'ouvre à personne"
            )]
            droits.set_readonly(false);
            fs::set_permissions(chemin, droits)?;
            fs::remove_file(chemin)
        }
        Err(erreur) => Err(erreur),
    }
}

fn retirer_dossier_vide(dossier: &Path) -> io::Result<()> {
    match fs::remove_dir(dossier) {
        Ok(()) => Ok(()),
        Err(erreur) if erreur.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(erreur) => Err(erreur),
    }
}

/// La taille de ce que tient `dossier`, sans suivre de lien.
pub fn taille(dossier: &Path) -> u64 {
    let Ok(info) = fs::symlink_metadata(dossier) else {
        return 0;
    };
    if est_un_lien(&info) {
        return 0;
    }
    if !info.is_dir() {
        return info.len();
    }
    fs::read_dir(dossier)
        .map(|entrees| entrees.flatten().map(|entree| taille(&entree.path())).sum())
        .unwrap_or(0)
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::essais_communs::lier_dossier;

    #[test]
    fn un_nom_de_paquet_reste_dans_son_dossier() {
        assert_eq!(chemin_relatif("public/index.html"), Some(vec!["public", "index.html"]));
        for nom in [
            "",
            "/etc/passwd",
            "../x",
            "a/../b",
            "a/./b",
            "a//b",
            "a\\b",
            "C:x",
            "a/b.",
            "a/b ",
            "con",
            "aux.txt",
            "dossier/COM1.log",
            "lpt9",
            "a\u{1}b",
        ] {
            assert_eq!(chemin_relatif(nom), None, "{nom:?}");
        }
        assert!(chemin_relatif("com10").is_some());
        assert!(chemin_relatif("console.txt").is_some());
    }

    #[test]
    fn effacer_ne_suit_jamais_un_lien() {
        let ici = tempfile::tempdir().unwrap();
        let garde = ici.path().join("garde");
        fs::create_dir_all(&garde).unwrap();
        fs::write(garde.join("precieux.txt"), b"x").unwrap();
        let cible = ici.path().join("axolithe");
        fs::create_dir_all(cible.join("a/b")).unwrap();
        fs::write(cible.join("a/b/f.txt"), b"abc").unwrap();
        let lien = cible.join("a/vers-garde");
        let lie = lier_dossier(&garde, &lien);
        assert_eq!(effacer_dossier(&cible).unwrap(), 3);
        assert!(!cible.exists());
        assert!(garde.join("precieux.txt").exists(), "le lien ({lie}) a été suivi");
        // Le dossier visé lui-même ne doit pas être un lien.
        if lier_dossier(&garde, &cible) {
            assert!(effacer_dossier(&cible).is_err());
            assert!(sans_lien_depuis(ici.path(), &cible.join("x")).is_err());
            assert!(garde.join("precieux.txt").exists());
        }
    }
}
