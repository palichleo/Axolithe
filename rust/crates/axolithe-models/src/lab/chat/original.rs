//! Un original, tel que le moteur le décrit (`llama-quantize --dry-run … Q8_0`) : ses tenseurs, et ceux qu'il sait arrondir. Lui
//! seul le sait, famille par famille : rien n'en est recopié ici.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use super::types::{Type, du_nom};
use crate::reunis::numerotee;

/// L'alignement des tenseurs dans un fichier.
const BORD: u64 = 32;
/// La table que le moteur lit sur le disque au fil des mots.
const TABLE: &str = "per_layer_token_embd.weight";
/// Celle de ses mots, et le début du nom de sa sortie.
const MOTS: &str = "token_embd.weight";
const SORTIE: &str = "output.";

/// Où le moteur garde un tenseur d'un modèle entier sur sa carte.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lieu {
    #[default]
    Carte,
    /// La table des mots, quand la sortie ne s'en sert pas aussi.
    Vive,
    Disque,
}

/// Ce que le moteur fera d'un tenseur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    /// Il l'écrit au type demandé.
    Libre,
    /// Il l'écrirait au type demandé, mais le tenseur est de la tête qui devine les mots suivants (`Tenseur::devine`).
    Devine,
    /// Il le garde tel quel.
    Garde,
    /// Il l'écrit toujours à un type à lui, qui pèse tant d'octets (les tenseurs d'une couche qui ne servent plus).
    Impose(u64),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tenseur {
    pub nom: String,
    /// Ses valeurs, celles d'une ligne, et ses tranches (une par expert).
    pub valeurs: u64,
    pub ligne: u64,
    pub tranches: u64,
    /// Son type dans l'original, et ses octets.
    pub genre: String,
    pub octets: u64,
    pub sort: Sort,
    #[serde(default)]
    pub lieu: Lieu,
}

impl Tenseur {
    /// Le moteur sait l'arrondir, qu'il se choisisse ou non.
    pub fn s_arrondit(&self) -> bool {
        matches!(self.sort, Sort::Libre | Sort::Devine)
    }

    pub fn type_d_origine(&self) -> Option<&'static Type> {
        du_nom(&self.genre)
    }

    /// Ses octets, une fois demandé à ce type.
    pub fn a(&self, genre: &Type) -> u64 {
        match self.sort {
            Sort::Libre => genre.octets(self.valeurs, self.ligne).unwrap_or(self.octets),
            Sort::Devine => self
                .devine()
                .and_then(|sien| sien.octets(self.valeurs, self.ligne))
                .unwrap_or(self.octets),
            Sort::Garde => self.octets,
            Sort::Impose(octets) => octets,
        }
    }

    /// Ce que prend le même dans un fichier, son remplissage compris.
    pub fn sur_le_disque(octets: u64) -> u64 {
        octets.next_multiple_of(BORD)
    }

    /// Le type d'un tenseur de la tête qui devine ; rien : ses lignes n'entrent dans aucun bloc. La réponse ne dépend pas d'elle, et ses bits
    /// sont pris au modèle : en 4 bits, celle de Qwen 4 devine aussi bien qu'en 8 (897 mots justes sur 1 287 des deux façons, 29/12/2026).
    pub fn devine(&self) -> Option<&'static Type> {
        du_nom("q4_K")?.pour(self.ligne)
    }

    /// Il attend sur le disque : la carte ne le porte pas.
    pub fn sur_disque(&self) -> bool {
        self.lieu == Lieu::Disque
    }

    /// La carte le porte avec son modèle : ni une table qui reste à côté, ni la tête qui devine, comptée avec ce qu'il lui faut pour
    /// travailler (`devineur`).
    pub fn sur_la_carte(&self) -> bool {
        self.lieu == Lieu::Carte && self.sort != Sort::Devine
    }
}

/// Les couches d'un original, telles que la page les dessine.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Couches {
    /// Ce qui précède leur numéro (« blk »).
    blocs: String,
    pub nombre: usize,
    /// Les numéros de celles qui ne font que deviner les mots suivants : elles n'en sont pas, et ne se comptent pas.
    devineurs: Vec<usize>,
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
        let (blocs, numero, partie) = numerotee(nom)?;
        let avant = self.devineurs.partition_point(|devineur| *devineur < numero);
        let couche = numero - avant;
        let sienne = blocs == self.blocs && couche < self.nombre && self.devineurs.get(avant) != Some(&numero);
        sienne.then(|| (couche, partie.strip_suffix(".weight").unwrap_or(partie)))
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
    let tranches = forme.iter().skip(2).product::<u64>().max(1);
    let pese =
        |connu: Option<&Type>, dit: &str| connu.and_then(|un| un.octets(valeurs, ligne)).or_else(|| lire_mio(dit));
    let suite = suite.split_once("size =")?.1;
    let (avant, vers) = match suite.split_once("->") {
        Some((avant, vers)) => (avant, Some(vers)),
        None => (suite, None),
    };
    let entier = du_nom(&genre).is_some_and(|un| !un.arrondit());
    let en_huit = du_nom(&genre).is_some_and(|un| un.d_un_original() && un.arrondit());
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
        // Déjà en 8 bits, ce qui lui est demandé : l'original l'est, et il s'arrondira encore.
        None if en_huit => Sort::Libre,
        None => Sort::Garde,
    };
    Some(Tenseur {
        nom: nom.trim().to_string(),
        octets: pese(du_nom(&genre), avant)?,
        valeurs,
        ligne,
        tranches,
        genre,
        sort,
        lieu: Lieu::default(),
    })
}

