//! Remettre le moteur d'aplomb, et refaire la réponse : une fois, tant qu'aucune n'est venue. Elle déraille encore : l'utilisateur
//! apprend ce qui s'est passé. Une ouverture allégée ne compte pas, il lui reste chaque fois moins à perdre.

use super::Deraillement;
use crate::conduite::{Arret, Conduite};
use axolithe_core::file::Case;
use axolithe_core::{Code, Probleme};
use axolithe_engines::llama::Chute;

/// Ce qui suit une réponse qui a déraillé.
pub(in crate::conduite) enum Suite {
    /// La même est redemandée.
    Refaire,
    /// Refaite, elle déraille encore.
    Dire(Probleme),
}

impl Conduite {
    /// À faire avant de rendre sa place : la suivante n'y trouve rien d'abîmé.
    pub(in crate::conduite) async fn redresser(&self, deraillement: &Deraillement, case: Case) {
        match deraillement {
            Deraillement::Motif(motif) => {
                tracing::warn!(
                    "Réponse arrêtée dans la conversation {} : le modèle n'écrivait plus que {motif:?}, sans fin.",
                    self.vivant.conversation
                );
                if !self.services.modeles.distant() {
                    self.services.modeles.vider_la_place(case).await;
                }
            }
            // Il se rouvre quand la réponse le redemande.
            Deraillement::Chute(chute) => tracing::warn!(
                "Moteur arrêté tout seul dans la conversation {} : il se rouvre {}.",
                self.vivant.conversation,
                match chute {
                    Chute::Allegee => "sans deviner les mots suivants, ou avec une seule place",
                    Chute::TelQuel => "tel quel",
                }
            ),
        }
    }

    /// Ce qui en était reçu s'efface quand la réponse se refait, le reste du tour est gardé. Un service en ligne est payant :
    /// rien ne lui est redemandé.
    pub(in crate::conduite) async fn reprendre(
        &mut self,
        deraillement: Deraillement,
        sans_reflexion: bool,
    ) -> Result<Suite, Arret> {
        let compte = deraillement != Deraillement::Chute(Chute::Allegee);
        if self.services.modeles.distant() || (compte && std::mem::replace(&mut self.refaite, true)) {
            return Ok(Suite::Dire(Probleme::new(match deraillement {
                Deraillement::Motif(_) => Code::BoucleMotifSansFin,
                Deraillement::Chute(_) => Code::BoucleMoteurTombe,
            })));
        }
        self.reponses_du_tour.rendre();
        self.redemander("", sans_reflexion);
        self.attendre_le_modele().await?;
        Ok(Suite::Refaire)
    }
}
