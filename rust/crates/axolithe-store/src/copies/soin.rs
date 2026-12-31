//! Le soin des copies, au calme : la copie du jour, celles d'avant une mise à jour ou un changement de format rangées avec les
//! autres, celles qu'un disque débranché avait laissées ici, et celles qui ne servent plus.
//!
//! Une copie par jour au plus, au premier calme du jour, si l'on a travaillé depuis la dernière : le matin, elle tient la veille
//! entière. Elle porte la date du dernier travail qu'elle tient. Sans aucune copie, elle n'attend pas le lendemain.

use std::path::Path;

use rusqlite::Connection;

use super::fichier::{self, Continuer, Rate};
use super::garde::{Gardable, qui_restent};
use super::lieu::{self, Brute, Copie, jour_de_ms, partie, sauvegardes};
use super::registre::{self, Registre};

/// Ce que le soin des copies demande autour de lui.
pub struct Moyens<'a> {
    /// Faux dès que quelque chose travaille : la copie en cours s'arrête, et ne laisse rien.
    pub continuer: Continuer<'a>,
    /// La place libre du disque d'un dossier, en octets ; rien quand elle ne se lit pas.
    pub libre: &'a dyn Fn(&Path) -> Option<u64>,
}

/// Tout le soin. Vrai : une copie de plus. `base` : celle que le serveur tient ouverte.
pub fn entretenir(donnees: &Path, base: &Path, moyens: &Moyens<'_>, maintenant_ms: i64) -> Result<bool, Rate> {
    let _seul = super::seul();
    let fait = soigner(donnees, base, moyens, maintenant_ms);
    lieu::travail_fini(donnees);
    fait
}

fn soigner(donnees: &Path, base: &Path, moyens: &Moyens<'_>, maintenant_ms: i64) -> Result<bool, Rate> {
    let lu = registre::lire(donnees)?;
    for sien in lu.lieux.iter().filter(|lieu| lieu.la()) {
        lieu::balayer(&sien.dossier(donnees), &lu.qui);
    }
    ranger_les_brutes(donnees, maintenant_ms, moyens.continuer, false)?;
    super::ailleurs::rejoindre(donnees, moyens.continuer)?;
    let fait = copie_du_jour(donnees, base, moyens, maintenant_ms);
    // (Jamais sur une copie ratée : les anciennes sont alors les seules bonnes.)
    if fait.is_ok() {
        garder(donnees, maintenant_ms)?;
    }
    fait
}

/// Les copies compressées des disques qui sont là.
fn toutes(donnees: &Path, registre: &Registre) -> Vec<(usize, Copie)> {
    let la = registre.lieux.iter().enumerate().filter(|(_, lieu)| lieu.la());
    la.flat_map(|(rang, lieu)| {
        let qui = lieu.ailleurs.is_some().then_some(registre.qui.as_str());
        let siennes = lieu::compressees(&lieu.dossier(donnees), qui);
        siennes.into_iter().map(move |copie| (rang, copie))
    })
    .collect()
}

/// Efface celles qui ne servent plus.
fn garder(donnees: &Path, maintenant_ms: i64) -> Result<(), Rate> {
    registre::changer(donnees, |registre| {
        registre.reconnaitre(donnees);
        let toutes = toutes(donnees, registre);
        let regardees: Vec<Gardable> = toutes.iter().map(|(_, copie)| copie.into()).collect();
        let restent = qui_restent(&regardees, jour_de_ms(maintenant_ms));
        for ((rang, copie), _) in toutes.iter().zip(restent).filter(|(_, reste)| !reste) {
            if partie(&copie.chemin) {
                registre.lieux[*rang].copies.remove(&copie.nom);
                registre.a_cote.remove(&copie.nom);
            }
        }
        registre.lieux.retain(|lieu| !lieu.ancien || !lieu.copies.is_empty());
        Ok(())
    })
    .map_err(Rate::from)
}

impl From<&Copie> for Gardable {
    fn from(copie: &Copie) -> Gardable {
        Gardable {
            jour: copie.jour,
            retour: copie.retour,
        }
    }
}

