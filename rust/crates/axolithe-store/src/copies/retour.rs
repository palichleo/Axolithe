//! Revenir à une copie, en deux temps.
//!
//! Serveur ouvert (`preparer`) : la copie est dépliée, mise au format d'aujourd'hui et relue, dans `sauvegardes/retour/`. Rien n'a
//! encore changé. Au lancement d'après, avant d'ouvrir la base (`finir_au_lancement`) : la base d'aujourd'hui, avec tout ce qui a
//! été écrit depuis, prend le nom d'une copie, puis celle qui revient prend sa place. Deux renommages : coupé n'importe où, le
//! lancement suivant finit.
//!
//! Les réglages (modèles, dossiers), les autorisations, les dépenses en ligne et la file des effacements sont ceux d'aujourd'hui : seul
//! ce que l'utilisateur a dit et créé revient en arrière. Les fichiers des conversations écrites depuis restent où ils sont, pour y revenir.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use axolithe_core::ancien_nom::des_deux;
use axolithe_core::{Code, Probleme};
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};

use super::fichier::{self, Continuer, Rate};
use super::lieu::{self, AVANT, BASE, RETOUR, partie, sauvegardes};
use super::registre;
use crate::Sql;

/// La demande : `{copy, folder, aside}`, écrite une fois la copie prête.
const DEMANDE: &str = "retour.json";
const PRETE: &str = "retour";

fn demande(donnees: &Path) -> PathBuf {
    sauvegardes(donnees).join(DEMANDE)
}

fn prete(donnees: &Path) -> PathBuf {
    sauvegardes(donnees).join(PRETE)
}

/// La copie `nom` prête à revenir au prochain lancement. Rien n'est changé d'ici là.
pub fn preparer(donnees: &Path, nom: &str, maintenant_ms: i64, continuer: Continuer<'_>) -> Result<(), Probleme> {
    let _seul = super::seul();
    let faite = preparer_dans(donnees, nom, maintenant_ms, continuer);
    if faite.is_err() {
        annuler(donnees);
    }
    faite
}

fn preparer_dans(donnees: &Path, nom: &str, maintenant_ms: i64, continuer: Continuer<'_>) -> Result<(), Probleme> {
    let introuvable = || Probleme::new(Code::CopieIntrouvable);
    let lu = registre::lire(donnees).map_err(Probleme::interne)?;
    let ou = lu.lieux.iter().filter(|lieu| lieu.la()).find(|lieu| {
        let qui = lieu.ailleurs.is_some().then_some(lu.qui.as_str());
        lieu::compressees(&lieu.dossier(donnees), qui)
            .iter()
            .any(|copie| copie.nom == nom)
    });
    let ou = ou.ok_or_else(introuvable)?;
    // Ce qui s'est effacé pour de bon n'en revient pas.
    if ou.copies.get(nom).is_some_and(|gestes| !gestes.is_empty()) {
        return Err(introuvable());
    }
    let la = prete(donnees);
    partie(&la);
    fs::create_dir_all(&la).map_err(Probleme::interne)?;
    let base = la.join(BASE);
    let refus = |rate: Rate| Probleme::new(Code::CopiePasRemise).cause(rate);
    fichier::deplier(&ou.dossier(donnees).join(nom), &base, continuer).map_err(refus)?;
    let connexion = crate::base::ouvrir_une_copie(&base)?;
    // Ce qui attendait ce jour-là dans la file des créations ne repart pas tout seul.
    connexion
        .execute_batch("DELETE FROM file_creations; DELETE FROM creations_en_cours;")
        .sql()?;
    drop(connexion);
    fichier::relire(&base, continuer).map_err(refus)?;
    let quand = jiff::Timestamp::from_millisecond(maintenant_ms).map_err(Probleme::interne)?;
    let quand = quand
        .to_zoned_datetime(jiff::tz::TimeZone::system())
        .strftime("%Y-%m-%dT%H%M%S");
    let texte = json!({"copy": nom, "folder": ou.ailleurs, "aside": format!("{AVANT}{RETOUR}{quand}")}).to_string();
    axolithe_core::fichiers::ecrire_entier(&demande(donnees), texte.as_bytes()).map_err(Probleme::interne)
}

