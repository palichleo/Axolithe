//! Ce qui est retiré à un réglage, quand cela revient (`retrait.rs` compte les attentes), et ce qu'une version d'avant a écarté à
//! tort.

use serde::{Deserialize, Serialize};

use super::super::retrait::{CHUTE, LENTEUR, MARGE};
use super::{Constat, Constats};

/// Comment les mesures d'un constat ont été prises. Avant celle-ci (la 0.7.371 comprise), les réponses écrites pendant une
/// création comptaient : ce qu'elles ont fait retirer se rejuge, une fois.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Regle(u32);

impl Default for Regle {
    fn default() -> Self {
        Regle(1)
    }
}

impl Regle {
    /// Celle d’un constat qui ne la dit pas.
    pub(super) fn d_avant() -> Self {
        Regle(0)
    }
}

impl Constat {
    /// Retiré après une chute, et pas encore à réessayer.
    pub fn refuse(&self) -> bool {
        self.chute.restent(CHUTE) > 0
    }

    /// Ce qu'il a mesuré est d'avant son retrait pour lenteur : à refaire.
    pub fn a_remesurer(&self) -> bool {
        self.lenteur.retire && self.lenteur.restent(LENTEUR) == 0
    }

    fn oublier_ses_mesures(&mut self) {
        self.reponses.clear();
        (self.lancements, self.proposes, self.acceptes) = (0, 0, 0);
    }

    /// Une ouverture sans débordement : une marge est rendue après assez d'entre elles.
    pub(super) fn sans_deborder(&mut self) {
        if self.crans == 0 {
            self.marge.bien();
            return;
        }
        self.marge.passer();
        if self.marge.restent(MARGE) == 0 {
            self.crans -= 1;
            if self.crans > 0 {
                self.marge.recommencer();
            } else {
                self.marge.revenir();
            }
        }
    }
}

impl Constats {
    /// Le moteur est tombé avec cela (les mots devinés, plusieurs places), ou la place a manqué : retiré. Rend les ouvertures
    /// calmes à attendre avant de le réessayer.
    pub fn retirer(&self, cle: &str) -> u32 {
        self.changer(cle, |constat| constat.chute.retirer());
        self.lire(cle).chute.restent(CHUTE)
    }

    /// Cela fait perdre du temps : retiré aussi.
    pub fn ralentit(&self, cle: &str) -> u32 {
        self.changer(cle, |constat| constat.lenteur.retirer());
        self.lire(cle).lenteur.restent(LENTEUR)
    }

    /// Une ouverture sans cela a répondu : elle est calme.
    pub fn calme(&self, cle: &str) {
        self.changer(cle, |constat| {
            constat.chute.passer();
            constat.lenteur.passer();
            constat.sans_deborder();
        });
    }

    /// Ce lancement a cela.
    pub fn servir(&self, cle: &str) {
        self.changer(cle, |constat| {
            if constat.lenteur.retire {
                constat.oublier_ses_mesures();
            }
            constat.chute.revenir();
            constat.lenteur.revenir();
        });
    }

    /// Une ouverture entière, réponses comprises, s'est bien passée avec cela.
    pub fn bien(&self, cle: &str) {
        self.changer(cle, |constat| constat.chute.bien());
    }

    /// Ce qu'une version d'avant a mesuré de travers se rejuge depuis rien, une fois. Vrai : c'est fait.
    pub fn rejuger(&self, cle: &str) -> bool {
        let d_avant = self.lire(cle).regle != Regle::default();
        if d_avant {
            self.changer(cle, |constat| {
                constat.oublier_ses_mesures();
                constat.crans = 0;
                constat.regle = Regle::default();
            });
        }
        d_avant
    }
}
