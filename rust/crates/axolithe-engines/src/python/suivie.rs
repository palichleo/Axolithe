//! La préparation de l'environnement, son avancée dite à qui la demande : l'installeur, le Lab, un bloc.

use std::time::Duration;

use axolithe_core::{Annulation, Code, Probleme, disque};

use super::environnement::{Environnement, EtatPreparation, place_prise};

/// Entre deux mots de l'avancée.
const PAS: Duration = Duration::from_millis(500);
/// Ce que l'avancée ne dépasse pas d'elle-même, en centièmes : la fin se dit quand elle est là.
const AVANT_LA_FIN: u64 = 98;

impl Environnement {
    /// `assurer`, avec son avancée : pris, sur combien, ce qui se fait. uv ne dit pas où il en est : la place prise sur le disque
    /// depuis le départ le dit pour lui, et elle ne recule jamais. `annulation` arrête tout ; ce qui est téléchargé reste.
    pub async fn assurer_en_disant(
        &self,
        annulation: &Annulation,
        dire: &(dyn Fn(u64, u64, String) + Send + Sync),
    ) -> Result<(), Probleme> {
        let total = place_prise(self.options().systeme.os);
        let libre = || disque::place(self.dossier().parent().unwrap_or(self.dossier())).map_or(0, |place| place.libre);
        let (depart, mut pris) = (libre(), 0u64);
        let travail = self.assurer(false);
        tokio::pin!(travail);
        let fait = loop {
            tokio::select! {
                fait = &mut travail => break fait,
                () = annulation.annulee() => {
                    self.annuler().await;
                    return Err(Probleme::new(Code::OperationAnnulee));
                }
                () = tokio::time::sleep(PAS) => {}
            }
            let statut = self.statut();
            if statut.state == EtatPreparation::Installing {
                pris = pris.max(depart.saturating_sub(libre())).min(total / 100 * AVANT_LA_FIN);
                dire(pris, total, statut.progress);
            }
        };
        fait.map(|_| ())
    }
}
