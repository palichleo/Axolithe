//! D'où vient le paquet à installer :
//! - donné (`--paquet`), ou posé à côté de l'installeur (`axolithe-<version>-<système>-<processeur>.zip`) ;
//! - porté par l'installeur lui-même (l'installeur complet : le paquet collé à la fin du programme, puis sa longueur
//!   et la marque `INSTALPQ`) ;
//! - sinon téléchargé : le manifeste signé du canal dit l'adresse, la taille et l'empreinte (axolithe-net vérifie).

use std::fs::{self, File};
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use axolithe_core::{Annulation, Code, Probleme};

use crate::canal::{self, Canal, Telechargeable};
use crate::insistance::{Attente, SILENCE, reessayer};
use crate::paquet::{self, Manifeste, Paquet};

const MARQUE: &[u8; 8] = b"INSTALPQ";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourcePaquet {
    Fichier(PathBuf),
    Integre {
        fichier: PathBuf,
        debut: u64,
        longueur: u64,
    },
}

/// Une part d'un fichier, lue comme un fichier entier.
pub struct Fenetre<R> {
    interieur: R,
    debut: u64,
    longueur: u64,
    position: u64,
}

impl<R: Read + Seek> Read for Fenetre<R> {
    fn read(&mut self, tampon: &mut [u8]) -> io::Result<usize> {
        let reste = self.longueur.saturating_sub(self.position);
        if reste == 0 {
            return Ok(0);
        }
        let n = tampon.len().min(usize::try_from(reste).unwrap_or(usize::MAX));
        self.interieur.seek(SeekFrom::Start(self.debut + self.position))?;
        let lu = self.interieur.read(&mut tampon[..n])?;
        self.position += lu as u64;
        Ok(lu)
    }
}

impl<R: Read + Seek> Seek for Fenetre<R> {
    fn seek(&mut self, ou: SeekFrom) -> io::Result<u64> {
        let nouvelle = match ou {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(d) => self.longueur.checked_add_signed(d),
            SeekFrom::Current(d) => self.position.checked_add_signed(d),
        };
        let nouvelle = nouvelle.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "avant le début"))?;
        self.position = nouvelle;
        Ok(nouvelle)
    }
}

pub type Lecteur = Fenetre<BufReader<File>>;

impl SourcePaquet {
    pub fn ouvrir(&self) -> Result<Paquet<Lecteur>, Probleme> {
        let (fichier, debut, longueur) = match self {
            SourcePaquet::Fichier(chemin) => {
                let longueur = fs::metadata(chemin)
                    .map_err(|e| Probleme::new(Code::PaquetInvalide).avec("raison", &e))?
                    .len();
                (chemin, 0, longueur)
            }
            SourcePaquet::Integre {
                fichier,
                debut,
                longueur,
            } => (fichier, *debut, *longueur),
        };
        let lu = File::open(fichier).map_err(|e| Probleme::new(Code::PaquetInvalide).avec("raison", &e))?;
        Paquet::lire(Fenetre {
            interieur: BufReader::new(lu),
            debut,
            longueur,
            position: 0,
        })
    }
}

/// Le paquet collé à la fin de `programme`, s'il y en a un.
pub fn integre(programme: &Path) -> Option<SourcePaquet> {
    let mut fichier = File::open(programme).ok()?;
    let taille = fichier.metadata().ok()?.len();
    if taille < 16 {
        return None;
    }
    fichier.seek(SeekFrom::End(-16)).ok()?;
    let mut fin = [0u8; 16];
    fichier.read_exact(&mut fin).ok()?;
    if &fin[8..] != MARQUE {
        return None;
    }
    let longueur = u64::from_le_bytes(fin[..8].try_into().ok()?);
    let debut = taille.checked_sub(16)?.checked_sub(longueur)?;
    Some(SourcePaquet::Integre {
        fichier: programme.to_path_buf(),
        debut,
        longueur,
    })
}

