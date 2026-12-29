//! Un moteur qui déraille : il s'arrête tout seul, ou ce qu'il a lu à une place est abîmé et il n'y écrit plus rien de sensé. Ce
//! qui l'apprend, et ce qui le remet d'aplomb.

use std::time::{Duration, Instant};

use axolithe_core::file::Case;

use super::Moteur;
use crate::etat::EtatModele;

/// Un moteur tombé : le temps d'apprendre comment, une fois sa connexion coupée.
const CHUTE: Duration = Duration::from_secs(5);

/// Comment un moteur prêt vient de s'arrêter tout seul.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chute {
    /// Il devinait les mots suivants, ou tenait plusieurs places : il se rouvrira sans.
    Allegee,
    /// Il se rouvrira tel quel.
    TelQuel,
}

impl Moteur {
    /// Vient-il de s'arrêter tout seul, une fois prêt ? Demandé dès que sa connexion est coupée, avant que sa fin soit lue ;
    /// vrai jusqu'à ce qu'il soit rouvert.
    pub async fn chute(&self) -> Option<Chute> {
        let fin = Instant::now() + CHUTE;
        loop {
            {
                let interieur = self.verrou();
                if interieur.chute.is_some() || interieur.etat != EtatModele::Ready || Instant::now() >= fin {
                    return interieur.chute;
                }
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Ce qui a été lu à cette case ne vaut plus rien : sa place est vidée, et sa conversation, où qu'elle revienne, sera
    /// relue en entier. Vider ne suffit pas : le moteur la chercherait dans sa mémoire vive, où il a pu en ranger une copie
    /// abîmée.
    pub async fn vider_la_place(&self, case: Case) {
        let place = if self.places() == 1 { 0 } else { case.numero };
        let Some(porte) = self.porte() else { return };
        self.verrou().a_relire.extend(case.qui);
        let tenait = porte
            .vues()
            .await
            .and_then(|vues| Some(vues.get(usize::from(place))?.jetons));
        let videe = porte.effacer(place).await;
        tracing::warn!(
            "La place {place} du moteur a déraillé avec {} jetons lus : {}, sa conversation sera relue en entier.",
            tenait.map_or_else(|| "?".to_string(), |jetons| jetons.to_string()),
            if videe { "elle est vidée" } else { "il ne la vide pas" }
        );
    }

    /// La demande qui part pour lui doit-elle tout relire ? Vrai une fois.
    pub fn relit_tout(&self, qui: Option<u64>) -> bool {
        qui.is_some_and(|qui| self.verrou().a_relire.remove(&qui))
    }
}
