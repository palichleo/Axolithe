//! Étudier un modèle : ce que coûte chaque type de chaque tenseur. Il y a plusieurs façons de le faire (`Facon`), chacune une suite
//! d'étapes (`Etape`) ; la première qui convient à cette machine et à ce modèle est prise. En ajouter une, c'est un fichier dans
//! `etude/facons` et une ligne dans `FACONS` : ni les notes qu'elle rend, ni qui l'appelle ne changent.

mod etapes;
mod facons;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use axolithe_core::{Annulation, Code, Probleme};
use axolithe_machine::processus::Commande;
use axolithe_models::lab::chat::disques::EnPassant;
use axolithe_models::lab::chat::moyens::Moyens;
use axolithe_models::lab::chat::notes::cloches::Cloche;
use axolithe_models::lab::chat::notes::{Essai, Notes};
use axolithe_models::lab::chat::{Chantier, Melange, Original};
use futures_util::future::BoxFuture;
use serde::Serialize;

use super::Atelier;
use crate::outils::{Fin, suivre};
use crate::python::fabrique::{Fabrique, memoire_pleine};

pub use etapes::Seize;

/// Dans l'ordre de ce qu'elles valent.
const FACONS: [&dyn Facon; 3] = [&facons::ParLesCartes, &facons::Sondee, &facons::Legere];

/// Ce que fait une étape, tel que la page le lit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Travail {
    /// Le modèle livré en dossier s'écrit en un fichier, dans ses 16 bits.
    Whole,
    /// Une version légère s'écrit, qui tient là où l'original ne tient pas.
    Light,
    /// Il lit nos textes.
    Texts,
    /// Chaque partie est arrondie seule.
    Parts,
    /// Ce que chaque précision abîme de chaque partie.
    Weights,
    /// Ce que le moteur choisit, de taille en taille ; ou, par les cartes, ce que perdent des versions entières de plusieurs tailles.
    Sizes,
}

/// Où en est une étape.
#[derive(Debug, Clone, PartialEq)]
pub enum Pas {
    /// Elle passe à un autre travail, qui commence à cette part d'elle, et en prend tant.
    Passe(Travail, f64, f64),
    /// De 0 à 1, quand rien ne se compte.
    Part(f64),
    /// Tant sur tant.
    Compte(usize, usize),
    /// La cloche des poids d'un tenseur, quand c'est l'étape qui les lit.
    Cloche(String, Cloche),
    /// Un tenseur vient d'être lu, par son nom ; ou essayé.
    Lu(String),
    Essai(Essai),
}

/// Qui suit une étude : à qui elle parle, et ce qui l'arrête.
pub struct Suivi<'a> {
    pub dire: &'a (dyn Fn(Pas) + Send + Sync),
    pub annulation: &'a Annulation,
}

/// Le banc d'une étude : le modèle, l'outil, la machine, et où poser les fichiers.
pub struct Banc<'a> {
    pub atelier: &'a Atelier,
    /// Les cartes, quand elles savent le faire ici.
    pub fabrique: Option<&'a Fabrique>,
    pub original: &'a Original,
    /// Les mélanges de l'outil, tels qu'il les écrirait de lui.
    pub connus: &'a BTreeMap<String, Melange>,
    /// Le modèle en 16 ou 32 bits. D'un modèle livré en dossier, il s'écrit d'abord, pour les façons qui le lisent.
    pub modele: &'a Path,
    /// Son nom, pour le dire quand cela rate.
    pub nom: &'a str,
    pub moyens: &'a Moyens,
    pub chantier: &'a Chantier,
    /// Ce que la dernière étape en tire.
    appris: Mutex<Notes>,
}

pub trait Etape: Send + Sync {
    fn travail(&self) -> Travail;

    /// Lui faut-il les cartes ?
    fn cartes(&self) -> bool {
        false
    }

    /// Le temps qu'elle prend, à côté des autres (mesuré sur un vrai modèle ; l'avancée se corrige à mesure).
    fn duree(&self) -> f64;

    /// Une étude arrêtée en route l'avait finie : elle ne se refait pas.
    fn faite(&self, _: &Banc<'_>) -> bool {
        false
    }