/// Les copies brutes que la règle garde deviennent des copies comme les autres ; les autres partent sans être compressées.
/// `exige` : quelque chose est à y effacer, une qui ne se compresse pas part aussi. Et toutes, pendant l'essai d'une version : celle
/// d'avant peut revenir, et ne saurait rien effacer d'une copie compressée.
pub(super) fn ranger_les_brutes(
    donnees: &Path,
    maintenant_ms: i64,
    continuer: Continuer<'_>,
    exige: bool,
) -> Result<(), Rate> {
    loop {
        let brutes = lieu::brutes(donnees);
        if brutes.is_empty() {
            return Ok(());
        }
        let deja = toutes(donnees, &registre::lire(donnees)?);
        let regardees: Vec<Gardable> = brutes
            .iter()
            .map(|brute| Gardable {
                jour: brute.jour,
                retour: brute.retour.is_some(),
            })
            .chain(deja.iter().map(|(_, copie)| copie.into()))
            .collect();
        let mut restent = qui_restent(&regardees, jour_de_ms(maintenant_ms));
        if exige && lieu::a_l_essai(donnees) {
            restent.fill(false);
        }
        let (gardees, de_trop): (Vec<_>, Vec<_>) = brutes.iter().zip(restent).partition(|(_, reste)| *reste);
        for (brute, _) in de_trop {
            jeter(donnees, brute)?;
        }
        let Some((brute, _)) = gardees.first() else {
            return Ok(());
        };
        match compresser(donnees, brute, continuer) {
            Ok(()) => {}
            Err(rate @ Rate::Disque(_)) if !exige => return Err(rate),
            Err(Rate::Arretee) => return Err(Rate::Arretee),
            Err(rate) => {
                tracing::warn!("copie effacée, {} : {rate}", brute.place.display());
                jeter(donnees, brute)?;
            }
        }
    }
}

fn jeter(donnees: &Path, brute: &Brute) -> Result<(), Rate> {
    if !brute.partie() {
        return Err(Rate::Disque(std::io::Error::other(format!(
            "{} est tenue",
            brute.place.display()
        ))));
    }
    registre::changer(donnees, |registre| {
        registre.ici().copies.remove(&brute.nom);
        registre.a_cote.remove(&brute.nom);
        Ok(())
    })
    .map_err(Rate::from)
}

fn compresser(donnees: &Path, brute: &Brute, continuer: Continuer<'_>) -> Result<(), Rate> {
    let base = lieu::en_travail(donnees)?.join(lieu::BASE);
    fichier::prendre(&brute.base, &base, continuer, |_| Ok(()))?;
    fichier::relire(&base, continuer)?;
    let nom = brute.deviendra(&registre::lire(donnees)?.qui);
    let copie = sauvegardes(donnees).join(&nom);
    let neuve = fichier::plier(&base, &copie, continuer)?;
    registre::changer(donnees, |registre| {
        poser(&neuve, &copie)?;
        // Ce qui restait à effacer dans la brute, ses fichiers gardés à côté : à la copie qu'elle devient.
        let gestes = registre.ici().copies.get(&brute.nom).cloned().unwrap_or_default();
        registre.ici().copies.insert(nom.clone(), gestes);
        if let Some(ids) = registre.a_cote.get(&brute.nom).cloned() {
            registre.a_cote.insert(nom.clone(), ids);
        }
        Ok(())
    })?;
    jeter(donnees, brute)
}

/// Une copie entière prend sa place.
pub(super) fn poser(neuve: &Path, copie: &Path) -> std::io::Result<()> {
    axolithe_core::fichiers::renommer_avec_reessai(neuve, copie, axolithe_core::fichiers::ESSAIS_DONNEES)?;
    axolithe_core::fichiers::nom_sur_le_disque(copie);
    Ok(())
}

/// Le dernier moment où l'utilisateur a travaillé dans cette base, en millisecondes.
pub(super) fn dernier_travail(connexion: &Connection) -> rusqlite::Result<Option<i64>> {
    // (Une date reprise d'un ancien fichier peut n'en être pas une.)
    let quand: Option<String> = connexion.query_row(
        "SELECT max(quand) FROM (SELECT modifie_le AS quand FROM conversations UNION ALL SELECT cree_le FROM creations \
         UNION ALL SELECT modifie_le FROM bobines UNION ALL SELECT cree_le FROM references_projet \
         UNION ALL SELECT le FROM souvenirs) WHERE quand GLOB '[0-9][0-9][0-9][0-9]-*'",
        [],
        |ligne| ligne.get(0),
    )?;
    Ok(quand.as_deref().and_then(crate::instants::ms))
}

