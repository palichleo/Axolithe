//! Où sont les copies, et leurs noms.
//!
//! `axolithe-<qui>-<jour>.sqlite.gz` : celle d'un jour. `axolithe-<qui>-retour-<jour>T<heure>.sqlite.gz` : ce qui était là avant un
//! retour. `<qui>` reconnaît les siennes dans un dossier que deux Axolithe partagent. Brutes, le temps d'une mise à jour :
//! `axolithe.sqlite.format-<n>.sauvegarde`, à côté de la base, et `sauvegardes/avant-<version>/`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use axolithe_core::ancien_nom::des_deux;
use jiff::civil::Date;
use serde_json::Value;

/// Où en est la mise à jour, dans le dossier des données (`axolithe-setup` l'écrit).
pub const STATUT: &str = "update-status.json";
const SAUVEGARDES: &str = "sauvegardes";
pub const AVANT: &str = "avant-";
/// La base laissée par un retour, le temps de devenir une copie : `sauvegardes/avant-retour-<jour>T<heure>/`.
pub(super) const RETOUR: &str = "retour-";
const EN_TRAVAIL: &str = "en-travail";
pub(super) const BASE: &str = "axolithe.sqlite";
const DEBUT: &str = "axolithe-";
const FIN: &str = ".sqlite.gz";
const JOURNAUX: [&str; 2] = ["-wal", "-shm"];
/// Une copie pas encore entière. Un arrêt brutal la laisse ; le passage suivant l'efface.
pub(super) const PAS_FINIE: &str = ".tmp";

/// Le dossier des copies de ces données, et celle d'avant `version`.
pub fn sauvegardes(donnees: &Path) -> PathBuf {
    donnees.join(SAUVEGARDES)
}

pub fn avant(donnees: &Path, version: &str) -> PathBuf {
    sauvegardes(donnees).join(format!("{AVANT}{version}"))
}

/// La copie faite avant de passer la base `chemin` du format `format` au suivant.
pub(crate) fn avant_le_format(chemin: &Path, format: i64) -> PathBuf {
    let mut nom = chemin.as_os_str().to_owned();
    nom.push(format!(".format-{format}.sauvegarde"));
    PathBuf::from(nom)
}

/// Cette version n'a pas encore été vue marcher : l'ancienne peut revenir, avec sa base.
pub fn a_l_essai(donnees: &Path) -> bool {
    en_essai(donnees).is_some()
}

/// La copie que l'essai de cette version demande encore ; rien quand elle a répondu, ou qu'aucune mise à jour ne se fait.
pub(super) fn en_essai(donnees: &Path) -> Option<PathBuf> {
    let statut = axolithe_core::json::lire(&fs::read(donnees.join(STATUT)).ok()?).ok()?;
    let dit = |cle: &str| statut.get(cle).and_then(Value::as_str).unwrap_or_default().to_owned();
    let finie = matches!(dit("state").as_str(), "done" | "rolled-back");
    (!finie && dit("version") == axolithe_core::VERSION).then(|| avant(donnees, axolithe_core::VERSION))
}

/// Une copie compressée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Copie {
    pub chemin: PathBuf,
    pub nom: String,
    pub qui: String,
    pub jour: Date,
    /// Ce qui était là avant un retour, et non la copie d'un jour.
    pub retour: bool,
}

pub(super) fn nom_du_jour(qui: &str, jour: Date) -> String {
    format!("{DEBUT}{qui}-{jour}{FIN}")
}

/// La copie que nomme `nom`, s'il en nomme une ; de `qui` seulement, quand il est donné.
fn lue(dossier: &Path, nom: &str, qui: Option<&str>) -> Option<Copie> {
    let (sien, reste) = nom.strip_prefix(DEBUT)?.strip_suffix(FIN)?.split_once('-')?;
    if qui.is_some_and(|qui| qui != sien) {
        return None;
    }
    let (retour, quand) = match reste.strip_prefix(RETOUR) {
        Some(quand) => (true, quand.split_once('T')?.0),
        None => (false, reste),
    };
    Some(Copie {
        chemin: dossier.join(nom),
        nom: nom.to_owned(),
        qui: sien.to_owned(),
        jour: quand.parse().ok()?,
        retour,
    })
}

fn noms(dossier: &Path) -> Vec<String> {
    let entrees = fs::read_dir(dossier).into_iter().flatten().flatten();
    entrees
        .map(|entree| entree.file_name().to_string_lossy().into_owned())
        .collect()
}

/// Les copies compressées de `dossier`. Ailleurs, les siennes seulement (`qui`) ; dans les données, toutes.
pub(super) fn compressees(dossier: &Path, qui: Option<&str>) -> Vec<Copie> {
    noms(dossier).iter().filter_map(|nom| lue(dossier, nom, qui)).collect()
}

/// Ce qu'un arrêt brutal a laissé à moitié écrit dans `dossier`.
pub(super) fn balayer(dossier: &Path, qui: &str) {
    for nom in noms(dossier) {
        if nom.starts_with(&format!("{DEBUT}{qui}-")) && nom.ends_with(PAS_FINIE) {
            partie(&dossier.join(nom));
        }
    }
}

