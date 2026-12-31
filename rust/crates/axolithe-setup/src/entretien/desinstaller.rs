//! Désinstaller : le programme, ce qui se retélécharge (les moteurs, Python, les caches) et ce que l'installeur a posé dans
//! le système. Les créations, les conversations et les modèles seulement si une case est cochée exprès, et alors : un
//! dossier que l'installeur a créé part en entier ; un dossier choisi par l'utilisateur, jamais (seuls les fichiers
//! d'Axolithe en sont retirés, pour les données ; rien, pour les modèles). Avec les conversations partent les clés et les
//! comptes rangés dans le coffre du système.
//!
//! Une seule règle : on n'efface que ce qui est à Axolithe (`avant`), on dit ce qui reste, on peut toujours recommencer.
//! Ni à travers un lien symbolique ou une jonction, ni ce qui était là avant lui : c'est dit. Un fichier ouvert ailleurs
//! n'arrête rien ; tant qu'il en reste un, l'installation se connaît encore (`installation.json`, l'installeur,
//! « Applications installées ») et désinstaller de nouveau finit. Un disque qui ne répond pas : rien ne part.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axolithe_core::ancien_nom::commence_par;
use axolithe_core::chemins::{ENTREES_DES_DONNEES, SE_REFONT};
use axolithe_core::coffre::{ChoixCoffre, Coffre, NomDeCle};
use axolithe_core::fichiers::copies_laissees;
use axolithe_core::{Code, Probleme};
use serde::Serialize;

use super::emplacements_de;
use crate::avant::noms_des_entrees;
use crate::disposition::{self, Disposition, Installation};
use crate::integration;
use crate::ouvert;
use crate::paquet;
use crate::souvenirs;
use crate::suite;
use crate::sur;
use crate::trousseau::{CLES_ET_COMPTES, oublier_les_cles};
use crate::verrou;

/// L'installeur posé dans l'installation, une fois sa copie de passage au travail : il vient de s'arrêter, Windows
/// le rend dans l'instant (quelques secondes au plus).
fn effacer_l_installeur(original: &Path) -> std::io::Result<()> {
    let mut essais = 0..50;
    loop {
        match sur::retirer_fichier(original) {
            Err(_) if essais.next().is_some() => std::thread::sleep(Duration::from_millis(100)),
            fait => return fait,
        }
    }
}

/// Ce que l'écran de désinstallation montre : les tailles, et si chaque dossier peut être retiré.
#[derive(Debug, Clone, Serialize)]
pub struct AvantDesinstaller {
    pub version: String,
    pub programme: PathBuf,
    pub donnees: PathBuf,
    pub taille_donnees: u64,
    pub modeles: PathBuf,
    pub taille_modeles: u64,
    /// Les modèles sont dans un dossier choisi par l'utilisateur : jamais effacé.
    pub modeles_a_vous: bool,
}

