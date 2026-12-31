//! Ce qu'un fichier de modèle est, lu dans son en-tête et nulle part ailleurs : le format de ses poids (INT8,
//! FP8, BF16, un GGUF et ses blocs). La page « Modèles » montre une version par ce que son fichier dit, jamais
//! par son nom : un fichier trouvé dans le dossier des modèles, ou ajouté par l'utilisateur, n'a été décrit par
//! personne avant.
//!
//! Deux contenants. Un safetensors dit le type de chaque tenseur ; là où ses poids sont quantifiés, une note à
//! côté de chacun (`.comfy_quant`, quelques octets de JSON) dit comment, et le moteur lit cette même note. Le type
//! seul ne suffit pas : un fichier d'entiers de 8 bits tenait des poids de 4 bits (« asym_w4a8_int8 »). Un GGUF
//! dit le type des blocs de chaque tenseur ; le moteur déplie ceux qu'il connaît pour réécrire le fichier dans
//! son format.
//!
//! Qu'une famille prenne un format, c'est elle qui le dit (`reads` de son composant), pas le fichier ; ce qui
//! distingue ses fichiers des autres aussi (`fingerprint`, sinon `signature`).

mod reecrits;

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use serde_json::{Map, Value, json};

pub use self::reecrits::octets_reecrits;
use crate::etroits;
use crate::gguf::lecteur::{Curseur, Faute, TABLEAU, TEXTE, largeur};
use crate::rangement;
use crate::torchao;
use crate::workflows::liste_de;

/// Les types de blocs GGUF que le moteur déplie, par leur numéro dans le fichier.
pub const GGUF_LUS: [(u32, &str); 13] = [
    (0, "F32"),
    (1, "F16"),
    (30, "BF16"),
    (2, "Q4_0"),
    (3, "Q4_1"),
    (6, "Q5_0"),
    (7, "Q5_1"),
    (8, "Q8_0"),
    (10, "Q2_K"),
    (11, "Q3_K"),
    (12, "Q4_K"),
    (13, "Q5_K"),
    (14, "Q6_K"),
];
/// Ceux qui existent et qu'il ne déplie pas : nommés dans un refus.
pub const GGUF_NON_LUS: [(u32, &str); 13] = [
    (9, "Q8_1"),
    (15, "Q8_K"),
    (16, "IQ2_XXS"),
    (17, "IQ2_XS"),
    (18, "IQ3_XXS"),
    (19, "IQ1_S"),
    (20, "IQ4_NL"),
    (21, "IQ3_S"),
    (22, "IQ2_S"),
    (23, "IQ4_XS"),
    (29, "IQ1_M"),
    (34, "TQ1_0"),
    (35, "TQ2_0"),
];

/// Les valeurs d'un bloc et ses octets, pour la part de chaque type dans un fichier.
fn bloc(genre: &str) -> Option<(u128, u128)> {
    Some(match genre {
        "F32" => (1, 4),
        "F16" | "BF16" => (1, 2),
        "Q4_0" => (32, 18),
        "Q4_1" => (32, 20),
        "Q5_0" => (32, 22),
        "Q5_1" => (32, 24),
        "Q8_0" => (32, 34),
        "Q2_K" => (256, 84),
        "Q3_K" => (256, 110),
        "Q4_K" => (256, 144),
        "Q5_K" => (256, 176),
        "Q6_K" => (256, 210),
        _ => return None,
    })
}

/// Ce que la page appelle le type d'un tenseur safetensors.
fn simple(genre: &str) -> Option<&'static str> {
    Some(match genre {
        "I8" => "INT8",
        "F8_E4M3" | "F8_E5M2" => "FP8",
        "BF16" => "BF16",
        "F16" => "FP16",
        "F32" => "FP32",
        _ => return None,
    })
}

/// La façon dont une note dit ses poids quantifiés ; une autre est montrée telle que la note l'écrit.
fn note_connue(schema: &str) -> Option<&'static str> {
    Some(match schema {
        "int8_tensorwise" => "INT8",
        "float8_e4m3fn" | "float8_e5m2" => "FP8",
        "asym_w4a8_int8" => "W4A8",
        "nvfp4" => "NVFP4",
        "mxfp8" => "MXFP8",
        _ => return None,
    })
}

/// Les formats que le moteur lit tels quels (`runner/models/precision.py`), quel que soit le modèle.
pub const LUS: [&str; 7] = ["INT8", "W4A8", "W6A8", "FP8", "BF16", "FP16", "FP32"];

const PLUS_LONG_ENTETE: u64 = 256 * 1024 * 1024;

/// Un fichier refusé : la phrase de l'ancien code (anglaise, elle n'était montrée qu'au journal et aux essais).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refus(pub String);

impl std::fmt::Display for Refus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refus {}

fn refus(texte: impl Into<String>) -> Refus {
    Refus(texte.into())
}

