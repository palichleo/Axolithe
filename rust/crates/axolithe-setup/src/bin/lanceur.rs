//! Le lanceur d'Axolithe, posé à la racine de l'installation (`Axolithe.exe`, `axolithe`, `Axolithe.app/Contents/MacOS/
//! Axolithe`) : c'est lui que les raccourcis visent. Il lit `actuelle.json` et lance la version en place avec les
//! mêmes arguments ; la version d'avant si celle-ci manque ; si plus aucune n'est là (un antivirus les a retirées),
//! l'installeur posé à côté s'ouvre, pour réparer : un double clic ne reste jamais sans réponse. Une mise à jour coupée par
//! le courant se finit d'abord. `--appliquer-maj <plan>` : il applique une mise à jour (axolithe_setup::mise_a_jour),
//! détaché du serveur qui l'a préparée. `--revenir` : la version d'avant revient, demandée par la fenêtre ; `--revenir ouvrir` :
//! puis sa fenêtre s'ouvre (celle qui le demande se ferme).

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use axolithe_setup::disposition::{self, Disposition};
use axolithe_setup::mise_a_jour::{self, Plan};

/// Ce qui ne va pas est noté à côté du lanceur : sans console, il n'a personne à qui le dire.
fn noter(racine: Option<&Path>, texte: &str) {
    let fichier = racine.map_or_else(
        || std::env::temp_dir().join("axolithe-lanceur.log"),
        |r| r.join("lanceur.log"),
    );
    if let Ok(mut journal) = std::fs::OpenOptions::new().create(true).append(true).open(fichier) {
        let _ = writeln!(journal, "{texte}");
    }
    eprintln!("{texte}");
}

fn main() -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    if arguments.first().is_some_and(|a| a == "--appliquer-maj") {
        let Some(chemin) = arguments.get(1) else {
            return ExitCode::FAILURE;
        };
        let Some(plan) = disposition::lire_json::<Plan>(Path::new(chemin)) else {
            noter(None, "plan de mise à jour illisible");
            return ExitCode::FAILURE;
        };
        let statut = mise_a_jour::appliquer(&plan);
        return if statut.state == "done" {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    let Ok(lanceur) = std::env::current_exe() else {
        return ExitCode::FAILURE;
    };
    let revenir = arguments.first().is_some_and(|a| a == "--revenir");
    let puis_ouvrir = arguments.get(1).is_some_and(|a| a == "ouvrir");
    let arguments = if revenir { Vec::new() } else { arguments };
    let Some(installation) = Disposition::de_l_outil(&lanceur) else {
        noter(
            None,
            &format!(
                "{} : aucune installation d'Axolithe à côté (actuelle.json)",
                lanceur.display()
            ),
        );
        return ExitCode::FAILURE;
    };
    // Ce qu'une mise à jour ou une réparation a mis de côté en remplaçant un programme qui tournait.
    for outil in installation.outils() {
        let _ = std::fs::remove_file(axolithe_setup::paquet::avec_suffixe(&outil, ".ancien"));
    }
    if revenir {
        let statut = mise_a_jour::revenir_sur_demande(&installation);
        let fait = statut.as_ref().is_some_and(|statut| statut.state == "rolled-back");
        noter(
            Some(&installation.racine),
            &format!("retour à la version d'avant demandé : {statut:?}"),
        );
        if !puis_ouvrir {
            return if fait { ExitCode::SUCCESS } else { ExitCode::FAILURE };
        }
    }
    // Une mise à jour coupée par le courant, ou posée par l'installeur : finie, ou défaite. (Sans argument : le double clic.) La
    // fenêtre s'ouvre d'abord : elle dit ce qui se passe, et prend le serveur qui en sort.
    let ouvrir = |port: u16| {
        let programme = programme(&installation)?;
        let mut commande = commande_de(&installation, &programme);
        commande.args(["--port", &port.to_string()]);
        disposition::donner(&mut commande, &programme, "AXOLITHE_MAJ_EN_COURS", "1");
        commande.spawn().ok()
    };
    if arguments.is_empty()
        && !revenir
        && let Some((statut, fenetre)) = mise_a_jour::finir_la_coupee(&installation, ouvrir)
    {
        noter(
            Some(&installation.racine),
            &format!(
                "mise à jour vers {} coupée : {} {}",
                statut.version, statut.state, statut.error
            ),
        );
        // Ouverte, ou refermée depuis par l'utilisateur. Plantée, une autre s'ouvre.
        if fenetre.is_some_and(|mut la| !matches!(la.try_wait(), Ok(Some(fin)) if !fin.success())) {
            return ExitCode::SUCCESS;
        }
    }
    let Some(programme) = programme(&installation) else {
        noter(
            Some(&installation.racine),
            "aucune version d'Axolithe à lancer : son installeur s'ouvre pour réparer",
        );
        let _ = Command::new(installation.installeur()).arg("--entretien").spawn();
        return ExitCode::FAILURE;
    };
    let mut commande = commande_de(&installation, &programme);
    commande.args(&arguments);
    lancer(commande, &installation.racine, &programme)
}

/// Lancer `programme`, une version de cette installation.
fn commande_de(installation: &Disposition, programme: &Path) -> Command {
    let mut commande = Command::new(programme);
    if let Some(configuration) = installation.installation().and_then(|i| i.configuration) {
        disposition::donner(&mut commande, programme, "AXOLITHE_CONFIGURATION", configuration);
    }
    // Sans fenêtre de console : le lanceur n'en a pas, Axolithe ouvre la sienne.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        commande.creation_flags(CREATE_NO_WINDOW);
    }
    commande
}

/// Le programme de la version en place, sinon de celle d'avant.
fn programme(installation: &Disposition) -> Option<PathBuf> {
    let actuelle = installation.actuelle()?;
    [Some(actuelle.version), actuelle.precedente]
        .into_iter()
        .flatten()
        .map(|version| installation.programme_de(&version))
        .find(|programme| programme.is_file())
}

#[cfg(unix)]
fn lancer(mut commande: Command, racine: &Path, programme: &Path) -> ExitCode {
    use std::os::unix::process::CommandExt;
    // Remplacé par Axolithe : même processus, mêmes signaux.
    let erreur = commande.exec();
    noter(Some(racine), &format!("{} : {erreur}", programme.display()));
    ExitCode::FAILURE
}

#[cfg(not(unix))]
fn lancer(mut commande: Command, racine: &Path, programme: &Path) -> ExitCode {
    match commande.spawn() {
        Ok(_) => ExitCode::SUCCESS,
        Err(erreur) => {
            noter(Some(racine), &format!("{} : {erreur}", programme.display()));
            ExitCode::FAILURE
        }
    }
}
