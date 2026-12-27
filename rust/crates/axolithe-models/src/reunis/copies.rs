//! Un dépôt livre souvent le même modèle deux fois : en morceaux et d'un seul tenant, dans le rangement de son auteur (`original/`),
//! en 32 bits et en 16. Deux modèles sont le même quand leurs grandes matrices ont les mêmes formes et les mêmes valeurs, à la
//! précision près, quels que soient leurs noms. Les valeurs comptent : les deux moitiés d'un modèle de vidéo (bruit fort, bruit
//! faible) ont les mêmes noms et les mêmes formes, et sont deux modèles. Une version réduite n'est pas une copie non plus.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

use super::{Defaut, Modele, Poids};

/// En dessous, une matrice ne distingue pas un modèle d'un autre.
const GRANDE: u64 = 4_096;
/// Les valeurs lues à chaque endroit, et ces endroits, en parts de la matrice.
const VALEURS: u64 = 16;
const ENDROITS: [u64; 3] = [1, 3, 5];
const PARTS: u64 = 7;
/// Les matrices comparées.
const TEMOINS: usize = 3;
/// Une forme aussi rare est celle de l'entrée ou de la sortie : aucun rangement ne la réécrit autrement.
const RARE: usize = 2;

type Formes<'a> = BTreeMap<&'a [u64], Vec<&'a Poids>>;

fn grandes(modele: &Modele) -> Formes<'_> {
    let mut formes: Formes<'_> = BTreeMap::new();
    for un in &modele.poids {
        if un.forme.len() >= 2 && un.forme.iter().product::<u64>() >= GRANDE {
            formes.entry(&un.forme).or_default().push(un);
        }
    }
    formes
}

fn largeur(genre: &str) -> Option<u64> {
    Some(match genre {
        "F64" => 8,
        "F32" => 4,
        "F16" | "BF16" => 2,
        _ => return None,
    })
}

fn demi(bits: u16) -> f64 {
    let signe = if bits >> 15 == 1 { -1.0 } else { 1.0 };
    let (exposant, reste) = (i32::from(bits >> 10 & 31), f64::from(bits & 1023));
    match exposant {
        0 => signe * reste * 2f64.powi(-24),
        31 => f64::NAN,
        _ => signe * (1.0 + reste / 1024.0) * 2f64.powi(exposant - 15),
    }
}

/// Quelques valeurs de ce poids, prises à trois endroits ; rien s'il est réduit, ou s'il ne se lit pas.
fn valeurs(modele: &Modele, poids: &Poids) -> Option<Vec<f64>> {
    let large = largeur(&poids.genre)?;
    let nombre = poids.octets / large;
    let mut fichier = File::open(modele.fichiers.get(poids.piece)?).ok()?;
    let mut lues = Vec::new();
    for endroit in ENDROITS {
        let debut = (nombre / PARTS * endroit).min(nombre.checked_sub(VALEURS)?);
        let mut octets = vec![0u8; usize::try_from(VALEURS * large).ok()?];
        fichier.seek(SeekFrom::Start(poids.debut + debut * large)).ok()?;
        fichier.read_exact(&mut octets).ok()?;
        lues.extend(octets.chunks_exact(large as usize).filter_map(|un| {
            Some(match (poids.genre.as_str(), un) {
                ("F64", un) => f64::from_le_bytes(un.try_into().ok()?),
                ("F32", un) => f64::from(f32::from_le_bytes(un.try_into().ok()?)),
                ("BF16", [bas, haut]) => f64::from(f32::from_le_bytes([0, 0, *bas, *haut])),
                (_, [bas, haut]) => demi(u16::from_le_bytes([*bas, *haut])),
                _ => return None,
            })
        }));
    }
    Some(lues)
}

/// Les mêmes, à la précision la plus courte près (sept bits et un arrondi).
fn egales(un: &[f64], autre: &[f64]) -> bool {
    let proches = |(a, b): (&f64, &f64)| (a - b).abs() <= a.abs().max(b.abs()) / 128.0 + 1e-7;
    un.len() == autre.len() && un.iter().any(|valeur| *valeur != 0.0) && un.iter().zip(autre).all(proches)
}

/// `autre` est-il une copie de `un`, entière ou non ?
fn copie(un: &Modele, autre: &Modele) -> bool {
    let (siennes, les_leurs) = (grandes(un), grandes(autre));
    let formes = |formes: &Formes<'_>| formes.keys().map(|forme| forme.to_vec()).collect::<BTreeSet<_>>();
    let memes = |forme: &[u64]| {
        let compte = |formes: &Formes<'_>| formes.get(forme).map_or(0, Vec::len);
        let (a, b) = (compte(&siennes), compte(&les_leurs));
        // Une table qui sert à l'entrée et à la sortie est écrite une fois, ou deux.
        a == b || a.max(b) <= RARE
    };
    let ensemble = match autre.defaut {
        Some(Defaut::Absents(_)) => formes(&les_leurs).is_subset(&formes(&siennes)),
        _ => formes(&les_leurs) == formes(&siennes) && siennes.keys().all(|forme| memes(forme)),
    };
    if !ensemble {
        return false;
    }
    // Les témoins : des matrices de même nom, réparties dans le modèle ; sinon celles dont la forme est rare.
    let par_nom: BTreeMap<&str, &Poids> = siennes.values().flatten().map(|un| (un.nom.as_str(), *un)).collect();
    let communs: Vec<(&Poids, Vec<&Poids>)> = les_leurs
        .values()
        .flatten()
        .filter_map(|poids| Some((*poids, vec![*par_nom.get(poids.nom.as_str())?])))
        .filter(|(poids, sien)| sien.iter().all(|sien| sien.forme == poids.forme))
        .collect();
    let mut temoins = communs;
    if temoins.is_empty() {
        let rares = les_leurs.iter().filter(|(_, poids)| poids.len() <= RARE);
        temoins = rares
            .filter_map(|(forme, poids)| {
                let siens = siennes.get(forme).filter(|siens| siens.len() <= RARE)?;
                Some((*poids.first()?, siens.clone()))
            })
            .collect();
    }
    let pas = temoins.len().div_ceil(TEMOINS).max(1);
    let mut choisis = temoins.iter().step_by(pas).peekable();
    choisis.peek().is_some()
        && choisis.all(|(poids, siens)| {
            let lues = valeurs(autre, poids);
            let pareil = |sien: &&Poids| Some(egales(&valeurs(un, sien)?, lues.as_ref()?));
            siens.iter().any(|sien| pareil(sien) == Some(true))
        })
}

/// Chaque modèle une fois : le plus complet de ses copies, puis celui dont un index dit les morceaux, puis le plus haut rangé.
pub(super) fn sans(mut modeles: Vec<Modele>) -> Vec<Modele> {
    let rang = |modele: &Modele| {
        let manque = matches!(modele.defaut, Some(Defaut::Absents(_)));
        let haut = modele.premier().components().count();
        let abime = modele.defaut.is_some();
        let plein = (std::cmp::Reverse(modele.valeurs()), std::cmp::Reverse(modele.octets));
        (manque, abime, plein, !modele.index, haut)
    };
    modeles.sort_by_key(rang);
    let mut gardes: Vec<Modele> = Vec::new();
    for modele in modeles {
        let deja = |garde: &Modele| {
            let dedans = modele.fichiers.iter().all(|fichier| garde.fichiers.contains(fichier));
            dedans || !modele.poids.is_empty() && !garde.poids.is_empty() && copie(garde, &modele)
        };
        if !gardes.iter().any(deja) {
            gardes.push(modele);
        }
    }
    gardes
}
