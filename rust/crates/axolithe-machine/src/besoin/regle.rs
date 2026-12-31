//! La règle : rien n'y est mesuré ici, et aucun nombre n'y est écrit. Tout se compare à ce que la carte montre.

/// Un programme qui a l'écran pour lui, et la carte où il dessine.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Programme {
    /// La part du temps où la carte dessine pour lui, et pour tous les autres programmes qu'Axolithe (en %).
    pub dessine: f64,
    pub autres: f64,
    /// La part du temps où elle lui décode une vidéo (en %).
    pub decode: f64,
    /// Ce qu'il tient de cette carte, et ce qui y reste libre, en octets.
    pub tenu: u64,
    pub libre: u64,
    /// Ce que chacun de nos moteurs en tient, dans l'ordre de `Siens::moteurs`.
    pub moteurs: Vec<u64>,
}

impl Programme {
    /// Nos moteurs dont le départ lui donnerait plus de place qu'il n'en reste : les autres n'y ont presque rien, un modèle posé
    /// sur une autre carte par exemple.
    pub fn a_rendre(&self) -> impl Iterator<Item = usize> + '_ {
        let tenus = self.moteurs.iter().enumerate();
        tenus.filter(|(_, tenu)| **tenu > self.libre).map(|(rang, _)| rang)
    }
}

/// Ce que l'ordinateur montre.
#[derive(Debug, Clone, PartialEq)]
pub enum Vue {
    /// Quelque chose ne se lit pas : un programme protégé, un système sans réponse.
    Illisible,
    /// Aucun autre programme n'a l'écran pour lui.
    Personne,
    Programme(Programme),
}

/// Pourquoi la carte se rend, ou se garde.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raison {
    Illisible,
    Personne,
    Video,
    NeDessinePas,
    PasLePremier,
    RienARendre,
    AssezDePlace,
    Besoin,
}

impl Raison {
    pub fn mots(self) -> &'static str {
        match self {
            Raison::Illisible => "l’écran ou la carte ne se lit pas",
            Raison::Personne => "aucun programme n’a l’écran pour lui",
            Raison::Video => "il lit une vidéo",
            Raison::NeDessinePas => "il ne dessine pas lui-même",
            Raison::PasLePremier => "d’autres se servent autant de la carte",
            Raison::RienARendre => "nos moteurs y tiennent moins que ce qui reste libre",
            Raison::AssezDePlace => "il lui reste autant de place qu’il en tient",
            Raison::Besoin => "il manque de place sur la carte",
        }
    }
}

/// Faut-il rendre la carte, et pourquoi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Avis {
    pub rendre: bool,
    pub raison: Raison,
}

impl From<Raison> for Avis {
    fn from(raison: Raison) -> Avis {
        Avis {
            rendre: raison == Raison::Besoin,
            raison,
        }
    }
}

pub fn juger(vue: &Vue) -> Avis {
    let programme = match vue {
        Vue::Illisible => return Raison::Illisible.into(),
        Vue::Personne => return Raison::Personne.into(),
        Vue::Programme(programme) => programme,
    };
    let raison = if programme.decode > 0.0 {
        Raison::Video
    } else if programme.dessine <= 0.0 {
        Raison::NeDessinePas
    } else if programme.dessine <= programme.autres {
        Raison::PasLePremier
    } else if programme.tenu <= programme.libre {
        // Il pourrait doubler sans que rien ne parte.
        Raison::AssezDePlace
    } else if programme.a_rendre().next().is_none() {
        Raison::RienARendre
    } else {
        Raison::Besoin
    };
    raison.into()
}
