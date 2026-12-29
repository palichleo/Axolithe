//! Un modèle livré en dossier s'écrit d'abord en un fichier, dans ses 16 bits : les outils du moteur ne lisent que cela. Il part avec
//! le chantier.

use axolithe_core::Probleme;
use axolithe_models::lab::chat::EnDossier;
use futures_util::FutureExt;
use futures_util::future::BoxFuture;

use crate::llama::atelier::etude::{Banc, Etape, Pas, Suivi, Travail};
use crate::outils::{en_regardant, part_ecrite};
use crate::python::MoteurPython;

pub struct Seize {
    pub python: MoteurPython,
    pub dossier: EnDossier,
    /// Ce qu'il pèsera.
    pub octets: u64,
}

impl Etape for Seize {
    fn travail(&self) -> Travail {
        Travail::Whole
    }

    fn duree(&self) -> f64 {
        40.0
    }

    fn faire<'a>(&'a self, banc: &'a Banc<'_>, suivi: &'a Suivi<'_>) -> BoxFuture<'a, Result<(), Probleme>> {
        async move {
            let annulation = suivi.annulation.clone();
            let ecrire = self
                .python
                .en_gguf(&self.dossier, Some(banc.modele), None, false, annulation);
            let regarder = || (suivi.dire)(Pas::Part(part_ecrite(banc.modele, self.octets)));
            en_regardant(ecrire, regarder).await.map(|_| ())
        }
        .boxed()
    }
}
