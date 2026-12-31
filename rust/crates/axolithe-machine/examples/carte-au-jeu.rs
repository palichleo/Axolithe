//! Regarde ce que la règle de `besoin` déciderait pendant une vraie partie, et l'écrit. N'agit jamais, n'ouvre rien.
//!
//!   carte-au-jeu <journal> <dossier du programme> <secondes que prend la réouverture du modèle>
//!
//! Une ligne à chaque changement : l'heure, la décision, ce qui se voit à l'instant, la carte. Aucun nom de programme.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::error::Error;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use axolithe_machine::besoin::{Programmes, Siens, Suivi, Vue, juger, regarder};
use sysinfo::Process;

/// Ce qui tourne depuis ce dossier (les moteurs), et ce que cela a lancé (les vues de la fenêtre).
fn a_lui(dossier: &Path) -> Siens {
    let programmes = Programmes::lire();
    let dedans = |processus: &Process| processus.exe().is_some_and(|exe| exe.starts_with(dossier));
    Siens {
        moteurs: vec![programmes.choisir(dedans)],
        tous: programmes.issus(dedans),
    }
}

fn carte(vue: &Vue) -> String {
    let Vue::Programme(lu) = vue else {
        return String::new();
    };
    let mio = |octets: u64| octets >> 20;
    format!(
        " ; il dessine {:.0} % (les autres {:.0} %, vidéo {:.0} %), tient {} Mio, libre {} Mio, nos moteurs {} Mio",
        lu.dessine,
        lu.autres,
        lu.decode,
        mio(lu.tenu),
        mio(lu.libre),
        mio(lu.moteurs.iter().sum())
    )
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [journal, dossier, reouverture] = arguments.as_slice() else {
        return Err("journal, dossier du programme, secondes de réouverture".into());
    };
    let patience = Duration::try_from_secs_f64(reouverture.parse()?)?;
    let dossier = PathBuf::from(dossier);
    let mut journal = std::fs::OpenOptions::new().create(true).append(true).open(journal)?;
    let mut suivi = Suivi::new(patience);
    let mut dit = None;
    loop {
        let sien = dossier.clone();
        let vue = regarder(move || a_lui(&sien)).await;
        let vu = juger(&vue);
        let decision = suivi.voir(vu, Instant::now());
        if dit != Some((decision.rendre, vu)) {
            dit = Some((decision.rendre, vu));
            let heure = jiff::ZonedDateTime::now().strftime("%Y-%m-%d %H:%M:%S").to_string();
            let decision = if decision.rendre { "RENDRE" } else { "garder" };
            writeln!(journal, "{heure} {decision} : {}{}", vu.raison.mots(), carte(&vue))?;
        }
        tokio::time::sleep(suivi.attente()).await;
    }
}
