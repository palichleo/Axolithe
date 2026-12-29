//! Ce que cette machine peut donner à l'étude d'un modèle, su avant de commencer : la place pour l'ouvrir. (Celle des disques :
//! `disques`.)

use super::original::{Original, Tenseur};
use crate::placement::marge_de_carte;

/// Le moteur juge un tenseur d'après tant de lignes de chaque tranche, au plus ; il en garde deux copies en nombres de 32 bits.
const LIGNES: u64 = 4096;
const PAR_VALEUR: u64 = 8;

/// Ce que les outils du moteur peuvent prendre de ce qui est `libre` en mémoire vive, fichiers ouverts « en place » compris : la moitié.
/// L'utilisateur travaille pendant ce temps.
fn permis(libre: u64) -> u64 {
    libre / 2
}

/// Comment juger les tenseurs d'un modèle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cadence {
    /// Autant à la fois, un fil chacun.
    pub fils: usize,
    /// Ce que ces fils lisent ensemble du fichier, ouvert « en place » : le moteur y vérifie chaque tenseur en entier. Rendre leurs
    /// pages plus tôt les leur ferait relire sans cesse : mesuré le 28/12/2026, quatre fils sur des tenseurs de 0,5 Gio, leurs pages
    /// reprises à 2 Gio, cinq fois plus de temps.
    pub en_place: u64,
}

/// La cadence que permet ce qui est `libre` en mémoire vive, avec la moitié des `coeurs`. Chaque tenseur ne se juge qu'une fois : au
/// pire, les plus gros tombent ensemble ; et un fil commence le suivant quand le sien est encore là.
pub fn cadence(original: &Original, libre: u64, coeurs: usize) -> Cadence {
    let copies = |un: &Tenseur| {
        let tranche = un.valeurs / un.tranches.max(1);
        tranche.min(LIGNES * un.ligne) * un.tranches * PAR_VALEUR
    };
    let du_plus_gros = |sien: &dyn Fn(&Tenseur) -> u64| {
        let juges = original.tenseurs.iter().filter(|un| un.s_arrondit());
        let mut siens: Vec<u64> = juges.map(sien).collect();
        siens.sort_unstable_by(|un, autre| autre.cmp(un));
        siens
    };
    let (copies, lus) = (du_plus_gros(&copies), du_plus_gros(&|un| un.octets));
    let plus_gros = lus.first().copied().unwrap_or(0);
    let ensemble = |siens: &[u64], fils: usize| siens.iter().take(fils).sum::<u64>();
    let permis = permis(libre);
    let tient = |fils: &usize| ensemble(&copies, *fils) + ensemble(&lus, *fils) + plus_gros <= permis;
    let fils = (1..=(coeurs / 2).max(1)).rev().find(tient).unwrap_or(1);
    // Un tenseur plus gros que tout ce qui est permis se lit quand même, du début à la fin : ses pages se rendent derrière lui.
    let reste = permis
        .saturating_sub(ensemble(&copies, fils))
        .max(plus_gros.min(permis / 2));
    Cadence {
        fils,
        en_place: (ensemble(&lus, fils) + plus_gros).min(reste),
    }
}

/// Comment écrire une version d'un modèle, un tenseur après l'autre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ecriture {
    /// Ce que le moteur déplie d'un tenseur à la fois : ses lignes telles quelles, en nombres de 32 bits, puis arrondies.
    pub tampon: u64,
    /// Voir `Cadence::en_place`.
    pub en_place: u64,
}

/// Le plus gros tenseur d'un coup ; s'il est trop gros, autant de ses lignes que le permet ce qui est `libre` en mémoire vive.
pub fn ecriture(original: &Original, libre: u64) -> Ecriture {
    let deplie = |un: &Tenseur| un.octets + un.valeurs * 4 + un.octets;
    let plus_gros = original.tenseurs.iter().map(deplie).max().unwrap_or(0);
    let permis = permis(libre);
    let tampon = plus_gros.min(permis / 2);
    Ecriture {
        tampon,
        en_place: permis - tampon,
    }
}

/// La mémoire de chaque carte, celle de l'ordinateur, et ce que le moteur prend pour lire nos textes avec ce modèle, ses poids à part ;
/// en octets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Moyens {
    pub cartes: Vec<u64>,
    pub vive: u64,
    pub travail: u64,
    /// Ces cartes savent étudier et écrire elles-mêmes un modèle (`runner/factory`) : des NVIDIA, et leur Python est là.
    pub fabrique: bool,
}

impl Moyens {
    /// La place des poids d'un modèle ouvert en entier là où il se calcule : les cartes ; sans carte, la moitié de la mémoire vive.
    /// Rien n'y déborde : chaque tenseur essayé relit tous les textes, et une part laissée en mémoire vive y prendrait des heures.
    pub fn place(&self) -> u64 {
        let des_cartes: u64 = self.cartes.iter().copied().map(sans_sa_marge).sum();
        let toute = if des_cartes > 0 { des_cartes } else { self.vive / 2 };
        toute.saturating_sub(self.travail)
    }

    /// La même, quand il s'ouvre en entier sur la plus grande des cartes ; rien sans carte.
    pub fn place_sur_une_seule(&self) -> u64 {
        let plus_grande = self.cartes.iter().copied().max().map_or(0, sans_sa_marge);
        plus_grande.saturating_sub(self.travail)
    }

    /// Le rang de la carte où des poids de tant d'octets s'ouvrent en entier : la plus grande, si elle suffit. Une seule calcule plus vite
    /// que deux qui se passent le relais.
    pub fn une_seule(&self, octets: u64) -> Option<usize> {
        let (rang, _) = self.cartes.iter().enumerate().rev().max_by_key(|(_, carte)| **carte)?;
        (self.place_sur_une_seule() >= octets).then_some(rang)
    }
}

