//! Ce qui est retiré à un réglage parce que cela s'y passait mal, et quand cela se réessaie. Jamais pour toujours : une mise à
//! jour du pilote ou un jeu suffisent à arrêter un moteur, et le modèle n'y est pour rien. Jamais en boucle non plus : à chaque
//! fois que cela recommence, l'attente double.

use serde::{Deserialize, Serialize};

/// Ce que coûte un nouvel essai raté fixe la première attente, en ouvertures calmes. Une chute : la réponse se refait seule.
pub const CHUTE: u32 = 1;
/// Une carte pleine : le modèle est lent jusqu'à sa prochaine ouverture.
pub const MARGE: u32 = 2;
/// Une façon d'écrire plus lente : quelques réponses de plus à la mesurer.
pub const LENTEUR: u32 = 8;
/// L'attente ne double plus après tant de fois.
const FOIS: u32 = 6;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Retrait {
    /// C'est retiré, ou à réessayer.
    pub retire: bool,
    /// Combien de fois ; une de moins à chaque ouverture où tout s'est bien passé avec.
    fois: u32,
    /// Les ouvertures calmes depuis, sans cela.
    calmes: u32,
}

impl Retrait {
    pub fn vide(&self) -> bool {
        *self == Retrait::default()
    }

    /// Les ouvertures calmes qu'il reste à attendre ; 0 : à réessayer, ou jamais retiré. `premiere` : la première attente.
    pub fn restent(&self, premiere: u32) -> u32 {
        if !self.retire {
            return 0;
        }
        let attente = premiere << (self.fois.max(1) - 1);
        attente.saturating_sub(self.calmes)
    }

    pub fn retirer(&mut self) {
        *self = Retrait {
            retire: true,
            fois: (self.fois + 1).min(FOIS),
            calmes: 0,
        };
    }

    /// Une ouverture calme sans cela.
    pub fn passer(&mut self) {
        if self.retire {
            self.calmes += 1;
        }
    }

    /// L'attente repart de zéro.
    pub fn recommencer(&mut self) {
        self.retire = true;
        self.calmes = 0;
    }

    /// C'est de nouveau là.
    pub fn revenir(&mut self) {
        self.retire = false;
        self.calmes = 0;
    }

    /// Une ouverture entière s'est bien passée avec.
    pub fn bien(&mut self) {
        self.fois = self.fois.saturating_sub(1);
    }
}

/// « 1 ouverture », « 4 ouvertures ».
pub fn ouvertures(combien: u32) -> String {
    format!("{combien} ouverture{}", if combien > 1 { "s" } else { "" })
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Un moteur qui tombe à chaque essai est essayé de moins en moins, sans jamais finir ; chaque ouverture entière avec lui
    /// raccourcit l'attente, jusqu'à ne plus rien en garder.
    #[test]
    fn ce_qui_recommence_toujours_s_essaie_de_moins_en_moins_sans_jamais_finir() {
        let mut retrait = Retrait::default();
        let mut essais = Vec::new();
        for ouverture in 1..=200 {
            if retrait.restent(CHUTE) == 0 {
                essais.push(ouverture);
                retrait.retirer();
            } else {
                retrait.passer();
            }
        }
        assert_eq!(essais, [1, 3, 6, 11, 20, 37, 70, 103, 136, 169]);
        retrait.revenir();
        (0..FOIS).for_each(|_| retrait.bien());
        assert!(retrait.vide());
    }
}
