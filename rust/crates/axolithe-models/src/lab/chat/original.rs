//! Un original, tel que le moteur le décrit (`llama-quantize --dry-run … Q8_0`) : ses tenseurs, et ceux qu'il sait arrondir. Lui
//! seul le sait, famille par famille : rien n'en est recopié ici.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::types::{Type, du_nom};
use crate::reunis::numerotee;

/// L'alignement des tenseurs dans un fichier.
const BORD: u64 = 32;
/// La table que le moteur lit sur le disque au fil des mots : elle ne prend rien à la carte.
const TABLE: &str = "per_layer_token_embd.weight";

/// Ce que le moteur fera d'un tenseur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    /// Il l'écrit au type demandé.
    Libre,
    /// Il le garde tel quel.
    Garde,
    /// Il l'écrit toujours à un type à lui, qui pèse tant d'octets (les tenseurs d'une couche qui ne servent plus).
    Impose(u64),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tenseur {
    pub nom: String,
    /// Ses valeurs, et celles d'une ligne.
    pub valeurs: u64,
    pub ligne: u64,
    /// Son type dans l'original, et ses octets.
    pub genre: String,
    pub octets: u64,
    pub sort: Sort,
}

impl Tenseur {
    pub fn type_d_origine(&self) -> Option<&'static Type> {
        du_nom(&self.genre)
    }

    /// Ses octets, une fois demandé à ce type.
    pub fn a(&self, genre: &Type) -> u64 {
        match self.sort {
            Sort::Libre => genre.octets(self.valeurs, self.ligne).unwrap_or(self.octets),
            Sort::Garde => self.octets,
            Sort::Impose(octets) => octets,
        }
    }

    /// Ce que prend le même dans un fichier, son remplissage compris.
    pub fn sur_le_disque(octets: u64) -> u64 {
        octets.next_multiple_of(BORD)
    }

    /// Il attend sur le disque : la carte ne le porte pas.
    pub fn sur_disque(&self) -> bool {
        self.nom == TABLE
    }
}

/// Les couches d'un original, telles que la page les dessine.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Couches {
    /// Ce qui précède leur numéro (« blk »).
    blocs: String,
    pub nombre: usize,
    /// Les parties qui s'arrondissent, dans l'ordre de l'alphabet.
    pub parties: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Original {
    pub tenseurs: Vec<Tenseur>,
}

impl Couches {
    /// La couche et la partie d'un tenseur ; rien s'il n'est dans aucune.
    pub fn place<'a>(&self, nom: &'a str) -> Option<(usize, &'a str)> {
        let (blocs, couche, partie) = numerotee(nom)?;
        (blocs == self.blocs && couche < self.nombre)
            .then(|| (couche, partie.strip_suffix(".weight").unwrap_or(partie)))
    }
}

/// « 1212.50 MiB », le poids qu'il dit d'un type qui n'est pas connu ici : à cinq mille octets près.
fn lire_mio(texte: &str) -> Option<u64> {
    let mio: f64 = texte.trim().split_once(" MiB")?.0.trim().parse().ok()?;
    Some((mio * f64::from(1 << 20)).round() as u64)
}

