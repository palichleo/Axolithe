//! D'où vient une version convertie. Un original ne s'efface que si l'une de ses versions vient bien de lui et est entière : son nom
//! ne suffit pas, deux modèles posés côte à côte peuvent en donner de semblables. Au moindre doute, il reste.
//!
//! Chaque version porte deux choses de son original : dans l'en-tête d'un INT8 (`converted_print`, `runner/convert.py`), dans les
//! métadonnées d'un GGUF (`axolithe.original`, `axolithe.etat`).
//! - Son empreinte, lue par morceaux : elle reconnaît une version, même quand l'original a changé de nom ou de dossier. Une couche refaite
//!   peut lui échapper : seule, elle ne permet jamais d'effacer.
//! - Son état, la taille exacte et la date de chacun de ses fichiers au début de la conversion : un original remplacé ou retouché
//!   depuis, plus récent ou non, n'est plus celui-là, et reste.
//!
//! Un INT8 d'avant (0.7.370) n'a ni l'une ni l'autre : il sert, son original reste.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use axolithe_core::{Code, Probleme};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::{fichiers, gguf};

/// Ce qui est lu d'un fichier pour le reconnaître : son début, puis des morceaux répartis jusqu'au bout.
const DEBUT: u64 = 1 << 20;
const MORCEAU: u64 = 4096;
const MORCEAUX: u64 = 64;

/// Les marques d'un GGUF fait ici : par qui (le champ standard, que Hugging Face montre) et par quelle version ; son original, et ce pour
/// quoi il est fait.
pub const FAIT_PAR: &str = "general.quantized_by";
pub const VERSION: &str = "axolithe.version";
pub const ORIGINAL: &str = "axolithe.original";
pub const ETAT: &str = "axolithe.etat";
pub const TAILLE: &str = "axolithe.go";
pub const CONTEXTE: &str = "axolithe.contexte";
/// (Le nom qu'elle avait au premier jour : les versions déjà faites la portent.)
pub const ETUDIEE: &str = "axolithe.mesuree";
pub const DEVINE: &str = "axolithe.devine";
pub const AUTRES: &str = "axolithe.autres";
pub const RECETTE: &str = "axolithe.recette";
pub const NUMERO: &str = "axolithe.recette_numero";

fn morceau(fichier: &mut File, place: u64, longueur: u64) -> io::Result<Vec<u8>> {
    let mut octets = Vec::new();
    fichier.seek(SeekFrom::Start(place))?;
    fichier.by_ref().take(longueur).read_to_end(&mut octets)?;
    Ok(octets)
}

/// L'empreinte des poids d'un modèle, tous ses fichiers compris, dans l'ordre : elle ne dépend pas de leurs noms.
pub fn empreinte(fichiers: &[impl AsRef<Path>]) -> io::Result<String> {
    let mut somme = Sha256::new();
    for chemin in fichiers {
        let mut fichier = File::open(chemin)?;
        let taille = fichier.metadata()?.len();
        somme.update(taille.to_le_bytes());
        somme.update(morceau(&mut fichier, 0, DEBUT)?);
        let reste = taille.saturating_sub(DEBUT);
        for rang in 1..=MORCEAUX {
            let place = DEBUT + (u128::from(reste) * u128::from(rang) / u128::from(MORCEAUX)) as u64;
            somme.update(morceau(&mut fichier, place.saturating_sub(MORCEAU), MORCEAU)?);
        }
    }
    Ok(hex::encode(&somme.finalize()[..16]))
}

/// La taille exacte et la date de chacun de ces fichiers, dans l'ordre. À prendre avant de convertir.
pub fn etat(fichiers: &[impl AsRef<Path>]) -> io::Result<String> {
    let mut somme = Sha256::new();
    for chemin in fichiers {
        let infos = fs::metadata(chemin)?;
        // (Avant 1970 : certains outils écrivent n'importe quelle date, et ce n'est pas une raison de ne pas convertir.)
        let (apres, date) = match infos.modified()?.duration_since(UNIX_EPOCH) {
            Ok(depuis) => (true, depuis),
            Err(avant) => (false, avant.duration()),
        };
        somme.update(infos.len().to_le_bytes());
        somme.update([u8::from(apres)]);
        somme.update(date.as_nanos().to_le_bytes());
    }
    Ok(hex::encode(&somme.finalize()[..16]))
}

/// Ce qu'un INT8 dit de son original : son empreinte et son état.
pub fn preuve(fichiers: &[impl AsRef<Path>]) -> io::Result<String> {
    Ok(format!("{}-{}", empreinte(fichiers)?, etat(fichiers)?))
}

