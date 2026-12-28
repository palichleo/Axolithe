//! Ce qui prévient l'écran qu'un parcours a du neuf, et ce qui l'entend. L'écoute tient son propre fil : confiée au
//! moteur de tâches, elle attendait que celui qui pose le programme rende la main, et la barre restait à 0 %.

use std::sync::mpsc::{Receiver, sync_channel};
use std::thread::JoinHandle;
use std::time::Duration;

/// L'écran ne se redit pas plus souvent.
const PAS: Duration = Duration::from_millis(100);

/// Un `avis` pour un parcours, et ce qui l'entend.
pub fn avis() -> (Box<dyn Fn() + Send + Sync>, Nouvelles) {
    // Une place suffit : une nouvelle déjà en attente dira aussi la suivante.
    let (dire, entendre) = sync_channel(1);
    let avis = move || {
        let _ = dire.try_send(());
    };
    (Box::new(avis), Nouvelles(entendre))
}

/// Les nouvelles d'un parcours. Celles qui se suivent de près n'en font qu'une, et la dernière n'est jamais perdue.
pub struct Nouvelles(Receiver<()>);

impl Nouvelles {
    /// Appelle `montrer` à chaque nouvelle, dix fois par seconde au plus, tant que le parcours est là : fini, il peut
    /// repartir (« Réessayer », un modèle choisi après la fin).
    pub fn suivre(self, montrer: impl Fn() + Send + 'static) -> JoinHandle<()> {
        std::thread::spawn(move || {
            while self.0.recv().is_ok() {
                montrer();
                std::thread::sleep(PAS);
            }
        })
    }
}
