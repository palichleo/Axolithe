//! Une conversion qu'un autre travail attend : celle d'un fichier téléchargé, que son téléchargement mène jusqu'au bout.

use axolithe_core::{Annulation, Code, Probleme};

use super::{Conversions, Piece};
use crate::telechargements::EtatTache;

impl Conversions {
    /// Convertit `piece` et attend la fin ; l'annulation l'arrête, et rien n'en reste.
    pub(crate) async fn mener(&self, piece: Piece, annulation: &Annulation) -> Result<(), Probleme> {
        self.commencer(vec![piece], 0)?;
        let fin = self.0.verrou().fin.take();
        if let Some(mut fin) = fin {
            tokio::select! {
                _ = &mut fin => {}
                () = annulation.annulee() => {
                    self.arreter();
                    let _ = fin.await;
                }
            }
        }
        let mut tache = self.0.verrou();
        match tache.etat.state {
            EtatTache::Done => Ok(()),
            EtatTache::Cancelled => Err(Probleme::new(Code::OperationAnnulee)),
            EtatTache::Idle | EtatTache::Running | EtatTache::Error => Err(tache
                .echec
                .take()
                .unwrap_or_else(|| Probleme::interne("conversion interrompue"))),
        }
    }
}
