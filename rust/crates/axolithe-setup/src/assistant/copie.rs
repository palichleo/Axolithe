//! La copie de passage : sous Windows un programme qui tourne ne s'efface pas, l'installeur posé se relance donc d'une
//! copie dans les fichiers temporaires.

use std::path::Path;

use super::Options;

/// Ce par quoi commence le nom d'une copie de passage, avant le numéro de qui l'a lancée.
const COPIE: &str = "installer-axolithe-";

/// Désinstaller efface l'installeur posé dans l'installation : sous Windows, un programme qui tourne ne s'efface pas,
/// la copie de passage le fait (`relancer_depuis_une_copie`). La fenêtre peut toujours mener à « Désinstaller », qu'elle
/// ait été ouverte par « Applications installées » (`--entretien`) ou d'un double-clic sur `Installer Axolithe.exe` du
/// dossier d'installation (sans option : il restait alors, « 1 élément n'a pas pu être retiré ») ; le terminal, par
/// `--desinstaller` seulement.
pub fn par_une_copie(options: &Options, fenetre: bool) -> bool {
    options.desinstaller || fenetre
}

/// Un installeur posé dans une installation (pour réparer, désinstaller) se relance depuis une copie de passage :
/// sous Windows, un programme qui tourne ne s'efface pas. Rend vrai si la copie a pris le relais.
pub fn relancer_depuis_une_copie(options: &Options, temporaire: &Path) -> bool {
    if options.depuis_copie.is_some() {
        return false;
    }
    let Ok(programme) = std::env::current_exe() else {
        return false;
    };
    if crate::disposition::Disposition::de_l_outil(&programme).is_none() {
        return false;
    }
    let copie = temporaire.join(format!("{COPIE}{}{}", std::process::id(), std::env::consts::EXE_SUFFIX));
    if std::fs::create_dir_all(temporaire).is_err() || std::fs::copy(&programme, &copie).is_err() {
        return false;
    }
    let mut commande = std::process::Command::new(&copie);
    commande
        .args(std::env::args_os().skip(1))
        .arg("--depuis-copie")
        .arg(&programme);
    commande.spawn().is_ok()
}

/// Les copies de passage des fois d'avant (15 Mo chacune) : effacées, sauf celle dont le lanceur vit encore. (Sous Windows,
/// une copie qui tourne ne s'efface pas : elle reste pour la fois suivante.)
pub fn effacer_les_anciennes_copies(temporaire: &Path) {
    let Ok(entrees) = std::fs::read_dir(temporaire) else {
        return;
    };
    for entree in entrees.flatten() {
        let nom = entree.file_name();
        let numero = nom
            .to_str()
            .and_then(|nom| nom.strip_prefix(COPIE)?.strip_suffix(std::env::consts::EXE_SUFFIX))
            .and_then(|numero| numero.parse::<u32>().ok());
        if numero.is_some_and(|numero| !axolithe_machine::processus::vivant(numero)) {
            let _ = std::fs::remove_file(entree.path());
        }
    }
}

#[cfg(test)]
mod essais {
    use clap::Parser;

    use super::*;

    #[test]
    fn les_copies_de_passage_finies_s_effacent_et_elles_seules() {
        let ici = tempfile::tempdir().unwrap();
        let mut fini = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        fini.wait().unwrap();
        let nom = |numero: &str| format!("installer-axolithe-{numero}{}", std::env::consts::EXE_SUFFIX);
        let (morte, vivante) = (nom(&fini.id().to_string()), nom(&std::process::id().to_string()));
        let autres = [nom("a-moi"), "installer-axolithe".to_string(), "photo.png".to_string()];
        for fichier in [&morte, &vivante].into_iter().chain(&autres) {
            std::fs::write(ici.path().join(fichier), b"x").unwrap();
        }
        effacer_les_anciennes_copies(ici.path());
        assert!(!ici.path().join(&morte).exists());
        for fichier in [&vivante].into_iter().chain(&autres) {
            assert!(ici.path().join(fichier).is_file(), "{fichier}");
        }
    }

    #[test]
    fn la_fenetre_passe_toujours_par_une_copie_pour_pouvoir_desinstaller() {
        let options = |arguments: &[&str]| {
            Options::parse_from(std::iter::once("installer-axolithe").chain(arguments.iter().copied()))
        };
        // Un double-clic sur `Installer Axolithe.exe` du dossier d'installation : la fenêtre, sans option.
        assert!(par_une_copie(&options(&[]), true));
        assert!(par_une_copie(&options(&["--entretien"]), true));
        // Le terminal : seulement pour désinstaller.
        assert!(par_une_copie(&options(&["--sans-fenetre", "--desinstaller"]), false));
        assert!(!par_une_copie(&options(&["--sans-fenetre", "--reparer"]), false));
        // Déjà la copie, ou un installeur qui n'est pas posé dans une installation : aucune copie n'est lancée.
        let copie = options(&["--depuis-copie", "C:/Axolithe/Installer Axolithe.exe"]);
        assert!(!relancer_depuis_une_copie(&copie, Path::new("inutilise")));
    }
}
