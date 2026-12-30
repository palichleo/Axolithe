//! Toutes ses cartes ensemble : ce qu'elles portent d'un modèle à elles toutes. Ses couches ne se coupent pas : elles se répartissent ici comme
//! le lancement les répartira (`moe::cartes`), et ce qui se dit « tient » s'ouvre entier.

use super::{Calcul, Compte, en_go};
use crate::lab::chat::partage::Plan;
use crate::moe::cartes::repartir;
use crate::placement::Memoire;
use crate::placement::carte::Avec;

/// Ce que grossissent les tampons d'un modèle dense, dont le moteur enchaîne les calculs sur plusieurs cartes (mesuré : de 1,3 à 1,6). Un mélange
/// d'experts les fait en un seul exemplaire.
const ENCHAINES: f64 = 1.6;
/// Ce qu'on rend à chaque essai quand les couches ne se rangent pas : cette part de la plus lourde.
const PAS: f64 = 0.25;

/// La taille de toutes ces cartes ensemble, en Go ; rien quand il n'en a qu'une.
pub(super) fn total(cartes: &[Memoire]) -> Option<u64> {
    (cartes.len() > 1).then(|| cartes.iter().map(|carte| en_go(carte.totale as u64)).sum())
}

/// Ces cartes, dont les autres programmes tiennent tant à elles toutes, chacune sa part de maintenant.
pub(super) fn laissant(cartes: &[Memoire], autres: f64) -> Vec<Memoire> {
    let tenus: Vec<f64> = cartes.iter().map(|carte| carte.totale - carte.libre).collect();
    let tous: f64 = tenus.iter().sum();
    let part = |rang: usize| match tous > 0.0 {
        true => tenus[rang] / tous,
        false => f64::from(u8::from(rang == 0)),
    };
    let laisser = |(rang, carte): (usize, &Memoire)| Memoire {
        libre: (carte.totale - autres * part(rang)).max(0.0),
        ..*carte
    };
    cartes.iter().enumerate().map(laisser).collect()
}

/// La place de chacune pour des couches, dans l'ordre où le moteur les voit, et ce que chaque couche y prend de conversation.
pub(super) struct Places {
    cartes: Vec<f64>,
    par_couche: f64,
}

impl Calcul<'_> {
    /// La plus libre d'abord, avec la vision ; la dernière a la sortie et ce qui devine les mots.
    pub(super) fn places(&self, cartes: &[Memoire], compte: Compte) -> Places {
        let mut vues = cartes.to_vec();
        vues.sort_by(|une, autre| autre.libre.total_cmp(&une.libre));
        let experts = self
            .partage
            .original()
            .tenseurs
            .iter()
            .any(|un| un.nom.contains("_exps"));
        let (en_un, derniere) = (compte.calcul as f64, vues.len() - 1);
        let devineur = self.devine(compte.contexte) as f64;
        // (Sur plusieurs cartes, celui d'un modèle dense ne se sert plus de ses tampons : il lui en faut d'aussi grands.)
        let devineur = devineur + if experts || devineur == 0.0 { 0.0 } else { en_un };
        let avec = |rang: usize| Avec {
            calcul: en_un * if experts { 1.0 } else { ENCHAINES },
            projecteur: if rang == 0 { self.demande.projecteur as f64 } else { 0.0 },
            devineur: if rang == derniere { devineur } else { 0.0 },
        };
        let siennes = vues.iter().enumerate();
        Places {
            cartes: siennes
                .map(|(rang, carte)| carte.aux_couches(1.0, avec(rang)).max(0.0))
                .collect(),
            par_couche: compte.octets as f64 / self.tableau.nombre().max(1) as f64,
        }
    }

    /// Les couches de ce partage se rangent-elles, entières, dans ces places ?
    pub(super) fn se_range(&self, plan: &Plan, places: &Places) -> bool {
        let (couches, sortie) = self.tableau.portes(plan);
        let poids: Vec<f64> = couches.iter().map(|une| *une as f64 + places.par_couche).collect();
        repartir(&poids, &places.cartes, sortie as f64).is_some()
    }

    /// Le partage le plus fidèle qui s'y range, et la place qu'il avait pour ses poids.
    pub(super) fn pour_toutes(&self, places: &Places) -> (u64, Plan) {
        let toute: f64 = places.cartes.iter().sum();
        let mut libre = toute - places.par_couche * self.tableau.nombre() as f64;
        loop {
            let plan = self.partage.pour(libre.max(0.0) as u64);
            if !plan.tient || self.se_range(&plan, places) {
                return (libre.max(0.0) as u64, plan);
            }
            let lourde = self.tableau.portes(&plan).0.into_iter().max().unwrap_or(0) as f64;
            libre -= (PAS * (lourde + places.par_couche)).max(1.0);
        }
    }
}
