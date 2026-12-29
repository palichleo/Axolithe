//! Ce qu'une étude apprend d'un modèle, quelle que soit la façon de l'étudier : ce que coûte chaque type de chaque tenseur. Un
//! partage de plus ne demande alors plus rien au moteur.
//!
//! - `etat` : ce que chaque précision abîme d'un tenseur, dit par le moteur ;
//! - `paliers` : ce que le moteur choisit de taille en taille, quand personne n'a comparé les réponses ;
//! - `fabrique` : la même chose que les deux premiers, trouvée par les cartes ;
//! - `entieres` : ce que perdent des versions entières, lues d'un coup : tout ce qui s'affirme d'une version ;
//! - `cloches` : les poids de chaque tenseur, tels qu'ils se répartissent ;
//! - `textes` : de vrais textes, déjà écrits, que le modèle lit pendant qu'on l'étudie ;
//! - `recette` : ce qui les pèse, et ce qui règle l'arrondi des cartes ;
//! - `familles` : à quelle famille de textes chaque partie sert surtout.

pub mod cloches;
pub mod entieres;
pub mod etat;
pub mod fabrique;
pub mod familles;
pub mod paliers;
pub mod recette;
pub mod textes;

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use self::entieres::{Entieres, Lecture};

/// Le prix de chaque type d'un tenseur, par son nom. D'une étude mesurée, ce que la réponse perd quand lui seul est écrit ainsi (en
/// divergence : elles s'ajoutent) ; d'une autre, un prix sans unité, qui range les tenseurs dans le bon ordre.
pub type Mesures = HashMap<String, Vec<(String, f64)>>;

/// Une sorte de texte : sa part dans la moyenne de toutes, et ce qu'elle perd à chaque tenseur à côté de cette moyenne : 1, autant ; 2,
/// deux fois plus.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Sorte {
    pub part: f64,
    pub tenseurs: HashMap<String, f64>,
}

pub type Sortes = BTreeMap<String, Sorte>;

/// Ce qui se garde d'abord : ce que compte chaque sorte de texte, en fois sa part. Celles qui n'y sont pas comptent pour 1.
pub type Priorites = HashMap<String, f64>;

/// Un tenseur essayé seul à `genre`, et ce que la réponse y perd.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Essai {
    pub tenseur: String,
    pub genre: String,
    pub ecart: f64,
}

/// Les types d'un original, que rien n'arrondit.
const ENTIERS: [&str; 3] = ["f32", "f16", "bf16"];

/// Une étude finie, telle qu'elle est gardée.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Notes {
    /// Les réponses ont été comparées à celles de l'original : ses prix sont des divergences.
    pub mesuree: bool,
    pub essais: Vec<Essai>,
    pub mesures: Mesures,
    /// Rien quand les textes n'ont pas été jugés à part.
    #[serde(default)]
    pub sortes: Sortes,
    /// Ce qu'il reste de l'erreur de chaque type quand les cartes la rattrapent d'un poids sur les suivants, mesuré sur ce modèle et sur des
    /// textes tenus à part. Un type qui n'y est pas ne gagne rien.
    #[serde(default)]
    pub gains: BTreeMap<String, f64>,
    /// Des versions entières lues d'un coup. Rien quand personne ne les a lues : la somme parle seule.
    #[serde(default)]
    pub entieres: Entieres,
    /// Celle qui l'a réglée (`recette::Recette::numero`) ; 0 : elle n'en suivait aucune.
    #[serde(default)]
    pub recette: u32,
}

/// Qui écrira la version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Arrondi {
    /// L'outil du moteur : chaque poids pour lui seul.
    Simple,
    /// Les cartes : l'erreur d'un poids se rattrape sur les suivants (`Notes::gains`).
    Fin,
}

/// Ce que perdrait la réponse d'une version, en divergence : chaque sorte de texte, et toutes ensemble. Là, comme dans le partage, chacune
/// compte pour sa part de tout ce qu'elle perdrait : celle dont les textes d'étude réagissent le plus ne décide pas seule.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Ecarts {
    pub all: f64,
    pub kinds: BTreeMap<String, f64>,
}

impl Notes {
    /// Ce qu'il reste de l'erreur de ce type, arrondi ainsi.
    pub fn reste(&self, genre: &str, arrondi: Arrondi) -> f64 {
        match arrondi {
            Arrondi::Simple => 1.0,
            Arrondi::Fin => self.gains.get(&genre.to_ascii_lowercase()).copied().unwrap_or(1.0),
        }
    }