pub fn avant_desinstaller(disposition: &Disposition) -> Result<AvantDesinstaller, Probleme> {
    let installation = disposition
        .installation()
        .ok_or_else(|| disposition::non_installe(&disposition.racine))?;
    let version = disposition.actuelle().map(|a| a.version).unwrap_or_default();
    let modeles_dedans = installation.modeles.starts_with(&installation.donnees);
    let taille_modeles = sur::taille(&installation.modeles);
    let taille_refaite: u64 = noms_des_entrees(SE_REFONT)
        .iter()
        .filter(|nom| installation.avant.efface(nom, installation.donnees_creees, false))
        .map(|nom| sur::taille(&installation.donnees.join(nom)))
        .sum();
    let taille_donnees = sur::taille(&installation.donnees)
        .saturating_sub(taille_refaite)
        .saturating_sub(if modeles_dedans { taille_modeles } else { 0 });
    Ok(AvantDesinstaller {
        version,
        programme: installation.programme,
        donnees: installation.donnees,
        taille_donnees,
        modeles: installation.modeles,
        taille_modeles,
        modeles_a_vous: !installation.modeles_crees,
    })
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Desinstallation {
    pub retires: Vec<PathBuf>,
    /// Ce qui n'a pas pu l'être : chaque fichier, puis « : » et sa raison. L'installation se connaît encore.
    pub restes: Vec<String>,
    /// Ce qui est laissé exprès, parce que ce n'est pas à cette installation seule.
    pub laisses: Vec<String>,
}

/// Ce qui part de `dossier` quand `garde`, rangé dedans, doit rester.
fn autour(dossier: &Path, garde: &Path) -> Vec<PathBuf> {
    if dossier == garde {
        return Vec::new();
    }
    if !garde.starts_with(dossier) {
        return vec![dossier.to_path_buf()];
    }
    let Ok(entrees) = fs::read_dir(dossier) else {
        return Vec::new();
    };
    entrees.flatten().flat_map(|e| autour(&e.path(), garde)).collect()
}

/// Ce que l'installeur a mis dans le dossier du programme, sans ce par quoi l'installation se connaît (`identite`).
fn pieces_du_programme(disposition: &Disposition) -> Vec<PathBuf> {
    let racine = &disposition.racine;
    let outils = disposition.outils();
    let mut pieces = vec![
        disposition.versions(),
        racine.join(disposition::JOURNAL),
        racine.join(suite::SUITE),
        racine.join("lanceur.log"),
    ];
    // Ce qu'une mise à jour ou une réparation a mis de côté en remplaçant un programme qui tournait.
    pieces.extend(outils.iter().map(|outil| paquet::avec_suffixe(outil, ".ancien")));
    let [lanceur, _, ancien_lanceur, _] = outils;
    pieces.extend([lanceur, ancien_lanceur]);
    pieces
}

/// Le coffre où sont les clés de cette installation. Rien pour une installation d'essai : celui du système est à
/// l'utilisateur.
fn son_coffre(installation: &Installation) -> Option<Arc<dyn Coffre>> {
    let sienne = installation.configuration.is_none();
    sienne.then(|| ChoixCoffre::de_l_environnement().ouvrir(&installation.donnees))
}

/// Désinstalle. `donnees`, `modeles` : les deux cases, décochées par défaut.
pub fn desinstaller(disposition: &Disposition, donnees: bool, modeles: bool) -> Result<Desinstallation, Probleme> {
    desinstaller_en_disant(disposition, donnees, modeles, |_, _| {})
}

/// La même, qui dit où elle en est : `avancee(ce qui est parti, ce qui doit partir)`, un dossier ou un fichier à la fois.
pub fn desinstaller_en_disant(
    disposition: &Disposition,
    donnees: bool,
    modeles: bool,
    avancee: impl Fn(u64, u64),
) -> Result<Desinstallation, Probleme> {
    retirer_l_installation(disposition, (donnees, modeles), true, avancee)
}

/// Pour une première installation annulée : le coffre n'est pas touché ici, ce qu'elle y a posé est parti avant
/// (`parcours`), et les clés d'un autre Axolithe restent.
pub(crate) fn defaire_la_premiere(
    disposition: &Disposition,
    donnees: bool,
    modeles: bool,
) -> Result<Desinstallation, Probleme> {
    retirer_l_installation(disposition, (donnees, modeles), false, |_, _| {})
}

fn retirer_l_installation(
    disposition: &Disposition,
    (donnees, modeles): (bool, bool),
    avec_les_cles: bool,
    avancee: impl Fn(u64, u64),
) -> Result<Desinstallation, Probleme> {
    let installation = disposition
        .installation()
        .ok_or_else(|| disposition::non_installe(&disposition.racine))?;
    if ouvert::port(&installation.donnees).is_some() {
        return Err(Probleme::new(Code::InstallationAxolitheOuvert));
    }
    let _verrou = verrou::ecrire_dans(&disposition.racine, Duration::ZERO)?;
    // Un disque débranché : rien ne part, ce qui est coché y est peut-être encore.
    let coches = [
        (donnees, &installation.donnees),
        (modeles && installation.modeles_crees, &installation.modeles),
    ];
    if let Some((_, absent)) = coches
        .into_iter()
        .find(|(coche, dossier)| *coche && !souvenirs::joignable(dossier, &installation))
    {
        return Err(Probleme::new(Code::InstallationDossierAbsent).avec("dossier", absent.display()));
    }
    let coffre = if donnees && avec_les_cles {
        son_coffre(&installation)
    } else {
        None
    };
    Ok(retirer_tout(
        disposition,
        &installation,
        (donnees, modeles),
        coffre.as_deref(),
        avancee,
    ))
}

fn retirer_tout(
    disposition: &Disposition,
    installation: &Installation,
    (donnees, modeles): (bool, bool),
    coffre: Option<&dyn Coffre>,
    avancee: impl Fn(u64, u64),
) -> Desinstallation {
    let programme = &installation.programme;
    let configuration = emplacements_de(installation).configuration;
    // (Dits à la fin s'ils restent : `integration::retirer` y revient.)
    integration::retirer_les_raccourcis(&installation.integration);
    let mut fait = Desinstallation::default();
    // Les clés d'abord : la base sait lesquelles. Refusées, elle reste, pour la fois suivante. Un autre Axolithe de
    // l'ordinateur, posé avant ou après, se sert des clés communes : elles restent.
    let partagees =
        !integration::la_derniere(&installation.integration, programme) || installation.avant.voisine().is_some();
    let communes: &[NomDeCle] = if partagees { &[] } else { &NomDeCle::COMMUNES };
    if partagees && coffre.is_some() {
        fait.laisses.push("Les clés qu’un autre Axolithe utilise aussi".into());
    }
    let oubliees = coffre.map(|coffre| oublier_les_cles(&installation.donnees, communes, coffre));
    let base_gardee = matches!(oubliees, Some(Err(_)));
    if let Some(Err(probleme)) = oubliees {
        fait.restes.push(format!("{CLES_ET_COMPTES} : {}", probleme.texte()));
    }
    let de_la_base = |nom: &str| commence_par(nom, "axolithe.sqlite");
    let mut entrees = noms_des_entrees(if donnees { ENTREES_DES_DONNEES } else { SE_REFONT });
    entrees.retain(|nom| !(base_gardee && de_la_base(nom)));
    let (a_nous, deja_la): (Vec<String>, Vec<String>) = entrees
        .into_iter()
        .partition(|nom| installation.avant.efface(nom, installation.donnees_creees, donnees));
    if donnees {
        let restees = deja_la.iter().map(|nom| installation.donnees.join(nom));
        let restees = restees.filter(|chemin| chemin.symlink_metadata().is_ok());
        fait.laisses.extend(restees.map(|chemin| chemin.display().to_string()));
    }
    if donnees && !base_gardee {
        // Celles des conversations, dans le dossier que l'utilisateur leur a choisi : elles seules.
        let absents = axolithe_store::copies::retirer_celles_d_ailleurs(&installation.donnees);
        let dits = absents.iter().map(|dossier| {
            format!(
                "Les copies des conversations, sur un disque débranché : {}",
                dossier.display()
            )
        });
        fait.laisses.extend(dits);
    }
    let pieces = pieces_du_programme(disposition);
    // Les modèles d'abord (ils peuvent être dans les données, et l'inverse) : seulement cochés, et créés par l'installeur.
    let modeles_partent = match (modeles && installation.modeles_crees, donnees) {
        (false, _) => Vec::new(),
        (true, true) => vec![installation.modeles.clone()],
        (true, false) => autour(&installation.modeles, &installation.donnees),
    };
    let a_faire = modeles_partent.len() + a_nous.len() + pieces.len() + 1;
    let faits = std::cell::Cell::new(0);
    let avancer = || {
        faits.set((faits.get() + 1).min(a_faire));
        avancee(faits.get() as u64, a_faire as u64);
    };
    avancee(0, a_faire as u64);
    // Avec ce qu'une écriture coupée a laissé à côté de lui. Un lien (un dossier déplacé à la main sur un autre disque)
    // n'est ni suivi ni retiré, et n'arrête rien : ce qu'il vise est à l'utilisateur, et c'est dit.
    let retirer = |chemin: &Path, fait: &mut Desinstallation| {
        for ici in copies_laissees(chemin).into_iter().chain([chemin.to_path_buf()]) {
            match fs::symlink_metadata(&ici) {
                Ok(info) if sur::est_un_lien(&info) => {
                    fait.laisses.push(ici.display().to_string());
                    continue;
                }
                Ok(_) => {}
                Err(erreur) if erreur.kind() == std::io::ErrorKind::NotFound => continue,
                Err(erreur) => {
                    fait.restes.push(format!("{} : {erreur}", ici.display()));
                    continue;
                }
            }
            let refus = sur::effacer(&ici);
            if refus.is_empty() {
                fait.retires.push(ici);
            }
            let dits = refus
                .iter()
                .map(|(reste, erreur)| format!("{} : {erreur}", reste.display()));
            fait.restes.extend(dits);
        }
    };
    for chemin in modeles_partent {
        retirer(&chemin, &mut fait);
        avancer();
    }
    // Rangés dans une entrée des données, les modèles gardés la gardent aussi.
    let modeles_dedans = installation.modeles.starts_with(&installation.donnees) && installation.modeles.exists();
    for nom in a_nous {
        avancer();
        let chemin = installation.donnees.join(nom);
        if !(modeles_dedans && installation.modeles.starts_with(&chemin)) {
            retirer(&chemin, &mut fait);
        }
    }
    if donnees {
        // Les copies de la base : avant un changement de format, ou mise de côté parce qu'une autre était là.
        for entree in fs::read_dir(&installation.donnees).into_iter().flatten().flatten() {
            let nom = entree.file_name().to_string_lossy().into_owned();
            if commence_par(&nom, "axolithe.sqlite.") && !base_gardee {
                retirer(&entree.path(), &mut fait);
            }
        }
        // Un dossier créé par l'installeur, s'il ne reste rien d'autre (ce que l'utilisateur y a mis reste).
        if installation.donnees_creees {
            let _ = fs::remove_dir(&installation.donnees);
        }
    }
    for chemin in pieces {
        retirer(&chemin, &mut fait);
        avancer();
    }
    // Quelque chose reste : l'installation se connaît encore, et la désinstallation se relance.
    if !fait.restes.is_empty() {
        return fait;
    }
    // Ce qui ouvre Axolithe d'abord : s'il en reste, l'installeur reste pour finir.
    let posees = [Some(&installation.integration), installation.ancienne.as_ref()];
    for posee in posees.into_iter().flatten() {
        fait.restes.extend(integration::retirer_les_raccourcis(posee));
    }
    if !fait.restes.is_empty() {
        return fait;
    }
    // Ce qui reste à l'utilisateur, noté avant que l'installation cesse de se connaître.
    souvenirs::garder(&configuration, installation);
    // L'installeur avant le registre et `dossiers.json`, qui le désignent et disent où est l'installation.
    let [_, installeur, _, ancien_installeur] = disposition.outils();
    for installeur in [installeur, ancien_installeur] {
        if fs::symlink_metadata(&installeur).is_err() {
            continue;
        }
        // Celui qui tourne (sa copie de passage n'a pas pu se lancer) ne s'efface pas : il ne retient pas le reste.
        if std::env::current_exe().is_ok_and(|moi| meme_fichier(&moi, &installeur)) {
            fait.laisses.push(installeur.display().to_string());
            continue;
        }
        match effacer_l_installeur(&installeur) {
            Ok(()) => fait.retires.push(installeur),
            Err(erreur) => {
                fait.restes.push(format!("{} : {erreur}", installeur.display()));
                return fait;
            }
        }
    }
    // (Un passage d'un nom à l'autre, resté en chemin : l'ancienne aussi.)
    for posee in posees.into_iter().flatten() {
        fait.restes.extend(integration::retirer(posee, programme));
    }
    if !fait.restes.is_empty() {
        return fait;
    }
    // En dernier, ce qui dit qu'Axolithe est là. La racine si l'installeur l'a créée (toujours un dossier « Axolithe » à
    // lui), sinon ce qu'il y a mis.
    let racine = &disposition.racine;
    for nom in [disposition::ACTUELLE, disposition::INSTALLATION] {
        retirer(&racine.join(nom), &mut fait);
    }
    if cfg!(target_os = "macos") {
        retirer(programme, &mut fait);
    } else if fs::remove_dir(racine).is_ok() {
        fait.retires.push(racine.clone());
    }
    avancer();
    fait
}

fn meme_fichier(un: &Path, autre: &Path) -> bool {
    matches!((fs::canonicalize(un), fs::canonicalize(autre)), (Ok(un), Ok(autre)) if un == autre)
}

#[cfg(test)]
mod essais;