fn nom_de(chemin: &Path) -> String {
    chemin.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Ce nom, ou le même suivi d'un numéro : le premier qui n'est pas pris, ou que `sien` reconnaît. Deux originaux ne partagent
/// ainsi jamais un fichier, et chacun retrouve toujours le sien.
pub fn place(voulu: PathBuf, sien: impl Fn(&Path) -> bool) -> PathBuf {
    let tige = voulu.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let genre = voulu.extension().unwrap_or_default().to_string_lossy().into_owned();
    let suivants = (2..1_000).map(|rang| voulu.with_file_name(format!("{tige}-{rang}.{genre}")));
    let mut places = std::iter::once(voulu.clone()).chain(suivants);
    let libre = places.find(|place| !place.exists() || sien(place));
    libre.unwrap_or(voulu)
}

/// Cet INT8 se dit-il d'un autre original que `premier` ? Un fichier qui ne le dit pas est cru sur son nom, pour servir ; jamais
/// pour effacer (`vient_de`).
pub fn d_un_autre(version: &Path, premier: &Path) -> bool {
    let dit = fichiers::entete(version).ok().and_then(|entete| {
        let dit = entete.origine.get("converted_from")?.as_str()?;
        Some(dit != nom_de(premier))
    });
    dit.unwrap_or(false)
}

/// Cet INT8 vient de ces originaux, tels qu'ils sont encore, et il est entier.
pub fn vient_de(version: &Path, originaux: &[PathBuf]) -> bool {
    let Ok(lue) = fichiers::entete(version) else {
        return false;
    };
    if fs::metadata(version).map_or(0, |infos| infos.len()) != lue.fin {
        return false;
    }
    let sienne = lue.origine.get("converted_print").and_then(Value::as_str);
    sienne.is_some_and(|sienne| preuve(originaux).is_ok_and(|preuve| preuve == sienne))
}

/// Pourquoi un original reste, alors qu'une version porte son nom, et quoi faire.
pub fn doute(version: &Path, original: &Path) -> Probleme {
    Probleme::new(Code::ConversionPasSaVersion)
        .avec("version", nom_de(version))
        .avec("fichier", nom_de(original))
}

/// Un GGUF fait ici : l'empreinte de son original, et ce pour quoi il est fait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marque {
    pub original: String,
    pub go: u64,
    pub contexte: u32,
    /// Ses bits ont été choisis d'après une étude.
    pub etudiee: bool,
    /// Ce qui devine ses mots suivants, s'il en a un, a sa place à côté d'elle.
    pub devine: bool,
    /// Ce que les autres programmes tenaient de la carte quand elle a été prévue, en Mio. Lu une fois, au début : coupée, elle se finit avec
    /// le même, et la même demande écrit le même fichier. Rien : faite avant la 0.7.379.
    pub autres: Option<u64>,
    /// La recette qu'elle a suivie d'un bout à l'autre ; rien : elle n'en porte pas le nom.
    pub recette: Option<Signature>,
}

/// Une recette (`lab::chat::notes::recette`), telle qu'une version la nomme. Son numéro ne se montre pas : il dit laquelle, plus tard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub nom: String,
    pub numero: u32,
}

/// La recette que ce GGUF dit avoir suivie, d'après ses métadonnées.
pub fn signature(dites: &Map<String, Value>) -> Option<Signature> {
    Some(Signature {
        nom: dites.get(RECETTE)?.as_str()?.to_string(),
        numero: u32::try_from(dites.get(NUMERO)?.as_u64()?).ok()?,
    })
}

/// La marque d'un GGUF entier ; rien s'il n'a pas été fait ici, ou s'il lui manque un bout.
pub fn marque(chemin: &Path) -> Option<Marque> {
    lire(&gguf::metadonnees_d_un_entier(chemin)?)
}

/// Celle d'un GGUF qui s'écrit encore : elle est au début de son en-tête.
pub fn marque_en_cours(chemin: &Path) -> Option<Marque> {
    lire(&gguf::entete(chemin, gguf::LIMITE_ENTETE)?.metadonnees)
}

fn lire(dites: &Map<String, Value>) -> Option<Marque> {
    Some(Marque {
        original: dites.get(ORIGINAL)?.as_str()?.to_string(),
        go: dites.get(TAILLE)?.as_u64()?,
        contexte: u32::try_from(dites.get(CONTEXTE)?.as_u64()?).ok()?,
        etudiee: dites.get(ETUDIEE)?.as_bool()?,
        // (Avant la 0.7.378, elle se gardait toujours, et ne se disait pas.)
        devine: dites.get(DEVINE).and_then(Value::as_bool).unwrap_or(true),
        autres: dites.get(AUTRES).and_then(Value::as_u64),
        recette: signature(dites),
    })
}

/// Ce GGUF, entier, porte-t-il cette marque ?
fn porte(chemin: &Path, cle: &str, valeur: &str) -> bool {
    let dites = gguf::metadonnees_d_un_entier(chemin);
    dites.is_some_and(|dites| dites.get(cle).and_then(Value::as_str) == Some(valeur))
}

/// Ce GGUF, entier, a-t-il été fait de cet original ?
pub fn fait_de(chemin: &Path, empreinte: &str) -> bool {
    porte(chemin, ORIGINAL, empreinte)
}

/// L'original de ce GGUF, entier, était-il dans cet état quand il en a été fait ?
pub fn dans_cet_etat(chemin: &Path, etat: &str) -> bool {
    porte(chemin, ETAT, etat)
}
