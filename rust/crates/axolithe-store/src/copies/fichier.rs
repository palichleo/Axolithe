//! Un fichier de copie : pris de la base sans la bloquer, relu, compressé, déplié.
//!
//! Compressé par gzip (`flate2`, déjà dans le programme) à son réglage habituel : un cinquième de place de moins que le plus rapide, pour
//! un temps que personne n'attend, une fois par jour au calme (`essais/mesure.rs`).

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use axolithe_core::{Code, Probleme};
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use rusqlite::{Connection, ErrorCode, OpenFlags};
use sha2::{Digest as _, Sha256};

use super::lieu::PAS_FINIE;

/// Pourquoi une copie ne s'est pas faite, ou ne s'est pas ouverte.
#[derive(Debug)]
pub enum Rate {
    /// Quelque chose travaille : plus tard.
    Arretee,
    /// Ce n'est pas une base, ou elle est abîmée.
    Illisible(String),
    /// Le disque l'a refusé, ou n'a pas la place.
    Disque(io::Error),
}

impl std::fmt::Display for Rate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Rate::Arretee => f.write_str("remise à plus tard"),
            Rate::Illisible(pourquoi) => write!(f, "abîmée : {pourquoi}"),
            Rate::Disque(erreur) => write!(f, "refusée par le disque : {erreur}"),
        }
    }
}

impl From<io::Error> for Rate {
    fn from(erreur: io::Error) -> Rate {
        // (Un flux compressé tronqué ou abîmé.)
        let abimee = [
            io::ErrorKind::InvalidData,
            io::ErrorKind::InvalidInput,
            io::ErrorKind::UnexpectedEof,
        ];
        if abimee.contains(&erreur.kind()) {
            Rate::Illisible(erreur.to_string())
        } else {
            Rate::Disque(erreur)
        }
    }
}

impl From<rusqlite::Error> for Rate {
    fn from(erreur: rusqlite::Error) -> Rate {
        match erreur.sqlite_error_code() {
            Some(ErrorCode::OperationInterrupted) => Rate::Arretee,
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => Rate::Illisible(erreur.to_string()),
            Some(_) | None => Rate::Disque(io::Error::other(erreur)),
        }
    }
}

impl From<Probleme> for Rate {
    fn from(probleme: Probleme) -> Rate {
        if [Code::BaseIllisible, Code::BaseTropRecente].contains(&probleme.code) {
            Rate::Illisible(probleme.to_string())
        } else {
            Rate::Disque(io::Error::other(probleme.to_string()))
        }
    }
}

pub(super) type Continuer<'a> = &'a dyn Fn() -> bool;

fn encore(continuer: Continuer<'_>) -> Result<(), Rate> {
    if continuer() { Ok(()) } else { Err(Rate::Arretee) }
}

