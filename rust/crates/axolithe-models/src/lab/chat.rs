//! Le Lab pour un modèle de chat : un GGUF en 16 ou 32 bits réécrit par le llama.cpp installé (`llama-quantize`), au type
//! choisi ici pour chacun de ses tenseurs. Ce que la page montre est ce qui est écrit : le même partage sert aux deux.
//!
//! - `carnet` : ce qui se retient d'un original ;
//! - `chantier` : les fichiers d'une étude pendant qu'elle se fait ;
//! - `dossier` : un original livré en dossier entier, écrit d'abord en GGUF ;
//! - `notes` : ce qu'une étude apprend de lui ;
//! - `moyens` : ce que cette machine peut étudier, et où écrire en passant ;
//! - `original` : ce que le moteur dit de ses tenseurs, et ses couches ;
//! - `types` : ceux de llama.cpp, leur poids et ce qu'ils abîment ;
//! - `partage` : le type de chaque tenseur sous un poids donné ;
//! - `devineur` : ce qui devinera les mots suivants, et sa place sur la carte ;
//! - `poids` : un modèle de chat en safetensors, reconnu à sa forme ;
//! - `prevision` : ce que donnent chaque taille de carte et chaque contexte ;
//! - `nommer` : où une version se range parmi les mélanges connus, son nom et sa bulle ;
//! - `version` : ce qu'une version dit d'elle-même, le nom de son fichier, et comment on la retrouve ;
//! - `fiche` : tout ce qui se sait d'une version écrite.

pub mod carnet;
pub mod chantier;
pub mod devineur;
pub mod disques;
pub mod dossier;
pub mod fiche;
mod gros;
pub mod moyens;
pub mod nommer;
pub mod notes;
pub mod original;
pub mod partage;
pub mod poids;
pub mod prevision;
pub mod types;
pub mod version;

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::contexte;
use crate::gguf::{entete, morceaux};

pub use carnet::{CONNUS, Carnet, DERNIER, Etude, Melange, ORDINAIRE, Refus, Tenu};
pub use chantier::{Chantier, Gardes, Issue};
pub use devineur::Devineur;
pub use dossier::{EnDossier, Seize, decrit, en_dossier, vision, vision_faite};
pub use notes::Notes;
pub use original::{Original, Sort, Tenseur};
pub use partage::{Partage, Plan};
pub use prevision::{Choisi, Compte, Demande, Grille, Prevu, prevoir};
pub use version::{
    Ensemble, Version, a_marquer, base, cible, commencees, ensemble, nom_final, porte_son_nom, tige, types_a_ecrire,
    versions,
};

/// Le contexte pris d'office, quand le modèle va jusque-là.
pub const CONTEXTE: u32 = 131_072;

/// Ce GGUF, tel que `fichiers::decrire` le dit, est un original : il est en 16 ou 32 bits (« GGUF BF16 »), ou rien n'y est sous 8 bits
/// (« GGUF Q8 ») : une grande table en 8 bits ne fait pas un original d'un modèle en 4.
pub fn original(decrit: &Value) -> bool {
    let court = decrit["format"]
        .as_str()
        .and_then(|format| format.strip_prefix("GGUF "));
    let genre = court.and_then(|court| types::du_nom(court).or_else(|| types::du_nom(&format!("{court}_0"))));
    let mut genres = decrit["kinds"].as_array().into_iter().flatten();
    let en_huit = |un: &Value| {
        un[0]
            .as_str()
            .and_then(types::du_nom)
            .is_some_and(types::Type::d_un_original)
    };
    genre.is_some_and(|genre| !genre.arrondit() || genres.all(en_huit))
}

/// Le premier fichier d'un modèle, quel que soit celui de ses morceaux qui est montré : le seul que le moteur ouvre.
pub fn premier(chemin: &Path) -> PathBuf {
    morceaux(chemin).swap_remove(0)
}

/// Tous les fichiers des poids d'un original.
pub fn fichiers(chemin: &Path) -> Vec<PathBuf> {
    en_dossier(chemin).map_or_else(|| morceaux(chemin), |dossier| dossier.morceaux)
}

/// Le plus long contexte de ce modèle, un GGUF.
pub fn contexte_max(chemin: &Path) -> u32 {
    let sien = entete(&premier(chemin), crate::gguf::LIMITE_ENTETE).and_then(|entete| contexte::du_modele(&entete));
    contexte::plafond(sien)
}

/// Les contextes proposés, jusqu'au plus grand de tous ; ceux que ce modèle n'accepte pas se voient, grisés. Le sien y est,
/// même s'il tombe entre deux.
pub fn contextes(max: u32) -> Vec<u32> {
    let mut liste: Vec<u32> = std::iter::successors(Some(contexte::MIN), |jetons| jetons.checked_mul(2))
        .take_while(|jetons| *jetons <= contexte::MAX)
        .collect();
    if !liste.contains(&max) {
        liste.push(max);
        liste.sort_unstable();
    }
    liste
}

/// « 128K », « 1M » : dans un nom de fichier.
fn en_court(contexte: u32) -> String {
    match contexte / 1024 {
        // Tombé entre deux : son nombre entier, pour que deux contextes voisins ne se confondent pas.
        _ if !contexte.is_multiple_of(1024) => contexte.to_string(),
        milliers if milliers >= 1024 && milliers % 1024 == 0 => format!("{}M", milliers / 1024),
        milliers => format!("{milliers}K"),
    }
}

#[cfg(test)]
mod essais;
