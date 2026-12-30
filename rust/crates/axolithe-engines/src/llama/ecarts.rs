//! Ce qu'une ouverture laisse de côté (ce qui devine les mots suivants, plusieurs places), ce que le journal en dit, et ce que
//! sa fin en retient.

use axolithe_core::{Code, Probleme};
use axolithe_models::reglages::Mtp;

use super::constats::Constat;
use super::devine::{self, Avis};
use super::reprise::Reprise;
use super::retrait::{CHUTE, LENTEUR, ouvertures};
use super::{Contexte, Lance, Moteur, places};

const DEVINER: &str = "Deviner les mots suivants";

/// Ce que ce lancement fait de ce qui devine les mots suivants.
pub(super) struct Devinette {
    /// Il les devine, s'il y a la place.
    pub voulu: bool,
    /// Ce qu'apprend l'utilisateur qui l'a demandé et ne l'a pas.
    pub sans_lui: Option<String>,
    /// Ce que ce réglage a montré sans, et avec.
    pub su_sans: Constat,
    pub su_avec: Constat,
}

impl Moteur {
    /// `sans`, `avec` : les clés des deux constats de ce réglage. `laisses` reçoit ce que cette ouverture laisse de côté.
    pub(super) fn juger_le_devineur(
        &self,
        contexte: &Contexte,
        sans: &str,
        avec: &str,
        laisses: &mut Vec<String>,
    ) -> Devinette {
        let constats = &self.options.constats;
        let automatique = contexte.lancement.options.mtp == Mtp::Auto;
        // Un devineur à part qui a fait tomber ce moteur est laissé de côté un moment, à tous les réglages.
        let pose = contexte
            .devineur
            .as_ref()
            .and_then(|devineur| devineur.fichier.as_deref());
        let refuse = pose.is_some_and(|pose| constats.lire(pose).refuse());
        let sans_lui = (refuse && !automatique).then(|| Probleme::new(Code::MoteurMtpRefuse).texte());
        let (su_sans, mut su_avec) = (constats.lire(sans), constats.lire(avec));
        let mut voulu = contexte.devineur.is_some() && !refuse;
        if voulu && automatique {
            let juger = |su_avec: &Constat| devine::avis(&su_sans, su_avec, pose.is_some());
            let mut avis = juger(&su_avec);
            // Une version d'avant l'a peut-être écarté sur des réponses qu'une création ralentissait.
            if matches!(avis, Avis::Ralentit | Avis::Deborde) && constats.rejuger(avec) {
                su_avec = constats.lire(avec);
                avis = juger(&su_avec);
            }
            // Tant qu'il s'essaie, une création n'est pas un lancement de plus : le modèle revient comme il était, et reprend sa conversation.
            let comme_avant = self.reprise.as_ref().and_then(Reprise::devinait);
            voulu = comme_avant
                .filter(|_| matches!(avis, Avis::Essai(_)))
                .unwrap_or_else(|| avis.voulu());
            if avis == Avis::Ralentit && su_avec.lenteur.restent(LENTEUR) == 0 {
                let restent = constats.ralentit(avec);
                self.ecrire(&format!(
                    "{DEVINER} lui faisait perdre du temps : laissé de côté pendant {}, puis un nouvel essai.",
                    ouvertures(restent)
                ));
            }
            if matches!(avis, Avis::Ralentit | Avis::Deborde | Avis::Refuse) {
                laisses.push(avec.to_string());
            }
        }
        if let Some(pose) = pose.filter(|_| refuse) {
            laisses.push(pose.to_string());
            self.ecrire(&format!(
                "{DEVINER} attend encore {} avant un nouvel essai : le moteur s’était arrêté avec.",
                ouvertures(constats.lire(pose).chute.restent(CHUTE))
            ));
        }
        Devinette {
            voulu,
            sans_lui,
            su_sans,
            su_avec,
        }
    }

    /// Ce qui est voulu (`voulu`) a-t-il eu sa place (`devine`) ? Ce qui sert est de nouveau là.
    pub(super) fn noter_le_devineur(
        &self,
        voulu: bool,
        devine: bool,
        non_mesure: bool,
        pose: Option<&str>,
        avec: &str,
    ) {
        let constats = &self.options.constats;
        if voulu {
            constats.changer(avec, |constat| {
                (constat.sans_place, constat.non_mesure) = (!devine, !devine && non_mesure);
            });
        }
        if devine {
            constats.servir(pose.unwrap_or(avec));
            constats.servir(avec);
        }
    }

    /// Plusieurs places sont-elles encore retirées à ce réglage ? Si oui, c'est dit, et laissé de côté.
    pub(super) fn places_retirees(&self, cle: &str, laisses: &mut Vec<String>) -> bool {
        let restent = self.options.constats.lire(cle).chute.restent(CHUTE);
        if restent > 0 {
            self.ecrire(&format!(
                "Une réponse à la fois pendant encore {} : avec plusieurs, le moteur s’était arrêté, ou la carte avait débordé.",
                ouvertures(restent)
            ));
            laisses.push(cle.to_string());
        }
        restent > 0
    }

    /// Le moteur est tombé avec cela : laissé de côté, et le journal dit jusqu'à quand.
    pub(super) fn laisser(&self, contexte: &mut Contexte, cle: String, quoi: &str) {
        let restent = self.options.constats.retirer(&cle);
        self.ecrire(&format!(
            "Le moteur s’est arrêté : {quoi} est laissé de côté pendant {}, puis un nouvel essai.",
            ouvertures(restent)
        ));
        contexte.retires.push(cle);
    }

    /// Fermé exprès après avoir répondu : ce qu'il avait en plus s'est bien passé.
    pub(super) fn bien_finir(&self, contexte: &Contexte, lance: &Lance) {
        let (constat, a_repondu) = {
            let interieur = self.verrou();
            (interieur.constat.cle.clone(), interieur.constat.a_repondu())
        };
        if !a_repondu {
            return;
        }
        if lance.places > 1 {
            self.options.constats.bien(&places::cle(&constat));
        }
        if lance.devine {
            let pose = contexte
                .devineur
                .as_ref()
                .and_then(|devineur| devineur.fichier.as_deref());
            self.options.constats.bien(pose.unwrap_or(&constat));
        }
    }
}
