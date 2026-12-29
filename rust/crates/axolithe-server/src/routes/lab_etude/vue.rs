//! Où en est une étude, telle que la page la lit.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use axolithe_engines::llama::atelier::etude::{Pas, Travail};
use axolithe_models::lab::chat::Original;
use axolithe_models::lab::chat::notes::change;
use axolithe_models::lab::chat::notes::cloches::Cloche;
use axolithe_models::lab::chat::original::Couches;
use serde::Serialize;

/// Avant cette part, le temps qui reste ne se devine pas.
const TROP_TOT: f64 = 0.03;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EtatEtude {
    #[default]
    Idle,
    /// La carte est prise : elle continuera seule.
    Waiting,
    Running,
    Done,
    Cancelled,
    Error,
}

/// Une partie lue, ou essayée.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Partie {
    layer: Option<usize>,
    part: String,
    weights: u64,
    /// Tant de tokens sur 100 changent, au plus, si elle seule passe à 2 bits ; rien : personne n'a comparé.
    changed: Option<f64>,
    /// La cloche de ses poids.
    bell: Option<Cloche>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Vue {
    pub state: EtatEtude,
    pub path: Option<String>,
    step: Option<Travail>,
    /// Ce qui est fait de cette étape ; 0 sur 0 quand rien ne s'y compte.
    n: usize,
    of: usize,
    done: f64,
    remaining: Option<u64>,
    /// Ce qu'elle attend.
    pub why: Option<String>,
    error: String,
    pub parts: Vec<Partie>,
}

/// Ce qui se dit de chaque partie.
pub struct Parties {
    poids: HashMap<String, u64>,
    couches: Couches,
    cloches: Mutex<HashMap<String, Cloche>>,
}

impl Parties {
    pub fn new(original: &Original) -> Self {
        let arrondis = original.tenseurs.iter().filter(|un| un.s_arrondit());
        Parties {
            poids: arrondis.map(|un| (un.nom.clone(), un.valeurs)).collect(),
            couches: original.couches(),
            cloches: Mutex::default(),
        }
    }

    /// Les cloches de plusieurs parties, sues d'un coup ou l'une après l'autre.
    pub fn retenir(&self, cloches: impl IntoIterator<Item = (String, Cloche)>) {
        self.cloches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(cloches);
    }

    fn dire(&self, tenseur: &str, ecart: Option<f64>) -> Partie {
        let place = self.couches.place(tenseur);
        Partie {
            layer: place.map(|(couche, _)| couche),
            part: place.map_or(tenseur, |(_, partie)| partie).to_string(),
            weights: self.poids.get(tenseur).copied().unwrap_or_default(),
            changed: ecart.map(|ecart| (change(ecart) * 10.0).round() / 10.0),
            bell: self
                .cloches
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(tenseur)
                .cloned(),
        }
    }
}

impl Vue {
    pub fn nouvelle(chemin: &Path) -> Vue {
        Vue {
            state: EtatEtude::Running,
            path: Some(chemin.to_string_lossy().into_owned()),
            ..Vue::default()
        }
    }

    pub fn en_cours(&self) -> bool {
        matches!(self.state, EtatEtude::Waiting | EtatEtude::Running)
    }

    /// Ce qui se dit sur le fil : la page a déjà les premières parties.
    pub fn depuis_la_partie(&self, rang: usize) -> Vue {
        Vue {
            parts: self.parts.get(rang..).unwrap_or_default().to_vec(),
            ..self.clone()
        }
    }

    /// Où elle en est, sans rien compter : ce que la page doit savoir aussitôt.
    pub fn moment(&self) -> (EtatEtude, Option<Travail>, Option<String>) {
        (self.state, self.step, self.why.clone())
    }

    pub fn commencer(&mut self, travail: Travail) {
        (self.step, self.n, self.of) = (Some(travail), 0, 0);
    }

    /// `(debut, part)` : où commence cette étape dans toute l'étude, et ce qu'elle en prend.
    pub fn avancer(&mut self, pas: Pas, (debut, part): (f64, f64), depuis: Option<Instant>, parties: &Parties) {
        let fait = match pas {
            Pas::Part(fait) => fait,
            Pas::Compte(n, of) => {
                (self.n, self.of) = (n, of);
                n as f64 / of.max(1) as f64
            }
            Pas::Passe(travail, ..) => return self.commencer(travail),
            Pas::Cloche(tenseur, cloche) => return parties.retenir([(tenseur, cloche)]),
            Pas::Lu(tenseur) => return self.parts.push(parties.dire(&tenseur, None)),
            Pas::Essai(essai) => return self.parts.push(parties.dire(&essai.tenseur, Some(essai.ecart))),
        };
        self.done = ((debut + part * fait).max(self.done) * 1000.0).round() / 1000.0;
        let passe = depuis.map_or(0.0, |depuis| depuis.elapsed().as_secs_f64());
        self.remaining = (self.done > TROP_TOT).then(|| (passe * (1.0 - self.done) / self.done).ceil() as u64);
    }

    pub fn finir(&mut self, (state, error): (EtatEtude, String)) {
        if state == EtatEtude::Done {
            self.done = 1.0;
        }
        (self.state, self.error) = (state, error);
        (self.step, self.remaining, self.why) = (None, None, None);
    }
}