/// Un tenseur lu : son type, sa forme (ordre de PyTorch), ses octets, où ils commencent (safetensors), et dans lequel des
/// fichiers de son modèle.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Tenseur {
    pub genre: String,
    pub forme: Value,
    pub octets: u64,
    pub debut: u64,
    pub piece: usize,
}

/// Les formes des tenseurs par leur nom, dans l'ordre du fichier.
type Tenseurs = Map<String, Value>;
/// Les tenseurs lus, dans l'ordre du fichier.
pub(crate) type Liste = Vec<(String, Tenseur)>;

/// Un même nom deux fois : le dernier, à la place du premier.
fn tenseurs_vers_liste(tenseurs: Vec<(String, Tenseur)>) -> Liste {
    let mut liste: Liste = Vec::new();
    let mut rangs: HashMap<String, usize> = HashMap::new();
    for (nom, tenseur) in tenseurs {
        match rangs.get(&nom) {
            Some(rang) => liste[*rang].1 = tenseur,
            None => {
                rangs.insert(nom.clone(), liste.len());
                liste.push((nom, tenseur));
            }
        }
    }
    liste
}

/// L'en-tête d'un safetensors, ou de tous les fichiers d'un même modèle.
pub(crate) struct Entete {
    pub tenseurs: Liste,
    /// Où finit son dernier poids : la taille du fichier entier.
    pub fin: u64,
    /// Ce que le fichier dit de lui (`__metadata__`), textes courts.
    metadonnees: Map<String, Value>,
    /// Ce qu'une conversion y a écrit de son original (`converted_…`).
    pub origine: Map<String, Value>,
    /// Ce qu'il y note de ses couches (`couches_de`).
    couches: Map<String, Value>,
}

fn safetensors(fichier: &mut File) -> Result<Entete, Refus> {
    let mut prefixe = [0u8; 8];
    fichier.seek(SeekFrom::Start(0)).map_err(|e| refus(e.to_string()))?;
    let lus = lire_tout(fichier, &mut prefixe).map_err(|e| refus(e.to_string()))?;
    let longueur = if lus == 8 { u64::from_le_bytes(prefixe) } else { 0 };
    if !(2..=PLUS_LONG_ENTETE).contains(&longueur) {
        return Err(refus("Invalid safetensors header size"));
    }
    let mut octets = vec![0u8; usize::try_from(longueur).map_err(|_| refus("Invalid safetensors header size"))?];
    let lus = lire_tout(fichier, &mut octets).map_err(|e| refus(e.to_string()))?;
    if lus != octets.len() {
        return Err(refus("Incomplete safetensors header"));
    }
    let entete: Value = serde_json::from_slice(&octets).map_err(|_| refus("Invalid safetensors header JSON"))?;
    let Value::Object(entete) = entete else {
        return Err(refus("Invalid safetensors header"));
    };
    let fins = entete
        .values()
        .filter_map(|tenseur| tenseur.pointer("/data_offsets/1")?.as_u64());
    let fin = fins.max().unwrap_or(0).saturating_add(8 + longueur);
    let mut entete = torchao::arranger(entete).map_err(refus)?;
    etroits::deplier(&mut entete);
    let metadonnees: Map<String, Value> = entete
        .get("__metadata__")
        .and_then(Value::as_object)
        .map(|dit| {
            dit.iter()
                .filter(|(_, valeur)| valeur.as_str().is_some_and(|texte| texte.encode_utf16().count() <= 256))
                .take(64)
                .map(|(cle, valeur)| (cle.clone(), valeur.clone()))
                .collect()
        })
        .unwrap_or_default();
    let dit = entete.get("__metadata__").and_then(Value::as_object);
    let origine = dit
        .into_iter()
        .flatten()
        .filter(|(cle, _)| cle.starts_with("converted_"));
    let origine = origine.map(|(cle, valeur)| (cle.clone(), valeur.clone())).collect();
    let couches = couches_de(&entete);
    let mut tenseurs = Vec::new();
    for (nom, tenseur) in &entete {
        if nom == "__metadata__" {
            continue;
        }
        let invalide = || refus(format!("Invalid safetensors header tensor: {nom}"));
        let positions = tenseur.get("data_offsets").and_then(Value::as_array);
        let (de, a) = match positions.map(|positions| (positions.first(), positions.get(1))) {
            Some((Some(de), Some(a))) => (de.as_f64(), a.as_f64()),
            _ => (None, None),
        };
        let genre = tenseur.get("dtype").and_then(Value::as_str);
        let forme = tenseur.get("shape").filter(|forme| forme.is_array());
        let (Some(genre), Some(forme), Some(de), Some(a)) = (genre, forme, de, a) else {
            return Err(invalide());
        };
        if a < de || de < 0.0 {
            return Err(invalide());
        }
        tenseurs.push((
            nom.clone(),
            Tenseur {
                genre: genre.to_string(),
                forme: forme.clone(),
                octets: (a - de) as u64,
                debut: (8 + longueur).saturating_add(de as u64),
                piece: 0,
            },
        ));
    }
    Ok(Entete {
        tenseurs: tenseurs_vers_liste(tenseurs),
        fin,
        metadonnees,
        origine,
        couches,
    })
}

