//! Les copies dans un dossier choisi par l'utilisateur, sur un autre disque. Il est pris tel quel : Axolithe n'y touche que ses
//! propres copies. Débranché, la copie du jour se fait dans les données, et rejoint les autres quand il revient.

use std::path::Path;

use axolithe_core::{Code, Probleme};

use super::fichier::{self, Continuer, Rate};
use super::gestes::Geste;
use super::lieu::{self, partie, sauvegardes};
use super::registre::{self, Lieu};

fn meme_dossier(un: &Path, autre: &Path) -> bool {
    match (un.canonicalize(), autre.canonicalize()) {
        (Ok(un), Ok(autre)) => un == autre,
        _ => un == autre,
    }
}

/// Un fichier peut s'y écrire.
fn accepte(dossier: &Path, qui: &str) -> std::io::Result<()> {
    let essai = dossier.join(format!("axolithe-{qui}-essai{}", lieu::PAS_FINIE));
    std::fs::write(&essai, b"")?;
    std::fs::remove_file(&essai)
}

/// Les copies vont dans `dossier` ; rien : dans les données. Celles d'avant les y rejoignent au prochain calme.
pub fn choisir(donnees: &Path, dossier: Option<&Path>) -> Result<(), Probleme> {
    let dossier = dossier.filter(|dossier| !meme_dossier(dossier, &sauvegardes(donnees)));
    registre::changer(donnees, |registre| {
        if let Some(dossier) = dossier {
            if !dossier.is_absolute() || !dossier.is_dir() {
                return Err(std::io::Error::other("ce n'est pas un dossier"));
            }
            accepte(dossier, &registre.qui)?;
        }
        registre.absent_dit = false;
        for lieu in registre.lieux.iter_mut().filter(|lieu| lieu.ailleurs.is_some()) {
            lieu.ancien = true;
        }
        let Some(dossier) = dossier else {
            return Ok(());
        };
        let mut voulu = registre.lieu(Some(dossier)).cloned().unwrap_or_default();
        (voulu.ailleurs, voulu.ancien) = (Some(dossier.to_owned()), false);
        // Le même disque sous une autre lettre : ses copies gardent ce qui restait à y effacer. Une copie dont plus rien ne dit ce
        // qui s'est effacé depuis ne se garde pas.
        for copie in lieu::compressees(dossier, Some(&registre.qui)) {
            let connue = registre.lieux.iter_mut().filter(|lieu| lieu.ailleurs.is_some());
            let ailleurs = connue.filter_map(|lieu| lieu.copies.remove(&copie.nom)).last();
            voulu
                .copies
                .entry(copie.nom)
                .or_insert(ailleurs.unwrap_or_else(|| vec![Geste::Tout]));
        }
        registre.lieux.retain(|lieu| lieu.ailleurs.as_deref() != Some(dossier));
        registre.lieux.push(voulu);
        Ok(())
    })
    .map_err(|erreur| Probleme::new(Code::DossierDesCopiesRefuse).cause(erreur))
}

/// Le disque choisi n'est pas là, et ce n'est pas encore dit : vrai une fois par débranchement.
pub fn a_dire(donnees: &Path) -> bool {
    let dit = registre::changer(donnees, |registre| {
        let absent = registre.choisi().is_some_and(|lieu| !lieu.la());
        let a_dire = absent && !registre.absent_dit;
        registre.absent_dit = absent;
        Ok(a_dire)
    });
    dit.unwrap_or(false)
}

/// Celles des autres dossiers rejoignent le dossier choisi, s'il est là ; sans dossier choisi, celui des données.
pub(super) fn rejoindre(donnees: &Path, continuer: Continuer<'_>) -> Result<(), Rate> {
    let lu = registre::lire(donnees)?;
    let voulu = lu.choisi().cloned().unwrap_or_default();
    if !voulu.la() {
        return Ok(());
    }
    let vers = voulu.dossier(donnees);
    let autres = lu
        .lieux
        .iter()
        .filter(|lieu| lieu.ailleurs != voulu.ailleurs && lieu.la());
    for (sien, copie) in autres.flat_map(|sien| siennes(donnees, sien, &lu.qui)) {
        // (Ce qui reste à y effacer l'est d'abord.)
        if sien.copies.get(&copie.nom).is_some_and(|gestes| !gestes.is_empty()) {
            continue;
        }
        let la_bas = vers.join(&copie.nom);
        let neuve = fichier::recopier(&copie.chemin, &la_bas, continuer)?;
        let passee = registre::changer(donnees, |registre| {
            let ici = registre.lieu(sien.ailleurs.as_deref());
            if ici.is_some_and(|ici| ici.copies.get(&copie.nom).is_some_and(|gestes| !gestes.is_empty())) {
                return Ok(false);
            }
            super::soin::poser(&neuve, &la_bas)?;
            for lieu in &mut registre.lieux {
                if lieu.ailleurs == voulu.ailleurs {
                    lieu.copies.insert(copie.nom.clone(), Vec::new());
                } else if lieu.ailleurs == sien.ailleurs && partie(&copie.chemin) {
                    lieu.copies.remove(&copie.nom);
                }
            }
            Ok(true)
        });
        if !matches!(passee, Ok(true)) {
            partie(&neuve);
            passee?;
        }
    }
    Ok(())
}

fn siennes<'a>(donnees: &Path, sien: &'a Lieu, qui: &str) -> Vec<(&'a Lieu, lieu::Copie)> {
    let qui = sien.ailleurs.is_some().then_some(qui);
    let copies = lieu::compressees(&sien.dossier(donnees), qui);
    copies.into_iter().map(|copie| (sien, copie)).collect()
}

/// Les conversations partent avec Axolithe : leurs copies aussi, dans les dossiers choisis qui sont là. Ceux qui ne le sont pas.
pub fn retirer_celles_d_ailleurs(donnees: &Path) -> Vec<std::path::PathBuf> {
    // (Désinstaller n'écrit rien dans des données qui n'ont pas de copies.)
    let Some(lu) = registre::y_est(donnees).then(|| registre::lire(donnees).ok()).flatten() else {
        return Vec::new();
    };
    let ailleurs = lu
        .lieux
        .iter()
        .filter_map(|lieu| lieu.ailleurs.as_ref().map(|dossier| (lieu, dossier)));
    ailleurs
        .filter(|(lieu, dossier)| {
            let parties = lieu::compressees(dossier, Some(&lu.qui))
                .iter()
                .all(|copie| partie(&copie.chemin));
            !lieu.copies.is_empty() && !(lieu.la() && parties)
        })
        .map(|(_, dossier)| dossier.clone())
        .collect()
}