/// La base `source` copiée dans `vers` telle qu'elle est à cet instant, par une connexion à part : ce qui y écrit pendant ce temps
/// n'attend pas, et n'est pas dans la copie. `lire` : ce qu'il faut en savoir, au même instant.
pub(super) fn prendre<T>(
    source: &Path,
    vers: &Path,
    continuer: Continuer<'_>,
    lire: impl FnOnce(&Connection) -> rusqlite::Result<T>,
) -> Result<T, Rate> {
    let connexion = Connection::open_with_flags(
        source,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    // Une lecture ouverte tient cet instant-là jusqu'au bout.
    connexion.execute_batch("PRAGMA busy_timeout = 5000; BEGIN; SELECT count(*) FROM sqlite_master;")?;
    let lu = lire(&connexion)?;
    crate::base::copier(&connexion, vers, crate::base::PATIENCE, &mut |_| continuer())?;
    Ok(lu)
}

/// La copie dépliée `base` est entière et se rouvre. Elle ne tient plus que dans un fichier : son journal y est versé.
pub(super) fn relire(base: &Path, continuer: Continuer<'_>) -> Result<(), Rate> {
    encore(continuer)?;
    let connexion = Connection::open_with_flags(
        base,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    if crate::base::format_de(&connexion)? == 0 {
        return Err(Rate::Illisible("vide".into()));
    }
    let dit: String = connexion.query_row("PRAGMA quick_check(1)", [], |ligne| ligne.get(0))?;
    if dit != "ok" {
        return Err(Rate::Illisible(dit));
    }
    let journal: String = connexion.query_row("PRAGMA journal_mode = DELETE", [], |ligne| ligne.get(0))?;
    if journal != "delete" {
        return Err(Rate::Disque(io::Error::other("le journal de la copie est tenu")));
    }
    Ok(())
}

/// Lit `de` jusqu'au bout, morceau par morceau.
fn couler(
    mut de: impl Read,
    continuer: Continuer<'_>,
    mut vers: impl FnMut(&[u8]) -> io::Result<()>,
) -> Result<(), Rate> {
    let mut tampon = vec![0u8; 1 << 20];
    loop {
        encore(continuer)?;
        match de.read(&mut tampon) {
            Ok(0) => return Ok(()),
            Ok(lus) => vers(&tampon[..lus])?,
            Err(erreur) if erreur.kind() == io::ErrorKind::Interrupted => {}
            Err(erreur) => return Err(erreur.into()),
        }
    }
}

/// À l'utilisateur seul, comme ses pièces jointes.
fn creer(fichier: &Path) -> io::Result<File> {
    let mut options = File::options();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(fichier)
}

fn pas_finie(copie: &Path) -> PathBuf {
    let mut nom = copie.as_os_str().to_owned();
    nom.push(PAS_FINIE);
    PathBuf::from(nom)
}

/// `base` compressée à côté de `copie`, puis dépliée et comparée octet par octet. Rend ce fichier, que `copie` devient d'un
/// renommage : jamais à sa place avant d'être entier et sur le disque.
pub(super) fn plier(base: &Path, copie: &Path, continuer: Continuer<'_>) -> Result<PathBuf, Rate> {
    let neuve = pas_finie(copie);
    let plier = || -> Result<(), Rate> {
        let mut vers = GzEncoder::new(creer(&neuve)?, Compression::default());
        let mut empreinte = Sha256::new();
        couler(File::open(base)?, continuer, |lus| {
            empreinte.update(lus);
            vers.write_all(lus)
        })?;
        vers.finish()?.sync_all()?;
        let mut relue = Sha256::new();
        couler(GzDecoder::new(File::open(&neuve)?), continuer, |lus| {
            relue.update(lus);
            Ok(())
        })?;
        if empreinte.finalize() != relue.finalize() {
            return Err(Rate::Disque(io::Error::other("la copie relue n'est pas la base")));
        }
        Ok(())
    };
    match plier() {
        Ok(()) => Ok(neuve),
        Err(rate) => {
            let _ = fs::remove_file(&neuve);
            Err(rate)
        }
    }
}

pub(super) fn deplier(copie: &Path, vers: &Path, continuer: Continuer<'_>) -> Result<(), Rate> {
    let mut base = creer(vers)?;
    couler(GzDecoder::new(File::open(copie)?), continuer, |lus| base.write_all(lus))
}

/// Un fichier déjà compressé recopié sur un autre disque, relu.
pub(super) fn recopier(de: &Path, copie: &Path, continuer: Continuer<'_>) -> Result<PathBuf, Rate> {
    let neuve = pas_finie(copie);
    let recopier = || -> Result<(), Rate> {
        let mut vers = creer(&neuve)?;
        couler(File::open(de)?, continuer, |lus| vers.write_all(lus))?;
        vers.sync_all()?;
        couler(GzDecoder::new(File::open(&neuve)?), continuer, |_| Ok(()))
    };
    match recopier() {
        Ok(()) => Ok(neuve),
        Err(rate) => {
            let _ = fs::remove_file(&neuve);
            Err(rate)
        }
    }
}

/// Une des `traces` est dans la copie, lue dépliée sans rien écrire.
pub(super) fn porte(copie: &Path, traces: &[&str], continuer: Continuer<'_>) -> Result<bool, Rate> {
    let motif = traces
        .iter()
        .map(|trace| regex::escape(trace))
        .collect::<Vec<_>>()
        .join("|");
    // (Trop pour un seul motif : elle s'ouvre, comme si elle les portait.)
    let Ok(motif) = regex::bytes::Regex::new(&motif) else {
        return Ok(true);
    };
    let plus_longue = traces.iter().map(|trace| trace.len()).max().unwrap_or(0);
    let (mut lecteur, mut tampon, mut fenetre) = (GzDecoder::new(File::open(copie)?), vec![0u8; 1 << 20], Vec::new());
    loop {
        encore(continuer)?;
        let lus = lecteur.read(&mut tampon)?;
        if lus == 0 {
            return Ok(false);
        }
        fenetre.extend_from_slice(&tampon[..lus]);
        if motif.is_match(&fenetre) {
            return Ok(true);
        }
        // Une trace à cheval sur deux morceaux.
        fenetre.drain(..fenetre.len().saturating_sub(plus_longue));
    }
}