/// L'en-tête du safetensors à `chemin`.
pub(crate) fn entete(chemin: &Path) -> Result<Entete, Refus> {
    safetensors(&mut File::open(chemin).map_err(|e| refus(e.to_string()))?)
}

/// Les en-têtes des fichiers d'un même modèle n'en font qu'un. Un poids que deux d'entre eux tiennent est refusé : rien ne dit
/// lequel est le bon.
fn reunis(fichiers: &mut [File], lire: impl Fn(&mut File) -> Result<Entete, Refus>) -> Result<Entete, Refus> {
    let mut tout: Option<Entete> = None;
    for (piece, fichier) in fichiers.iter_mut().enumerate() {
        let mut sien = lire(fichier)?;
        sien.tenseurs.iter_mut().for_each(|(_, tenseur)| tenseur.piece = piece);
        let Some(tout) = &mut tout else {
            tout = Some(sien);
            continue;
        };
        tout.tenseurs.append(&mut sien.tenseurs);
        for (cle, valeur) in sien.metadonnees {
            tout.metadonnees.entry(cle).or_insert(valeur);
        }
        tout.couches.append(&mut sien.couches);
    }
    let tout = tout.ok_or_else(|| refus("No model file"))?;
    let mut vus = HashSet::new();
    match tout.tenseurs.iter().find(|(nom, _)| !vus.insert(nom.as_str())) {
        Some((nom, _)) => Err(refus(format!("Duplicate tensor: {nom}"))),
        None => Ok(tout),
    }
}

/// Ouvre les fichiers d'un modèle, et dit si ce sont des GGUF : son premier le dit pour tous.
fn ouvrir(chemins: &[impl AsRef<Path>]) -> Result<(Vec<File>, bool), Refus> {
    let ouvrir = |chemin: &_| File::open(AsRef::<Path>::as_ref(chemin)).map_err(|e| refus(e.to_string()));
    let mut fichiers: Vec<File> = chemins.iter().map(ouvrir).collect::<Result<_, _>>()?;
    let mut magie = [0u8; 4];
    let lus = match fichiers.first_mut() {
        Some(premier) => lire_tout(premier, &mut magie).map_err(|e| refus(e.to_string()))?,
        None => 0,
    };
    Ok((fichiers, lus == 4 && &magie == b"GGUF"))
}

/// Un GGUF ne dit rien de lui-même ici.
fn entete_gguf(fichier: &mut File) -> Result<Entete, Refus> {
    Ok(Entete {
        tenseurs: tenseurs_vers_liste(gguf(fichier)?),
        fin: 0,
        metadonnees: Map::new(),
        origine: Map::new(),
        couches: Map::new(),
    })
}

fn lire_tout(fichier: &mut File, tampon: &mut [u8]) -> io::Result<usize> {
    let mut lus = 0;
    while lus < tampon.len() {
        match fichier.read(&mut tampon[lus..])? {
            0 => break,
            n => lus += n,
        }
    }
    Ok(lus)
}

/// L'en-tête d'un GGUF : ses tenseurs, chacun avec le type de ses blocs. Lu de plus en plus loin.
fn gguf(fichier: &mut File) -> Result<Vec<(String, Tenseur)>, Refus> {
    let mut taille = 4 * 1024 * 1024u64;
    while taille <= PLUS_LONG_ENTETE {
        let octets = crate::gguf::lire_debut(fichier, taille).map_err(|e| refus(e.to_string()))?;
        let entier = (octets.len() as u64) < taille;
        match tenseurs_gguf(&octets) {
            Ok(tenseurs) => return Ok(tenseurs),
            // Au-delà de ce qui a été lu : la suite du fichier, sauf s'il a été lu en entier.
            Err(Lecture::Coupe) if entier => return Err(refus("Incomplete GGUF header")),
            Err(Lecture::Coupe) => taille *= 4,
            Err(Lecture::Refus(refus)) => return Err(refus),
        }
    }
    Err(refus("GGUF header too long"))
}

enum Lecture {
    Coupe,
    Refus(Refus),
}

