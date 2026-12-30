//! Ce qui règle nos versions, en un seul endroit, avec un nom et un numéro : `donnees/etude/recette.json`, ses textes à côté (`textes`).
//! Des méthodes connues, réglées ensemble ; rien n'y est propre à un modèle. Cherchée et jugée les 28 et 29/12/2026 sur vingt-trois sortes
//! de textes que l'étude ne lit pas : un écart à l'original de 8 à 2,74 Go, contre 21 pour l'outil du moteur seul, à la même taille.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::origine::Signature;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Recette {
    pub nom: String,
    /// Il change avec un réglage ou un texte : une étude dit par laquelle elle est faite.
    pub numero: u32,
    /// Les textes se lisent par morceaux de tant de tokens ; les premiers de chacun ne disent rien des réponses.
    pub morceau: usize,
    pub premiers: usize,
    /// La part de chaque sorte de texte, quelle que soit sa longueur.
    pub parts: BTreeMap<String, f64>,
    /// Ce qui se dit d'une partie, après « Cette partie sert surtout » : des sortes réunies, les seules que deux mesures faites sur d'autres
    /// textes séparent de la même façon (`familles`).
    pub familles: BTreeMap<String, Famille>,
    /// Ce qui s'ajoute à la diagonale de ce que les textes disent des colonnes, en fois sa moyenne et √(colonnes / tokens entendus) : pour
    /// toute matrice ; pour celle qui donne les mots (`runner.factory.rounding.replay.share`). Moins abîme les textes qu'on n'a pas montrés,
    /// et les experts qui en ont peu vu ; plus perd ce que les textes ont appris.
    pub nettoyage: [f64; 2],
}

/// Des sortes de textes auxquelles servent les mêmes parties, et comment elles se disent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Famille {
    pub sortes: Vec<String>,
    pub dite: String,
}

impl Recette {
    /// Ce qu'une version dit d'elle quand elle l'a suivie d'un bout à l'autre.
    pub fn signature(&self) -> Signature {
        Signature {
            nom: self.nom.clone(),
            numero: self.numero,
        }
    }
}

pub fn recette() -> &'static Recette {
    static LUE: LazyLock<Recette> = LazyLock::new(|| {
        let ecrite = include_str!("../../../../donnees/etude/recette.json");
        serde_json::from_str(ecrite).unwrap_or_default()
    });
    &LUE
}
