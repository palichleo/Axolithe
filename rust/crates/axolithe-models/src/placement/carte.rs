//! Ce qu'une carte a pour les couches d'un modèle, une fois retiré tout le reste. Un seul calcul : celui qui ouvre un modèle (`moe`, `profils`)
//! et celui qui en prévoit une version à la taille d'une carte (`lab::chat::prevision`) passent par ici. Ce qui est prévu s'ouvre comme prévu.

use super::{MIO, Memoire, marge_de_carte};

/// Ce que le moteur prend sur une carte à côté du modèle ; mesuré avec CUDA de 100 à 210 Mio, puis de 184 à 409 le 29/12/2026 (b13712 et b13759, une
/// ou deux cartes) : la marge paie ce qui dépasse.
pub(crate) const MOTEUR: f64 = 256.0 * MIO;

/// Ce qui vient avec un modèle sur une carte, ses couches à part, en octets.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Avec {
    /// Les tampons où elle calcule.
    pub calcul: f64,
    /// Le fichier qui lui fait voir les images ; 0 : il n'en a pas, ou pas sur cette carte.
    pub projecteur: f64,
    /// Ce qui devine ses mots suivants, poids compris ; 0 : rien, ou pas sur cette carte.
    pub devineur: f64,
}

impl Memoire {
    /// Ce qu'elle a pour les couches d'un modèle : leurs poids, et leur part de la conversation. `marges` : combien de fois la marge
    /// d'Axolithe y reste libre. Négatif : elle ne porte même pas ce qui vient avec elles.
    pub fn aux_couches(self, marges: f64, avec: Avec) -> f64 {
        let a_cote = avec.calcul + octets_projecteur(avec.projecteur) + avec.devineur;
        self.libre - marge_de_carte(self.totale) * marges - MOTEUR - a_cote
    }
}

/// Le projecteur sur la carte : son fichier et le tampon où il voit une image, qui grandit avec lui (248 Mio mesurés
/// pour un projecteur de 858 Mio, 813 pour un de 3 219 Mio).
pub fn octets_projecteur(taille: f64) -> f64 {
    if taille > 0.0 {
        taille + (256.0 * MIO).max(taille / 4.0)
    } else {
        0.0
    }
}
