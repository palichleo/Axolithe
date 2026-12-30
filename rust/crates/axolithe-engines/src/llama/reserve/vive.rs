//! Ce que les conversations rangées prennent de la mémoire vive, et ce qui en reste à Windows.

use axolithe_models::placement::{GIO, MIO, Memoire};

/// Ce que les conversations rangées peuvent prendre de la mémoire vive.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vive {
    /// Ce qu'Axolithe en remplit, en octets : ce qui en est libre à l'ouverture, moins la marge, la moitié de toute au plus.
    pub(super) remplie: f64,
    /// Et ce que le moteur accepte (`--cache-ram`) : une conversation entière de plus, le temps d'un échange.
    pub(super) permise: f64,
}

impl Vive {
    /// `une` : ce que pèse la plus longue conversation.
    pub fn new(ram: Memoire, une: f64) -> Self {
        // Une valeur trop petite empêcherait le moteur de garder quoi que ce soit.
        let au_moins = GIO;
        let remplie = (ram.libre - marge(ram)).min(ram.totale / 2.0).max(au_moins);
        Vive {
            remplie,
            permise: (remplie + une).min(ram.libre - marge(ram) / 2.0).max(remplie),
        }
    }

    pub fn en_mio(self) -> u32 {
        (self.permise / MIO) as u32
    }

    /// À une seule place : les Mio de conversations que le moteur peut garder une fois posé ce que le modèle met en mémoire
    /// vive ; rien : ses 8 Gio d'ordinaire y tiennent. `fichiers` : ce que pèse le modèle ; `sur_cartes` : ce que ses cartes ont
    /// de libre pour lui.
    pub fn a_une_place(ram: Memoire, fichiers: f64, sur_cartes: f64) -> Option<u32> {
        let libre = (ram.libre - (fichiers - sur_cartes).max(0.0)).max(0.0);
        let mio = Vive::new(Memoire { libre, ..ram }, 0.0).en_mio();
        (mio < D_ORDINAIRE).then_some(mio)
    }
}

/// Ce que llama.cpp garde de conversations en mémoire vive quand personne ne lui dit rien (`--cache-ram`), en Mio.
const D_ORDINAIRE: u32 = 8192;

/// Les octets de conversations que ce lancement peut ranger : `--cache-ram` de ses arguments, sinon la variable de
/// l'utilisateur, sinon les 8 Gio d'ordinaire ; négatif : sans limite.
pub fn rangeables(args: &[String], variable: Option<&str>) -> f64 {
    let dit = args
        .iter()
        .rposition(|arg| arg == "--cache-ram")
        .and_then(|rang| args.get(rang + 1));
    let mio = dit.map(String::as_str).or(variable);
    match mio.and_then(|mio| mio.trim().parse::<i64>().ok()) {
        Some(mio) if mio < 0 => f64::INFINITY,
        Some(mio) => mio as f64 * MIO,
        None => f64::from(D_ORDINAIRE) * MIO,
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn ce_que_le_moteur_peut_ranger() {
        let args = |mots: &str| mots.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(rangeables(&args("--cache-ram 1024"), Some("0")), 1024.0 * MIO);
        assert_eq!(rangeables(&args("-m x"), Some("0")), 0.0);
        assert_eq!(rangeables(&args("-m x"), Some("-1")), f64::INFINITY);
        assert_eq!(rangeables(&args("-m x"), None), 8192.0 * MIO);
    }

    /// Ce que le modèle met en mémoire vive, entier sans carte ou pour la part qui n'y tient pas, est retiré d'abord.
    #[test]
    fn une_seule_place_ne_garde_que_ce_qui_reste() {
        let gardees = |totale: f64, libre: f64, fichiers: f64, sur_cartes: f64| {
            let ram = Memoire {
                totale: totale * GIO,
                libre: libre * GIO,
            };
            Vive::a_une_place(ram, fichiers * GIO, sur_cartes * GIO)
        };
        assert_eq!(gardees(32.0, 16.0, 9.0, 0.0), Some(3072));
        assert_eq!(gardees(32.0, 20.0, 17.0, 6.0), Some(5120));
        assert_eq!(gardees(32.0, 24.0, 5.0, 11.0), None);
    }
}

/// Ce qui reste toujours libre à Windows et aux créations.
pub(super) fn marge(ram: Memoire) -> f64 {
    (4.0 * GIO).max(ram.totale / 8.0)
}

/// Ce que pèse une conversation de ce modèle, sans ses points de reprise : elle les a déjà en mémoire vive avant d'être rangée.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Poids {
    pub par_jeton: f64,
    /// Ce qui ne dépend pas de sa longueur : une fenêtre glissante, un état récurrent.
    pub fixe: f64,
}

impl Poids {
    pub fn de(self, jetons: u64) -> f64 {
        jetons as f64 * self.par_jeton + self.fixe
    }
}