/// Une copie brute : la base telle qu'elle était, avant une mise à jour, un changement de format ou un retour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Brute {
    /// Ce qui part avec elle : son fichier, ou son dossier.
    pub place: PathBuf,
    pub nom: String,
    /// Sa base.
    pub base: PathBuf,
    pub jour: Date,
    /// Le nom que prend celle d'un retour ; celle d'un jour prend le sien.
    pub retour: Option<String>,
}

/// Les copies brutes de ces données, sans celle qu'une version à l'essai demande encore.
pub(super) fn brutes(donnees: &Path) -> Vec<Brute> {
    let attend = en_essai(donnees);
    let mut brutes: Vec<Brute> = crate::passage::copies(&donnees.join(BASE))
        .into_iter()
        .filter(|place| attend.as_ref() != Some(place) && !est_un_journal(place))
        .filter_map(|place| {
            let nom = place.file_name()?.to_string_lossy().into_owned();
            let base = if place.is_dir() {
                des_deux(&place, BASE).into_iter().find(|base| base.is_file())
            } else {
                Some(place.clone())
            };
            let retour = nom.strip_prefix(AVANT).filter(|reste| reste.starts_with(RETOUR));
            let ecrite = |base: &PathBuf| fs::metadata(base).and_then(|infos| infos.modified()).ok();
            let jour = match retour.and_then(|retour| retour[RETOUR.len()..].split_once('T')) {
                Some((jour, _)) => jour.parse().ok()?,
                None => match base.as_ref().and_then(ecrite) {
                    Some(quand) => jour_de(jiff::Timestamp::try_from(quand).ok()?),
                    None => Date::MIN,
                },
            };
            Some(Brute {
                retour: retour.map(|reste| reste.to_owned()),
                base: base.unwrap_or_else(|| place.join(BASE)),
                place,
                nom,
                jour,
            })
        })
        .collect();
    brutes.sort_by(|un, autre| un.jour.cmp(&autre.jour).then_with(|| un.nom.cmp(&autre.nom)));
    brutes
}

/// Le journal que SQLite pose à côté d'une copie brute le temps de la lire : il part avec elle.
fn est_un_journal(place: &Path) -> bool {
    let nom = place.to_string_lossy();
    let sienne = JOURNAUX.iter().find_map(|fin| nom.strip_suffix(fin));
    sienne.is_some_and(|sienne| Path::new(sienne).exists())
}

/// Celle qu'une version à l'essai demande encore, si elle est là.
pub(super) fn celle_de_l_essai(donnees: &Path) -> Option<String> {
    let la = en_essai(donnees).filter(|la| la.exists())?;
    Some(la.file_name()?.to_string_lossy().into_owned())
}

impl Brute {
    /// Le nom de la copie compressée qu'elle devient.
    pub fn deviendra(&self, qui: &str) -> String {
        match &self.retour {
            Some(retour) => format!("{DEBUT}{qui}-{retour}{FIN}"),
            None => nom_du_jour(qui, self.jour),
        }
    }

    pub fn partie(&self) -> bool {
        let journaux = JOURNAUX.iter().map(|fin| {
            let mut nom = self.place.as_os_str().to_owned();
            nom.push(fin);
            PathBuf::from(nom)
        });
        journaux.chain([self.place.clone()]).all(|la| partie(&la))
    }
}

/// Le jour d'un instant, à la montre de l'utilisateur.
pub(super) fn jour_de(instant: jiff::Timestamp) -> Date {
    instant.to_zoned_datetime(jiff::tz::TimeZone::system()).date()
}

pub(super) fn jour_de_ms(ms: i64) -> Date {
    jiff::Timestamp::from_millisecond(ms).map_or(Date::MIN, jour_de)
}

/// Le dossier où une copie se déplie et se prépare, vide : ce qu'un arrêt brutal y a laissé part d'abord. Dans les données,
/// jamais sur l'autre disque.
pub(super) fn en_travail(donnees: &Path) -> io::Result<PathBuf> {
    let la = sauvegardes(donnees).join(EN_TRAVAIL);
    if !partie(&la) {
        return Err(io::Error::other("le dossier de travail des copies est tenu"));
    }
    fs::create_dir_all(&la)?;
    Ok(la)
}

/// Le dossier de travail parti : rien n'en reste entre deux soins.
pub(super) fn travail_fini(donnees: &Path) {
    partie(&sauvegardes(donnees).join(EN_TRAVAIL));
}

/// Un fichier ou un dossier de copie retiré, réessayé une seconde environ quand Windows le tient. Faux : il est encore là.
pub(super) fn partie(copie: &Path) -> bool {
    for essai in 0..=axolithe_core::fichiers::ESSAIS_DONNEES {
        let faite = match fs::symlink_metadata(copie) {
            Ok(infos) if infos.is_dir() => fs::remove_dir_all(copie),
            Ok(_) => fs::remove_file(copie),
            Err(erreur) => Err(erreur),
        };
        match faite {
            Ok(()) => return true,
            Err(erreur) if erreur.kind() == io::ErrorKind::NotFound => return true,
            Err(erreur)
                if essai < axolithe_core::fichiers::ESSAIS_DONNEES
                    && axolithe_core::fichiers::refus_passager(&erreur) =>
            {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(erreur) => {
                tracing::warn!("copie de la base pas encore effacée : {erreur}");
                return false;
            }
        }
    }
    false
}
