//! `sauvegardes/copies.json` : où sont les copies, et ce qui reste à effacer dans chacune. À côté de la base, pas dedans : revenir à
//! une copie ne doit pas l'oublier. Écrit en entier ou pas du tout.
//!
//! Chaque copie a sa liste de gestes : celle d'un disque débranché l'attend, le temps qu'il faut.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde_json::{Map, Value, json};

use super::gestes::Geste;
use super::lieu::{self, sauvegardes};

const REGISTRE: &str = "copies.json";

/// Un dossier de copies.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Lieu {
    /// Celui que l'utilisateur a choisi ; rien : `sauvegardes/`, dans les données.
    pub ailleurs: Option<PathBuf>,
    /// Il n'est plus choisi : ce qui y est encore rejoint les autres quand son disque est là.
    pub ancien: bool,
    /// Chaque copie qui y est, et ce qui reste à y effacer.
    pub copies: BTreeMap<String, Vec<Geste>>,
}

impl Lieu {
    pub fn dossier(&self, donnees: &Path) -> PathBuf {
        self.ailleurs.clone().unwrap_or_else(|| sauvegardes(donnees))
    }

    /// Son disque est là. (Celui des données l'est toujours.)
    pub fn la(&self) -> bool {
        self.ailleurs.as_ref().is_none_or(|dossier| dossier.is_dir())
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Registre {
    /// À qui sont ces copies, dans leur nom.
    pub qui: String,
    /// Celui des données d'abord.
    pub lieux: Vec<Lieu>,
    /// Combien de fois quelque chose s'est effacé pour de bon : une copie commencée avant ne se garde pas.
    pub effacements: u64,
    /// Le dernier travail que tient la dernière copie du jour, en millisecondes.
    pub jusqu_a: Option<i64>,
    /// Le jour où la dernière copie du jour s'est faite.
    pub faite: Option<jiff::civil::Date>,
    /// Celui où elle n'a pas pu se faire : elle ne se redemande que le lendemain.
    pub ratee: Option<jiff::civil::Date>,
    /// Les conversations que seule tient la copie d'avant un retour : leurs fichiers restent avec elle.
    pub a_cote: BTreeMap<String, Vec<String>>,
    /// Le disque débranché a été dit.
    pub absent_dit: bool,
}

impl Registre {
    pub fn ici(&mut self) -> &mut Lieu {
        &mut self.lieux[0]
    }

    /// Le dossier choisi par l'utilisateur, s'il en a choisi un.
    pub fn choisi(&self) -> Option<&Lieu> {
        self.lieux.iter().find(|lieu| lieu.ailleurs.is_some() && !lieu.ancien)
    }

    pub fn lieu(&mut self, ailleurs: Option<&Path>) -> Option<&mut Lieu> {
        self.lieux.iter_mut().find(|lieu| lieu.ailleurs.as_deref() == ailleurs)
    }

    /// Les copies qui sont dans les données et que le registre ne connaît pas encore, rangées parmi les autres.
    pub fn reconnaitre(&mut self, donnees: &Path) {
        let connues = &mut self.ici().copies;
        for copie in lieu::compressees(&sauvegardes(donnees), None) {
            connues.entry(copie.nom).or_default();
        }
        for brute in lieu::brutes(donnees) {
            connues.entry(brute.nom).or_default();
        }
        if let Some(nom) = lieu::celle_de_l_essai(donnees) {
            connues.entry(nom).or_default();
        }
    }

    fn depuis(lu: &Value) -> Option<Registre> {
        let gestes = |liste: &Value| {
            liste
                .as_array()
                .into_iter()
                .flatten()
                .map(Geste::lire)
                .collect::<Vec<_>>()
        };
        let lieux = lu.get("places")?.as_array()?.iter().map(|lieu| Lieu {
            ailleurs: lieu["folder"].as_str().map(PathBuf::from),
            ancien: lieu["old"] == json!(true),
            copies: lieu["copies"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(nom, liste)| (nom.clone(), gestes(liste)))
                .collect(),
        });
        let lieux: Vec<Lieu> = lieux.collect();
        lieux.first().filter(|ici| ici.ailleurs.is_none())?;
        let ids = |liste: &Value| {
            let liste = liste.as_array().into_iter().flatten();
            liste.filter_map(Value::as_str).map(str::to_owned).collect()
        };
        Some(Registre {
            qui: lu["id"].as_str().filter(|qui| qui.len() == 8)?.to_owned(),
            lieux,
            effacements: lu["erasures"].as_u64().unwrap_or(0),
            jusqu_a: lu["until"].as_i64(),
            faite: lu["made"].as_str().and_then(|jour| jour.parse().ok()),
            ratee: lu["failed"].as_str().and_then(|jour| jour.parse().ok()),
            a_cote: lu["aside"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(nom, liste)| (nom.clone(), ids(liste)))
                .collect(),
            absent_dit: lu["told"] == json!(true),
        })
    }

    fn json(&self) -> Value {
        let lieux = self.lieux.iter().map(|lieu| {
            let copies: Map<String, Value> = lieu
                .copies
                .iter()
                .map(|(nom, gestes)| (nom.clone(), gestes.iter().map(Geste::json).collect()))
                .collect();
            json!({ "folder": lieu.ailleurs, "old": lieu.ancien, "copies": copies })
        });
        json!({
            "id": self.qui, "places": lieux.collect::<Vec<_>>(), "erasures": self.effacements, "until": self.jusqu_a,
            "made": self.faite.map(|jour| jour.to_string()), "failed": self.ratee.map(|jour| jour.to_string()), "aside": self.a_cote, "told": self.absent_dit,
        })
    }

    /// Le premier. Celui d'avant est perdu : les copies des données disent encore à qui elles sont.
    fn neuf(donnees: &Path) -> Registre {
        let deja = lieu::compressees(&sauvegardes(donnees), None).into_iter().next();
        let tire = || uuid::Uuid::new_v4().simple().to_string()[..8].to_owned();
        Registre {
            qui: deja.map_or_else(tire, |copie| copie.qui),
            lieux: vec![Lieu::default()],
            ..Registre::default()
        }
    }

    fn ecrire(&self, donnees: &Path) -> io::Result<()> {
        std::fs::create_dir_all(sauvegardes(donnees))?;
        let texte = self.json().to_string();
        axolithe_core::fichiers::ecrire_entier(&sauvegardes(donnees).join(REGISTRE), texte.as_bytes())
    }
}

static VERROU: Mutex<()> = Mutex::new(());

/// Ce que dit le disque ; le premier s'écrit aussitôt : le nom des copies en vient. Un registre illisible ne dit plus ce qui restait à effacer : tout ce qui est dans les données l'est.
fn du_disque(donnees: &Path) -> io::Result<Registre> {
    let octets = match std::fs::read(sauvegardes(donnees).join(REGISTRE)) {
        Ok(octets) => octets,
        Err(erreur) if erreur.kind() == io::ErrorKind::NotFound => {
            let premier = Registre::neuf(donnees);
            premier.ecrire(donnees)?;
            return Ok(premier);
        }
        Err(erreur) => return Err(erreur),
    };
    if let Some(lu) = axolithe_core::json::lire(&octets)
        .ok()
        .as_ref()
        .and_then(Registre::depuis)
    {
        return Ok(lu);
    }
    tracing::warn!("registre des copies illisible : celles des données sont effacées");
    let mut registre = Registre::neuf(donnees);
    registre.reconnaitre(donnees);
    for gestes in registre.ici().copies.values_mut() {
        gestes.push(Geste::Tout);
    }
    registre.ecrire(donnees)?;
    Ok(registre)
}

pub(super) fn y_est(donnees: &Path) -> bool {
    sauvegardes(donnees).join(REGISTRE).is_file()
}

pub(super) fn lire(donnees: &Path) -> io::Result<Registre> {
    let _tenu = VERROU.lock().unwrap_or_else(PoisonError::into_inner);
    du_disque(donnees)
}

/// Le registre changé, seul à l'être, puis écrit s'il ne dit plus la même chose. Ce que `change` renomme ou efface sur le disque
/// l'est du même geste.
pub(super) fn changer<T>(donnees: &Path, change: impl FnOnce(&mut Registre) -> io::Result<T>) -> io::Result<T> {
    let _tenu = VERROU.lock().unwrap_or_else(PoisonError::into_inner);
    let avant = du_disque(donnees)?;
    let mut registre = avant.clone();
    let rendu = change(&mut registre)?;
    if registre != avant {
        registre.ecrire(donnees)?;
    }
    Ok(rendu)
}

/// Les conversations que seule tient une copie d'avant un retour : leur dossier n'est à personne d'autre, et n'est pas à effacer.
pub fn gardees_a_cote(donnees: &Path) -> Vec<String> {
    lire(donnees)
        .map(|registre| registre.a_cote.into_values().flatten().collect())
        .unwrap_or_default()
}
