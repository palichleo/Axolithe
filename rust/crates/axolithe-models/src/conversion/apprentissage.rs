//! Écrite, une version d'un modèle de chat apprend de ce que répondait son original (`runner.factory.tuning`) : ce qu'elle y a gagné, ce
//! qu'elle y gagnerait encore, et où elle s'arrête. Tout s'y compte en pas ; la page en fait des minutes.

use serde::{Deserialize, Serialize};

/// Un pas, et la part du chemin vers son original qu'elle a faite, ou ferait, à ce pas.
pub type Gain = (u32, f64);

/// Où elle en est : la fabrique le dit après chaque pas, la page le lit tel quel.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Apprentissage {
    pub step: u32,
    /// Au-delà, elle s'arrête quoi qu'il arrive.
    pub most: u32,
    /// Ce que dure un pas, en secondes.
    pub pace: f64,
    /// Ce qui a été mesuré, et ce qui viendrait ensuite.
    pub gains: Vec<Gain>,
    pub coming: Vec<Gain>,
    /// Le pas où elle s'arrête d'elle-même : elle n'a presque plus rien à gagner.
    pub ends: u32,
    /// Le pas où l'utilisateur veut qu'elle s'arrête ; rien : à `ends`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<u32>,
}
