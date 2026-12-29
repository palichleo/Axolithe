//! Dire moins souvent ce qui change très vite : dix fois par seconde au plus, et toujours la dernière.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const PAS: Duration = Duration::from_millis(100);

/// Quand dire ce qui vient de changer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quand {
    Maintenant,
    /// Dans tant de temps, par celui qui l'a demandé (`Cadence::echoir`) : ce qui change d'ici là part avec.
    Dans(Duration),
    /// Un autre attend déjà pour le dire.
    Deja,
}

#[derive(Debug, Default)]
struct Rythme {
    dit: Option<Instant>,
    attend: bool,
}

#[derive(Debug, Default)]
pub struct Cadence(Mutex<Rythme>);

impl Cadence {
    /// `pressant` : ce qui ne peut pas attendre, comme la fin.
    pub fn demander(&self, pressant: bool) -> Quand {
        let mut rythme = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let depuis = rythme.dit.map_or(PAS, |dit| dit.elapsed());
        if pressant || depuis >= PAS {
            rythme.dit = Some(Instant::now());
            return Quand::Maintenant;
        }
        if std::mem::replace(&mut rythme.attend, true) {
            Quand::Deja
        } else {
            Quand::Dans(PAS - depuis)
        }
    }

    /// Le temps est venu : celui qui attendait le dit.
    pub fn echoir(&self) {
        let mut rythme = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        (rythme.dit, rythme.attend) = (Some(Instant::now()), false);
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn ce_qui_change_trop_vite_part_ensemble() {
        let cadence = Cadence::default();
        assert_eq!(cadence.demander(false), Quand::Maintenant);
        // Le suivant attend son tour ; ceux d'après partiront avec lui ; la fin, tout de suite.
        assert!(matches!(cadence.demander(false), Quand::Dans(attente) if attente <= PAS));
        assert_eq!(cadence.demander(false), Quand::Deja);
        assert_eq!(cadence.demander(true), Quand::Maintenant);
        cadence.echoir();
        assert!(matches!(cadence.demander(false), Quand::Dans(_)));
    }
}