fn tenseurs_gguf(octets: &[u8]) -> Result<Vec<(String, Tenseur)>, Lecture> {
    let mut curseur = Curseur::new(octets, 4);
    // Tout ce qui dépasse est une coupure ; un nombre au-delà de 2⁵³ dit l'en-tête invalide.
    curseur.strict = false;
    let faute = |faute: Faute, texte: &str| match faute {
        Faute::Coupe => Lecture::Coupe,
        Faute::Invalide => Lecture::Refus(refus(texte)),
    };
    let entete = |faute: Faute| match faute {
        Faute::Coupe => Lecture::Coupe,
        Faute::Invalide => Lecture::Refus(refus("Invalid GGUF header")),
    };
    let texte = |curseur: &mut Curseur<'_>| -> Result<String, Lecture> {
        let longueur = curseur.u64().map_err(entete)?;
        if longueur > 1 << 24 {
            return Err(Lecture::Refus(refus("Invalid GGUF text length")));
        }
        let morceau = curseur.morceau(longueur).map_err(|f| faute(f, ""))?;
        Ok(String::from_utf8_lossy(morceau).into_owned())
    };
    fn sauter(curseur: &mut Curseur<'_>, genre: u32, profondeur: u32) -> Result<(), Lecture> {
        let coupe = |_| Lecture::Coupe;
        if let Some(taille) = largeur(genre) {
            return curseur.avancer(taille).map(|_| ()).map_err(coupe);
        }
        if genre == TEXTE {
            let longueur = curseur.u64().map_err(|faute| match faute {
                Faute::Coupe => Lecture::Coupe,
                Faute::Invalide => Lecture::Refus(refus("Invalid GGUF header")),
            })?;
            if longueur > 1 << 24 {
                return Err(Lecture::Refus(refus("Invalid GGUF text length")));
            }
            return curseur.avancer(longueur).map(|_| ()).map_err(coupe);
        }
        if genre != TABLEAU || profondeur > 3 {
            return Err(Lecture::Refus(refus(format!("Unknown GGUF metadata type {genre}"))));
        }
        let interieur = curseur.u32().map_err(coupe)?;
        let nombre = curseur.u64().map_err(|faute| match faute {
            Faute::Coupe => Lecture::Coupe,
            Faute::Invalide => Lecture::Refus(refus("Invalid GGUF header")),
        })?;
        match largeur(interieur) {
            Some(taille) => curseur.sauter(taille, nombre).map_err(coupe),
            None => {
                for _ in 0..nombre {
                    sauter(curseur, interieur, profondeur + 1)?;
                }
                Ok(())
            }
        }
    }
    let version = curseur.u32().map_err(entete)?;
    let nombre = curseur.u64().map_err(entete)?;
    let paires = curseur.u64().map_err(entete)?;
    if !matches!(version, 2 | 3) || nombre > 1 << 20 || paires > 1 << 20 {
        return Err(Lecture::Refus(refus(format!("Unsupported GGUF version {version}"))));
    }
    for _ in 0..paires {
        texte(&mut curseur)?;
        let genre = curseur.u32().map_err(entete)?;
        sauter(&mut curseur, genre, 0)?;
    }
    let mut tenseurs = Vec::new();
    for _ in 0..nombre {
        let nom = texte(&mut curseur)?;
        let dimensions = curseur.u32().map_err(entete)?;
        if dimensions > 8 {
            return Err(Lecture::Refus(refus(format!("Invalid GGUF tensor: {nom}"))));
        }
        let mut forme = Vec::new();
        for _ in 0..dimensions {
            forme.insert(0, curseur.u64().map_err(entete)?);
        }
        let genre_numero = curseur.u32().map_err(entete)?;
        curseur.avancer(8).map_err(entete)?;
        let genre = nom_du_type(genre_numero);
        let valeurs = forme
            .iter()
            .fold(1u128, |total, &taille| total.saturating_mul(u128::from(taille)));
        let octets = match bloc(&genre) {
            Some((valeurs_par_bloc, octets_par_bloc)) => {
                valeurs.div_ceil(valeurs_par_bloc).saturating_mul(octets_par_bloc)
            }
            None => valeurs,
        };
        tenseurs.push((
            nom,
            Tenseur {
                genre,
                forme: json!(forme),
                octets: u64::try_from(octets).unwrap_or(u64::MAX),
                debut: 0,
                piece: 0,
            },
        ));
    }
    Ok(tenseurs)
}

pub(crate) fn nom_du_type(numero: u32) -> String {
    GGUF_LUS
        .iter()
        .chain(GGUF_NON_LUS.iter())
        .find(|(sien, _)| *sien == numero)
        .map(|(_, nom)| (*nom).to_string())
        .unwrap_or_else(|| format!("type {numero}"))
}

/// Les octets de chaque type dans un fichier, la plus grande part d'abord.
fn parts(tenseurs: &[(String, Tenseur)], ecarte: impl Fn(&str) -> bool) -> Vec<(String, u64)> {
    let mut tenues: Vec<(String, u64)> = Vec::new();
    let mut rangs: HashMap<&str, usize> = HashMap::new();
    for (nom, tenseur) in tenseurs {
        if ecarte(nom) {
            continue;
        }
        let rang = *rangs.entry(&tenseur.genre).or_insert_with(|| {
            tenues.push((tenseur.genre.clone(), 0));
            tenues.len() - 1
        });
        tenues[rang].1 = tenues[rang].1.saturating_add(tenseur.octets);
    }
    // Tri stable : à parts égales, l'ordre du fichier.
    tenues.sort_by_key(|(_, octets)| std::cmp::Reverse(*octets));
    tenues
}

