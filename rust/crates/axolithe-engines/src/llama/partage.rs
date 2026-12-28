//! Comment la mémoire se partage entre les conversations : les places sur les cartes et la réserve qu'elles se partagent ; à une
//! seule, ce que la mémoire vive en garde.

use axolithe_models::placement::{Memoire, Placement};

use super::environnement::{self, Variables};
use super::reserve::Vive;
use super::{Moteur, lire_variable, places};

impl Moteur {
    /// Ce qui reste sur ses cartes devient des places : leur nombre, leur réserve et le placement qui va avec. `une` : le modèle à
    /// une place ; `placer` : le même à tant de places, avec leur réserve ou celle qui est dite.
    pub(super) async fn partager(
        &self,
        contexte: u32,
        une: Placement,
        cartes: Vec<(Option<String>, Memoire)>,
        placer: impl Fn(u16, Option<u32>) -> Placement,
    ) -> (u16, u32, Placement) {
        let logis = self.logis(cartes).await;
        let (places, choisi) = places::choisir(une.clone(), &logis, |places| placer(places, None));
        let avec = |reserve| placer(places, Some(reserve));
        let (reserve, choisi) = places::elargir(contexte, places, &une, choisi, &logis, avec);
        (places, reserve, choisi)
    }
}

/// À une seule place, les conversations mises de côté ne prennent que la mémoire vive qui reste, pas 8 Gio d'office. Dit par sa
/// variable, qu'un ancien llama.cpp ignore ; celle de l'utilisateur reste.
pub(super) fn limiter_les_conversations(variables: &mut Variables, ram: Memoire, fichiers: f64, sur_cartes: f64) {
    if let Some(mio) = Vive::a_une_place(ram, fichiers, sur_cartes) {
        environnement::par_defaut(variables, "LLAMA_ARG_CACHE_RAM", &mio.to_string(), &lire_variable);
    }
}
