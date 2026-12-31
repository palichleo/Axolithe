//! Ce qui s'efface pour de bon dans la base s'efface aussi dans chaque copie : elle se déplie, prend le format d'aujourd'hui, le même
//! code y efface la même chose, et la copie refaite prend la place de l'autre. Les autres jours restent ainsi à l'utilisateur, quoi
//! qu'il efface. Une copie où cela ne se peut pas (abîmée, d'une version plus récente, plus de place) est effacée tout entière :
//! jamais gardée dans le doute.
//!
//! Tout de suite, sans attendre le calme, hors du fil des demandes. Un arrêt au milieu : la liste est sur le disque, le lancement
//! d'après la finit. Un disque débranché : elle l'attend.

use std::io;
use std::path::Path;
use std::sync::LazyLock;

use tokio::sync::watch;

use super::fichier::{self, Continuer, Rate};
use super::gestes::Geste;
use super::lieu::{self, partie};
use super::registre;
use crate::reglages::Cle;

static REVEIL: LazyLock<watch::Sender<u64>> = LazyLock::new(|| watch::Sender::new(0));

/// Change chaque fois que des copies ont quelque chose à effacer.
pub fn reveil() -> watch::Receiver<u64> {
    REVEIL.subscribe()
}

/// Ce qui attend peut se faire maintenant : un disque est revenu, un autre dossier est choisi.
pub fn reveiller() {
    REVEIL.send_modify(|rang| *rang += 1);
}

/// Ces `gestes` viennent d'être faits dans la base : écrits à faire dans chaque copie, celles d'un disque absent comprises.
pub(crate) fn confier(donnees: &Path, gestes: &[Geste]) -> io::Result<()> {
    registre::changer(donnees, |registre| {
        registre.reconnaitre(donnees);
        registre.effacements += 1;
        for restent in registre.lieux.iter_mut().flat_map(|lieu| lieu.copies.values_mut()) {
            for geste in gestes {
                if !restent.contains(geste) && !restent.contains(&Geste::Tout) {
                    restent.push(geste.clone());
                }
            }
            // Le reste n'a plus rien à dire.
            if restent.contains(&Geste::Tout) {
                *restent = vec![Geste::Tout];
            }
        }
        Ok(())
    })?;
    reveiller();
    Ok(())
}

/// Efface dans chaque copie ce qui reste à y effacer. Vrai : il en reste (un disque absent, un fichier tenu, une version à
/// l'essai) ; le passage suivant le refait.
pub fn rattraper(donnees: &Path, maintenant_ms: i64, continuer: Continuer<'_>) -> bool {
    let _seul = super::seul();
    let fait = rattraper_dans(donnees, maintenant_ms, continuer);
    lieu::travail_fini(donnees);
    fait.unwrap_or_else(|rate| {
        tracing::warn!("effacement dans les copies pas fini : {rate}");
        true
    })
}

fn rattraper_dans(donnees: &Path, maintenant_ms: i64, continuer: Continuer<'_>) -> Result<bool, Rate> {
    let mut lu = registre::lire(donnees)?;
    // Ce qu'un arrêt brutal a laissé : une copie à moitié faite tient peut-être ce qui s'est effacé depuis.
    for sien in lu.lieux.iter().filter(|lieu| lieu.la()) {
        lieu::balayer(&sien.dossier(donnees), &lu.qui);
    }
    if lu.lieux.iter().all(|lieu| lieu.copies.values().all(Vec::is_empty)) {
        return Ok(false);
    }
    if lu.ici().copies.values().any(|gestes| !gestes.is_empty()) {
        // Les brutes d'abord : celles qui restent deviennent des copies comme les autres, avec leur liste.
        match super::soin::ranger_les_brutes(donnees, maintenant_ms, continuer, true) {
            Err(Rate::Arretee) => return Err(Rate::Arretee),
            Err(rate) => tracing::warn!("copies pas encore rangées : {rate}"),
            Ok(()) => {}
        }
        lu = registre::lire(donnees)?;
    }
    let mut reste = false;
    for sien in lu.lieux.iter() {
        let dossier = sien.dossier(donnees);
        for (nom, gestes) in sien.copies.iter().filter(|(_, gestes)| !gestes.is_empty()) {
            let copie = dossier.join(nom);
            // Sur un autre disque, une copie qu'on ne voit pas est peut-être sur celui qu'on a débranché.
            let absente = !sien.la() || (sien.ailleurs.is_some() && !copie.exists());
            if absente || copie.is_dir() {
                reste = true;
                continue;
            }
            let gardee = nettoyer(donnees, &copie, gestes, continuer)?;
            if !gardee && !partie(&copie) {
                reste = true;
                continue;
            }
            registre::changer(donnees, |registre| {
                let Some(copies) = registre.lieu(sien.ailleurs.as_deref()).map(|lieu| &mut lieu.copies) else {
                    return Ok(());
                };
                if !gardee {
                    copies.remove(nom);
                    registre.a_cote.remove(nom);
                } else if let Some(restent) = copies.get_mut(nom) {
                    // Ce qui s'est ajouté pendant ce temps reste à faire.
                    restent.retain(|geste| !gestes.contains(geste));
                    reste |= !restent.is_empty();
                }
                Ok(())
            })?;
        }
    }
    Ok(reste)
}

/// La copie sans ce que `gestes` effacent. Faux : elle ne peut pas l'être, elle est à effacer.
fn nettoyer(donnees: &Path, copie: &Path, gestes: &[Geste], continuer: Continuer<'_>) -> Result<bool, Rate> {
    if gestes.contains(&Geste::Tout) || !copie.exists() {
        return Ok(false);
    }
    match refaire(donnees, copie, gestes, continuer) {
        Ok(()) => Ok(true),
        Err(Rate::Arretee) => Err(Rate::Arretee),
        Err(rate) => {
            tracing::warn!("copie effacée, {} : {rate}", copie.display());
            Ok(false)
        }
    }
}

fn refaire(donnees: &Path, copie: &Path, gestes: &[Geste], continuer: Continuer<'_>) -> Result<(), Rate> {
    // Une copie d'avant la conversation ne la tient pas : lue sans rien écrire, elle reste telle quelle.
    let traces: Option<Vec<&str>> = gestes.iter().map(Geste::trace).collect();
    if let Some(traces) = traces
        && !fichier::porte(copie, &traces, continuer)?
    {
        return Ok(());
    }
    let travail = lieu::en_travail(donnees)?;
    let base = travail.join(lieu::BASE);
    fichier::deplier(copie, &base, continuer)?;
    let mut connexion = crate::base::ouvrir_une_copie(&base)?;
    // (Jetable : coupée ici, elle se redéplie.)
    connexion.execute_batch("PRAGMA synchronous = OFF;")?;
    for geste in gestes {
        if !continuer() {
            return Err(Rate::Arretee);
        }
        geste.refaire(&mut connexion, &travail)?;
    }
    // La file des effacements de ce jour-là, et ce que ces gestes viennent d'y remettre : la base d'aujourd'hui a la sienne.
    crate::reglages::ecrire_dans(&connexion, Cle::Effacements, None)?;
    drop(connexion);
    fichier::relire(&base, continuer)?;
    let neuve = fichier::plier(&base, copie, continuer)?;
    axolithe_core::fichiers::renommer_avec_reessai(&neuve, copie, axolithe_core::fichiers::ESSAIS_DONNEES)?;
    axolithe_core::fichiers::nom_sur_le_disque(copie);
    Ok(())
}
