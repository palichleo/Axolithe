//! Ce que les autres programmes laisseront des cartes quand un modèle s'ouvrira, pour le Lab : ce qu'ils en tenaient aux dernières ouvertures, et
//! ce qu'ils en tiennent quand la page demande une prévision (`axolithe_engines::llama::bureau`). Rien de ce qu'Axolithe y tient lui-même n'est
//! compté : il le rend. La version que la page commence ensuite reprend la même lecture, et la garde avec elle (`origine::Marque::autres`).

use std::sync::PoisonError;

use axolithe_engines::etat::EtatModele;
use axolithe_models::placement::{MIO, Memoire, marge_de_carte};
use axolithe_models::profils::AUTRES;
use futures_util::future::join_all;

use super::a_cote::tenu;
use super::{Affectation, voix_sur};
use crate::etat::Etat;

/// La part de sa marge au-dessous de laquelle un écart ne se voit pas : deux lectures voisines donnent la même version.
const GRAIN: f64 = 0.25;

/// Ce que ces programmes tiennent d'une carte de cette taille, compté au grain au-dessus.
fn au_grain(autres: f64, totale: f64) -> f64 {
    let grain = marge_de_carte(totale) * GRAIN;
    ((autres.max(0.0) / grain).ceil() * grain / MIO).ceil() * MIO
}

impl Affectation {
    /// Ses cartes sans rien d'Axolithe, la première d'abord. `relire` : maintenant ; sinon telles que la dernière prévision les a vues.
    pub async fn sans_axolithe(&self, relire: bool) -> Vec<Memoire> {
        let Some(etat) = self.etat() else { return Vec::new() };
        let planificateur = self.planificateur(&etat).await;
        let cartes = planificateur.cartes();
        let connus = || self.autres.write().unwrap_or_else(PoisonError::into_inner);
        if relire || connus().is_empty() {
            let lues = join_all(cartes.iter().map(|carte| self.tenu_par_d_autres(&etat, &carte.id))).await;
            let attendus = cartes.iter().zip(lues).filter_map(|(carte, maintenant)| {
                let bureau = etat.moteurs.chat.bureau(&carte.id);
                Some((carte.id.clone(), bureau.attendu(carte.memory, maintenant)?))
            });
            connus().extend(attendus);
        }
        let connus = connus().clone();
        let libres = cartes.iter().map(|carte| {
            let autres = connus.get(&carte.id).copied().unwrap_or(AUTRES);
            Memoire {
                totale: carte.memory,
                libre: (carte.memory - au_grain(autres, carte.memory)).max(0.0),
            }
        });
        libres.collect()
    }

    /// Ce que les autres programmes tiennent de cette carte ; rien : elle ne se lit pas, ou ce qu'Axolithe y tient ne se sait pas (une
    /// création y travaille, un modèle ouvert sans qu'on l'ait vu).
    async fn tenu_par_d_autres(&self, etat: &Etat, carte: &str) -> Option<f64> {
        if self.creation_sur(etat, Some(carte)) {
            return None;
        }
        let lue = self.memoire_de(carte).await?;
        let chat = &etat.moteurs.chat;
        let ouvert = matches!(chat.etat_seul(), EtatModele::Loading | EtatModele::Ready);
        let du_chat = match chat.pose().filter(|_| ouvert) {
            Some(pose) => tenu(&pose, carte, self.libre_a_l_ouverture(carte), lue.libre)?,
            None => 0.0,
        };
        // De la dictée et de la voix, leurs fichiers seulement : ce qui n'est pas sûr reste compté aux autres.
        let des_voix: f64 = voix_sur(etat, Some(carte)).map(|pose| pose.fichiers as f64).sum();
        Some(lue.totale - lue.libre - du_chat - des_voix)
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn deux_lectures_voisines_donnent_la_meme_place() {
        let mio = |autres: f64, totale: f64| au_grain(autres * MIO, totale * MIO) / MIO;
        assert_eq!([mio(0.0, 24_576.0), mio(-50.0, 24_576.0)], [0.0, 0.0]);
        assert_eq!([mio(630.0, 24_576.0), mio(910.0, 24_576.0)], [922.0, 922.0]);
        // Jamais moins que ce qui est tenu, ni un grain de plus.
        for totale in [6144.0, 12_282.0, 24_576.0, 49_140.0] {
            for autres in (0..40).map(|n| f64::from(n) * 77.0) {
                let de_plus = mio(autres, totale) - autres;
                let grain = marge_de_carte(totale * MIO) / MIO * GRAIN;
                assert!(
                    (0.0..=grain + 1.0).contains(&de_plus),
                    "{autres} sur {totale} : {de_plus}"
                );
            }
        }
    }
}