/// Le retour demandé n'aura pas lieu : la relance n'est pas partie.
pub fn annuler(donnees: &Path) {
    partie(&demande(donnees));
    partie(&prete(donnees));
}

/// Finit le retour demandé, s'il y en a un, avant que la base s'ouvre. Une erreur : la base n'est pas à sa place, rien ne doit en
/// ouvrir une neuve. Vrai : la base est celle de la copie.
pub fn finir_au_lancement(donnees: &Path) -> Result<bool, Probleme> {
    let Ok(octets) = fs::read(demande(donnees)) else {
        // Une préparation coupée avant sa fin.
        partie(&prete(donnees));
        return Ok(false);
    };
    let lue = axolithe_core::json::lire(&octets).unwrap_or(Value::Null);
    let mot = |cle: &str| lue[cle].as_str().unwrap_or_default().to_owned();
    let (base, revient) = (donnees.join(BASE), prete(donnees).join(BASE));
    let garde = mot("aside");
    if !garde.starts_with(AVANT) || Path::new(&garde).components().count() != 1 {
        annuler(donnees);
        return Ok(false);
    }
    let gardee = sauvegardes(donnees).join(&garde).join(BASE);
    // Où elle en était : la base part, la copie arrive, puis il reste à ranger.
    if revient.is_file()
        && !gardee.is_file()
        && let Err(erreur) = garder_celle_d_aujourd_hui(donnees, &revient, &gardee)
    {
        tracing::warn!("retour à une copie abandonné, la base n'a pas bougé : {erreur}");
        remettre_en_place(&gardee, &base)?;
        annuler(donnees);
        return Ok(false);
    }
    if !revient.is_file() && !gardee.is_file() {
        annuler(donnees);
        return Ok(false);
    }
    if revient.is_file()
        && let Err(erreur) = renommer(&revient, &base)
    {
        tracing::warn!("retour à une copie abandonné : {erreur}");
        remettre_en_place(&gardee, &base)?;
        annuler(donnees);
        return Ok(false);
    }
    axolithe_core::fichiers::nom_sur_le_disque(&base);
    ranger(
        donnees,
        &garde,
        &gardee,
        &base,
        &mot("copy"),
        lue["folder"].as_str().map(Path::new),
    )
    .map_err(Probleme::interne)?;
    annuler(donnees);
    tracing::info!("retour à la copie {}, la base d'avant est gardée", mot("copy"));
    Ok(true)
}

/// Une minute au plus : l'utilisateur a demandé ce retour, un antivirus qui relit la copie ne l'en prive pas.
fn renommer(de: &Path, vers: &Path) -> io::Result<()> {
    axolithe_core::fichiers::renommer_avec_reessai(de, vers, axolithe_core::fichiers::ESSAIS_LONGS)
}

/// La base partie avant qu'une autre arrive retrouve sa place.
fn remettre_en_place(gardee: &Path, base: &Path) -> Result<(), Probleme> {
    if gardee.is_file() && !base.exists() {
        renommer(gardee, base).map_err(|erreur| {
            Probleme::new(Code::BaseIllisible)
                .avec("chemin", gardee.display())
                .cause(erreur)
        })?;
    }
    Ok(())
}

/// La base d'aujourd'hui, et son journal, dans le dossier d'une copie brute. Ses réglages passent d'abord dans celle qui revient.
fn garder_celle_d_aujourd_hui(donnees: &Path, revient: &Path, gardee: &Path) -> io::Result<()> {
    let base = des_deux(donnees, BASE).into_iter().find(|base| base.is_file());
    let Some(base) = base else {
        return Ok(());
    };
    let journal = |de: &Path| {
        let mut nom = de.as_os_str().to_owned();
        nom.push("-wal");
        PathBuf::from(nom)
    };
    // Coupé entre les deux : la base ne s'ouvre jamais sans son journal.
    if journal(gardee).is_file() {
        renommer(&journal(gardee), &journal(&base))?;
    }
    // (Abîmée, elle est gardée telle quelle : c'est pour cela qu'on revient.)
    if let Err(erreur) = passer_ce_qui_reste(&base, revient) {
        tracing::warn!("réglages d'aujourd'hui pas repris : {erreur}");
    }
    let dossier = gardee.parent().unwrap_or(donnees);
    fs::create_dir_all(dossier)?;
    // Le journal d'abord : sans lui, la base est encore à sa place ; la base partie, tout l'est.
    if journal(&base).is_file() {
        renommer(&journal(&base), &journal(gardee))?;
    }
    if let Err(erreur) = renommer(&base, gardee) {
        if journal(gardee).is_file() {
            renommer(&journal(gardee), &journal(&base))?;
        }
        return Err(erreur);
    }
    let _ = fs::remove_file(donnees.join("axolithe.sqlite-shm"));
    Ok(())
}

