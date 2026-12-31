//! Un instant ne décide de rien : une cinématique, un retour au bureau, un menu ne rangent ni ne rouvrent un modèle.

use std::time::{Duration, Instant};

use super::regle::{Avis, Raison};

/// Entre deux regards, au moins. Un regard dure une seconde (les compteurs de la carte se lisent sur un temps) : il ne
/// prend jamais plus du tiers du temps.
pub const PAS: Duration = Duration::from_secs(3);

/// La décision, tenue dans le temps. Elle change quand le contraire a duré `patience` : ce que rouvrir le modèle prend
/// sur cet ordinateur. Se tromper ne coûte alors jamais plus que ce qui a été attendu.
#[derive(Debug, Clone)]
pub struct Suivi {
    patience: Duration,
    avis: Avis,
    contraire: Option<Instant>,
    attente: Duration,
}

impl Suivi {
    pub fn new(patience: Duration) -> Suivi {
        Suivi {
            patience,
            avis: Raison::Personne.into(),
            contraire: None,
            attente: PAS,
        }
    }

    /// Le modèle a mis ce temps-là à s'ouvrir, la dernière fois.
    pub fn patienter(&mut self, patience: Duration) {
        self.patience = patience;
    }

    /// Ce qui se voit à cet instant ; rend la décision.
    pub fn voir(&mut self, vu: Avis, maintenant: Instant) -> Avis {
        let pareil = vu == self.avis && self.contraire.is_none();
        if vu.rendre == self.avis.rendre {
            self.avis = vu;
            self.contraire = None;
        } else {
            let depuis = *self.contraire.get_or_insert(maintenant);
            if maintenant.saturating_duration_since(depuis) >= self.patience {
                self.avis = vu;
                self.contraire = None;
            }
        }
        // Rien ne bouge : de moins en moins souvent, sans dépasser ce qu'il faut de toute façon attendre.
        self.attente = if pareil {
            (self.attente * 2).min(self.patience).max(PAS)
        } else {
            PAS
        };
        self.avis
    }

    /// Le temps à laisser passer avant le regard suivant.
    pub fn attente(&self) -> Duration {
        self.attente
    }
}
