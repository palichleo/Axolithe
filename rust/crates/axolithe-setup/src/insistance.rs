//! Insister auprès d'une source qui se tait, refuse pour l'instant ou coupe : un nouvel essai, de plus en plus tard. `Attente` dit
//! à l'écran pourquoi, et jusqu'à quand. Ce qui est déjà reçu est gardé (`axolithe_net::telecharger`).

use std::time::{Duration, Instant};

use axolithe_core::{Annulation, Code, Probleme};

use crate::canal::SIGNATURE_FAUSSE;

/// Sans un octet pendant ce temps, une demande est abandonnée et refaite.
pub const SILENCE: Duration = Duration::from_secs(15);
/// L'attente avant chaque nouvel essai.
const REPRISES: [Duration; 5] = [
    Duration::from_secs(1),
    Duration::from_secs(3),
    Duration::from_secs(8),
    Duration::from_secs(20),
    Duration::from_secs(30),
];
/// La plus longue attente qu'une source peut demander (`Retry-After`) sans que l'échec soit dit.
const PATIENCE: Duration = Duration::from_secs(120);

/// Pourquoi l'essai d'avant a manqué.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pourquoi {
    /// Pas un octet à temps.
    Muette,
    /// Trop de demandes, ou une panne chez elle (408, 429, 5xx).
    Refus,
    Coupee,
    /// Deux fichiers lus à deux moments d'une publication ne vont pas ensemble.
    Publication,
}

impl Pourquoi {
    /// Le mot que la page traduit (`public/fenetre/mise-a-jour.mjs`).
    pub fn mot(self) -> &'static str {
        match self {
            Pourquoi::Muette => "silence",
            Pourquoi::Refus => "refus",
            Pourquoi::Coupee => "coupure",
            Pourquoi::Publication => "publication",
        }
    }

    /// Rien pour un échec qu'un autre essai ne changerait pas.
    pub fn de(probleme: &Probleme) -> Option<Pourquoi> {
        let statut = || probleme.valeur("statut").and_then(|statut| statut.parse::<u16>().ok());
        if probleme.code == Code::DistantLent {
            Some(Pourquoi::Muette)
        } else if probleme.code == Code::TelechargementCoupe {
            Some(Pourquoi::Coupee)
        } else if probleme.code == Code::TelechargementSourceRepond && matches!(statut(), Some(408 | 429 | 500..=599)) {
            Some(Pourquoi::Refus)
        } else if probleme.code == Code::MiseAJourRefusee && probleme.valeur("raison") == Some(SIGNATURE_FAUSSE) {
            Some(Pourquoi::Publication)
        } else {
            None
        }
    }
}

/// Un nouvel essai est prévu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attente {
    pub pourquoi: Pourquoi,
    pub jusqu_a: Instant,
}

/// Refaire, après `faites` essais ratés de suite ? Dit l'attente (`dire`), attend, puis vrai. Faux : l'échec est à dire (rien de
/// passager, trop de fois, une attente trop longue, ou un arrêt demandé).
pub async fn reessayer(
    probleme: &Probleme,
    faites: usize,
    annulation: &Annulation,
    dire: impl FnOnce(Attente),
) -> bool {
    let (Some(pourquoi), Some(sienne)) = (Pourquoi::de(probleme), REPRISES.get(faites)) else {
        return false;
    };
    let demandee = probleme
        .valeur(axolithe_net::ATTENDRE)
        .and_then(|secondes| secondes.parse().ok())
        .map_or(Duration::ZERO, Duration::from_secs);
    if demandee > PATIENCE || annulation.est_annulee() {
        return false;
    }
    let attente = demandee.max(*sienne);
    dire(Attente {
        pourquoi,
        jusqu_a: Instant::now() + attente,
    });
    tokio::select! {
        () = tokio::time::sleep(attente) => true,
        () = annulation.annulee() => false,
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn refus(statut: u16) -> Probleme {
        Probleme::new(Code::TelechargementSourceRepond).avec("statut", statut)
    }

    /// Le temps est celui de tokio, arrêté : l'essai n'attend pas.
    #[tokio::test(start_paused = true)]
    async fn ce_qui_passe_se_refait_de_plus_en_plus_tard_le_reste_jamais() {
        let libre = Annulation::new();
        let mut dites = Vec::new();
        for faites in 0..5 {
            assert!(reessayer(&refus(503), faites, &libre, |a| dites.push(a.jusqu_a - Instant::now())).await);
        }
        assert!(dites.is_sorted() && dites[4] > dites[0], "{dites:?}");
        assert!(!reessayer(&refus(503), 5, &libre, |_| {}).await);
        for non in [
            refus(404),
            Probleme::new(Code::InstallationDisquePlein),
            Probleme::new(Code::MiseAJourRefusee).avec("raison", "autre canal"),
        ] {
            assert!(!reessayer(&non, 0, &libre, |_| {}).await, "{non}");
        }
        for (oui, pourquoi) in [
            (Probleme::new(Code::DistantLent), Pourquoi::Muette),
            (Probleme::new(Code::TelechargementCoupe), Pourquoi::Coupee),
            (refus(429), Pourquoi::Refus),
            (
                Probleme::new(Code::MiseAJourRefusee).avec("raison", SIGNATURE_FAUSSE),
                Pourquoi::Publication,
            ),
        ] {
            assert_eq!(Pourquoi::de(&oui), Some(pourquoi));
        }
        let arretee = Annulation::new();
        arretee.annuler();
        assert!(!reessayer(&refus(503), 0, &arretee, |_| {}).await);
    }

    #[tokio::test(start_paused = true)]
    async fn l_attente_que_la_source_demande_est_respectee_si_elle_est_courte() {
        let libre = Annulation::new();
        let debut = tokio::time::Instant::now();
        assert!(reessayer(&refus(429).avec(axolithe_net::ATTENDRE, 40), 0, &libre, |_| {}).await);
        assert_eq!(debut.elapsed().as_secs(), 40);
        assert!(!reessayer(&refus(429).avec(axolithe_net::ATTENDRE, 3600), 0, &libre, |_| {}).await);
    }
}
