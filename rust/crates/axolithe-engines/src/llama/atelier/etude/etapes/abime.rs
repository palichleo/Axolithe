//! Ce que chaque type abîme de chaque tenseur de l'original, sur le processeur (`llama-quantize --state-file`). Avec les essais de la
//! sonde, ce que la réponse y perd ; sans eux, de quoi laisser le moteur choisir (`paliers`). Interrompu, il note ce qu'il a jugé, et
//! ne juge ensuite que le reste.

use axolithe_core::Probleme;
use axolithe_models::lab::chat::moyens::cadence;
use axolithe_models::lab::chat::notes::etat;
use futures_util::FutureExt;
use futures_util::future::BoxFuture;

use crate::llama::atelier::etude::{Banc, Etape, Pas, Suivi, Travail};

pub struct Abime {
    /// Les réponses ont été comparées.
    pub sonde: bool,
}

/// « target_bpw_type: - processing tensor     blk.0.ffn_down.weight     (    23592960 elements) ».
pub fn lire_tenseur(ligne: &str) -> Option<&str> {
    ligne.split_once("- processing tensor ")?.1.split_whitespace().next()
}

impl Etape for Abime {
    fn travail(&self) -> Travail {
        Travail::Weights
    }

    fn duree(&self) -> f64 {
        190.0
    }

    fn faire<'a>(&'a self, banc: &'a Banc<'_>, suivi: &'a Suivi<'_>) -> BoxFuture<'a, Result<(), Probleme>> {
        async move {
            let nombre = banc.original.tenseurs.iter().filter(|un| un.s_arrondit()).count();
            // Ce qu'une étude arrêtée en route avait déjà jugé.
            let deja = tokio::fs::read(banc.chantier.etat()).await.unwrap_or_default();
            let mut vus = etat::lire(&deja).map_or(0, |juges| juges.len());
            let lire = |ligne: &str| {
                if let Some(tenseur) = lire_tenseur(ligne) {
                    vus += 1;
                    (suivi.dire)(Pas::Compte(vus, nombre.max(vus)));
                    // (Essayé par la sonde, il est déjà dit.)
                    if !self.sonde {
                        (suivi.dire)(Pas::Lu(tenseur.to_string()));
                    }
                }
            };
            let note = if self.sonde { "measured" } else { "estimated" };
            let coeurs = std::thread::available_parallelism().map_or(1, usize::from);
            let libre = axolithe_machine::direct::memoire_vive().1;
            let sienne = cadence(banc.original, libre, coeurs);
            tracing::info!("étude : {sienne:?}, {} Mio libres", libre >> 20);
            let commande = banc
                .atelier
                .viser((banc.modele, banc.original), banc.chantier, 0, note, Some(sienne));
            banc.lancer(commande.s_interrompt(), suivi, lire).await?;
            if !self.sonde {
                return Ok(());
            }
            let octets = tokio::fs::read(banc.chantier.etat()).await.map_err(Probleme::interne)?;
            let erreurs = etat::lire(&octets).ok_or_else(|| banc.rate("état de llama-quantize illisible"))?;
            banc.appris().mesures = etat::mesures(erreurs, &banc.chantier.essais().unwrap_or_default());
            Ok(())
        }
        .boxed()
    }
}
