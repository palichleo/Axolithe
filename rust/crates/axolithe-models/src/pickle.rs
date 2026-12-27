//! Ce qu'un fichier `.pth` tient, lu sans rien exécuter de ce qu'il contient.
//!
//! Un `.pth` est un « pickle » de Python : une suite d'instructions qui fabriquent des objets, et qui peuvent en
//! appeler n'importe lequel (c'est ainsi qu'un tel fichier cache un programme). Celles-ci sont suivies ici sur des
//! valeurs inertes : des nombres, des textes, des tables, et des poids réduits à leur type et à leur forme. Ce qui
//! demande autre chose refuse le fichier. Le moteur l'ouvre avec la même retenue (`torch.load(weights_only=True)`), qui
//! connaît les mêmes instructions et les mêmes objets.
//!
//! Deux rangements : une archive ZIP dont `data.pkl` dit les poids (depuis PyTorch 1.6), et avant elle quatre pickles
//! l'un après l'autre, les poids dans le dernier.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};

use serde_json::{Map, Value, json};

/// Ce qui dit les poids d'un agrandisseur fait moins de cent kilooctets ; au-delà de ceci, ce n'en est pas un.
const PLUS_LONG: u64 = 64 * 1024 * 1024;
/// Les valeurs qu'un fichier peut faire tenir en mémoire.
const PLUS_DE_VALEURS: usize = 4_000_000;

/// Pourquoi un `.pth` n'est pas ouvert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refus {
    /// Il demande autre chose que des poids : ce nom d'un objet de Python.
    Programme(String),
    /// Il n'est pas un `.pth`, ou il est abîmé.
    Illisible,
}

/// Les objets de Python qu'un fichier de poids nomme (`_get_allowed_globals` de PyTorch), hors ceux que leur nom range :
/// les sortes de stockage et de nombres.
const PERMIS: [&str; 15] = [
    "collections.OrderedDict",
    "collections.Counter",
    "torch.nn.parameter.Parameter",
    "torch.serialization._get_layout",
    "torch.Size",
    "torch.Tensor",
    "torch.device",
    "_codecs.encode",
    "builtins.bytearray",
    "builtins.set",
    "builtins.complex",
    "torch._utils._rebuild_parameter",
    "torch._utils._rebuild_tensor",
    "torch._utils._rebuild_tensor_v2",
    "torch._utils._rebuild_tensor_v3",
];

