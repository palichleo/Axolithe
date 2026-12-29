//! Le prix de chaque type, déduit de ce que le moteur choisit à des tailles de plus en plus grandes. Il a ses propres règles pour un
//! modèle que personne n'a sondé (quels tenseurs protéger, jusqu'où) : rien n'en est recopié ici, son ordre suffit.

use std::collections::HashMap;

use super::Mesures;
use crate::lab::chat::original::{Original, Sort, Tenseur};
use crate::lab::chat::types::{Type, du_nom};

/// Le type de chaque tenseur à une taille.
pub type Palier = HashMap<String, String>;

/// Les tailles à demander au moteur, de `petite` à `grande` : chacune est plus lourde que la précédente de la même part.
pub fn tailles(petite: u64, grande: u64, nombre: usize) -> Vec<u64> {
    let pas = (grande as f64 / petite.max(1) as f64)
        .max(1.0)
        .powf(1.0 / nombre.max(1) as f64);
    let taille = |rang: usize| (petite as f64 * pas.powf(rang as f64)).ceil() as u64;
    (0..=nombre).map(taille).collect()
}

/// Les prix d'un tenseur. Un type gagné plus tôt vaut plus cher par octet : le partage le remonte donc dans le même ordre.
fn prix(un: &Tenseur, paliers: &[Palier]) -> Option<Vec<(String, f64)>> {
    let a = |palier: &Palier| -> Option<(&'static Type, u64)> {
        let genre = du_nom(palier.get(&un.nom)?)?;
        Some((genre, genre.octets(un.valeurs, un.ligne)?))
    };
    let nombre = paliers.len();
    let mut lus = paliers
        .iter()
        .rev()
        .enumerate()
        .filter_map(|(depuis, palier)| Some((depuis, a(palier)?)));
    let (_, (mut genre, mut octets)) = lus.next()?;
    let (mut prix, mut siens) = (0.0, vec![(genre.nom.to_string(), 0.0)]);
    for (depuis, (autre, pese)) in lus {
        // (Le moteur reprend parfois à un tenseur ce qu'il lui avait donné : seul compte le palier à partir duquel il le garde.)
        if autre != genre && pese < octets {
            prix += depuis as f64 / nombre as f64 * (octets - pese) as f64;
            siens.push((autre.nom.to_string(), prix));
            (genre, octets) = (autre, pese);
        }
    }
    Some(siens)
}

/// Les prix de tous les tenseurs qui se choisissent. `paliers` : du plus léger au plus lourd.
pub fn mesures(original: &Original, paliers: &[Palier]) -> Mesures {
    let libres = original.tenseurs.iter().filter(|un| un.sort == Sort::Libre);
    libres
        .filter_map(|un| Some((un.nom.clone(), prix(un, paliers)?)))
        .collect()
}