/// Comment un safetensors range ses poids : la part de chaque type, la note du plus gros, et le format qui s'en déduit.
struct Quantifie {
    parts: Vec<(String, u64)>,
    note: Option<Value>,
    schema: String,
    format: String,
}

/// Le format d'un fichier qui a des poids de 4 ou 6 bits, quoi que disent ses autres couches : c'est ce que le moteur
/// doit savoir lire. « W4A8 » dès qu'une couche est en 4 bits. Des codes décalés (`.weight_correction`) ou des pas écrits en
/// entiers, comme dans un fichier public de Qwen-Image-Edit, ne sont pas lus.
fn serres(tenseurs: &[(String, Tenseur)]) -> Option<&'static str> {
    let tient = |fin: &str| tenseurs.iter().any(|(nom, _)| nom.ends_with(fin));
    if !tient(etroits::PAS) {
        return None;
    }
    let pas_entiers = tenseurs
        .iter()
        .any(|(nom, tenseur)| nom.ends_with(etroits::PAS) && !matches!(tenseur.genre.as_str(), "F8_E4M3" | "F32"));
    Some(if tient(".weight_correction") || pas_entiers {
        "W4A8 non lu"
    } else if tient(etroits::NIVEAUX) {
        "W4A8"
    } else {
        "W6A8"
    })
}

/// `couches` : les notes de l'en-tête ; `lire` : celle rangée à côté d'un poids.
fn quantifie(
    tenseurs: &[(String, Tenseur)],
    couches: &Map<String, Value>,
    mut lire: impl FnMut(&Tenseur) -> Option<Value>,
) -> Quantifie {
    // La note d'un poids quantifié n'est pas un poids.
    let parts = parts(tenseurs, |nom| nom.ends_with(".comfy_quant"));
    let principal = parts.first().map(|(genre, _)| genre.clone()).unwrap_or_default();
    let par_nom: HashMap<&str, &Tenseur> = tenseurs.iter().map(|(nom, t)| (nom.as_str(), t)).collect();
    let a_cote = |couche: &str| par_nom.get(format!("{couche}.comfy_quant").as_str()).copied();
    // La note du plus gros poids du type qui tient le plus d'octets.
    let mut notes: Vec<(&str, u64)> = tenseurs
        .iter()
        .filter(|(_, tenseur)| tenseur.genre == principal)
        .filter_map(|(nom, tenseur)| Some((nom.strip_suffix(".weight")?, tenseur.octets)))
        .filter(|(couche, _)| a_cote(couche).is_some() || couches.contains_key(*couche))
        .collect();
    notes.sort_by_key(|(_, octets)| std::cmp::Reverse(*octets));
    let note = notes.first().and_then(|(couche, _)| match a_cote(couche) {
        Some(note) => lire(note),
        None => couches.get(*couche).cloned(),
    });
    let schema: String = note
        .as_ref()
        .and_then(|note| note.get("format"))
        .and_then(Value::as_str)
        .map(|format| tronquer_utf16(format, 64))
        .unwrap_or_default();
    let format = if let Some(serre) = serres(tenseurs) {
        serre.to_string()
    } else if schema.is_empty() {
        simple(&principal).map_or(principal, str::to_string)
    } else {
        note_connue(&schema).map_or_else(|| schema.to_uppercase(), str::to_string)
    };
    Quantifie {
        parts,
        note,
        schema,
        format,
    }
}

/// Le format d'un en-tête d'essai, dont chaque note rangée à côté d'un poids est `note`.
#[cfg(test)]
pub(crate) fn format_d_un_entete(entete: &Map<String, Value>, note: Option<&Value>) -> String {
    let tenseurs: Liste = entete
        .iter()
        .filter(|(nom, _)| nom.as_str() != "__metadata__")
        .map(|(nom, tenseur)| {
            let genre = tenseur["dtype"].as_str().unwrap().to_string();
            let nombres: u64 = tenseur["shape"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_u64)
                .product();
            let octets = nombres * crate::registre::octets_par_element(&genre).unwrap() as u64;
            let forme = tenseur["shape"].clone();
            (
                nom.clone(),
                Tenseur {
                    genre,
                    forme,
                    octets,
                    debut: 0,
                    piece: 0,
                },
            )
        })
        .collect();
    quantifie(&tenseurs, &couches_de(entete), |_| note.cloned()).format
}

/// Les notes qu'un en-tête garde sur ses couches (`_quantization_metadata`), quand il n'en range pas une à côté de chaque
/// poids : le moteur lit les deux (`runner/models/precision.py`).
fn couches_de(entete: &Map<String, Value>) -> Map<String, Value> {
    entete
        .get("__metadata__")
        .and_then(|dit| dit.get("_quantization_metadata"))
        .and_then(Value::as_str)
        .and_then(|note| serde_json::from_str::<Value>(note).ok())
        .and_then(|note| note.get("layers").and_then(Value::as_object).cloned())
        .unwrap_or_default()
}

