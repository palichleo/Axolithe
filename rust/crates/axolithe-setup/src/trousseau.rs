//! Les clés d'une installation au coffre : ce que la désinstallation en retire, et ce qu'une première installation annulée
//! y avait posé.

use std::path::Path;
use std::sync::Arc;

use axolithe_core::Probleme;
use axolithe_core::ancien_nom::dans;
use axolithe_core::coffre::{Coffre, NomDeCle};
use axolithe_distants::chatgpt::compte_connecte;

/// Ce qui reste au coffre du système quand il refuse de le rendre, tel que l'écran le nomme.
pub(crate) const CLES_ET_COMPTES: &str = "Vos clés et vos comptes";

/// Le coffre des clés d'une installation, et ce qu'il tenait avant elle : annulée, elle ne retire que ce qu'elle y a posé.
/// Une clé commune à l'ordinateur (`NomDeCle::COMMUNES`) qu'un autre Axolithe y avait mise reste.
#[derive(Clone)]
pub struct Trousseau {
    pub coffre: Arc<dyn Coffre>,
    /// Les clés communes absentes avant elle.
    communes: Vec<NomDeCle>,
    /// Faux : rien n'y est jamais retiré.
    retirable: bool,
    /// Aucun compte ChatGPT n'était connecté : celui d'après est le sien.
    pub chatgpt_libre: bool,
}

impl Trousseau {
    /// Lu avant que rien n'y soit écrit (appels bloquants). Une clé qui ne se lit pas compte comme déjà là.
    pub fn de(coffre: Arc<dyn Coffre>) -> Trousseau {
        let communes = NomDeCle::COMMUNES
            .into_iter()
            .filter(|cle| matches!(coffre.lire(*cle), Ok(None)))
            .collect();
        let chatgpt_libre = match coffre.lire(NomDeCle::ChatGpt) {
            Ok(None) => true,
            Ok(Some(fiche)) => serde_json::from_str(&fiche).is_ok_and(|fiche| !compte_connecte(&fiche)),
            Err(_) => false,
        };
        Trousseau {
            coffre,
            communes,
            retirable: true,
            chatgpt_libre,
        }
    }

    /// Le coffre du système pour une installation d'essai : il est à l'utilisateur.
    pub fn intouchable(coffre: Arc<dyn Coffre>) -> Trousseau {
        Trousseau {
            coffre,
            communes: Vec::new(),
            retirable: false,
            chatgpt_libre: false,
        }
    }

    /// Retire ce que cette installation a posé : les clés que sa base `donnees` nomme, et les communes qui n'étaient pas là
    /// (appels bloquants).
    pub fn retirer_les_siennes(&self, donnees: &Path) -> Result<(), Probleme> {
        if !self.retirable {
            return Ok(());
        }
        oublier_les_cles(donnees, &self.communes, self.coffre.as_ref())
    }
}

/// Les clés et les comptes de ces données partent du coffre, et `communes`, celles que toutes les données de l'ordinateur
/// partagent : aucune s'il a une autre installation, qui s'en sert.
pub(crate) fn oublier_les_cles(donnees: &Path, communes: &[NomDeCle], coffre: &dyn Coffre) -> Result<(), Probleme> {
    let base = dans(donnees, "axolithe.sqlite");
    let siennes = if base.is_file() {
        axolithe_store::cles::au_coffre(&base).unwrap_or_else(|probleme| {
            tracing::warn!("les clés de {} ne se lisent pas : {probleme}", base.display());
            Vec::new()
        })
    } else {
        Vec::new()
    };
    siennes
        .into_iter()
        .chain(communes.iter().copied())
        .try_for_each(|cle| coffre.effacer(cle))
}
