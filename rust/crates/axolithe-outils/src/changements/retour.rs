//! Au retour d'un arrêt brutal, quand un regard ne suffit pas à `Acte::constater` : une écriture coupée en route, une copie vers un
//! autre disque pas encore nommée. Rien de ce qui pourrait être le seul exemplaire d'un fichier ne s'efface ici.

use std::fs;
use std::path::Path;

use axolithe_machine::renommer;

use super::{Arrivee, CONTENU_MAX, Etat, Issue, Nature, absent};

/// L'écart de date qui laisse deux fichiers de même taille être le même, en microsecondes : FAT, celui des clés USB, ne garde que
/// les secondes paires, et aucun disque courant ne les garde plus grossièrement.
const PRES: u64 = 2_000_000;

impl Etat {
    /// `ici` est-il cette chose-là, sans l'avoir lue ?
    pub(super) fn est_reste(&self, ici: &Etat) -> bool {
        match (self.nature, self.date.zip(ici.date)) {
            (Nature::Fichier, Some((une, autre))) => {
                ici.nature == Nature::Fichier && self.taille == ici.taille && une.abs_diff(autre) <= PRES
            }
            (_, _) => self == ici,
        }
    }
}

/// Une écriture coupée en route : ce qu'elle a laissé, pour que l'ancien contenu puisse revenir sans que celui-ci se perde. Trop
/// lourd pour être gardé, ou tenu par un autre programme : personne ne peut le dire.
pub(super) fn coupee(chemin: &Path) -> Issue {
    let etat = match Etat::lire(chemin, &mut { CONTENU_MAX }) {
        Ok(etat) if etat.nature == Nature::Fichier && etat.empreinte.is_some() => Some(etat),
        Err(_) if absent(chemin) => None,
        Ok(_) | Err(_) => return Issue::Inconnu,
    };
    Issue::Fait(Some(Arrivee {
        etat,
        coupe: true,
        ..Arrivee::default()
    }))
}

/// Un déplacement fait : ce qui est arrivé à `vers`.
pub(super) fn arrive(vers: &Path) -> Issue {
    Issue::Fait(Some(Arrivee {
        etat: Etat::lire(vers, &mut { CONTENU_MAX }).ok(),
        ..Arrivee::default()
    }))
}

/// Une copie vers un autre disque restée sous son nom de travail ; `parti` : ce qui partait. Les deux disques n'écrivent pas leurs
/// noms ensemble : l'original a pu partir sans elle, et elle est alors le seul exemplaire. Rien : il n'y en a pas, ou elle était de
/// trop, la chose étant à l'une de ses places, et le disque se lit sans elle. Sinon, ce que le déplacement est devenu.
pub(super) fn copie_restee(de: &Path, vers: &Path, parti: Option<&Etat>) -> Option<Issue> {
    let copie = crate::deplacer::copie_de(de, vers)?;
    let la = Etat::leger(&copie).ok()?;
    let le_sien = |ici: &Etat| parti.is_some_and(|parti| parti.est_reste(ici));
    if [de, vers]
        .iter()
        .any(|place| Etat::leger(place).is_ok_and(|ici| le_sien(&ici)))
    {
        let _ = fs::remove_file(copie);
        return None;
    }
    let entiere = match parti {
        Some(_) => le_sien(&la),
        // Rien ne dit ce qui partait : l'original ne s'en va qu'une fois sa copie relue.
        None => la.nature == Nature::Fichier && absent(de),
    };
    // (Une place d'arrivée prise depuis reste à celui qui la tient.)
    if entiere && renommer::sans_ecraser(&copie, vers).is_ok() {
        Some(arrive(vers))
    } else {
        Some(Issue::Inconnu)
    }
}
