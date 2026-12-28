//! Les mots d'un fichier : ce qu'une mise en forme ne change pas. Espaces, ponctuation et ordre des lignes (un outil de mise en
//! forme range les imports) n'y comptent pas.

use sha2::{Digest, Sha256};

use super::Contenu;

/// L'empreinte des mots de `octets`, comptés, sans leur ordre : les suites qui ne sont ni des espaces ni de la ponctuation
/// ASCII, sans supposer de langue (un octet au-delà de l'ASCII fait partie de son mot). Avec un octet nul (UTF-16, binaire),
/// des octets de ponctuation tombent au milieu des lettres : il n'y a pas de mots à comparer, tout le contenu en tient lieu.
pub(super) fn empreinte(octets: &[u8]) -> String {
    if octets.contains(&0) {
        return Contenu::de(octets).empreinte;
    }
    let mut mots: Vec<&[u8]> = octets
        .split(|octet| octet.is_ascii_whitespace() || octet.is_ascii_punctuation())
        .filter(|mot| !mot.is_empty())
        .collect();
    mots.sort_unstable();
    hex::encode(Sha256::digest(mots.join(&b' ')))
}
