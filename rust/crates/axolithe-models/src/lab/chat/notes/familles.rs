//! À quoi sert surtout une partie : la famille de textes qui y perd nettement plus que les autres, chacune à côté de ce qu'elle perd
//! partout.
//!
//! Une matrice sondée sur quelques centaines de tokens ne le dit pas. Mais celles d'une couche et de ses voisines servent presque toujours à la
//! même chose, et chacune a lu d'autres textes (`runner/factory/weighing.py`) : ce qui se dit d'une matrice est le goût de sa pièce, dans
//! toutes les couches, puis celui de sa couche, dans toutes les pièces.

use std::collections::{BTreeMap, HashMap};

use super::Notes;
use super::recette::Famille;
use crate::lab::chat::original::Couches;

/// En dessous, elle sert un peu à tout.
const NETTEMENT: f64 = 1.2;
/// Ce que compte une couche voisine, et jusqu'où ; et le goût de la pièce, que toutes les couches brouillent. (Choisis sur SmolLM3 : neuf
/// parties nommées sur dix le sont aussi par une mesure dix fois plus longue, sur vingt et une sortes de textes, le 29/12/2026.)
const VOISINE: f64 = 0.85;
const PORTEE: usize = 5;
const PIECE: f64 = 0.5;

/// De chaque sorte de texte, en logarithme, ce qu'elle perd à côté de ce qu'elle perd d'ordinaire.
type Gout = Vec<f64>;

/// La moyenne de ces goûts, chacun avec son poids.
fn moyenne<'a>(gouts: impl Iterator<Item = (f64, &'a Gout)>, sortes: usize) -> Gout {
    let (mut somme, mut poids) = (vec![0.0; sortes], 0.0);
    for (compte, gout) in gouts {
        poids += compte;
        somme.iter_mut().zip(gout).for_each(|(une, sien)| *une += compte * sien);
    }
    somme
        .iter_mut()
        .for_each(|une| *une /= f64::max(poids, f64::MIN_POSITIVE));
    somme
}

fn sans(gout: &Gout, commun: &Gout) -> Gout {
    gout.iter().zip(commun).map(|(sien, commun)| sien - commun).collect()
}

/// La famille à laquelle sert surtout chaque matrice, quand il y en a une. Rien d'une étude qui n'a pas jugé les textes à part.
pub fn servent<'a>(
    notes: &Notes,
    familles: &'a BTreeMap<String, Famille>,
    couches: &Couches,
) -> HashMap<String, &'a str> {
    let sortes: Vec<&String> = notes.sortes.keys().collect();
    let gout = |tenseur: &String| -> Option<Gout> {
        let perdu = |sorte: &super::Sorte| Some(sorte.tenseurs.get(tenseur).filter(|perdu| **perdu > 0.0)?.ln());
        notes.sortes.values().map(perdu).collect()
    };
    let gouts: BTreeMap<&String, Gout> = notes.mesures.keys().filter_map(|nom| Some((nom, gout(nom)?))).collect();
    let partout = moyenne(gouts.values().map(|gout| (1.0, gout)), sortes.len());
    let siens: BTreeMap<&String, Gout> = gouts.iter().map(|(nom, gout)| (*nom, sans(gout, &partout))).collect();
    // Le goût de chaque pièce, puis ce qu'il en reste à chaque couche.
    let mut par_piece: BTreeMap<&str, Vec<&Gout>> = BTreeMap::new();
    for (nom, gout) in &siens {
        if let Some((_, piece)) = couches.place(nom) {
            par_piece.entry(piece).or_default().push(gout);
        }
    }
    let de_piece = |(piece, leurs): (&&'_ str, &Vec<&Gout>)| {
        let gout = moyenne(leurs.iter().map(|gout| (1.0, *gout)), sortes.len());
        (piece.to_string(), gout)
    };
    let pieces: BTreeMap<String, Gout> = par_piece.iter().map(de_piece).collect();
    let mut par_couche: BTreeMap<usize, Vec<Gout>> = BTreeMap::new();
    for (nom, gout) in &siens {
        if let Some((couche, piece)) = couches.place(nom) {
            par_couche.entry(couche).or_default().push(sans(gout, &pieces[piece]));
        }
    }
    let de_couche = |ici: usize| {
        let voisines = par_couche.iter().filter(|(autre, _)| autre.abs_diff(ici) <= PORTEE);
        let gouts = voisines.flat_map(|(autre, leurs)| {
            let compte = VOISINE.powi(autre.abs_diff(ici) as i32);
            leurs.iter().map(move |gout| (compte, gout))
        });
        moyenne(gouts, sortes.len())
    };
    let rangees: BTreeMap<usize, Gout> = par_couche.keys().map(|couche| (*couche, de_couche(*couche))).collect();
    let sert = |(nom, gout): (&&String, &Gout)| {
        let gout = match couches.place(nom) {
            Some((couche, piece)) => pieces[piece]
                .iter()
                .zip(&rangees[&couche])
                .map(|(piece, couche)| PIECE * piece + couche)
                .collect(),
            None => gout.clone(),
        };
        let perd = |famille: &Famille| {
            let siennes = sortes
                .iter()
                .zip(&gout)
                .filter(|(sorte, _)| famille.sortes.contains(sorte));
            let siennes: Vec<f64> = siennes.map(|(_, perdu)| perdu.exp()).collect();
            siennes.iter().sum::<f64>() / siennes.len().max(1) as f64
        };
        let toutes: Vec<(&str, f64)> = familles
            .iter()
            .map(|(nom, famille)| (nom.as_str(), perd(famille)))
            .collect();
        let commune = toutes.iter().map(|(_, perdu)| perdu).sum::<f64>() / toutes.len().max(1) as f64;
        let (famille, perdu) = toutes.into_iter().max_by(|(_, une), (_, autre)| une.total_cmp(autre))?;
        (perdu >= NETTEMENT * commune && commune > 0.0).then(|| ((*nom).clone(), famille))
    };
    siens.iter().filter_map(sert).collect()
}
