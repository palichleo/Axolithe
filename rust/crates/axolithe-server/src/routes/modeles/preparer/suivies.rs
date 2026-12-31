//! Les préparations en cours, telles que la page de leur LLM les montre : lesquelles, où elles en sont, ce qui les débloque ; et ce
//! qu'on a appris de celles qui n'iront pas.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use axolithe_core::Annulation;
use axolithe_models::loras_llm::{Atelier, Base, Livre};
use axolithe_models::origine;
use serde::Serialize;
use serde_json::{Value, json};

use crate::routes::modeles::meme_chemin;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Ou {
    /// Attend son tour, ou se prépare.
    Running,
    /// Le moteur s'installe d'abord.
    Installing,
    Error,
}

/// Ce qui débloque une préparation, sur un clic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Besoin {
    Engine,
    Description,
    /// Rien à prendre : ce qui l'a arrêté a pu passer.
    Retry,
}

/// Une préparation, telle que la page du LLM la montre.
#[derive(Debug, Clone, Serialize)]
pub(super) struct Vue {
    #[serde(skip)]
    pub(super) llm: String,
    pub(super) path: String,
    pub(super) name: String,
    pub(super) state: Ou,
    pub(super) written: u64,
    pub(super) total: u64,
    pub(super) reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) need: Option<Besoin>,
    /// Son GGUF déjà choisi, qui se refait : l'original a changé.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) replaces: Option<String>,
}

pub(super) struct Suivie {
    /// Son tour : celle qui la remplace n'est plus elle.
    pub(super) numero: u64,
    pub(super) vue: Vue,
    pub(super) annulation: Annulation,
}

/// Un LoRA jugé pour un modèle : l'état de ses fichiers ce jour-là, et pourquoi il ne lui va pas.
type Refusees = HashMap<(PathBuf, PathBuf), (String, String)>;

pub struct Preparations {
    pub(in crate::routes::modeles) atelier: Atelier,
    pub(super) suivies: Mutex<Vec<Suivie>>,
    pub(super) refusees: Mutex<Refusees>,
    /// L'état de ceux dont l'utilisateur a retiré la ligne : ils ne se refont plus d'eux-mêmes.
    pub(super) laissees: Mutex<HashSet<String>>,
}

pub(super) fn verrou<T>(tenu: &Mutex<T>) -> MutexGuard<'_, T> {
    tenu.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn etat_de(livre: &Livre) -> Option<String> {
    origine::etat(&[livre.poids.clone(), livre.reglages()]).ok()
}

impl Preparations {
    pub fn new(donnees: &Path) -> Self {
        Preparations {
            atelier: Atelier::new(donnees),
            suivies: Mutex::default(),
            refusees: Mutex::default(),
            laissees: Mutex::default(),
        }
    }

    /// Celles de ce LLM, dans l'ordre où elles ont été demandées.
    pub(in crate::routes::modeles) fn vues(&self, llm: &str) -> Value {
        let suivies = verrou(&self.suivies);
        let siennes = suivies.iter().filter(|suivie| suivie.vue.llm == llm);
        siennes.map(|suivie| json!(suivie.vue)).collect()
    }

    /// Ce que ce LoRA a de contraire à ce modèle, d'après lui et d'après la dernière fois qu'on l'a préparé pour lui.
    pub(in crate::routes::modeles) fn refus(&self, livre: &Livre, modele: &Path, base: &Base) -> Option<String> {
        if let Err(refus) = livre.lire().and_then(|lu| livre.convient(&lu, base)) {
            return Some(refus.texte());
        }
        let refusees = verrou(&self.refusees);
        let (alors, raison) = refusees.get(&(livre.poids.clone(), modele.to_path_buf()))?;
        (Some(alors) == etat_de(livre).as_ref()).then(|| raison.clone())
    }

    /// Change celle de ce LLM et de ce LoRA ; faux : elle n'est plus suivie.
    pub(super) fn changer(&self, qui: &Qui, changer: impl FnOnce(&mut Vue)) -> bool {
        let mut suivies = verrou(&self.suivies);
        let sienne = suivies.iter_mut().find(|suivie| qui.est(suivie));
        sienne.map(|suivie| changer(&mut suivie.vue)).is_some()
    }

    /// Ne la suit plus, et l'arrête.
    pub(super) fn lacher(&self, qui: &Qui) {
        verrou(&self.suivies).retain(|suivie| {
            let sienne = qui.est(suivie);
            if sienne {
                suivie.annulation.annuler();
            }
            !sienne
        });
    }
}

/// Une préparation : ce LoRA, pour ce LLM ; `numero` : celle-là et pas une autre d'eux.
#[derive(Debug, Clone)]
pub(super) struct Qui {
    pub(super) llm: String,
    pub(super) livre: Livre,
    pub(super) numero: Option<u64>,
}

impl Qui {
    pub(super) fn est(&self, suivie: &Suivie) -> bool {
        self.numero.is_none_or(|numero| numero == suivie.numero)
            && suivie.vue.llm == self.llm
            && meme_chemin(&suivie.vue.path, &self.livre.poids.to_string_lossy())
    }
}