    /// Ce que perdrait une version écrite à ces types : (tenseur, type). Rien quand personne n'a comparé les réponses, ou quand l'étude ne
    /// sait pas ce que coûte l'un d'eux : on ne devine pas.
    pub fn ecarts<'a>(&self, types: impl IntoIterator<Item = (&'a str, &'a str)>, arrondi: Arrondi) -> Option<Ecarts> {
        let mut ecarts = Ecarts::default();
        for (tenseur, genre) in types {
            let Some(siens) = self.mesures.get(tenseur) else {
                continue;
            };
            let connu = siens.iter().find(|(nom, _)| nom.eq_ignore_ascii_case(genre));
            let entier = ENTIERS.iter().any(|sien| sien.eq_ignore_ascii_case(genre));
            // (Ce qui ne s'arrondit pas ne coûte rien.)
            let perd = connu.map(|(_, perd)| *perd).or(entier.then_some(0.0))?;
            let perd = perd * self.reste(genre, arrondi);
            ecarts.all += perd;
            for (nom, sorte) in &self.sortes {
                let sienne = sorte.tenseurs.get(tenseur).copied().unwrap_or(1.0);
                *ecarts.kinds.entry(nom.clone()).or_default() += perd * sienne;
            }
        }
        self.mesuree.then_some(ecarts)
    }

    /// Ce qui se dit d'une version écrite à ces types : ce qui a été lu des nôtres d'un coup ; la somme, quand rien ne l'a été.
    pub fn lecture<'a>(
        &self,
        types: impl IntoIterator<Item = (&'a str, &'a str)>,
        arrondi: Arrondi,
    ) -> Option<Lecture> {
        let somme = self.ecarts(types, arrondi)?;
        self.notre(somme.all).or_else(|| Some(Lecture::de_la_somme(&somme)))
    }

    /// Le même d'un mélange connu, tel que l'outil du moteur l'écrit.
    pub fn lecture_connue(&self, nom: &str, melange: &BTreeMap<String, String>) -> Option<Lecture> {
        let types = melange.iter().map(|(tenseur, genre)| (&**tenseur, &**genre));
        let somme = || Some(Lecture::de_la_somme(&self.ecarts(types, Arrondi::Simple)?));
        self.connue(nom).or_else(somme)
    }

    /// Les prix quand chaque sorte de texte compte ce que disent `priorites`, et que la version s'arrondit ainsi.
    pub fn prix(&self, priorites: &Priorites, arrondi: Arrondi) -> Cow<'_, Mesures> {
        let mut prix = self.prix_simples(priorites);
        if arrondi == Arrondi::Fin && !self.gains.is_empty() {
            for (genre, ecart) in prix.to_mut().values_mut().flatten() {
                *ecart *= self.reste(genre, arrondi);
            }
        }
        prix
    }

    fn prix_simples(&self, priorites: &Priorites) -> Cow<'_, Mesures> {
        let fois = |nom: &String| priorites.get(nom).copied().unwrap_or(1.0).max(0.0);
        let tous: f64 = self.sortes.iter().map(|(nom, sorte)| fois(nom) * sorte.part).sum();
        if tous <= 0.0 || self.sortes.keys().all(|nom| fois(nom) == 1.0) {
            return Cow::Borrowed(&self.mesures);
        }
        let pese = |(tenseur, types): (&String, &Vec<(String, f64)>)| {
            let perd = |(nom, sorte): (&String, &Sorte)| {
                fois(nom) * sorte.part * sorte.tenseurs.get(tenseur).copied().unwrap_or(1.0)
            };
            let sien = self.sortes.iter().map(perd).sum::<f64>() / tous;
            let types = types.iter().map(|(genre, ecart)| (genre.clone(), ecart * sien));
            (tenseur.clone(), types.collect())
        };
        Cow::Owned(self.mesures.iter().map(pese).collect())
    }
}

/// Une divergence, en tokens changés sur 100, au plus (inégalité de Pinsker) : « 4 tokens sur 100 changent ».
pub fn change(ecart: f64) -> f64 {
    100.0 * (ecart.max(0.0) / 2.0).sqrt()
}

#[cfg(test)]
mod essais;
