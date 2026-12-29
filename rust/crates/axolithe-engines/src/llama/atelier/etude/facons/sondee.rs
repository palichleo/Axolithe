//! La plus sûre : chaque tenseur est arrondi seul, et les réponses comparées à celles de l'original. Il doit tenir en entier là où il
//! se calcule.

use axolithe_models::lab::chat::disques::EnPassant;
use axolithe_models::lab::chat::moyens::Moyens;
use axolithe_models::lab::chat::{Original, Partage};

use crate::llama::atelier::etude::etapes::{Abime, Importance, Lu, Sonde};
use crate::llama::atelier::etude::{Etape, Facon};

pub struct Sondee;

impl Facon for Sondee {
    fn mesuree(&self) -> bool {
        true
    }

    fn convient(&self, original: &Original, moyens: &Moyens) -> bool {
        Partage::new(original.clone(), None).entier().carte <= moyens.place()
    }

    fn passe(&self, _: &Original, _: &Moyens, _: bool) -> EnPassant {
        EnPassant::default()
    }

    fn etapes(&self, _: bool) -> Vec<Box<dyn Etape>> {
        vec![
            Box::new(Importance { lu: Lu::Original }),
            Box::new(Sonde),
            Box::new(Abime { sonde: true }),
        ]
    }
}
