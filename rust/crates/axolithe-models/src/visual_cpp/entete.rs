//! La version de Visual C++ qu'un moteur demande, lue dans l'en-tête de ses programmes : celle de l'éditeur de liens qui
//! les a faits. Microsoft : le Visual C++ posé doit être au moins aussi récent ; plus ancien, Windows ouvre le moteur, qui
//! s'arrête net ensuite. Ceux faits avec LLVM disent 14.0 et ne demandent donc rien. Aucune liste de versions.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// (majeure, mineure).
pub type Version = (u16, u16);

/// La plus haute parmi les programmes de `dossier` qui chargent Visual C++. Rien : aucun, ou le dossier apporte le sien
/// (Windows prend d'abord celui posé à côté du programme).
pub fn exigee(dossier: &Path) -> Option<Version> {
    if dossier.join("msvcp140.dll").is_file() {
        return None;
    }
    std::fs::read_dir(dossier)
        .ok()?
        .flatten()
        .map(|entree| entree.path())
        .filter(|chemin| {
            chemin
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe") || ext.eq_ignore_ascii_case("dll"))
        })
        .filter_map(|chemin| du_programme(&chemin))
        .max()
}

/// La version écrite dans la ressource d'une bibliothèque de Windows (`VS_FIXEDFILEINFO`), celle que ses propriétés
/// montrent : son en-tête, lui, peut en dire une plus ancienne.
pub fn du_fichier(chemin: &Path) -> Option<Version> {
    let octets = std::fs::read(chemin).ok()?;
    let debut = octets.windows(4).position(|f| f == 0xFEEF_04BDu32.to_le_bytes())?;
    let haute = u32_en(&octets, debut + 8)?;
    Some(((haute >> 16) as u16, haute as u16))
}

fn u16_en(octets: &[u8], ou: usize) -> Option<u16> {
    Some(u16::from_le_bytes(octets.get(ou..ou + 2)?.try_into().ok()?))
}

fn u32_en(octets: &[u8], ou: usize) -> Option<u32> {
    Some(u32::from_le_bytes(octets.get(ou..ou + 4)?.try_into().ok()?))
}

/// `longueur` octets au plus à partir de `ou`, sans lire le reste (une bibliothèque de PyTorch pèse des centaines de Mo).
fn lire(fichier: &mut File, ou: u64, longueur: u64) -> Option<Vec<u8>> {
    fichier.seek(SeekFrom::Start(ou)).ok()?;
    let mut octets = Vec::new();
    fichier.take(longueur).read_to_end(&mut octets).ok()?;
    Some(octets)
}

/// La version de l'éditeur de liens de ce programme, s'il charge Visual C++ ; rien : sans lui, ou pas un programme de
/// Windows.
fn du_programme(chemin: &Path) -> Option<Version> {
    let mut fichier = File::open(chemin).ok()?;
    let tete = lire(&mut fichier, 0, 0x1000)?;
    let pe = u32_en(&tete, 0x3c)? as usize;
    if !tete.starts_with(b"MZ") || tete.get(pe..pe.checked_add(4)?)? != b"PE\0\0" {
        return None;
    }
    let facultatif = pe + 24;
    let version = (
        u16::from(*tete.get(facultatif + 2)?),
        u16::from(*tete.get(facultatif + 3)?),
    );
    // La table des imports : la deuxième des annuaires, placés plus loin en 64 bits qu'en 32.
    let annuaires = facultatif + if u16_en(&tete, facultatif)? == 0x20b { 112 } else { 96 };
    let imports = u32_en(&tete, annuaires + 8)?;
    let sections = usize::from(u16_en(&tete, pe + 6)?);
    let premiere = facultatif + usize::from(u16_en(&tete, pe + 20)?);
    // Où est dans le fichier ce que le programme désigne par son adresse en mémoire.
    let place = |adresse: u32| {
        (0..sections).find_map(|rang| {
            let section = premiere + 40 * rang;
            let debut = u32_en(&tete, section + 12)?;
            let dedans = adresse.checked_sub(debut)?;
            (dedans < u32_en(&tete, section + 16)?)
                .then(|| u64::from(u32_en(&tete, section + 20).unwrap_or(0)) + u64::from(dedans))
        })
    };
    let table = place(imports)?;
    // Une entrée de 20 octets par bibliothèque, la dernière vide ; bornées, un fichier abîmé ne fait pas tourner en rond.
    for rang in 0..512 {
        let entree = lire(&mut fichier, table + 20 * rang, 20)?;
        let nom = u32_en(&entree, 12)?;
        if nom == 0 {
            break;
        }
        let nom = lire(&mut fichier, place(nom)?, 16)?.to_ascii_lowercase();
        if nom.starts_with(b"msvcp140") || nom.starts_with(b"vcruntime140") {
            return Some(version);
        }
    }
    None
}
