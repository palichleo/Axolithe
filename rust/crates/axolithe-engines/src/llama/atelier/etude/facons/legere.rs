//! Pour un modèle trop gros pour cette machine : une version légère lit nos textes à sa place, et le moteur choisit lui-même, de
//! taille en taille, d'après les poids de l'original. Mesuré le 28/12/2026 sur Qwen3.5-4B : ces notes valent celles de l'original, et
//! il manque ce que la sonde apporte.

use axolithe_models::lab::chat::disques::EnPassant;
use axolithe_models::lab::chat::moyens::Moyens;
use axolithe_models::lab::chat::{Original, Plan};

use crate::llama::atelier::etude::etapes::{Abime, Alleger, Importance, Lu, Paliers, version_legere};
use crate::llama::atelier::etude::{Etape, Facon};

pub struct Legere;

impl Facon for Legere {
    fn mesuree(&self) -> bool {
        false
    }

    fn convient(&self, _: &Original, _: &Moyens) -> bool {
        true
    }

    fn passe(&self, original: &Original, moyens: &Moyens, _: bool) -> EnPassant {
        let Plan { octets, .. } = version_legere(original, moyens);
        EnPassant {
            lecteur: octets,
            ..EnPassant::default()
        }
    }

    fn etapes(&self, _: bool) -> Vec<Box<dyn Etape>> {
        vec![
            Box::new(Alleger { par_les_cartes: false }),
            Box::new(Importance { lu: Lu::Legere }),
            Box::new(Abime { sonde: false }),
            Box::new(Paliers),
        ]
    }
}
