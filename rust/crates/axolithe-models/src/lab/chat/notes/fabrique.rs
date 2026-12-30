//! Ce que la fabrique (`runner/factory/study.py`) trouve d'un modèle avec les cartes, une ligne chacun : l'énergie que l'arrondi à chaque
//! type ajoute à ce qui sort d'une matrice, et de combien la réponse bouge pour une unité de cette énergie, à chaque sorte de texte.
//! L'une fois l'autre, c'est ce que la réponse y perd : la perte suit l'énergie tant qu'elle est petite. Celles qui pèsent le plus sont
//! mesurées à chacun de leurs types ; celle qui attend sur le disque, à part : elle peut perdre plus que toutes les autres.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use super::entieres::Entiere;
use super::recette::Recette;
use super::{Mesures, Notes, Sorte, Sortes};

/// Ce que compte, dans la note d'une matrice, celle de la même matrice à la couche voisine. Quelques centaines de tokens donnent une note
/// à 10 ou 25 % près ; d'une couche à l'autre, elle change à peine. Calculé le 29/12/2026 avec les notes de Qwen3.5-4B (douze fois plus
/// de tokens) : ainsi lissée, le partage y perd moins de 1 %.
const VOISINE: f64 = 0.3;
/// Plus loin, elle ne compte plus.
const PORTEE: usize = 2;

/// Un nombre par sorte de texte, ou par type.
type Nombres = BTreeMap<String, f64>;

#[derive(Deserialize)]
#[serde(tag = "sort", rename_all = "lowercase")]
enum Ligne {
    Errors {
        tensor: String,
        found: Nombres,
    },
    Moves {
        tensor: String,
        found: Nombres,
    },
    Curves {
        tensor: String,
        found: BTreeMap<String, Nombres>,
    },
    /// (Elle ne compte pas dans ce que toutes perdent ensemble.)
    Apart {
        tensor: String,
    },
    Levels {
        found: Nombres,
    },
    /// (Une version entière, par son nom.)
    Whole {
        tensor: String,
        found: Entiere,
    },
    Gains {
        found: Nombres,
    },
}

/// Ce qui est trouvé : par tenseur, l'énergie de chaque type, et la note de chaque sorte de texte ; de ceux qui pèsent le plus, cette note à
/// chacun de leurs types ; ce qui multiplie ces notes, une part de ce que tous perdent ensemble, pour les dire en divergence ; et, de
/// quelques-uns, ce qu'il reste de cette énergie quand les cartes rattrapent l'erreur. Tout y est rangé : la même étude, relue, donne les
/// mêmes notes au dernier chiffre.
#[derive(Debug, Default)]
pub struct Trouve {
    energies: BTreeMap<String, Nombres>,
    notes: BTreeMap<String, Nombres>,
    courbes: BTreeMap<String, BTreeMap<String, Nombres>>,
    a_part: BTreeSet<String>,
    niveaux: Nombres,
    gains: Vec<Nombres>,
    /// Les versions entières, lues d'un coup.
    pub entieres: BTreeMap<String, Entiere>,
}

/// Le nom d'un tenseur sans le numéro de sa couche, et ce numéro.
fn place(nom: &str) -> (String, usize) {
    let mut morceaux: Vec<&str> = nom.split('.').collect();
    let couche = morceaux
        .iter()
        .position(|morceau| !morceau.is_empty() && morceau.bytes().all(|un| un.is_ascii_digit()));
    let numero = couche.map_or(0, |rang| morceaux.remove(rang).parse().unwrap_or(0));
    (morceaux.join("."), numero)
}

/// Chaque note rapprochée de celles de la même matrice dans les couches voisines : une moyenne de leurs logarithmes. Ce qui change à peine d'une
/// couche à l'autre, c'est ce qu'elles perdent au même type : `plus_leger`, l'énergie du plus léger des siens. Une couche où quelques tokens
/// rares en apportent dix fois plus ne perd pas davantage que ses voisines (Qwen 4, couche 26, mesuré le 29/12/2026).
fn lissees(notes: &BTreeMap<String, f64>, plus_leger: impl Fn(&str) -> f64) -> BTreeMap<&str, f64> {
    let mut suites: BTreeMap<String, Vec<(usize, &str, f64)>> = BTreeMap::new();
    for (nom, note) in notes {
        let (matrice, couche) = place(nom);
        // (Une matrice que la réponse ne sent pas du tout : la plus petite des notes.)
        let logarithme = note.max(f64::MIN_POSITIVE).ln() + plus_leger(nom).ln();
        suites.entry(matrice).or_default().push((couche, nom, logarithme));
    }
    let mut rendues = BTreeMap::new();
    for suite in suites.values_mut() {
        suite.sort_by_key(|(couche, ..)| *couche);
        for (rang, (_, nom, _)) in suite.iter().enumerate() {
            let voisines = suite.iter().enumerate().skip(rang.saturating_sub(PORTEE));
            let (mut somme, mut poids) = (0.0, 0.0);
            for (autre, (.., logarithme)) in voisines.take_while(|(autre, _)| *autre <= rang + PORTEE) {
                let compte = VOISINE.powi(i32::try_from(autre.abs_diff(rang)).unwrap_or(i32::MAX));
                somme += compte * logarithme;
                poids += compte;
            }
            rendues.insert(*nom, (somme / poids - plus_leger(nom).ln()).exp());
        }
    }
    rendues
}

