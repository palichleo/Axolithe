//! Un faux Axolithe pour les essais du lanceur (`tests/lanceur.rs`) : rien ne s'ouvre à l'écran.
//!
//! - `serve --port P --data-dir D` : 0.7.1 et la suite changent le format de la base ; une version plus ancienne refuse une
//!   base changée, comme le vrai. Un fichier `casse` à côté de lui : il s'arrête une fois la base changée, sans répondre.
//!   Un fichier `bloque` : un Axolithe resté pris en s'arrêtant (les données tenues, `axolithe.instance` écrit, son port fermé).
//!   `lent` : il prépare ses données cinq secondes, en le disant ; `muet` : il les tient et ne répond jamais.
//! - Sans `serve` (la fenêtre) : il note sa version et ce que tient la base, à côté du lanceur. Ouverte pendant qu'une mise à
//!   jour se finit, elle le note (`fenetre-attend.txt`), et attend d'abord le serveur, comme la vraie.

use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::ExitCode;

use axolithe_core::ancien_nom::{dans, variable_texte};
use axolithe_setup::en_attendant::{Attendu, Dit, EnAttendant};

const CHANGE: &str = "format suivant : ";

/// La fenêtre ouverte avant le serveur (`--port P`) : elle l'attend, une minute au plus.
fn attendre_le_serveur(port: &str) {
    let port = port.parse().unwrap_or_default();
    for _ in 0..600 {
        if axolithe_setup::local::bootstrap(port).is_some_and(|dit| dit["updating"].as_bool() != Some(true)) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// Vrai, une minute plus tard.
fn rester_muet() -> bool {
    std::thread::sleep(std::time::Duration::from_secs(60));
    true
}

/// Il s'arrête seul au bout d'une minute : un essai coupé n'en laisse aucun.
fn rester_pris(donnees: &Path, port: &str) -> ExitCode {
    let Ok(verrou) = fs::File::create(donnees.join("axolithe.verrou")) else {
        return ExitCode::FAILURE;
    };
    let pid = std::process::id();
    let dit = format!(r#"{{"pid":{pid},"port":{port}}}"#);
    if verrou.try_lock().is_err() || fs::write(donnees.join("axolithe.instance"), dit).is_err() {
        return ExitCode::FAILURE;
    }
    std::thread::sleep(std::time::Duration::from_secs(60));
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let lui = std::env::current_exe().unwrap_or_default();
    let ici = lui.parent().unwrap_or(Path::new("."));
    let version = ici
        .file_name()
        .map(|nom| nom.to_string_lossy().into_owned())
        .unwrap_or_default();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [_, _, port, _, donnees, ..] = arguments.as_slice() else {
        let racine = ici.parent().and_then(Path::parent).unwrap_or(ici);
        if variable_texte("AXOLITHE_MAJ_EN_COURS").is_some()
            && let [_, port] = arguments.as_slice()
        {
            let _ = fs::write(racine.join("fenetre-attend.txt"), &version);
            attendre_le_serveur(port);
        }
        let base = fs::read_to_string(dans(&racine.join("Conversations"), "axolithe.sqlite")).unwrap_or_default();
        let dit = fs::write(racine.join("fenetre.txt"), format!("{version} · {base}"));
        return if dit.is_ok() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    };
    let donnees = Path::new(donnees);
    if ici.join("bloque").is_file() {
        return rester_pris(donnees, port);
    }
    let base = dans(donnees, "axolithe.sqlite");
    let tenue = fs::read_to_string(&base).unwrap_or_default();
    let change = tenue.starts_with(CHANGE);
    if version == "0.7.0" && change {
        return ExitCode::from(9);
    }
    if version != "0.7.0" && !change && fs::write(&base, format!("{CHANGE}{tenue}")).is_err() {
        return ExitCode::FAILURE;
    }
    if ici.join("casse").is_file() {
        return ExitCode::from(7);
    }
    if ici.join("muet").is_file() {
        let verrou = fs::File::create(donnees.join("axolithe.verrou"));
        if verrou.is_ok_and(|verrou| verrou.try_lock().is_ok() && rester_muet()) {
            return ExitCode::SUCCESS;
        }
        return ExitCode::FAILURE;
    }
    let Ok(ecoute) = TcpListener::bind(format!("127.0.0.1:{port}")) else {
        return ExitCode::from(3);
    };
    let jeton = variable_texte("AXOLITHE_MAJ_JETON").unwrap_or_default();
    if ici.join("lent").is_file()
        && let Ok(ecoute) = ecoute.try_clone()
    {
        let dit = Dit::default();
        let identite = serde_json::json!({ "starting": true, "version": version, "startingNonce": jeton });
        let _attend = EnAttendant::sur(ecoute, move || identite.clone(), donnees, &dit);
        for battement in 0..25 {
            dit.dire(Attendu {
                battement,
                ..Attendu::de("base")
            });
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }
    let _ = ecoute.set_nonblocking(false);
    // Il s'arrête seul : un essai coupé n'en laisse aucun.
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(60));
        std::process::exit(0);
    });
    let pid = std::process::id();
    let _ = fs::write(
        dans(donnees, "axolithe.instance"),
        format!(r#"{{"pid":{pid},"port":{port}}}"#),
    );
    for flux in ecoute.incoming().flatten() {
        let mut flux = flux;
        let _ = flux.read(&mut [0u8; 2048]);
        let corps = format!(r#"{{"version":"{version}","updateNonce":"{jeton}","pid":{pid}}}"#);
        let _ = write!(
            flux,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{corps}",
            corps.len()
        );
    }
    ExitCode::SUCCESS
}
