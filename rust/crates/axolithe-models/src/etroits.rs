//! Les poids de 4 et 6 bits (W4A8, W6A8). Leurs codes sont serrés dans des octets : la forme d'un tel tenseur dans le fichier
//! n'est pas celle de sa couche, alors que les familles sont reconnues à leurs formes. L'en-tête lu dit la forme de la couche,
//! comme le moteur le fait (`_spoken`, `runner/models/headers.py`) : aussi large que son pas par groupe de 16 le dit.

use serde_json::{Map, Value, json};

/// Un pas pour chaque groupe de 16 poids d'une ligne : ce qui dit qu'une couche est en 4 ou 6 bits.
pub(crate) const PAS: &str = ".weight_s_rel";
/// Les 16 niveaux d'une couche de 4 bits ; une couche de 6 bits n'en a pas.
pub(crate) const NIVEAUX: &str = ".weight_codebook";
/// `GRAIN` de `runner/models/precision.py`.
const GRAIN: u64 = 16;

/// Donne à chaque poids serré d'un en-tête la forme de sa couche.
pub(crate) fn deplier(entete: &mut Map<String, Value>) {
    let largeurs: Vec<(String, u64, u64)> = entete
        .iter()
        .filter_map(|(nom, tenseur)| {
            let couche = nom.strip_suffix(PAS)?;
            let forme = tenseur.get("shape")?.as_array()?;
            let [lignes, groupes] = forme.as_slice() else {
                return None;
            };
            Some((
                format!("{couche}.weight"),
                lignes.as_u64()?,
                groupes.as_u64()?.checked_mul(GRAIN)?,
            ))
        })
        .collect();
    for (poids, lignes, colonnes) in largeurs {
        if let Some(forme) = entete.get_mut(&poids).and_then(|tenseur| tenseur.get_mut("shape"))
            && forme.as_array().is_some_and(|forme| forme.len() == 2)
        {
            *forme = json!([lignes, colonnes]);
        }
    }
}

#[cfg(test)]
mod essais;