fn ouvrir(base: &Path) -> rusqlite::Result<Connection> {
    let connexion = Connection::open_with_flags(
        base,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connexion.execute_batch("PRAGMA busy_timeout = 5000; PRAGMA secure_delete = ON;")?;
    Ok(connexion)
}

/// Ce qui ne revient pas en arrière : les réglages, ce que l'utilisateur permet, ce qu'il a dépensé, et les numéros déjà donnés.
const RESTE_D_AUJOURD_HUI: &str = "BEGIN;
    DELETE FROM reglages; INSERT INTO reglages SELECT * FROM celle.reglages;
    DELETE FROM accords; INSERT INTO accords SELECT * FROM celle.accords;
    DELETE FROM depenses_cloud; INSERT INTO depenses_cloud SELECT * FROM celle.depenses_cloud;
    INSERT OR IGNORE INTO prises_effacees SELECT * FROM celle.prises_effacees;
    INSERT INTO compteurs_prises SELECT * FROM celle.compteurs_prises WHERE true
        ON CONFLICT DO UPDATE SET dernier = max(dernier, excluded.dernier);
    INSERT INTO compteurs_references SELECT * FROM celle.compteurs_references WHERE true
        ON CONFLICT DO UPDATE SET prochain = max(prochain, excluded.prochain);
    COMMIT; DETACH DATABASE celle;";

fn passer_ce_qui_reste(base: &Path, revient: &Path) -> rusqlite::Result<()> {
    // Le journal de celle d'aujourd'hui versé dedans : un seul fichier à renommer.
    ouvrir(base)?.query_row("PRAGMA journal_mode = DELETE", [], |ligne| ligne.get::<_, String>(0))?;
    let connexion = ouvrir(revient)?;
    connexion.execute("ATTACH DATABASE ?1 AS celle", [base.to_string_lossy()])?;
    connexion.execute_batch(RESTE_D_AUJOURD_HUI)
}

/// La copie revenue n'en est plus une, celle d'aujourd'hui en devient une ; les conversations que seule tient celle-ci gardent leurs
/// fichiers.
fn ranger(
    donnees: &Path,
    garde: &str,
    gardee: &Path,
    base: &Path,
    copie: &str,
    ailleurs: Option<&Path>,
) -> io::Result<()> {
    let ids = |base: &Path| -> rusqlite::Result<Vec<String>> {
        let connexion = ouvrir(base)?;
        let mut requete = connexion.prepare("SELECT id FROM conversations")?;
        let ids = requete.query_map([], |ligne| ligne.get(0))?;
        ids.collect()
    };
    let la = ids(base).map_err(io::Error::other)?;
    // (Illisible : rien ne dit lesquelles, l'élagage des dossiers attend trente jours.)
    let mut a_cote = ids(gardee).unwrap_or_default();
    a_cote.retain(|id| !la.contains(id));
    registre::changer(donnees, |registre| {
        registre.ici().copies.entry(garde.to_owned()).or_default();
        registre.a_cote.insert(garde.to_owned(), a_cote);
        (registre.jusqu_a, registre.faite, registre.ratee) = (None, None, None);
        if let Some(lieu) = registre.lieu(ailleurs)
            && partie(&lieu.dossier(donnees).join(copie))
        {
            lieu.copies.remove(copie);
        }
        registre.a_cote.remove(copie);
        Ok(())
    })
}
