//! Ce que les autres programmes tiennent d'une carte quand le modèle de chat s'ouvre : l'écran, le navigateur, une messagerie. Noté à chaque
//! ouverture, quand Axolithe n'y tient rien, et gardé d'une fois à l'autre (`moteur-bureau.json`). Cela bouge d'une heure à l'autre, et une
//! seule lecture tombe sur un bon ou un mauvais moment : le Lab, qui taille un modèle pour les ouvertures à venir, compte la plus haute.

use axolithe_models::placement::Memoire;
use serde::{Deserialize, Serialize};

use super::garde::Garde;
use super::occupee::{self, LireTenue};

/// Les ouvertures gardées. De tant de lectures, la suivante ne dépasse la plus haute qu'une fois sur tant et une : ici, une sur vingt.
const OUVERTURES: usize = 19;

/// Ce qu'une carte avait de pris à ses dernières ouvertures, en octets, la plus récente à la fin.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bureau {
    tenus: Vec<f64>,
}

/// Ceux des cartes de cet ordinateur, par leur identifiant.
pub type Bureaux = Garde<Bureau>;

impl Bureau {
    fn noter(&mut self, tenu: f64) {
        self.tenus.push(tenu);
        let trop = self.tenus.len().saturating_sub(OUVERTURES);
        self.tenus.drain(..trop);
    }

    /// Ce qu'ils en tiendront à une prochaine ouverture ; `maintenant` : ce qu'ils en tiennent. Rien : personne ne l'a jamais lu.
    pub fn attendu(&self, totale: f64, maintenant: Option<f64>) -> Option<f64> {
        let lus = self.tenus.iter().copied().chain(maintenant);
        // Un programme qui l'occupe (un jeu) sera fermé : le lancement le demande. Il y est à chaque lecture : c'est le repos de cette carte.
        let (occupees, calmes): (Vec<f64>, Vec<f64>) = lus.partition(|tenu| occupee::occupe(*tenu, totale));
        let la_plus_haute = calmes.into_iter().max_by(f64::total_cmp);
        la_plus_haute.or_else(|| occupees.into_iter().min_by(f64::total_cmp))
    }
}

/// Le modèle de chat s'ouvre, et voici ses cartes telles qu'il les a trouvées.
pub(super) fn noter(bureaux: &Bureaux, cartes: &[(Option<String>, Memoire)], tenue: &LireTenue) {
    for (id, carte) in cartes {
        if let Some(tenue) = tenue(id.as_deref()).filter(|tenue| tenue.a_axolithe == 0.0) {
            bureaux.changer(&tenue.carte, |bureau| bureau.noter(carte.totale - carte.libre));
        }
    }
}

#[cfg(test)]
mod essais {
    use std::sync::Arc;

    use axolithe_models::placement::MIO;

    use super::super::occupee::Tenue;
    use super::*;

    const TOTALE: f64 = 12_282.0 * MIO;

    fn attendu(lus: &[f64], maintenant: Option<f64>) -> Option<f64> {
        let mut bureau = Bureau::default();
        lus.iter().for_each(|lu| bureau.noter(lu * MIO));
        let attendu = bureau.attendu(TOTALE, maintenant.map(|lu| lu * MIO));
        attendu.map(|octets| octets / MIO)
    }

    #[test]
    fn la_plus_haute_des_dernieres_ouvertures_sans_un_jeu_qui_se_fermera() {
        assert_eq!(attendu(&[], None), None);
        assert_eq!(attendu(&[], Some(431.0)), Some(431.0));
        assert_eq!(attendu(&[131.0, 900.0, 267.0], Some(431.0)), Some(900.0));
        assert_eq!(attendu(&[131.0, 267.0], Some(431.0)), Some(431.0));
        // Un jeu y tenait six Go, une fois, ou maintenant. S'il y est toujours, c'est ainsi qu'elle est.
        assert_eq!(attendu(&[131.0, 6000.0], Some(267.0)), Some(267.0));
        assert_eq!(attendu(&[131.0], Some(6000.0)), Some(131.0));
        assert_eq!(attendu(&[7000.0], Some(6000.0)), Some(6000.0));
        // Une habitude perdue s'oublie.
        let mut lus = vec![1400.0];
        lus.extend([300.0; OUVERTURES - 1]);
        assert_eq!(attendu(&lus, None), Some(1400.0));
        lus.push(200.0);
        assert_eq!(attendu(&lus, None), Some(300.0));
    }

    /// Deux cent cinquante ouvertures d'ordinateurs dont le bureau va d'un extrême à l'autre : la règle ne connaît ni eux, ni leur carte.
    #[test]
    fn la_plupart_des_ouvertures_tiennent_dans_ce_qui_etait_attendu() {
        let mut graine: u64 = 1;
        let mut tirer = || {
            graine = graine
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (graine >> 40) as f64 / (1u64 << 24) as f64
        };
        for totale in [6144.0 * MIO, TOTALE, 49_140.0 * MIO] {
            let mut bureau = Bureau::default();
            let mut tenues = 0;
            for _ in 0..250 {
                let prochain = totale * 0.2 * tirer() * tirer();
                tenues += u32::from(bureau.attendu(totale, None).is_some_and(|attendu| prochain <= attendu));
                bureau.noter(prochain);
            }
            assert!(tenues >= 225, "{tenues} sur 250");
        }
    }

    #[test]
    fn ce_qu_axolithe_y_tenait_ne_se_note_pas() {
        let dossier = tempfile::tempdir().unwrap();
        let fichier = dossier.path().join("moteur-bureau.json");
        let bureaux = Bureaux::new(Some(fichier.clone()));
        let ouvrir = |libre: f64, a_axolithe: f64| {
            let tenue: LireTenue = Arc::new(move |_| {
                Some(Tenue {
                    carte: "GPU-1".into(),
                    nom: "une carte".into(),
                    a_axolithe,
                })
            });
            let carte = Memoire {
                totale: TOTALE,
                libre: libre * MIO,
            };
            noter(&bureaux, &[(None, carte)], &tenue);
        };
        ouvrir(11_982.0, 0.0);
        ouvrir(9000.0, f64::INFINITY);
        ouvrir(10_000.0, 2048.0 * MIO);
        let relu = Bureaux::new(Some(fichier)).lire("GPU-1");
        assert_eq!(relu.attendu(TOTALE, None), Some(300.0 * MIO));
    }
}