    fn faire<'a>(&'a self, banc: &'a Banc<'_>, suivi: &'a Suivi<'_>) -> BoxFuture<'a, Result<(), Probleme>>;
}

pub trait Facon: Send + Sync {
    /// Ses prix sont des divergences : les réponses ont été comparées.
    fn mesuree(&self) -> bool;

    fn convient(&self, original: &Original, moyens: &Moyens) -> bool;

    /// Ce que cette machine lui laisse : ce qu'elle garde pour elle à côté du modèle est déjà pris.
    fn moyens(&self, _: &Original, moyens: &Moyens) -> Moyens {
        moyens.clone()
    }

    /// Elle lit le modèle en un fichier, dans ses 16 bits : livré en dossier, il s'écrit d'abord.
    fn d_un_fichier(&self) -> bool {
        true
    }

    /// Ce qu'elle écrit sur le disque et n'y laisse pas. `fichier` : le modèle est déjà un fichier du moteur, pas un dossier.
    fn passe(&self, original: &Original, moyens: &Moyens, fichier: bool) -> EnPassant;

    /// `relire` : le modèle est déjà étudié, il manque seulement ce qu'entend chaque matrice.
    fn etapes(&self, relire: bool) -> Vec<Box<dyn Etape>>;
}

/// Celle qui fait travailler les cartes, quand elles peuvent porter ce modèle, même réduit.
pub fn par_les_cartes(original: &Original, moyens: &Moyens) -> Option<&'static dyn Facon> {
    let mut siennes = FACONS.into_iter().filter(|facon| !facon.d_un_fichier());
    siennes.find(|facon| facon.convient(original, moyens))
}

/// La meilleure de celles qui se font par l'outil du moteur, au processeur : pour un modèle dont les cartes ne peuvent rien apprendre.
pub fn par_l_outil(original: &Original, moyens: &Moyens) -> Option<&'static dyn Facon> {
    let mut siennes = FACONS.into_iter().filter(|facon| facon.d_un_fichier());
    siennes.find(|facon| facon.convient(original, moyens))
}

impl<'a> Banc<'a> {
    pub fn new(
        (atelier, fabrique): (&'a Atelier, Option<&'a Fabrique>),
        (nom, modele): (&'a str, &'a Path),
        (original, connus): (&'a Original, &'a BTreeMap<String, Melange>),
        moyens: &'a Moyens,
        chantier: &'a Chantier,
    ) -> Self {
        Banc {
            atelier,
            fabrique,
            original,
            connus,
            modele,
            nom,
            moyens,
            chantier,
            appris: Mutex::default(),
        }
    }

    fn appris(&self) -> MutexGuard<'_, Notes> {
        self.appris.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ce que l'étude a appris, une fois toutes ses étapes faites.
    pub fn notes(&self, facon: &dyn Facon) -> Result<Notes, Probleme> {
        let appris = std::mem::take(&mut *self.appris());
        if appris.mesures.is_empty() {
            return Err(self.rate("aucun tenseur mesuré"));
        }
        Ok(Notes {
            mesuree: facon.mesuree(),
            essais: self.chantier.essais().filter(|_| facon.mesuree()).unwrap_or_default(),
            ..appris
        })
    }

    /// L'étude n'a pas pu se faire : la mémoire qui manque se dit, le reste va au journal.
    fn rate(&self, mots: &str) -> Probleme {
        let code = if memoire_pleine(mots) {
            Code::LabEtudeMemoire
        } else {
            Code::LabEtudeRatee
        };
        Probleme::new(code).avec("fichier", self.nom).cause(mots)
    }

    /// Lance un outil jusqu'au bout.
    async fn lancer(&self, commande: Commande, suivi: &Suivi<'_>, lire: impl FnMut(&str)) -> Result<(), Probleme> {
        match suivre(commande, suivi.annulation, lire).await? {
            Fin::Reussie => Ok(()),
            Fin::Ratee(mots) => Err(self.rate(&mots)),
        }
    }
}

#[cfg(test)]
mod essais;
