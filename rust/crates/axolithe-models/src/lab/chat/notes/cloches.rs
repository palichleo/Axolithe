//! La cloche des poids de chaque tenseur d'un original : combien de poids à chaque valeur, zéro au milieu. Lue dans quelques
//! morceaux répartis, pas dans tout le fichier.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::gguf::places;
use crate::lab::chat::original::Original;

/// Les colonnes d'une cloche, et ce que sa moitié couvre, en écarts types.
const COLONNES: usize = 33;
const LARGE: f64 = 3.6;
/// Les hauteurs s'écrivent d'un signe, de 0 à 61.
const SIGNES: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
/// Ce qui est lu d'un tenseur.
const MORCEAUX: u64 = 4;
const MORCEAU: u64 = 8192;

/// `s` : l'écart type des poids ; `c` : la hauteur de chaque colonne.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Cloche {
    pub s: f64,
    pub c: String,
}

/// Un nombre de 16 bits, une fois déplié.
fn f16(brut: u16) -> f32 {
    let signe = if brut >> 15 == 1 { -1.0 } else { 1.0 };
    let (exposant, reste) = (i32::from(brut >> 10 & 31), f32::from(brut & 1023) / 1024.0);
    signe
        * match exposant {
            0 => reste * 2f32.powi(-14),
            31 => 0.0,
            _ => (1.0 + reste) * 2f32.powi(exposant - 15),
        }
}

/// Les valeurs de ces octets, d'après leur type ; aucune d'un type qui ne se lit pas tel quel.
fn valeurs(genre: &str, octets: &[u8]) -> Vec<f64> {
    let deux = || octets.as_chunks::<2>().0.iter().map(|deux| u16::from_le_bytes(*deux));
    let lues: Vec<f32> = match genre.to_ascii_lowercase().as_str() {
        "bf16" => deux().map(|brut| f32::from_bits(u32::from(brut) << 16)).collect(),
        "f16" => deux().map(f16).collect(),
        "f32" => octets
            .as_chunks::<4>()
            .0
            .iter()
            .map(|quatre| f32::from_le_bytes(*quatre))
            .collect(),
        _ => Vec::new(),
    };
    lues.into_iter()
        .filter(|valeur| valeur.is_finite())
        .map(f64::from)
        .collect()
}

impl Cloche {
    /// D'après ce que compte chacune de ses colonnes ; rien quand tous les poids sont nuls.
    pub fn de(ecart: f64, colonnes: &[f64]) -> Option<Cloche> {
        let haut = colonnes.iter().copied().fold(0.0, f64::max);
        let signe = |nombre: &f64| char::from(SIGNES[(61.0 * nombre / haut).round() as usize]);
        (haut > 0.0 && ecart > 0.0).then(|| Cloche {
            s: ecart,
            c: colonnes.iter().map(signe).collect(),
        })
    }
}

fn cloche(valeurs: &[f64]) -> Option<Cloche> {
    let carres: f64 = valeurs.iter().map(|valeur| valeur * valeur).sum();
    let ecart = (carres / valeurs.len().max(1) as f64).sqrt();
    if ecart <= 0.0 {
        return None;
    }
    let mut colonnes = [0.0; COLONNES];
    let bout = (COLONNES - 1) as f64;
    for valeur in valeurs {
        let ou = ((valeur / ecart / LARGE + 1.0) / 2.0 * bout).round().clamp(0.0, bout);
        colonnes[ou as usize] += 1.0;
    }
    Cloche::de(ecart, &colonnes)
}

/// La cloche de chaque tenseur qui s'arrondit ; ceux qui ne se lisent pas n'y sont pas.
pub fn lire(chemin: &Path, original: &Original) -> HashMap<String, Cloche> {
    let places = places(chemin);
    let mut ouvert: Option<(&Path, File)> = None;
    let mut cloches = HashMap::new();
    for un in original.tenseurs.iter().filter(|un| un.s_arrondit()) {
        let Some((fichier, debut)) = places.get(&un.nom) else {
            continue;
        };
        if ouvert.as_ref().is_none_or(|(chemin, _)| *chemin != fichier.as_path()) {
            ouvert = File::open(fichier).ok().map(|lu| (fichier.as_path(), lu));
        }
        let Some((_, lu)) = &mut ouvert else { continue };
        let mut siennes = Vec::new();
        for rang in 0..MORCEAUX {
            // (Sur un multiple de quatre : une valeur ne se coupe pas.)
            let place = debut + un.octets.saturating_sub(MORCEAU) / MORCEAUX.max(2) * rang / 4 * 4;
            let mut octets = Vec::new();
            let fait = lu
                .seek(SeekFrom::Start(place))
                .and_then(|_| lu.by_ref().take(MORCEAU.min(un.octets)).read_to_end(&mut octets));
            if fait.is_ok() {
                siennes.extend(valeurs(&un.genre, &octets));
            }
        }
        if let Some(cloche) = cloche(&siennes) {
            cloches.insert(un.nom.clone(), cloche);
        }
    }
    cloches
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn les_nombres_de_16_bits_se_lisent() {
        for (brut, vaut) in [
            (0x3C00, 1.0),
            (0xC000, -2.0),
            (0x3555, 0.333_251_95),
            (0x0001, 5.960_464_5e-8),
            (0, 0.0),
        ] {
            assert_eq!(f16(brut), vaut);
        }
        assert_eq!(valeurs("BF16", &[0x80, 0x3F, 0x00, 0xC0]), [1.0, -2.0]);
        assert_eq!(valeurs("f32", &1.5f32.to_le_bytes()), [1.5]);
        assert!(valeurs("q8_0", &[1, 2]).is_empty());
    }

    #[test]
    fn une_cloche_est_haute_au_milieu_et_basse_aux_bords() {
        // Des valeurs en triangle : autant de chaque côté.
        let valeurs: Vec<f64> = (-50i32..=50)
            .flat_map(|n| vec![f64::from(n); (51 - n.abs()) as usize])
            .collect();
        let cloche = cloche(&valeurs).unwrap();
        assert_eq!((cloche.c.len(), cloche.c.as_bytes()[16]), (33, b'z'));
        assert!(cloche.c.starts_with('0') && cloche.c.ends_with('0'));
        assert!((cloche.s - 20.8).abs() < 0.1, "{}", cloche.s);
        assert_eq!(super::cloche(&[0.0; 8]), None);
    }
}