/// Une ligne de ce que le moteur écrit :
/// « [   2/ 378] token_embd.weight - [  2560, 248320, 1, 1], type =   bf16, size = 1212.50 MiB -> 644.14 MiB (q8_0) ».
fn lire_ligne(ligne: &str) -> Option<Tenseur> {
    let suite = ligne.trim_start().strip_prefix('[')?;
    let (rang, suite) = suite.split_once(']')?;
    rang.split_once('/')?.0.trim().parse::<usize>().ok()?;
    let (nom, suite) = suite.split_once(" - [")?;
    let (forme, suite) = suite.split_once(']')?;
    let forme: Vec<u64> = forme
        .split(',')
        .map(|cote| cote.trim().parse())
        .collect::<Result<_, _>>()
        .ok()?;
    let (genre, suite) = suite.split_once("type =")?.1.split_once(',')?;
    let genre = genre.trim().to_string();
    let (valeurs, ligne) = (forme.iter().product(), *forme.first()?);
    let pese =
        |connu: Option<&Type>, dit: &str| connu.and_then(|un| un.octets(valeurs, ligne)).or_else(|| lire_mio(dit));
    let suite = suite.split_once("size =")?.1;
    let (avant, vers) = match suite.split_once("->") {
        Some((avant, vers)) => (avant, Some(vers)),
        None => (suite, None),
    };
    let entier = du_nom(&genre).is_some_and(|un| !un.arrondit());
    let sort = match vers {
        // Déjà arrondi, ou d'un type qui n'est pas connu ici : l'arrondir encore l'abîmerait.
        Some(_) if !entier => Sort::Garde,
        Some(dit) => {
            let connu = du_nom(dit.rsplit_once('(')?.1.trim().trim_end_matches(')'));
            match connu {
                // En 8 bits, comme demandé : il s'arrondira aussi autrement.
                Some(vers) if vers.nom == "q8_0" => Sort::Libre,
                // Ses lignes n'entrent dans aucun bloc : gardé tel quel plutôt que réécrit pour rien.
                Some(vers) if !vers.arrondit() => Sort::Garde,
                Some(_) | None => Sort::Impose(pese(connu, dit)?),
            }
        }
        None => Sort::Garde,
    };
    Some(Tenseur {
        nom: nom.trim().to_string(),
        octets: pese(du_nom(&genre), avant)?,
        valeurs,
        ligne,
        genre,
        sort,
    })
}

impl Original {
    /// Rien quand le moteur n'a pas décrit un modèle entier : un poids faux ne se montre pas.
    pub fn lire(sortie: &str) -> Option<Original> {
        let tenseurs: Vec<Tenseur> = sortie.lines().filter_map(lire_ligne).collect();
        let annonces = sortie.lines().find_map(|ligne| {
            let rang = ligne.trim_start().strip_prefix('[')?.split_once(']')?.0;
            rang.split_once('/')?.1.trim().parse::<usize>().ok()
        });
        (annonces == Some(tenseurs.len())).then_some(Original { tenseurs })
    }

    /// Le poids de ses tenseurs dans un fichier.
    pub fn octets(&self) -> u64 {
        self.tenseurs.iter().map(|un| Tenseur::sur_le_disque(un.octets)).sum()
    }

    /// Ses couches : la suite numérotée qui pèse le plus, quel que soit son nom. Aucune quand rien ne se répète.
    pub fn couches(&self) -> Couches {
        let numerotes = || self.tenseurs.iter().filter_map(|un| Some((un, numerotee(&un.nom)?)));
        let mut poids: BTreeMap<&str, u64> = BTreeMap::new();
        for (un, (blocs, ..)) in numerotes() {
            *poids.entry(blocs).or_default() += un.octets;
        }
        let Some((blocs, _)) = poids.into_iter().max_by_key(|(_, octets)| *octets) else {
            return Couches::default();
        };
        let siens = || numerotes().filter(|(_, (sien, ..))| *sien == blocs);
        let nombre = siens().map(|(_, (_, couche, _))| couche + 1).max().unwrap_or(0);
        let couches = Couches {
            blocs: blocs.to_string(),
            // Un numéro sans suite ferait une grille immense : ce n'est pas une suite de couches.
            nombre: if nombre <= self.tenseurs.len() { nombre } else { 0 },
            parties: Vec::new(),
        };
        let libres = self.tenseurs.iter().filter(|un| un.sort == Sort::Libre);
        let parties: BTreeSet<&str> = libres.filter_map(|un| Some(couches.place(&un.nom)?.1)).collect();
        Couches {
            parties: parties.into_iter().map(str::to_string).collect(),
            ..couches
        }
    }
}
