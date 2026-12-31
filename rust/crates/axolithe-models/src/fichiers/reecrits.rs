//! Ce que pèsera un fichier qui stocke ses poids en flottants de 8 bits (« fp8 scaled » ou non), réécrit en INT8 par `runner/convert.py` :
//! compté dans son en-tête, comme il le fait. Le Lab, lui, ne propose pas de convertir un tel fichier (`convertis`).

use std::collections::HashSet;
use std::path::Path;

use super::{lignes_tournees, octets_convertis, ouvrir, reunis, safetensors, tailles};

/// Les flottants de 8 bits d'un safetensors (`FLOAT8`).
const FLOTTANTS: [&str; 2] = ["F8_E4M3", "F8_E5M2"];
/// Ce qui est rangé à côté d'une matrice, et que ses entiers remplacent (`SCALES`, `INPUT_SCALE`, `BESIDE_NOTE`).
const A_COTE: [&str; 4] = [".weight_scale", ".scale_weight", ".scale_input", ".comfy_quant"];
/// La note de chaque couche écrite.
const NOTE: u64 = 72;

/// Ce qu'écrit la conversion en INT8 de ce fichier, en octets, qu'il stocke des poids en 16 bits ou déjà en 8. Rien quand il n'y a rien
/// à réécrire.
pub fn octets_reecrits(chemin: &Path) -> Option<u64> {
    octets_convertis(&[chemin]).or_else(|| des_flottants_de_8_bits(chemin))
}

fn des_flottants_de_8_bits(chemin: &Path) -> Option<u64> {
    let (mut fichiers, gguf) = ouvrir(&[chemin]).ok()?;
    if gguf {
        return None;
    }
    let tenseurs = reunis(&mut fichiers, safetensors).ok()?.tenseurs;
    let couches: HashSet<&str> = tenseurs
        .iter()
        .filter(|(nom, tenseur)| FLOTTANTS.contains(&tenseur.genre.as_str()) && lignes_tournees(nom, &tailles(tenseur)))
        .filter_map(|(nom, _)| nom.strip_suffix(".weight"))
        .collect();
    if couches.is_empty() {
        return None;
    }
    let ecrit = tenseurs.iter().map(|(nom, tenseur)| {
        let de = |fin: &str| nom.strip_suffix(fin).is_some_and(|couche| couches.contains(couche));
        if A_COTE.iter().any(|fin| de(fin)) {
            0
        } else if de(".weight") {
            // (Un octet par poids, comme avant, et une échelle par ligne.)
            let lignes = tailles(tenseur).first().copied().unwrap_or_default();
            tenseur
                .octets
                .saturating_add(lignes.saturating_mul(4))
                .saturating_add(NOTE)
        } else {
            tenseur.octets
        }
    });
    Some(ecrit.fold(0, u64::saturating_add))
}
