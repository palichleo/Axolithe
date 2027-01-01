//! Le port de la page pendant qu'aucun serveur d'Axolithe n'y répond : l'ancien se ferme, le lanceur met la base à l'abri ou
//! laisse passer un antivirus, le nouveau prépare ses données. Chacun le tient à son tour, et répond à la seule question
//! posée alors (`GET /api/bootstrap?brief=1`) par ce qui se passe. « Annuler » y arrive aussi (`POST /api/updates/cancel`) :
//! la demande s'écrit dans les données, et vaut pour qui tient le port ensuite.

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use crate::mise_a_jour::dossier;
use crate::sur;

/// Le pas de l'écoute (un démarrage n'attend pas plus pour reprendre le port), et le temps qu'une demande a pour arriver.
const PAS: Duration = Duration::from_millis(10);
const DEMANDE: Duration = Duration::from_secs(1);

/// Ce qu'on attend, tel que la page et la fenêtre le lisent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Attendu {
    /// Un mot que la page traduit (`public/fenetre/mise-a-jour.mjs`).
    #[serde(rename = "what")]
    pub quoi: &'static str,
    /// Où il en est, sur combien ; 0 : il ne se mesure pas.
    #[serde(rename = "done")]
    pub fait: u64,
    pub total: u64,
    /// Un nouvel essai part dans ce nombre de secondes.
    #[serde(rename = "in")]
    pub dans: u64,
    /// Change tant que le travail avance, même sans autre nombre à dire : le signe de vie.
    #[serde(rename = "beat")]
    pub battement: u64,
}

impl Attendu {
    pub fn de(quoi: &'static str) -> Self {
        Attendu {
            quoi,
            ..Attendu::default()
        }
    }
}

/// Ce qui est dit maintenant, partagé entre qui travaille et qui répond.
#[derive(Debug, Clone, Default)]
pub struct Dit(Arc<Mutex<Attendu>>);

impl Dit {
    pub fn dire(&self, attendu: Attendu) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = attendu;
    }

    pub fn lire(&self) -> Attendu {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

fn marque(donnees: &Path) -> PathBuf {
    dossier(donnees).join("annulee")
}

/// « Annuler » a été pressé depuis `oublier_l_annulation`.
pub fn annulee(donnees: &Path) -> bool {
    marque(donnees).is_file()
}

/// « Annuler », ou « Revenir à la version d'avant » : lu par qui applique la mise à jour.
pub fn demander_l_annulation(donnees: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dossier(donnees))?;
    std::fs::write(marque(donnees), b"")
}

pub fn oublier_l_annulation(donnees: &Path) {
    if let Err(erreur) = sur::retirer_fichier(&marque(donnees)) {
        tracing::warn!("l'annulation d'avant reste notée : {erreur}");
    }
}

/// Tient un port tant qu'il vit.
#[derive(Debug)]
pub struct EnAttendant {
    arret: Arc<AtomicBool>,
    fil: Option<JoinHandle<TcpListener>>,
}

impl EnAttendant {
    /// Prend `port` ; rien s'il est tenu.
    pub fn ouvrir(port: u16, donnees: &Path, dit: &Dit) -> Option<Self> {
        let ecoute = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).ok()?;
        EnAttendant::sur(ecoute, || json!({}), donnees, dit).ok()
    }

    /// Répond sur `ecoute`, déjà prise. `identite` : ce que la réponse dit de plus (un nouveau serveur dit qui il est).
    pub fn sur(
        ecoute: TcpListener,
        identite: impl Fn() -> Value + Send + 'static,
        donnees: &Path,
        dit: &Dit,
    ) -> std::io::Result<Self> {
        ecoute.set_nonblocking(true)?;
        let port = ecoute.local_addr()?.port();
        let arret = Arc::new(AtomicBool::new(false));
        let (fini, dit, donnees) = (arret.clone(), dit.clone(), donnees.to_path_buf());
        let fil = thread::spawn(move || {
            while !fini.load(Ordering::SeqCst) {
                match ecoute.accept() {
                    Ok((flux, _)) => {
                        // Une page partie au milieu n'a plus rien à lire.
                        let _ = repondre(flux, port, identite(), &dit, &donnees);
                    }
                    Err(erreur) if erreur.kind() == ErrorKind::WouldBlock => thread::sleep(PAS),
                    Err(_) => thread::sleep(PAS * 4),
                }
            }
            ecoute
        });
        Ok(EnAttendant { arret, fil: Some(fil) })
    }

    /// Il finit, et rend l'écoute à qui répond pour de bon.
    pub fn rendre(mut self) -> Option<TcpListener> {
        self.finir()
    }

    fn finir(&mut self) -> Option<TcpListener> {
        self.arret.store(true, Ordering::SeqCst);
        self.fil.take()?.join().ok()
    }
}

/// Le port est libre quand il a fini.
impl Drop for EnAttendant {
    fn drop(&mut self) {
        if let Some(ecoute) = self.finir() {
            taire(ecoute);
        }
    }
}

/// Finie pour de bon, pas seulement fermée : sous Linux et Mac, un programme lancé au même instant tient un moment une copie de
/// l'écoute, et le port répondrait encore.
fn taire(ecoute: TcpListener) {
    #[cfg(unix)]
    let _ = TcpStream::from(std::os::fd::OwnedFd::from(ecoute)).shutdown(std::net::Shutdown::Both);
    #[cfg(not(unix))]
    drop(ecoute);
}

