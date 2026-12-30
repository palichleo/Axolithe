//! Ce que le moteur choisit, de la plus petite taille à l'original : ses notes sont prises (`abime`), chaque taille ne lui demande
//! plus qu'un instant.

use axolithe_core::{Code, Probleme};
use axolithe_models::lab::chat::Tenseur;
use axolithe_models::lab::chat::notes::paliers::{self, Palier};
use axolithe_models::lab::chat::original::types_choisis;
use axolithe_models::lab::chat::types::du_nom;
use futures_util::FutureExt;
use futures_util::future::BoxFuture;

use crate::llama::atelier::etude::{Banc, Etape, Pas, Suivi, Travail};

/// Autant de tailles : de l'une à l'autre, 1,5 % de plus pour un modèle qui peut maigrir de sept fois. Mesuré le 28/12/2026 : l'ordre
/// qui en sort vaut le choix direct du moteur à chaque taille ; avec deux fois moins, il s'en écarte tout en bas.
const TAILLES: usize = 128;

pub struct Paliers;

/// Ce que choisit le moteur pour un fichier de cette taille.
async fn demander(banc: &Banc<'_>, taille: u64) -> Result<Palier, Probleme> {
    let commande = banc
        .atelier
        .viser((banc.modele, banc.original), banc.chantier, taille, "estimated", None);
    let sortie = banc.atelier.repondre(commande).await;
    let choisis = sortie
        .as_deref()
        .map(types_choisis)
        .filter(|choisis| !choisis.is_empty());
    choisis.ok_or_else(|| banc.rate(sortie.as_deref().unwrap_or("llama-quantize n'a pas répondu")))
}

impl Etape for Paliers {
    fn travail(&self) -> Travail {
        Travail::Sizes
    }

    fn duree(&self) -> f64 {
        55.0
    }

    fn faire<'a>(&'a self, banc: &'a Banc<'_>, suivi: &'a Suivi<'_>) -> BoxFuture<'a, Result<(), Probleme>> {
        async move {
            let leger = demander(banc, 0).await?;
            let sien = |un: &Tenseur| {
                let genre = leger.get(&un.nom).and_then(|nom| du_nom(nom));
                genre.map_or(un.octets, |genre| un.a(genre))
            };
            let petite: u64 = banc.original.tenseurs.iter().map(sien).sum();
            // (Le moteur compte aussi l'en-tête dans la taille qu'on lui demande.)
            let fichiers = axolithe_models::gguf::morceaux(banc.modele);
            let pese: u64 = fichiers
                .iter()
                .filter_map(|un| std::fs::metadata(un).ok())
                .map(|un| un.len())
                .sum();
            let entete = pese.saturating_sub(banc.original.octets());
            let mut tous = vec![leger];
            for (rang, taille) in paliers::tailles(petite, banc.original.octets(), TAILLES)
                .into_iter()
                .enumerate()
            {
                if suivi.annulation.est_annulee() {
                    return Err(Probleme::new(Code::OperationAnnulee));
                }
                tous.push(demander(banc, taille + entete).await?);
                (suivi.dire)(Pas::Compte(rang, TAILLES));
            }
            banc.appris().mesures = paliers::mesures(banc.original, &tous);
            Ok(())
        }
        .boxed()
    }
}