/// Une valeur inerte. Les autres y sont nommées par leur rang : une table peut se tenir elle-même.
#[derive(Debug, Clone)]
enum Valeur {
    Entier(i64),
    Texte(String),
    Objet(String),
    Suite(Vec<usize>),
    Table(Vec<(usize, usize)>),
    Stockage(&'static str),
    Poids { genre: &'static str, forme: Vec<u64> },
    Autre,
}

/// Les valeurs d'un fichier, et celle qu'il donne.
pub struct Contenu {
    valeurs: Vec<Valeur>,
    donnee: usize,
}

impl Contenu {
    /// Les poids par leur nom (`{ dtype, shape }`, comme un en-tête de safetensors), ceux des tables `dedans` quand le
    /// fichier les y range. Ce qui n'est pas un poids y est aussi, sans type ni forme.
    pub fn poids(&self, dedans: &[String]) -> Map<String, Value> {
        let mut table = self.donnee;
        for nom in dedans {
            if let Some(plus_bas) = self.dans(table, nom) {
                table = plus_bas;
            }
        }
        let Some(Valeur::Table(paires)) = self.valeurs.get(table) else {
            return Map::new();
        };
        paires
            .iter()
            .map(|(cle, valeur)| {
                let nom = match self.valeurs.get(*cle) {
                    Some(Valeur::Texte(nom)) => nom.clone(),
                    Some(Valeur::Entier(rang)) => rang.to_string(),
                    _ => "?".into(),
                };
                let dit = match self.valeurs.get(*valeur) {
                    Some(Valeur::Poids { genre, forme }) => json!({ "dtype": genre, "shape": forme }),
                    _ => json!({}),
                };
                (nom, dit)
            })
            .collect()
    }

    /// La table que `table` tient sous `nom`.
    fn dans(&self, table: usize, nom: &str) -> Option<usize> {
        let Valeur::Table(paires) = self.valeurs.get(table)? else {
            return None;
        };
        let (_, valeur) = paires
            .iter()
            .rfind(|(cle, _)| matches!(self.valeurs.get(*cle), Some(Valeur::Texte(sien)) if sien == nom))?;
        matches!(self.valeurs.get(*valeur), Some(Valeur::Table(_))).then_some(*valeur)
    }
}

/// Lit ce qu'un `.pth` tient.
pub fn lire(fichier: &mut File) -> Result<Contenu, Refus> {
    let illisible = |_| Refus::Illisible;
    let mut magie = [0u8; 2];
    fichier.seek(SeekFrom::Start(0)).map_err(illisible)?;
    fichier.read_exact(&mut magie).map_err(illisible)?;
    fichier.seek(SeekFrom::Start(0)).map_err(illisible)?;
    let mut octets = Vec::new();
    if &magie == b"PK" {
        let mut archive = zip::ZipArchive::new(BufReader::new(fichier)).map_err(|_| Refus::Illisible)?;
        let nom = archive
            .file_names()
            .filter_map(Result::ok)
            .find(|nom| *nom == "data.pkl" || nom.ends_with("/data.pkl"))
            .map(Cow::into_owned)
            .ok_or(Refus::Illisible)?;
        let entree = archive.by_name(&nom).map_err(|_| Refus::Illisible)?;
        entree.take(PLUS_LONG).read_to_end(&mut octets).map_err(illisible)?;
        return Machine::new(&octets).lire();
    }
    fichier.take(PLUS_LONG).read_to_end(&mut octets).map_err(illisible)?;
    // Sa marque, la version de son rangement, ce que l'ordinateur était, puis les poids.
    let mut reste = octets.as_slice();
    for _ in 0..3 {
        let mut machine = Machine::new(reste);
        machine.lire_un()?;
        reste = machine.reste;
    }
    Machine::new(reste).lire()
}

/// Ce que PyTorch appelle un stockage : le type de ses nombres, comme un safetensors le nomme.
fn stockage(nom: &str) -> Option<&'static str> {
    Some(match nom.strip_prefix("torch.")?.strip_suffix("Storage")? {
        "Float" => "F32",
        "Half" => "F16",
        "BFloat16" => "BF16",
        "Double" => "F64",
        "Long" => "I64",
        "Int" => "I32",
        "Short" => "I16",
        "Char" => "I8",
        "Byte" => "U8",
        "Bool" => "BOOL",
        "storage.Untyped" | "storage.Typed" => "U8",
        _ => return None,
    })
}

/// Un type de nombres de PyTorch (`torch.float32`).
fn genre_de_nombres(nom: &str) -> bool {
    nom.strip_prefix("torch.").is_some_and(|reste| {
        ["float", "bfloat", "int", "uint", "complex", "bool", "qint", "quint"]
            .iter()
            .any(|debut| reste.starts_with(debut))
            && reste
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    })
}

struct Machine<'a> {
    reste: &'a [u8],
    valeurs: Vec<Valeur>,
    pile: Vec<usize>,
    marques: Vec<usize>,
    notes: HashMap<u32, usize>,
}

impl<'a> Machine<'a> {
    fn new(reste: &'a [u8]) -> Self {
        Machine {
            reste,
            valeurs: Vec::new(),
            pile: Vec::new(),
            marques: Vec::new(),
            notes: HashMap::new(),
        }
    }

    fn lire(mut self) -> Result<Contenu, Refus> {
        let donnee = self.lire_un()?;
        Ok(Contenu {
            valeurs: self.valeurs,
            donnee,
        })
    }

