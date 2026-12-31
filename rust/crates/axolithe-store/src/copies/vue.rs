//! Ce que les Paramètres montrent des copies.

use std::path::{Path, PathBuf};

use super::lieu;
use super::registre;

/// Une copie où l'on peut revenir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UneVue {
    pub nom: String,
    /// `2026-12-30`.
    pub jour: String,
    pub retour: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Vue {
    /// La plus récente d'abord ; celles où il reste quelque chose à effacer n'y sont pas encore.
    pub copies: Vec<UneVue>,
    /// Ce qu'elles pèsent, celles qui attendent d'être rangées comprises.
    pub octets: u64,
    pub ailleurs: Option<PathBuf>,
    /// Le dossier choisi n'est pas là.
    pub absent: bool,
    /// La dernière n'a pas pu se faire.
    pub ratee: bool,
}

fn pese(chemin: &Path) -> u64 {
    match std::fs::metadata(chemin) {
        Ok(infos) if infos.is_dir() => {
            let entrees = std::fs::read_dir(chemin).into_iter().flatten().flatten();
            entrees.map(|entree| pese(&entree.path())).sum()
        }
        Ok(infos) => infos.len(),
        Err(_) => 0,
    }
}

pub fn voir(donnees: &Path) -> std::io::Result<Vue> {
    let lu = registre::lire(donnees)?;
    let mut octets = lieu::brutes(donnees).iter().map(|brute| pese(&brute.place)).sum();
    let mut trouvees = Vec::new();
    for lieu in lu.lieux.iter().filter(|lieu| lieu.la()) {
        let qui = lieu.ailleurs.is_some().then_some(lu.qui.as_str());
        for copie in lieu::compressees(&lieu.dossier(donnees), qui) {
            octets += pese(&copie.chemin);
            if lieu.copies.get(&copie.nom).is_none_or(Vec::is_empty) {
                trouvees.push(copie);
            }
        }
    }
    trouvees.sort_by(|un, autre| {
        autre
            .jour
            .cmp(&un.jour)
            .then(autre.retour.cmp(&un.retour))
            .then(autre.nom.cmp(&un.nom))
    });
    trouvees.dedup_by(|une, autre| une.nom == autre.nom);
    trouvees.truncate(super::garde::AU_PLUS);
    let copies = trouvees.into_iter().map(|copie| UneVue {
        nom: copie.nom,
        jour: copie.jour.to_string(),
        retour: copie.retour,
    });
    Ok(Vue {
        copies: copies.collect(),
        octets,
        absent: lu.choisi().is_some_and(|lieu| !lieu.la()),
        ailleurs: lu.choisi().and_then(|lieu| lieu.ailleurs.clone()),
        ratee: lu.ratee.is_some(),
    })
}