fn repondre(mut flux: TcpStream, port: u16, identite: Value, dit: &Dit, donnees: &Path) -> std::io::Result<()> {
    flux.set_nonblocking(false)?;
    flux.set_read_timeout(Some(DEMANDE))?;
    flux.set_write_timeout(Some(DEMANDE))?;
    let mut lu = Vec::new();
    let mut tampon = [0u8; 4096];
    while !lu.windows(4).any(|bout| bout == b"\r\n\r\n") && lu.len() < 32 * 1024 {
        match flux.read(&mut tampon)? {
            0 => break,
            n => lu.extend_from_slice(&tampon[..n]),
        }
    }
    let texte = String::from_utf8_lossy(&lu);
    let mut lignes = texte.lines();
    let demande = lignes.next().unwrap_or_default();
    let entete = |nom: &str| {
        lignes
            .clone()
            .filter_map(|ligne| ligne.split_once(':'))
            .find(|(sien, _)| sien.eq_ignore_ascii_case(nom))
            .map(|(_, valeur)| valeur.trim().to_ascii_lowercase())
    };
    // Cette machine seulement, et une page d'Axolithe : une autre ne peut pas envoyer de JSON ici sans le demander d'abord.
    let ici =
        entete("host").is_some_and(|hote| [format!("127.0.0.1:{port}"), format!("localhost:{port}")].contains(&hote));
    let json = entete("content-type").is_some_and(|sorte| sorte.starts_with("application/json"));
    let (statut, corps) = if ici && demande.starts_with("GET /api/bootstrap") {
        let mut corps = identite;
        corps["application"] = json!("atelier-local");
        corps["updating"] = json!(true);
        corps["update"] = json!(dit.lire());
        ("200 OK", corps)
    } else if ici && json && demande.starts_with("POST /api/updates/cancel") {
        demander_l_annulation(donnees)?;
        ("200 OK", json!({ "cancelled": true }))
    } else {
        (
            "503 Service Unavailable",
            json!({ "error": "Axolithe redémarre.", "busy": true }),
        )
    };
    let corps = corps.to_string();
    let reponse = format!(
        "HTTP/1.1 {statut}\r\nContent-Type: application/json; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{corps}",
        corps.len()
    );
    flux.write_all(reponse.as_bytes())?;
    flux.flush()
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::local::{bootstrap, demander, repond};

    #[test]
    fn la_page_lit_ce_qui_se_passe_et_peut_annuler_puis_le_port_est_rendu() {
        let ici = tempfile::tempdir().unwrap();
        let (port, dit) = (axolithe_essais::port_libre(), Dit::default());
        let tenu = EnAttendant::ouvrir(port, ici.path(), &dit).unwrap();
        assert!(EnAttendant::ouvrir(port, ici.path(), &dit).is_none(), "déjà tenu");
        dit.dire(Attendu {
            fait: 3,
            total: 8,
            ..Attendu::de("copie")
        });
        let lu = bootstrap(port).unwrap();
        assert_eq!(
            (lu["updating"].as_bool(), lu["update"]["what"].as_str()),
            (Some(true), Some("copie"))
        );
        assert_eq!((&lu["update"]["done"], &lu["update"]["total"]), (&json!(3), &json!(8)));
        assert_eq!(lu["token"], Value::Null, "personne ne le prend pour un serveur prêt");

        let attente = Duration::from_secs(3);
        assert_eq!(demander(port, "GET", "/", None, "", attente).unwrap().statut, 503);
        assert!(!annulee(ici.path()));
        assert_eq!(
            demander(port, "POST", "/api/updates/cancel", None, "{}", attente)
                .unwrap()
                .statut,
            200
        );
        assert!(annulee(ici.path()));
        oublier_l_annulation(ici.path());
        assert!(!annulee(ici.path()));

        drop(tenu);
        assert!(!repond(port));
        assert!(TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok());
    }

    /// Un programme qui part au même instant garde une copie de l'écoute : le port est rendu quand même.
    #[cfg(target_os = "linux")]
    #[test]
    fn le_port_est_rendu_meme_si_un_programme_part_au_meme_instant() {
        let ici = tempfile::tempdir().unwrap();
        let port = axolithe_essais::port_libre();
        let ecoute = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).unwrap();
        let _copie = ecoute.try_clone().unwrap();
        drop(EnAttendant::sur(ecoute, || json!({}), ici.path(), &Dit::default()).unwrap());
        assert!(!repond(port));
        assert!(TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok());
    }

    /// Une page d'un autre site ouverte dans le navigateur : ni un formulaire, ni un nom qui mène ici n'annulent rien.
    #[test]
    fn une_autre_page_n_annule_rien() {
        let ici = tempfile::tempdir().unwrap();
        let port = axolithe_essais::port_libre();
        let _tenu = EnAttendant::ouvrir(port, ici.path(), &Dit::default()).unwrap();
        for entetes in [
            format!("Host: 127.0.0.1:{port}\r\nContent-Type: text/plain"),
            format!("Host: ailleurs.exemple:{port}\r\nContent-Type: application/json"),
        ] {
            let mut flux = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
            write!(
                flux,
                "POST /api/updates/cancel HTTP/1.1\r\n{entetes}\r\nContent-Length: 2\r\n\r\n{{}}"
            )
            .unwrap();
            let mut lue = String::new();
            let _ = flux.read_to_string(&mut lue);
            assert!(lue.starts_with("HTTP/1.1 503"), "{lue}");
        }
        assert!(!annulee(ici.path()));
    }
}
