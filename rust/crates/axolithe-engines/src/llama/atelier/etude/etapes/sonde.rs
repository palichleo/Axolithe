//! Chaque tenseur est arrondi seul à 2 bits, et la réponse comparée à celle de l'original (`llama-imatrix --dkl-probe`) : ce qu'elle
//! y perd dit s'il compte.

use axolithe_core::Probleme;
use axolithe_models::lab::chat::Sort;
use axolithe_models::lab::chat::notes::{Essai, textes};
use futures_util::FutureExt;
use futures_util::future::BoxFuture;

use crate::llama::atelier::etude::{Banc, Etape, Pas, Suivi, Travail};

pub struct Sonde;

/// « 3.43.660.930 I probe_tensors: [ 198] blk.8.ssm_out.weight   q2_K   1.417149e-03 ±1.335599e-04 ».
pub fn lire_essai(ligne: &str) -> Option<Essai> {
    let suite = ligne.split_once("probe_tensors: [")?.1.split_once(']')?.1;
    let mut mots = suite.split_whitespace();
    Some(Essai {
        tenseur: mots.next()?.to_string(),
        genre: mots.next()?.to_string(),
        ecart: mots.next()?.parse().ok()?,
    })
}

impl Etape for Sonde {
    fn travail(&self) -> Travail {
        Travail::Parts
    }

    fn cartes(&self) -> bool {
        true
    }

    fn duree(&self) -> f64 {
        370.0
    }

    /// (Arrêtée au milieu, elle recommence : le moteur ne sait pas en essayer une part.)
    fn faite(&self, banc: &Banc<'_>) -> bool {
        banc.chantier.essais().is_some()
    }

    fn faire<'a>(&'a self, banc: &'a Banc<'_>, suivi: &'a Suivi<'_>) -> BoxFuture<'a, Result<(), Probleme>> {
        async move {
            let (importance, sondee) = (banc.chantier.importance(), banc.chantier.importance_commencee());
            let relus = textes::RELUS.to_string();
            let commande = banc
                .atelier
                .imatrix(banc.modele, &banc.chantier.textes(), textes::SONDE)
                .argument("--in-file")
                .argument(&importance)
                .arguments(["--dkl-probe", "--probe-chunks", &relus, "-o"])
                .argument(&sondee);
            let libres = banc
                .original
                .tenseurs
                .iter()
                .filter(|un| un.sort == Sort::Libre)
                .count();
            let mut essais = Vec::new();
            let lire = |ligne: &str| {
                if let Some(essai) = lire_essai(ligne) {
                    essais.push(essai.clone());
                    (suivi.dire)(Pas::Compte(essais.len(), libres.max(essais.len())));
                    (suivi.dire)(Pas::Essai(essai));
                }
            };
            banc.lancer(commande, suivi, lire).await?;
            if essais.is_empty() {
                return Err(banc.rate("llama-imatrix : aucun tenseur essayé"));
            }
            // Elle tient l'importance, et les essais en plus.
            tokio::fs::rename(sondee, importance).await.map_err(Probleme::interne)?;
            banc.chantier.noter_les_essais(&essais).map_err(Probleme::interne)
        }
        .boxed()
    }
}