/// Ce que le fichier à `chemin` est (`describeModelFile`), dans la forme JSON que lisent la page et les familles :
/// `{ container, format, kinds, tensors }`, et `scheme`, `rotated` (safetensors), `unread` (GGUF), `shapes` et
/// `metadata` avec `formes`.
pub fn decrire(chemin: &Path, formes: bool) -> Result<Value, Refus> {
    decrire_tous(&[chemin], formes)
}

/// La même chose d'un modèle en plusieurs fichiers (`reunis::Modele::fichiers`), comme s'il n'en faisait qu'un.
pub fn decrire_tous(chemins: &[impl AsRef<Path>], formes: bool) -> Result<Value, Refus> {
    let (mut fichiers, blocs) = ouvrir(chemins)?;
    let nommes = |tenseurs: &[(String, Tenseur)], metadonnees: Map<String, Value>, objet: &mut Map<String, Value>| {
        if formes {
            let formes: Tenseurs = tenseurs.iter().map(|(nom, t)| (nom.clone(), t.forme.clone())).collect();
            objet.insert("shapes".into(), Value::Object(formes));
            objet.insert("metadata".into(), Value::Object(metadonnees));
        }
    };
    let genres = |parts: &[(String, u64)]| {
        json!(
            parts
                .iter()
                .map(|(genre, octets)| json!([genre, octets]))
                .collect::<Vec<_>>()
        )
    };
    if blocs {
        let Entete { tenseurs, .. } = reunis(&mut fichiers, entete_gguf)?;
        let parts = parts(&tenseurs, |_| false);
        let principal = parts.first().map(|(genre, _)| genre.as_str()).unwrap_or_default();
        let court = principal
            .strip_suffix("_0")
            .or_else(|| principal.strip_suffix("_K"))
            .unwrap_or(principal);
        let non_lus: Vec<&str> = parts
            .iter()
            .map(|(genre, _)| genre.as_str())
            .filter(|genre| !GGUF_LUS.iter().any(|(_, lu)| lu == genre))
            .collect();
        let mut objet = Map::new();
        objet.insert("container".into(), json!("gguf"));
        objet.insert("format".into(), json!(format!("GGUF {court}").trim()));
        objet.insert("kinds".into(), genres(&parts));
        objet.insert("tensors".into(), json!(tenseurs.len()));
        objet.insert("unread".into(), json!(non_lus));
        // Un GGUF ne dit rien de lui-même ici : \`metadata\` est un objet vide.
        nommes(&tenseurs, Map::new(), &mut objet);
        return Ok(Value::Object(objet));
    }
    let Entete {
        tenseurs,
        metadonnees,
        couches,
        ..
    } = reunis(&mut fichiers, safetensors)?;
    if tenseurs.is_empty() {
        return Err(refus("Safetensors header contains no tensors"));
    }
    let Quantifie {
        parts,
        note,
        schema,
        format,
    } = quantifie(&tenseurs, &couches, |note| {
        lire_note(fichiers.get_mut(note.piece)?, note)
    });
    let mut objet = Map::new();
    objet.insert("container".into(), json!("safetensors"));
    objet.insert("format".into(), json!(format));
    objet.insert("scheme".into(), json!(schema));
    objet.insert(
        "rotated".into(),
        json!(note.as_ref().and_then(|note| note.get("convrot")) == Some(&Value::Bool(true))),
    );
    objet.insert("kinds".into(), genres(&parts));
    objet.insert("tensors".into(), json!(tenseurs.len()));
    nommes(&tenseurs, metadonnees, &mut objet);
    Ok(Value::Object(objet))
}

/// Un tenseur avant et après la conversion en INT8 : ses octets, et si elle le réécrit en entiers de 8 bits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Converti {
    pub nom: String,
    pub forme: Vec<u64>,
    pub avant: u64,
    pub apres: u64,
    pub en_entiers: bool,
}