/// Le nom du paquet d'une version pour ce système.
pub fn nom_du_paquet(version: &str) -> String {
    format!(
        "axolithe-{version}-{}-{}.zip",
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}

/// Le paquet à prendre sans réseau : donné, porté, ou posé à côté de l'installeur (le plus récent).
pub fn locale(programme: &Path, donne: Option<&Path>) -> Option<SourcePaquet> {
    if let Some(chemin) = donne {
        return Some(SourcePaquet::Fichier(chemin.to_path_buf()));
    }
    if let Some(porte) = integre(programme) {
        return Some(porte);
    }
    let dossier = programme.parent()?;
    let suffixe = format!("-{}-{}.zip", std::env::consts::OS, std::env::consts::ARCH);
    // Dans une application Mac, il est dans Resources : collé au programme, il en casserait la signature.
    let mut trouves: Vec<(crate::version::Version, PathBuf)> = [dossier.to_path_buf(), dossier.join("../Resources")]
        .iter()
        .flat_map(|ou| fs::read_dir(ou).into_iter().flatten().flatten())
        .filter_map(|entree| {
            let nom = entree.file_name().to_string_lossy().into_owned();
            let version = nom.strip_prefix("axolithe-")?.strip_suffix(&suffixe)?;
            Some((crate::version::Version::lire(version)?, entree.path()))
        })
        .collect();
    trouves.sort();
    trouves.pop().map(|(_, chemin)| SourcePaquet::Fichier(chemin))
}

/// L'installeur complet : `installeur` suivi du paquet, de sa longueur et de la marque, écrit dans `vers`.
pub fn coller(installeur: &Path, paquet: &Path, vers: &Path) -> io::Result<()> {
    let mut sortie = File::create(vers)?;
    io::copy(&mut File::open(installeur)?, &mut sortie)?;
    let longueur = io::copy(&mut File::open(paquet)?, &mut sortie)?;
    sortie.write_all(&longueur.to_le_bytes())?;
    sortie.write_all(MARQUE)?;
    sortie.sync_all()
}

/// Lit un petit fichier en entier (un manifeste, sa signature), borné en taille et en silence.
pub async fn lire_petit(adresse: &str, taille_max: usize) -> Result<Vec<u8>, Probleme> {
    let client = axolithe_net::client()?;
    let reseau = |erreur: reqwest::Error| {
        Probleme::new(Code::TelechargementCoupe)
            .avec("nom", adresse)
            .cause(erreur)
    };
    let muette = |_| Probleme::new(Code::DistantLent).avec("hote", hote(adresse));
    let demande = tokio::time::timeout(SILENCE, client.get(adresse).send());
    let mut reponse = demande.await.map_err(muette)?.map_err(reseau)?;
    if !reponse.status().is_success() {
        return Err(axolithe_net::refus(&reponse, adresse));
    }
    if reponse.content_length().is_some_and(|n| n > taille_max as u64) {
        return Err(Probleme::new(Code::TelechargementTropGros).avec("nom", adresse));
    }
    let mut octets = Vec::new();
    while let Some(morceau) = tokio::time::timeout(SILENCE, reponse.chunk())
        .await
        .map_err(muette)?
        .map_err(reseau)?
    {
        if octets.len() + morceau.len() > taille_max {
            return Err(Probleme::new(Code::TelechargementTropGros).avec("nom", adresse));
        }
        octets.extend_from_slice(&morceau);
    }
    Ok(octets)
}

/// L'hôte d'une adresse, tel que l'utilisateur le connaît.
fn hote(adresse: &str) -> String {
    let lue = reqwest::Url::parse(adresse).ok();
    lue.and_then(|adresse| adresse.host_str().map(str::to_string))
        .unwrap_or_default()
}

/// Le manifeste vérifié d'un canal, lu à ses adresses (celles de GitHub, ou d'autres pour les essais). Muette, refusée ou
/// coupée, la lecture se refait (`dire` : l'attente). Les deux fichiers se relisent ensemble quand ils ne vont pas l'un avec
/// l'autre : GitHub garde chacun cinq minutes de son côté, et une publication a pu passer entre les deux.
pub async fn lire_canal(
    (adresse, adresse_signature): (&str, &str),
    nom: &str,
    annulation: &Annulation,
    mut dire: impl FnMut(Attente),
) -> Result<Canal, Probleme> {
    let mut faites = 0;
    loop {
        let lu = lire_les_deux(adresse, adresse_signature, nom).await;
        match lu {
            Err(probleme) if reessayer(&probleme, faites, annulation, &mut dire).await => faites += 1,
            Ok(_) | Err(_) => return lu,
        }
    }
}

async fn lire_les_deux(adresse: &str, adresse_signature: &str, nom: &str) -> Result<Canal, Probleme> {
    let octets = lire_petit(adresse, canal::TAILLE_MAX).await?;
    let signature = lire_petit(adresse_signature, 1024).await?;
    canal::verifier(
        &octets,
        &String::from_utf8_lossy(&signature),
        &canal::cles_du_programme(),
        nom,
    )
}

/// Ce qu'un téléchargement dit de lui pendant qu'il se fait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nouvelle {
    /// Des octets, reçus ou posés, sur combien.
    Avance(u64, u64),
    /// Il a manqué : un nouvel essai est prévu.
    Attend(Attente),
}

