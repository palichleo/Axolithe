//! Ce qui était là avant une installation n'est pas à elle : noté au départ, jamais effacé par sa désinstallation.

use std::path::PathBuf;

use axolithe_core::ancien_nom::{avant, tient_une_base};
use axolithe_core::chemins::ENTREES_DES_DONNEES;
use serde::{Deserialize, Serialize};

use crate::disposition::Disposition;
use crate::emplacements::Emplacements;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Avant {
    /// Les entrées du dossier des données qui y étaient déjà, sous les noms qu'Axolithe y prend. `None` : installé avant
    /// cette note.
    #[serde(default)]
    pub entrees: Option<Vec<String>>,
    /// Les autres Axolithe de l'ordinateur à son arrivée : les clés communes leur servent aussi.
    #[serde(default)]
    pub voisines: Vec<PathBuf>,
}

impl Avant {
    /// À noter avant que rien ne soit écrit. `connue` : ce qu'une installation de ces mêmes données, là ou désinstallée,
    /// en avait noté. Un dossier qui tient les conversations d'un Axolithe n'a que ses affaires.
    pub fn noter(emplacements: &Emplacements, connue: Option<Avant>) -> Avant {
        let donnees = &emplacements.donnees;
        let mut voisines = emplacements.voisines();
        let entrees = match connue {
            Some(connue) => {
                voisines.extend(connue.voisines);
                connue.entrees
            }
            None if tient_une_base(donnees) => Some(Vec::new()),
            None => Some(
                noms_des_entrees(ENTREES_DES_DONNEES)
                    .into_iter()
                    .filter(|nom| donnees.join(nom).symlink_metadata().is_ok())
                    .collect(),
            ),
        };
        voisines.sort();
        voisines.dedup();
        voisines.retain(|voisine| *voisine != emplacements.programme);
        Avant { entrees, voisines }
    }

    /// La désinstallation peut effacer l'entrée `nom` des données. `dossier_cree` : l'installeur a créé ce dossier ;
    /// `demande` : la case est cochée. Sans note, et sans case, rien ne part d'un dossier qui n'est pas le sien.
    pub fn efface(&self, nom: &str, dossier_cree: bool, demande: bool) -> bool {
        match &self.entrees {
            Some(deja_la) => !deja_la.iter().any(|deja| deja == nom),
            None => dossier_cree || demande,
        }
    }

    /// Un autre Axolithe, noté à l'arrivée, est toujours installé.
    pub fn voisine(&self) -> Option<&PathBuf> {
        self.voisines
            .iter()
            .find(|programme| Disposition::depuis_dossier(programme).installation().is_some())
    }
}

/// Ces entrées des données, sous les deux noms.
pub(crate) fn noms_des_entrees(noms: &[&str]) -> Vec<String> {
    noms.iter()
        .flat_map(|nom| {
            let ancien = avant(nom);
            [Some(nom.to_string()), Some(ancien).filter(|ancien| ancien != nom)]
        })
        .flatten()
        .collect()
}
