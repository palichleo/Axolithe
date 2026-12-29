//! Le modèle lit nos textes, et le moteur note ce qui travaille dans chaque colonne de ses poids (`llama-imatrix`) : l'arrondi la
//! protégera.

use std::sync::Mutex;
use std::sync::PoisonError;
use std::time::{Duration, Instant};

use axolithe_core::Probleme;
use axolithe_models::lab::chat::notes::textes;
use futures_util::FutureExt;
use futures_util::future::BoxFuture;

use crate::llama::atelier::etude::{Banc, Etape, Pas, Suivi, Travail};
use crate::outils::en_regardant;

/// Qui lit : lui, ou sa version légère.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lu {
    Original,
    Legere,
}

pub struct Importance {
    pub lu: Lu,
}

/// Combien de temps il lira : tout ce que l'outil dit de son avancée. D'abord « computing over 97 chunks, n_ctx=512, batch_size=2048,
/// n_seq=4 », puis, le premier passage fait, « 2.14 seconds per pass ». (La suite de cette ligne part sur son autre sortie.)
#[derive(Default)]
pub struct Prevision {
    passages: f64,
}

impl Prevision {
    pub fn lire(&mut self, ligne: &str) -> Option<Duration> {
        let apres = |mots: &str| -> Option<f64> {
            let suite = ligne.split_once(mots)?.1;
            suite
                .split(|lettre: char| !lettre.is_ascii_digit())
                .next()?
                .parse()
                .ok()
        };
        if let (Some(morceaux), Some(ensemble)) = (apres("computing over "), apres("n_seq=")) {
            self.passages = (morceaux / ensemble.max(1.0)).ceil();
        }
        let un: f64 = ligne
            .split_once(" seconds per pass")?
            .0
            .rsplit(' ')
            .next()?
            .parse()
            .ok()?;
        let toute = Some(un * self.passages).filter(|toute| (0.0..1e7).contains(toute));
        toute.map(Duration::from_secs_f64)
    }
}

impl Etape for Importance {
    fn travail(&self) -> Travail {
        Travail::Texts
    }

    fn cartes(&self) -> bool {
        true
    }

    fn duree(&self) -> f64 {
        45.0
    }

    fn faite(&self, banc: &Banc<'_>) -> bool {
        banc.chantier.importance().is_file()
    }

    fn faire<'a>(&'a self, banc: &'a Banc<'_>, suivi: &'a Suivi<'_>) -> BoxFuture<'a, Result<(), Probleme>> {
        async move {
            let legere = banc.chantier.legere();
            let lu = match self.lu {
                Lu::Original => banc.modele,
                Lu::Legere => &legere,
            };
            let tous = textes::nombre();
            let ecrits = tokio::fs::write(banc.chantier.textes(), textes::tous()).await;
            ecrits.map_err(Probleme::interne)?;
            let commande = banc
                .atelier
                .imatrix(lu, &banc.chantier.textes(), textes::LECTURE)
                .arguments(["--no-ppl", "-o"])
                .argument(banc.chantier.importance_commencee());
            let prevu: Mutex<Option<(Instant, Duration)>> = Mutex::default();
            let note = || prevu.lock().unwrap_or_else(PoisonError::into_inner);
            let mut prevision = Prevision::default();
            let lire = |ligne: &str| {
                if let Some(duree) = prevision.lire(ligne) {
                    *note() = Some((Instant::now(), duree));
                }
            };
            let regarder = || {
                if let Some((depuis, duree)) = *note() {
                    // Il lit toujours à la même vitesse : où il en est se déduit de ce qu'il a prévu.
                    let part = (depuis.elapsed().as_secs_f64() / duree.as_secs_f64().max(1.0)).min(1.0);
                    (suivi.dire)(Pas::Compte((part * tous as f64) as usize, tous));
                }
            };
            en_regardant(banc.lancer(commande, suivi, lire), regarder).await?;
            let entiere = tokio::fs::rename(banc.chantier.importance_commencee(), banc.chantier.importance()).await;
            entiere.map_err(Probleme::interne)?;
            match self.lu {
                Lu::Original => Ok(()),
                // (Elle a fini de servir, et peut peser autant que tout le reste du disque.)
                Lu::Legere => tokio::fs::remove_file(legere).await.map_err(Probleme::interne),
            }
        }
        .boxed()
    }
}