/// Ce que la conversion en INT8 (`runner/convert.py`) fait de chaque tenseur, compté dans l'en-tête comme elle le fait :
/// les matrices réécrites en entiers de 8 bits, avec leur échelle et leur note, les autres tenseurs en blocs d'un GGUF en
/// 16 bits, le reste tel quel. D'un GGUF, les matrices quantifiées ; d'un original en 16 ou 32 bits, celles de ses blocs
/// (`matrices_des_blocs`). Dans l'ordre où elle les écrit. Rien pour un fichier illisible, ni pour un safetensors qui n'est
/// pas un tel original.
pub fn convertis(chemins: &[impl AsRef<Path>]) -> Option<Vec<Converti>> {
    const NOTE: u64 = 72;
    let (mut fichiers, gguf_) = ouvrir(chemins).ok()?;
    let lire: fn(&mut File) -> Result<Entete, Refus> = if gguf_ { entete_gguf } else { safetensors };
    let mut tenseurs = reunis(&mut fichiers, lire).ok()?.tenseurs;
    tenseurs.sort_by_key(|(_, tenseur)| (tenseur.piece, tenseur.debut));
    let blocs = if gguf_ {
        None
    } else {
        Some(matrices_des_blocs(&tenseurs)?)
    };
    let un = |(nom, tenseur): &(String, Tenseur)| {
        let forme = tailles(tenseur);
        let valeurs = forme.iter().fold(1u64, |total, taille| total.saturating_mul(*taille));
        let choisi = match &blocs {
            Some(blocs) => blocs.contains(nom.as_str()),
            None => !plain(&tenseur.genre) && lignes_tournees(nom, &forme),
        };
        let (apres, en_entiers) = match forme.as_slice() {
            [lignes, _] if choisi => {
                let echelle = lignes.saturating_mul(4).saturating_add(NOTE);
                (valeurs.saturating_add(echelle), true)
            }
            _ if gguf_ && !plain(&tenseur.genre) => (valeurs.saturating_mul(2), false),
            _ => (tenseur.octets, false),
        };
        Converti {
            nom: nom.clone(),
            avant: tenseur.octets,
            forme,
            apres,
            en_entiers,
        }
    };
    Some(tenseurs.iter().map(un).collect())
}

/// Ce qu'écrit la conversion en INT8, en octets (`convertis`).
pub fn octets_convertis(chemins: &[impl AsRef<Path>]) -> Option<u64> {
    let tenseurs = convertis(chemins)?;
    Some(tenseurs.iter().fold(0u64, |total, un| total.saturating_add(un.apres)))
}

/// La largeur d'un groupe de ConvRot (`GROUP` de `runner/convert.py`).
const GROUPE: u64 = 256;

fn plain(genre: &str) -> bool {
    matches!(genre, "F32" | "F16" | "BF16")
}

pub(crate) fn tailles(tenseur: &Tenseur) -> Vec<u64> {
    tenseur
        .forme
        .as_array()
        .map(|tailles| tailles.iter().filter_map(Value::as_u64).collect())
        .unwrap_or_default()
}

/// Une matrice dont les lignes sont un multiple du groupe.
fn lignes_tournees(nom: &str, forme: &[u64]) -> bool {
    matches!(forme, [_, colonnes] if nom.ends_with(".weight") && colonnes % GROUPE == 0)
}

/// Les matrices qu'un original en 16 ou 32 bits verrait réécrites, choisies comme `_original` de `runner/convert.py` :
/// d'au moins 256 de côté, et semblables (même nom aux numéros près, même forme) dans trois blocs au moins. Rien pour un
/// fichier qui stocke déjà des poids quantifiés, ni quand aucune couche n'est à écrire.
fn matrices_des_blocs(tenseurs: &[(String, Tenseur)]) -> Option<HashSet<&str>> {
    const BLOCS: usize = 3;
    if tenseurs.iter().any(|(nom, tenseur)| {
        nom.ends_with(".comfy_quant") && tenseur.genre == "U8"
            || matches!(tenseur.genre.as_str(), "I8" | "F8_E4M3" | "F8_E5M2")
    }) {
        return None;
    }
    let numeros = regex::Regex::new(r"\d+").ok()?;
    let mut sortes: HashMap<(String, Vec<u64>), Vec<&str>> = HashMap::new();
    for (nom, tenseur) in tenseurs {
        let forme = tailles(tenseur);
        if plain(&tenseur.genre) && lignes_tournees(nom, &forme) && forme.iter().all(|taille| *taille >= GROUPE) {
            let sorte = (numeros.replace_all(nom, "#").into_owned(), forme);
            sortes.entry(sorte).or_default().push(nom);
        }
    }
    let choisies: HashSet<&str> = sortes
        .into_values()
        .filter(|noms| noms.len() >= BLOCS)
        .flatten()
        .collect();
    (!choisies.is_empty()).then_some(choisies)
}

/// Les `longueur` premières unités UTF-16 d'un texte (comme `slice` de JavaScript), sans couper un caractère.
fn tronquer_utf16(texte: &str, longueur: usize) -> String {
    let mut compte = 0;
    texte
        .chars()
        .take_while(|caractere| {
            compte += caractere.len_utf16();
            compte <= longueur
        })
        .collect()
}

/// La note d'un poids quantifié (son JSON), ou rien.
fn lire_note(fichier: &mut File, note: &Tenseur) -> Option<Value> {
    if !(2..=65536).contains(&note.octets) {
        return None;
    }
    let mut octets = vec![0u8; usize::try_from(note.octets).ok()?];
    fichier.seek(SeekFrom::Start(note.debut)).ok()?;
    let lus = lire_tout(fichier, &mut octets).ok()?;
    octets.truncate(lus);
    serde_json::from_slice(&octets).ok()
}