/// Une sorte de texte : sa part, ce qu'elle perdrait en tout si chaque matrice s'arrondissait, et ce qu'elle perd à chaque type de chacune.
struct Pesee<'a> {
    nom: &'a str,
    part: f64,
    perdrait: f64,
    pertes: BTreeMap<&'a str, Vec<(&'a str, f64)>>,
}

impl<'a> Pesee<'a> {
    /// Ce qu'elle perd à chaque type de cette matrice.
    fn siennes(&self, tenseur: &str) -> &[(&'a str, f64)] {
        self.pertes.get(tenseur).map_or(&[], Vec::as_slice)
    }
}

/// Ce que perd une matrice, tous ses types ensemble : une moyenne de leurs logarithmes.
fn en_moyenne(pertes: &[(&str, f64)]) -> f64 {
    let logarithmes: Vec<f64> = pertes
        .iter()
        .filter(|(_, une)| *une > 0.0)
        .map(|(_, une)| une.ln())
        .collect();
    match logarithmes.len() {
        0 => 0.0,
        nombre => (logarithmes.iter().sum::<f64>() / nombre as f64).exp(),
    }
}

impl Trouve {
    /// Les lignes d'une étude, celle qu'une coupure a laissée en route comprise : elle ne compte pas.
    pub fn lire(lignes: &str) -> Trouve {
        let mut trouve = Trouve::default();
        for ligne in lignes.lines().filter_map(|ligne| serde_json::from_str(ligne).ok()) {
            match ligne {
                Ligne::Errors { tensor, found } => _ = trouve.energies.insert(tensor, found),
                Ligne::Moves { tensor, found } => _ = trouve.notes.insert(tensor, found),
                Ligne::Curves { tensor, found } => _ = trouve.courbes.insert(tensor, found),
                Ligne::Apart { tensor } => _ = trouve.a_part.insert(tensor),
                Ligne::Levels { found } => trouve.niveaux = found,
                Ligne::Whole { tensor, found } => _ = trouve.entieres.insert(tensor, found),
                Ligne::Gains { found } => trouve.gains.push(found),
            }
        }
        trouve
    }

    /// L'énergie que ce type ajoute à ce qui sort de cette matrice.
    pub fn energie(&self, tenseur: &str, genre: &str) -> Option<f64> {
        let siennes = self.energies.get(tenseur)?.iter();
        siennes
            .clone()
            .find(|(nom, _)| nom.eq_ignore_ascii_case(genre))
            .map(|(_, energie)| *energie)
    }

    /// Ce qu'une étude par les cartes a appris, réglée ainsi.
    pub fn notes(&self, recette: &Recette) -> Notes {
        let (mesures, sortes) = self.prix(&recette.parts);
        Notes {
            mesuree: true,
            mesures,
            sortes,
            gains: self.gains(),
            recette: recette.numero,
            ..Notes::default()
        }
    }

    /// Ce qu'il reste de l'erreur de chaque type : la moyenne, en logarithmes, des tenseurs où c'est mesuré.
    fn gains(&self) -> BTreeMap<String, f64> {
        let mut tous: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        for (genre, reste) in self.gains.iter().flatten().filter(|(_, reste)| **reste > 0.0) {
            tous.entry(genre.to_ascii_lowercase()).or_default().push(reste.ln());
        }
        let moyenne = |restes: Vec<f64>| (restes.iter().sum::<f64>() / restes.len() as f64).exp();
        tous.into_iter()
            .map(|(genre, restes)| (genre, moyenne(restes)))
            .collect()
    }