/// Ce qu'une carte peut porter, sa marge laissée à l'écran et aux autres programmes.
fn sans_sa_marge(carte: u64) -> u64 {
    carte.saturating_sub(marge_de_carte(carte as f64) as u64)
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Un modèle de ces tenseurs, en 16 bits.
    fn modele(formes: &[&str]) -> Original {
        let lignes = formes.iter().enumerate().map(|(rang, forme)| {
            let (rang, tous) = (rang + 1, formes.len());
            format!("[{rang}/{tous}] blk.{rang}.x.weight - [ {forme}], type = bf16, size = 1.00 MiB -> 0.53 MiB (q8_0)")
        });
        Original::lire(&lignes.collect::<Vec<_>>().join("\n")).unwrap()
    }

    const GO: u64 = 1 << 30;

    #[test]
    fn de_gros_tenseurs_se_jugent_moins_a_la_fois() {
        // Un gros modèle d'experts : ses tenseurs font un demi-Gio chacun, deux de plus une fois dépliés.
        let gros = modele(&["2048, 512, 256, 1"; 9]);
        assert_eq!(cadence(&gros, 24 * GO, 20).fils, 4);
        assert_eq!(cadence(&gros, 16 * GO, 20).fils, 3);
        assert_eq!(cadence(&gros, 2 * GO, 20).fils, 1, "jamais zéro");
        // Un petit : la moitié des cœurs, quoi qu'il soit libre ; sa table n'est dépliée que sur une part de ses lignes.
        let petit = modele(&["2560, 248320, 1, 1", "2560, 9216, 1, 1", "9216, 2560, 1, 1"]);
        assert_eq!(cadence(&petit, 16 * GO, 20).fils, 10);
        assert_eq!(cadence(&petit, 16 * GO, 1).fils, 1);
    }

    #[test]
    fn les_fichiers_en_place_restent_le_temps_d_etre_lus() {
        let gros = modele(&["2048, 512, 256, 1"; 9]);
        for (libre, fils) in [(24 * GO, 4), (16 * GO, 3)] {
            let sienne = cadence(&gros, libre, 20);
            // Plus que ce que ses fils lisent ensemble ; et tout ce qu'il prend tient dans la moitié de ce qui est libre.
            assert!(sienne.en_place > fils * (GO / 2), "{sienne:?}");
            assert!(sienne.en_place + fils * 2 * GO <= libre / 2, "{sienne:?}");
        }
        // Un petit modèle : ses trois tenseurs, et le plus gros une fois de plus. Pas un Gio de principe.
        let petit = modele(&["2560, 248320, 1, 1", "2560, 9216, 1, 1", "9216, 2560, 1, 1"]);
        let octets: Vec<u64> = petit.tenseurs.iter().map(|un| un.octets).collect();
        let (toute, plus_gros) = (octets.iter().sum::<u64>(), octets[0]);
        assert_eq!(cadence(&petit, 16 * GO, 20).en_place, toute + plus_gros);
        // Une table plus grosse que la mémoire : elle se lit du début à la fin, sans jamais prendre plus que permis.
        let table = modele(&["256, 80000000, 1, 1"]);
        assert_eq!(cadence(&table, 16 * GO, 20).en_place, 8 * GO - cadence_copies(&table));
        assert!(cadence(&table, 0, 20).en_place == 0);
    }

    /// Les copies que garde le moteur du seul tenseur de ce modèle.
    fn cadence_copies(original: &Original) -> u64 {
        LIGNES * original.tenseurs[0].ligne * PAR_VALEUR
    }

    #[test]
    fn une_version_s_ecrit_dans_la_moitie_de_ce_qui_est_libre() {
        let gros = modele(&["2048, 512, 256, 1", "2048, 248320, 1, 1"]);
        let petit = modele(&["2560, 1024, 1, 1"]);
        for libre in [GO, 16 * GO] {
            for original in [&gros, &petit] {
                let sienne = ecriture(original, libre);
                assert!(sienne.tampon + sienne.en_place <= libre / 2, "{sienne:?}");
            }
        }
        // Rien ne sert de prendre plus que son plus gros tenseur.
        assert_eq!(ecriture(&petit, 16 * GO).tampon, 2560 * 1024 * 8);
        assert_eq!(ecriture(&gros, GO).tampon, GO / 4);
    }

    #[test]
    fn la_place_d_un_modele_laisse_de_quoi_calculer() {
        let moyens = |cartes: &[u64], vive: u64, travail: u64| Moyens {
            cartes: cartes.iter().map(|go| go * GO).collect(),
            vive: vive * GO,
            travail,
            fabrique: false,
        };
        // Un gros modèle prend deux Gio pour lire nos textes, un petit un quart : la place de ses poids en dépend.
        assert_eq!(moyens(&[1], 64, 2 * GO).place(), 0);
        assert_eq!(moyens(&[10], 64, 2 * GO).place(), 15 << 29);
        assert_eq!(moyens(&[10], 64, GO / 4).place(), 37 << 28);
        assert_eq!(moyens(&[], 32, 2 * GO).place(), 14 * GO);
        // Entier sur la plus grande des deux, ou partagé.
        let deux = moyens(&[12, 24], 32, GO);
        assert_eq!(deux.une_seule(18 * GO), Some(1));
        assert_eq!(deux.une_seule(26 * GO), None);
        assert_eq!(moyens(&[], 32, GO).une_seule(GO), None);
    }
}