/// Télécharge un paquet décrit par un manifeste vérifié : repris là où il s'est arrêté s'il se tait ou se coupe, vérifié par
/// son empreinte. Tant qu'il avance d'un essai à l'autre, il ne renonce pas.
pub async fn telecharger(
    paquet: &Telechargeable,
    vers: &Path,
    annulation: &Annulation,
    mut dire: impl FnMut(Nouvelle),
) -> Result<(), Probleme> {
    if let Some(dossier) = vers.parent() {
        fs::create_dir_all(dossier).map_err(paquet::ecriture)?;
    }
    if paquet_deja_la(vers, paquet) {
        return Ok(());
    }
    let demande = axolithe_net::Demande {
        adresse: paquet.adresse.clone(),
        vers: vers.to_path_buf(),
        taille: Some(paquet.taille),
        sha256: Some(paquet.sha256.clone()),
        silence: Some(SILENCE),
        ..axolithe_net::Demande::default()
    };
    // Les essais ratés de suite, et le plus loin où l'un d'eux est allé.
    let (mut faites, mut loin) = (0, 0);
    loop {
        let mut recus = 0;
        let avancee = |a: axolithe_net::Avancee| {
            recus = a.recus;
            dire(Nouvelle::Avance(a.recus, a.total.unwrap_or(paquet.taille)));
        };
        let Err(probleme) = axolithe_net::telecharger(&demande, avancee, annulation).await else {
            return Ok(());
        };
        if recus > loin {
            (faites, loin) = (0, recus);
        }
        if !reessayer(&probleme, faites, annulation, |attente| dire(Nouvelle::Attend(attente))).await {
            return Err(probleme);
        }
        faites += 1;
    }
}

fn paquet_deja_la(vers: &Path, paquet: &Telechargeable) -> bool {
    fs::metadata(vers).is_ok_and(|info| info.len() == paquet.taille)
        && paquet::empreinte(vers).is_ok_and(|(sha, _)| sha == paquet.sha256)
}

/// Le manifeste d'une source, sans rien extraire.
pub fn manifeste(source: &SourcePaquet) -> Result<Manifeste, Probleme> {
    Ok(source.ouvrir()?.manifeste)
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Une réponse qui ne dit pas sa taille et ne finit pas : lue jusqu'à la taille permise, puis lâchée.
    #[test]
    fn un_petit_fichier_qui_ne_finit_pas_ne_remplit_pas_la_memoire() {
        const BEAUCOUP: usize = 64 << 20;
        let ecoute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let adresse = format!("http://{}/canal.json", ecoute.local_addr().unwrap());
        let serveur = std::thread::spawn(move || {
            let (mut flux, _) = ecoute.accept().unwrap();
            let _ = flux.read(&mut [0u8; 4096]);
            let _ = flux.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n");
            let mut envoyes = 0;
            while envoyes < BEAUCOUP && flux.write_all(&[b' '; 65536]).is_ok() {
                envoyes += 65536;
            }
            envoyes
        });
        let lu = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(lire_petit(&adresse, canal::TAILLE_MAX));
        assert_eq!(lu.unwrap_err().code, Code::TelechargementTropGros);
        let envoyes = serveur.join().unwrap();
        assert!(envoyes < BEAUCOUP, "{envoyes} octets reçus");
    }
}
