//! Le moteur de cet ordinateur a déraillé pendant une réponse. Reconnaître (`signes.rs`) et réparer (`remede.rs`) ne se
//! connaissent que par ce qui est arrivé : une panne de plus est un signe de plus, et son remède.

mod remede;
mod signes;

use axolithe_engines::llama::Chute;

pub(super) use remede::Suite;
pub(super) use signes::{Coupee, constater};

/// Ce qui est arrivé.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Deraillement {
    /// Il n'écrivait plus que ce motif, sans fin.
    Motif(String),
    /// Il s'est arrêté tout seul.
    Chute(Chute),
}
