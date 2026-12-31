//! Axolithe, la feuille de calcul. Le modèle écrit des lignes (`q [kN/m] = 12 | Charge`, `M [kN.m] = q*L^2/8 | Moment`) ; cette
//! crate les lit, les comprend, les calcule deux fois et rend des textes prêts à montrer. Rien d'autre : ni disque, ni réseau, ni
//! horloge, ni bibliothèque.
//!
//! - `feuille` : les lignes, et ce qu'on en change (`avec`, `changer`) ; `ligne`, `lecture`, `nombre_ecrit` les lisent.
//! - `sens` : chaque nom existe, chaque unité tombe juste (`unites`, `dimension`, `calendrier`, `angles`), aucune conversion n'est faite deux
//!   fois (`conversions`), chaque contrôle passe par une autre route.
//! - `premier` : le calcul qui s'affiche, exact tant que c'est possible (`fraction`, `nombre`).
//! - `second` : le même « entre tant et tant » (`intervalle`), par d'autres méthodes. Il ne prend rien au premier, sauf la formule
//!   lue : c'est elle aussi que la page dessine.
//! - `essai` : des lignes envoyées, une feuille montrable ou toutes ses fautes.
//! - `calcul` : les deux comparés, la réponse rédigée, en textes (`ecrire`, `dessin`, `reponse`).
//! - `modele` : ce que le modèle en lit ; `origine`, d'où vient un nombre ; `changement`, ce que l'utilisateur y a changé.
//! - `fautes` : ce qui ne va pas, dit au modèle avec sa ligne et la façon de l'écrire.
//!
//! « Vérifié » porte sur le compte et sur les unités ; sur la formule seulement quand le modèle en a écrit une autre route
//! (`check`), et jamais sur l'énoncé.

mod angles;
mod bornes;
pub mod calcul;
mod calendrier;
mod changement;
mod conversions;
mod dessin;
mod dimension;
mod ecrire;
mod essai;
mod fautes;
mod feuille;
mod formule;
mod fraction;
mod intervalle;
mod lecture;
mod ligne;
pub mod modele;
mod nombre;
mod nombre_ecrit;
mod noms;
pub mod origine;
mod premier;
mod rangs;
mod reponse;
mod second;
mod sens;
mod tournures;
mod unites;

use std::collections::BTreeSet;

pub use calcul::Calcul;
pub use changement::Changement;
pub use essai::{Essai, essayer};
pub use fautes::{Cle, Faute, Raison};
pub use feuille::{Feuille, Place};

/// La feuille comprise, calculée et contrôlée ; ou toutes ses fautes. `douteuses` : les données que personne n'a données.
pub fn calculer(feuille: &Feuille, douteuses: &BTreeSet<Cle>) -> Result<Calcul, Vec<Faute>> {
    let sens = sens::comprendre(feuille)?;
    Ok(calcul::calculer(&sens, douteuses))
}