/// Le composant d'une famille dont les fichiers sont ses versions (celui qui dit les formats qu'il lit) :
/// `(rôle, spec)`, ou rien.
pub fn composant_des_versions(manifeste: &Value) -> Option<(&str, &Value)> {
    manifeste
        .get("components")?
        .as_object()?
        .iter()
        .find(|(_, spec)| spec.get("reads").is_some_and(Value::is_array))
        .map(|(role, spec)| (role.as_str(), spec))
}

/// Une recette du modèle est en deux fichiers dont aucun ne sert sans l'autre : le rôle du second, et ce qui l'annonce
/// (`companion`). Un second facultatif (`required` faux) n'en fait pas une paire.
pub fn seconds_requis(manifeste: &Value) -> impl Iterator<Item = (&str, &Value)> {
    let recettes = composant_des_versions(manifeste).and_then(|(_, spec)| spec.get("recipes"));
    liste_de(recettes).iter().filter_map(|recette| {
        let role = recette.get("companion")?.get("role")?.as_str()?;
        let requis = manifeste.get("components")?.get(role)?.get("required") == Some(&Value::Bool(true));
        requis.then_some((role, recette))
    })
}

/// Un fichier de ce rôle ne sert-il qu'avec celui d'un autre ? Aucun autre fichier, trouvé seul, n'en tient alors lieu.
pub fn va_par_deux(manifeste: &Value, role: &str) -> bool {
    let premier = composant_des_versions(manifeste).is_some_and(|(sien, _)| sien == role);
    seconds_requis(manifeste).any(|(second, _)| premier || second == role)
}

/// Les tenseurs (`formes` : leur forme par nom) sont-ils ce que `entrees` décrit, sous les noms que `spec` leur donne
/// (`rangement`) ? Rien de décrit ne reconnaît rien.
pub fn correspond(spec: &Value, formes: Option<&Value>, entrees: Option<&Value>) -> bool {
    let (Some(spec), Some(Value::Object(formes))) = (spec.as_object(), formes) else {
        return false;
    };
    !liste_de(entrees).is_empty()
        && rangement::renommes(spec, formes).is_some_and(|formes| rangement::manque(&formes, entrees).is_none())
}

/// Les familles dont un fichier est une version (leurs noms), par ce qu'il tient : une, ou aucune.
pub fn familles_de(decrit: &Value, manifestes: &Map<String, Value>) -> Vec<String> {
    manifestes
        .values()
        .filter(|manifeste| {
            composant_des_versions(manifeste).is_some_and(|(_, spec)| {
                let reconnait = spec.get("fingerprint").or_else(|| spec.get("signature"));
                correspond(spec, decrit.get("shapes"), reconnait)
            })
        })
        .filter_map(|manifeste| manifeste.get("family").cloned())
        .map(|famille| famille.as_str().map_or_else(|| famille.to_string(), str::to_string))
        .collect()
}

/// Comment une famille prend un fichier de son modèle : `{"how":"direct"}`, `{"how":"convert"}` (un GGUF que le
/// moteur déplie et réécrit en INT8), ou `{"how":"refused","reason":…}`.
pub fn prise(spec: &Value, decrit: &Value) -> Value {
    let lit = |format: &str| {
        spec.get("reads")
            .and_then(Value::as_array)
            .is_some_and(|formats| formats.iter().any(|lu| lu.as_str() == Some(format)))
    };
    let format = decrit.get("format").and_then(Value::as_str).unwrap_or_default();
    if decrit.get("container").and_then(Value::as_str) == Some("gguf") {
        let non_lus: Vec<&str> = decrit
            .get("unread")
            .and_then(Value::as_array)
            .map(|liste| liste.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        if !non_lus.is_empty() {
            return json!({ "how": "refused", "reason": non_lus.join(", ") });
        }
        return if lit("INT8") {
            json!({ "how": "convert" })
        } else {
            json!({ "how": "refused", "reason": format })
        };
    }
    if lit(format) && decrit.get("format").is_some() {
        json!({ "how": "direct" })
    } else {
        json!({ "how": "refused", "reason": format })
    }
}

/// Un original en 16 ou 32 bits, d'après son fichier seul.
pub fn original(decrit: &Value) -> bool {
    decrit.get("container").and_then(Value::as_str) == Some("safetensors")
        && matches!(
            decrit.get("format").and_then(Value::as_str),
            Some("BF16" | "FP16" | "FP32")
        )
}

/// La famille calcule-t-elle avec un fichier en INT8, celui qu'une conversion écrit ?
pub fn lit_l_int8(spec: &Value) -> bool {
    spec.get("reads")
        .and_then(Value::as_array)
        .is_some_and(|formats| formats.iter().any(|lu| lu.as_str() == Some("INT8")))
}

#[cfg(test)]
mod essais;