/// Ce que l'outil du moteur vient d'écrire : un tenseur, et son type. Sa ligne ne finit qu'une fois le tenseur sur le disque :
/// « [  39/ 378] blk.3.attn_k.weight - [ 2560, 1024, 1, 1], type = bf16, converting to q4_K size = 5.00 MiB -> 1.41 MiB ».
pub fn ecrit(ligne: &str) -> Option<(String, String)> {
    let suite = ligne.trim_start().strip_prefix('[')?.split_once(']')?.1;
    let (nom, suite) = suite.split_once(" - [")?;
    let (sien, suite) = suite.split_once("type =")?.1.split_once(',')?;
    let vers = suite.split_once("converting to").map(|(_, vers)| vers);
    suite.contains("size =").then(|| {
        let genre = vers.and_then(|vers| vers.split_whitespace().next()).unwrap_or(sien);
        (nom.trim().to_string(), genre.trim().to_string())
    })
}

/// Le type que le moteur dit prendre pour chaque tenseur, à la taille demandée (`--dry-run --target-size`) : le sien quand il le garde.
pub fn types_choisis(sortie: &str) -> HashMap<String, String> {
    let lire = |ligne: &str| {
        let suite = ligne.trim_start().strip_prefix('[')?.split_once(']')?.1;
        let (nom, suite) = suite.split_once(" - [")?;
        let (sien, taille) = suite.split_once("type =")?.1.split_once(',')?;
        let vers = taille.split_once("->").and_then(|(_, vers)| vers.rsplit_once('('));
        let genre = vers.map_or(sien, |(_, vers)| vers.trim_end().trim_end_matches(')'));
        Some((nom.trim().to_string(), genre.trim().to_string()))
    };
    sortie.lines().filter_map(lire).collect()
}

impl Original {
    /// Rien quand le moteur n'a pas décrit un modèle entier : un poids faux ne se montre pas.
    pub fn lire(sortie: &str) -> Option<Original> {
        let mut tenseurs: Vec<Tenseur> = sortie.lines().filter_map(lire_ligne).collect();
        let a_sa_sortie = tenseurs.iter().any(|un| un.nom.starts_with(SORTIE));
        for un in &mut tenseurs {
            un.lieu = match un.nom.as_str() {
                TABLE => Lieu::Disque,
                MOTS if a_sa_sortie => Lieu::Vive,
                _ => Lieu::Carte,
            };
        }
        let annonces = sortie.lines().find_map(|ligne| {
            let rang = ligne.trim_start().strip_prefix('[')?.split_once(']')?.0;
            rang.split_once('/')?.1.trim().parse::<usize>().ok()
        });
        (annonces == Some(tenseurs.len())).then_some(Original { tenseurs })
    }

    /// Ce que son outil refuserait d'arrondir encore sans qu'on le lui permette : il est déjà en 8 bits.
    pub fn en_huit(&self) -> bool {
        let deja = |un: &Tenseur| un.type_d_origine().is_some_and(Type::arrondit);
        self.tenseurs.iter().any(|un| un.s_arrondit() && deja(un))
    }

    /// Les tenseurs de la tête qui devine les mots suivants, quand le modèle en a une.
    pub fn avec_sa_tete(mut self, sienne: impl Fn(&str) -> bool) -> Original {
        let libres = self.tenseurs.iter_mut().filter(|un| un.sort == Sort::Libre);
        libres
            .filter(|un| sienne(&un.nom))
            .for_each(|un| un.sort = Sort::Devine);
        self
    }

    /// Ce que cette tête pèse dans une version ; rien : ce modèle n'en a pas.
    pub fn tete(&self) -> Option<u64> {
        let siens = self.tenseurs.iter().filter(|un| un.sort == Sort::Devine);
        let octets = |un: &Tenseur| un.devine().map_or(un.octets, |sien| un.a(sien));
        siens
            .map(|un| Tenseur::sur_le_disque(octets(un)))
            .reduce(|tous, siens| tous + siens)
    }

    /// Le moteur n'en impose aucun type : un autre que lui peut l'écrire.
    pub fn tous_a_choisir(&self) -> bool {
        !self.tenseurs.iter().any(|un| matches!(un.sort, Sort::Impose(_)))
    }

    /// Le poids de ses tenseurs dans un fichier.
    pub fn octets(&self) -> u64 {
        self.tenseurs.iter().map(|un| Tenseur::sur_le_disque(un.octets)).sum()
    }

    /// Ses couches : la suite numérotée qui pèse le plus, quel que soit son nom. Aucune quand rien ne se répète. Une dont rien ne se choisit,
    /// et qui a des tenseurs de la tête qui devine, n'est que cette tête.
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
        let de = |sort: Sort| -> BTreeSet<usize> {
            let siennes = siens().filter(|(un, _)| un.sort == sort);
            siennes.map(|(_, (_, couche, _))| couche).collect()
        };
        let devineurs: Vec<usize> = de(Sort::Devine).difference(&de(Sort::Libre)).copied().collect();
        let couches = Couches {
            blocs: blocs.to_string(),
            // Un numéro sans suite ferait une grille immense : ce n'est pas une suite de couches.
            nombre: if nombre <= self.tenseurs.len() {
                nombre - devineurs.len()
            } else {
                0
            },
            devineurs,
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