/// La copie du dernier jour où l'on s'est servi d'Axolithe, si elle manque.
fn copie_du_jour(donnees: &Path, base: &Path, moyens: &Moyens<'_>, maintenant_ms: i64) -> Result<bool, Rate> {
    let lu = registre::lire(donnees)?;
    let aujourd_hui = jour_de_ms(maintenant_ms);
    let aucune = toutes(donnees, &lu).iter().all(|(_, copie)| copie.retour);
    if lu.ratee == Some(aujourd_hui) || (lu.faite == Some(aujourd_hui) && !aucune) {
        return Ok(false);
    }
    let faire = || -> Result<bool, Rate> {
        let travail = {
            let connexion = Connection::open_with_flags(base, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
            dernier_travail(&connexion)?
        };
        let Some(travail) = travail.filter(|travail| aucune || lu.jusqu_a.is_none_or(|jusqu_a| jusqu_a < *travail))
        else {
            return Ok(false);
        };
        copier_la_base(donnees, base, moyens, &lu, aujourd_hui)?;
        tracing::info!("copie des conversations du {}", jour_de_ms(travail));
        Ok(true)
    };
    let faite = faire();
    if matches!(faite, Err(Rate::Illisible(_) | Rate::Disque(_))) {
        registre::changer(donnees, |registre| {
            registre.ratee = Some(aujourd_hui);
            Ok(())
        })?;
    }
    faite
}

/// La place qu'il faut avant de commencer : la base dépliée le temps du travail, sa copie, et de quoi doubler encore la base. Jamais
/// une copie qui finirait de remplir le disque.
fn verifier_la_place(donnees: &Path, vers: &Path, base: &Path, moyens: &Moyens<'_>) -> Result<(), Rate> {
    let mut journal = base.as_os_str().to_owned();
    journal.push("-wal");
    let pese = |chemin: &Path| std::fs::metadata(chemin).map_or(0, |infos| infos.len());
    let base = pese(base) + pese(Path::new(&journal));
    for (dossier, faut) in [(donnees, base * 3), (vers, base)] {
        if (moyens.libre)(dossier).is_some_and(|libre| libre < faut) {
            let pourquoi = format!("moins de {faut} octets libres dans {}", dossier.display());
            return Err(Rate::Disque(std::io::Error::new(
                std::io::ErrorKind::StorageFull,
                pourquoi,
            )));
        }
    }
    Ok(())
}

fn copier_la_base(
    donnees: &Path,
    base: &Path,
    moyens: &Moyens<'_>,
    lu: &Registre,
    aujourd_hui: jiff::civil::Date,
) -> Result<(), Rate> {
    // Le disque choisi, s'il est là ; sinon ici, d'où elle le rejoindra.
    let ailleurs = lu
        .choisi()
        .filter(|lieu| lieu.la())
        .and_then(|lieu| lieu.ailleurs.clone());
    let vers = ailleurs.clone().unwrap_or_else(|| sauvegardes(donnees));
    verifier_la_place(donnees, &vers, base, moyens)?;
    let depliee = lieu::en_travail(donnees)?.join(lieu::BASE);
    let jusqu_a = fichier::prendre(base, &depliee, moyens.continuer, dernier_travail)?.unwrap_or_default();
    fichier::relire(&depliee, moyens.continuer)?;
    let nom = lieu::nom_du_jour(&lu.qui, jour_de_ms(jusqu_a).min(aujourd_hui));
    let copie = vers.join(&nom);
    let neuve = fichier::plier(&depliee, &copie, moyens.continuer)?;
    let posee = registre::changer(donnees, |registre| {
        // Quelque chose s'est effacé pour de bon depuis qu'elle est commencée : elle le tient peut-être encore.
        let sien = registre.effacements == lu.effacements;
        let Some(la) = registre.lieu(ailleurs.as_deref()).filter(|_| sien) else {
            return Ok(false);
        };
        poser(&neuve, &copie)?;
        la.copies.insert(nom.clone(), Vec::new());
        (registre.jusqu_a, registre.faite, registre.ratee) = (Some(jusqu_a), Some(aujourd_hui), None);
        Ok(true)
    });
    if !matches!(posee, Ok(true)) {
        partie(&neuve);
        posee?;
        return Err(Rate::Arretee);
    }
    Ok(())
}