    fn octets(&mut self, combien: usize) -> Result<&'a [u8], Refus> {
        let (pris, reste) = self.reste.split_at_checked(combien).ok_or(Refus::Illisible)?;
        self.reste = reste;
        Ok(pris)
    }

    fn fixe<const N: usize>(&mut self) -> Result<[u8; N], Refus> {
        self.octets(N)?.try_into().map_err(|_| Refus::Illisible)
    }

    fn ligne(&mut self) -> Result<String, Refus> {
        let fin = self.reste.iter().position(|b| *b == b'\n').ok_or(Refus::Illisible)?;
        let texte = String::from_utf8_lossy(self.octets(fin)?).into_owned();
        self.octets(1)?;
        Ok(texte)
    }

    fn poser(&mut self, valeur: Valeur) -> Result<(), Refus> {
        if self.valeurs.len() >= PLUS_DE_VALEURS {
            return Err(Refus::Illisible);
        }
        self.pile.push(self.valeurs.len());
        self.valeurs.push(valeur);
        Ok(())
    }

    fn prendre(&mut self) -> Result<usize, Refus> {
        self.pile.pop().ok_or(Refus::Illisible)
    }

    /// Ce qui a été posé depuis la dernière marque.
    fn depuis_la_marque(&mut self) -> Result<Vec<usize>, Refus> {
        let marque = self.marques.pop().ok_or(Refus::Illisible)?;
        if marque > self.pile.len() {
            return Err(Refus::Illisible);
        }
        Ok(self.pile.split_off(marque))
    }

    fn suite(&mut self, combien: usize) -> Result<(), Refus> {
        let debut = self.pile.len().checked_sub(combien).ok_or(Refus::Illisible)?;
        let siennes = self.pile.split_off(debut);
        self.poser(Valeur::Suite(siennes))
    }

    /// La valeur en haut de la pile, à changer sur place.
    fn sommet(&mut self) -> Result<&mut Valeur, Refus> {
        let rang = *self.pile.last().ok_or(Refus::Illisible)?;
        self.valeurs.get_mut(rang).ok_or(Refus::Illisible)
    }

    fn ranger(&mut self, siennes: &[usize]) -> Result<(), Refus> {
        let (paires, []) = siennes.as_chunks::<2>() else {
            return Err(Refus::Illisible);
        };
        let Valeur::Table(table) = self.sommet()? else {
            return Err(Refus::Illisible);
        };
        table.extend(paires.iter().map(|[cle, valeur]| (*cle, *valeur)));
        Ok(())
    }

    fn ajouter(&mut self, siennes: &[usize]) -> Result<(), Refus> {
        let Valeur::Suite(suite) = self.sommet()? else {
            return Err(Refus::Illisible);
        };
        suite.extend_from_slice(siennes);
        Ok(())
    }

    fn elements(&self, rang: usize) -> &[usize] {
        match self.valeurs.get(rang) {
            Some(Valeur::Suite(suite)) => suite,
            _ => &[],
        }
    }

    /// Un poids, de son stockage et de sa taille (`_rebuild_tensor_v2(stockage, début, taille, …)`).
    fn poids(&self, arguments: &[usize]) -> Option<Valeur> {
        let Valeur::Stockage(genre) = self.valeurs.get(*arguments.first()?)? else {
            return None;
        };
        let forme = self
            .elements(*arguments.get(2)?)
            .iter()
            .map(|rang| match self.valeurs.get(*rang) {
                Some(Valeur::Entier(cote)) => u64::try_from(*cote).ok(),
                _ => None,
            })
            .collect::<Option<Vec<u64>>>()?;
        Some(Valeur::Poids { genre, forme })
    }

    /// Ce que donne un objet permis appelé avec ses arguments. Rien n'est appelé : sa valeur est écrite ici.
    fn appeler(&mut self) -> Result<(), Refus> {
        let arguments = self.prendre()?;
        let objet = self.prendre()?;
        let arguments = self.elements(arguments).to_vec();
        let Some(Valeur::Objet(nom)) = self.valeurs.get(objet) else {
            return Err(Refus::Illisible);
        };
        let donne = match nom.as_str() {
            "collections.OrderedDict" => {
                let paires = arguments
                    .first()
                    .map_or(&[][..], |rang| self.elements(*rang))
                    .iter()
                    .filter_map(|paire| match self.elements(*paire) {
                        [cle, valeur] => Some((*cle, *valeur)),
                        _ => None,
                    })
                    .collect();
                Valeur::Table(paires)
            }
            "torch._utils._rebuild_tensor" | "torch._utils._rebuild_tensor_v2" | "torch._utils._rebuild_tensor_v3" => {
                self.poids(&arguments).ok_or(Refus::Illisible)?
            }
            "torch._utils._rebuild_parameter" | "torch.nn.parameter.Parameter" => arguments
                .first()
                .and_then(|rang| self.valeurs.get(*rang))
                .cloned()
                .ok_or(Refus::Illisible)?,
            "torch.Size" => {
                let cotes = arguments.first().map_or(&[][..], |rang| self.elements(*rang)).to_vec();
                Valeur::Suite(cotes)
            }
            _ => Valeur::Autre,
        };
        self.poser(donne)
    }

    /// Suit les instructions jusqu'à la fin d'un pickle, et rend le rang de ce qu'il donne.
    fn lire_un(&mut self) -> Result<usize, Refus> {
        loop {
            match self.fixe::<1>()?[0] {
                0x80 => {
                    self.octets(1)?;
                }
                b'.' => return self.prendre(),
                b'(' => self.marques.push(self.pile.len()),
                b'N' | 0x88 | 0x89 => self.poser(Valeur::Autre)?,
                b'J' => {
                    let nombre = i32::from_le_bytes(self.fixe()?);
                    self.poser(Valeur::Entier(i64::from(nombre)))?;
                }
                b'K' => {
                    let [nombre] = self.fixe()?;
                    self.poser(Valeur::Entier(i64::from(nombre)))?;
                }
                b'M' => {
                    let nombre = u16::from_le_bytes(self.fixe()?);
                    self.poser(Valeur::Entier(i64::from(nombre)))?;
                }
                0x8a => {
                    let [longueur] = self.fixe()?;
                    let octets = self.octets(usize::from(longueur))?;
                    self.poser(entier_long(octets).map_or(Valeur::Autre, Valeur::Entier))?;
                }
                b'G' => {
                    self.octets(8)?;
                    self.poser(Valeur::Autre)?;
                }
                b'X' => {
                    let longueur = u32::from_le_bytes(self.fixe()?);
                    let octets = self.octets(usize::try_from(longueur).map_err(|_| Refus::Illisible)?)?;
                    self.poser(Valeur::Texte(String::from_utf8_lossy(octets).into_owned()))?;
                }
                b'U' => {
                    let [longueur] = self.fixe()?;
                    let octets = self.octets(usize::from(longueur))?;
                    self.poser(Valeur::Texte(String::from_utf8_lossy(octets).into_owned()))?;
                }
                b')' | b']' => self.poser(Valeur::Suite(Vec::new()))?,
                b'}' => self.poser(Valeur::Table(Vec::new()))?,
                0x8f => self.poser(Valeur::Autre)?,
                b't' => {
                    let siennes = self.depuis_la_marque()?;
                    self.poser(Valeur::Suite(siennes))?;
                }
                0x85 => self.suite(1)?,
                0x86 => self.suite(2)?,
                0x87 => self.suite(3)?,
                b'a' => {
                    let sienne = self.prendre()?;
                    self.ajouter(&[sienne])?;
                }
                b'e' => {
                    let siennes = self.depuis_la_marque()?;
                    self.ajouter(&siennes)?;
                }
                b's' => {
                    let valeur = self.prendre()?;
                    let cle = self.prendre()?;
                    self.ranger(&[cle, valeur])?;
                }
                b'u' => {
                    let siennes = self.depuis_la_marque()?;
                    self.ranger(&siennes)?;
                }
                b'c' => {
                    let module = self.ligne()?;
                    let nom = self.ligne()?;
                    // Le nom que le module des fonctions de base portait dans Python 2.
                    let module = if module == "__builtin__" {
                        "builtins".into()
                    } else {
                        module
                    };
                    let entier = format!("{module}.{nom}");
                    let permis =
                        PERMIS.contains(&entier.as_str()) || stockage(&entier).is_some() || genre_de_nombres(&entier);
                    if !permis {
                        return Err(Refus::Programme(entier));
                    }
                    self.poser(Valeur::Objet(entier))?;
                }
                b'R' | 0x81 => self.appeler()?,
                // L'état d'un objet : celui d'une table ne dit rien des poids.
                b'b' => {
                    self.prendre()?;
                    self.sommet()?;
                }
                // Un stockage : ('storage', sa sorte, sa place, la carte, combien de nombres).
                b'Q' => {
                    let dit = self.prendre()?;
                    let genre = match self.elements(dit) {
                        [marque, sorte, ..] => match (self.valeurs.get(*marque), self.valeurs.get(*sorte)) {
                            (Some(Valeur::Texte(marque)), Some(Valeur::Objet(sorte))) if marque == "storage" => {
                                stockage(sorte)
                            }
                            _ => None,
                        },
                        _ => None,
                    };
                    self.poser(Valeur::Stockage(genre.ok_or(Refus::Illisible)?))?;
                }
                instruction @ (b'h' | b'j') => {
                    let note = self.note(instruction == b'h')?;
                    self.pile.push(*self.notes.get(&note).ok_or(Refus::Illisible)?);
                }
                instruction @ (b'q' | b'r') => {
                    let note = self.note(instruction == b'q')?;
                    self.notes.insert(note, *self.pile.last().ok_or(Refus::Illisible)?);
                }
                _ => return Err(Refus::Illisible),
            }
        }
    }

    fn note(&mut self, courte: bool) -> Result<u32, Refus> {
        Ok(if courte {
            u32::from(self.fixe::<1>()?[0])
        } else {
            u32::from_le_bytes(self.fixe()?)
        })
    }
}

/// Un entier écrit en petits octets d'abord, son signe dans le dernier ; rien au-delà de 64 bits.
fn entier_long(octets: &[u8]) -> Option<i64> {
    if octets.len() > 8 {
        return None;
    }
    let negatif = octets.last().is_some_and(|dernier| dernier & 0x80 != 0);
    let mut entiers = [if negatif { 0xff } else { 0 }; 8];
    entiers[..octets.len()].copy_from_slice(octets);
    Some(i64::from_le_bytes(entiers))
}

#[cfg(test)]
mod essais;