    /// Ce que cette sorte de texte perd quand la matrice s'arrondit à chacun de ses types. `note` : celle de la matrice, quand elle n'a pas sa
    /// courbe : la perte suit alors l'énergie. Un type que la courbe ne dit pas se lit comme le suivant, plus gros.
    fn pertes(&self, tenseur: &str, sorte: &str, note: f64) -> Vec<(&str, f64)> {
        let Some(energies) = self.energies.get(tenseur) else {
            return Vec::new();
        };
        let courbe = self.courbes.get(tenseur);
        let sienne = |energie: f64| {
            let notes = courbe?.iter().filter_map(|(genre, notes)| {
                let lue = *energies.get(genre)?;
                (lue >= energie).then_some((lue, *notes.get(sorte)?))
            });
            notes
                .min_by(|(une, _), (autre, _)| une.total_cmp(autre))
                .map(|(_, note)| note)
        };
        let niveau = self.niveaux.get(sorte).copied().unwrap_or(1.0);
        let perd = |energie: f64| energie * sienne(energie).unwrap_or(note) * niveau;
        let toutes = energies.iter().map(|(genre, energie)| (genre.as_str(), perd(*energie)));
        toutes.collect()
    }

    /// Ce que coûte chaque type de chaque tenseur, chaque sorte de textes comptant pour sa part (`Recette::parts` ; toutes autant quand elle
    /// ne la dit pas) ; et, de chacune, ce qu'elle y perd à côté de cette moyenne. Un tenseur que les textes n'ont pas traversé n'y est pas.
    ///
    /// La part d'une sorte est celle de tout ce qu'elle perdrait, pas de ce qu'un token y perd : une phrase sue par cœur perd dix fois plus
    /// qu'une autre, et déciderait seule de tout. (29/12/2026, Qwen3.5-4B : le partage fait en les ajoutant telles quelles était jugé 20 %
    /// moins fidèle.)
    pub(super) fn prix(&self, parts: &BTreeMap<String, f64>) -> (Mesures, Sortes) {
        let mut par_sorte: BTreeMap<&str, BTreeMap<String, f64>> = BTreeMap::new();
        for (tenseur, notes) in &self.notes {
            for (sorte, note) in notes {
                par_sorte.entry(sorte).or_default().insert(tenseur.clone(), *note);
            }
        }
        let part = |sorte: &str| parts.get(sorte).copied().unwrap_or(1.0);
        let toutes: f64 = par_sorte.keys().map(|sorte| part(sorte)).sum();
        let plus_leger = |tenseur: &str| {
            let siennes = self
                .energies
                .get(tenseur)
                .into_iter()
                .flatten()
                .map(|(_, energie)| *energie);
            siennes.reduce(f64::max).filter(|energie| *energie > 0.0).unwrap_or(1.0)
        };
        let peser = |(nom, notes)| {
            let (nom, notes): (&&str, _) = (nom, lissees(notes, plus_leger));
            let siennes = notes
                .iter()
                .map(|(tenseur, note)| (*tenseur, self.pertes(tenseur, nom, *note)));
            let pertes: BTreeMap<&str, Vec<(&str, f64)>> = siennes.collect();
            let ensemble = pertes.iter().filter(|(tenseur, _)| !self.a_part.contains(**tenseur));
            let perdrait: f64 = ensemble.map(|(_, siennes)| en_moyenne(siennes)).sum();
            Pesee {
                nom,
                part: part(nom) / toutes.max(f64::MIN_POSITIVE),
                perdrait: perdrait.max(f64::MIN_POSITIVE),
                pertes,
            }
        };
        let pesees: Vec<Pesee<'_>> = par_sorte.iter().map(peser).collect();
        let ensemble: f64 = pesees.iter().map(|une| une.part * une.perdrait).sum();
        // Ce qu'une sorte y perd, ramené à ce que perdent toutes ensemble.
        let ramenee = |une: &Pesee<'_>, perd: f64| ensemble * une.part * perd / une.perdrait;
        let (mut mesures, mut sortes) = (Mesures::new(), Sortes::new());
        for tenseur in self.notes.keys().filter(|nom| self.energies.contains_key(*nom)) {
            let genres = pesees.first().map_or(&[][..], |une| une.siennes(tenseur));
            let prix = genres.iter().enumerate().map(|(rang, (genre, _))| {
                let perd = pesees.iter().map(|une| ramenee(une, une.siennes(tenseur)[rang].1));
                ((*genre).to_string(), perd.sum())
            });
            mesures.insert(tenseur.clone(), prix.collect());
            let moyenne = pesees.iter().map(|une| ramenee(une, en_moyenne(une.siennes(tenseur))));
            let moyenne = moyenne.sum::<f64>().max(f64::MIN_POSITIVE);
            for une in &pesees {
                let sorte = sortes.entry(une.nom.to_string()).or_insert_with(|| Sorte {
                    part: une.part,
                    ..Sorte::default()
                });
                let perd = en_moyenne(une.siennes(tenseur));
                sorte.tenseurs.insert(tenseur.clone(), perd / moyenne);
            }
        }
        (mesures, sortes)
    }
}
