//! `CUDA_VISIBLE_DEVICES` mis par l'utilisateur : son choix reste, aucun moteur ne reçoit rien, mais le modèle se compte sur
//! ce qu'il montre, et non sur la plus grande carte.

use super::{Peripheriques, Planificateur, uuid};
use crate::cartes::Carte;

/// La carte d'un moteur dont on ne sait pas laquelle il voit : sa mémoire ne se lit pas, llama.cpp place le modèle lui-même.
pub const CARTE_INCONNUE: &str = "inconnue";

impl Planificateur {
    /// La valeur donnée à `CUDA_VISIBLE_DEVICES` ; `par_le_bus` : `CUDA_DEVICE_ORDER=PCI_BUS_ID`, l'ordre de nvidia-smi.
    #[must_use]
    pub fn voyant(mut self, valeur: &str, par_le_bus: bool) -> Self {
        self.vues = Some(que_voit_cuda(valeur, &self.cartes, par_le_bus));
        self
    }

    /// Les cartes que verra un programme lancé ici : toutes, ou celles que la valeur montre quand on peut le dire.
    pub fn visibles(&self) -> impl Iterator<Item = &Carte> {
        let vues = self.vues.as_ref().filter(|vues| !vues.is_empty());
        let montree = move |carte: &&Carte| vues.is_none_or(|vues| vues.contains(&carte.id));
        self.cartes.iter().filter(montree)
    }

    /// Les cartes d'un moteur qui ne tourne pas au processeur, ramenées à ce que la valeur montre.
    pub(super) fn ramener_aux_vues(&self, moteur: &mut Peripheriques) {
        let Some(vues) = self.vues.as_ref().filter(|_| !moteur.cpu && self.cartes.len() > 1) else {
            return;
        };
        moteur.several = vues.len() > 1;
        moteur.card = match vues.as_slice() {
            [] => Some(CARTE_INCONNUE.to_string()),
            [seule] => Some(seule.clone()),
            _ => None,
        };
        if !vues.is_empty() {
            moteur.cards.clone_from(vues);
        }
    }
}

/// Les cartes que cette valeur laisse voir, dans son ordre ; vide quand on ne peut pas le dire. Un rang ne désigne la même carte
/// que pour nvidia-smi quand elles sont rangées par le bus, ou ont toutes la même mémoire. Comme CUDA, la liste s'arrête au
/// premier rang qui n'existe pas.
fn que_voit_cuda(valeur: &str, cartes: &[Carte], par_le_bus: bool) -> Vec<String> {
    let rangs_surs = par_le_bus || cartes.windows(2).all(|deux| deux[0].memory == deux[1].memory);
    let mut vues: Vec<String> = Vec::new();
    for mot in valeur.split(',').map(str::trim) {
        let carte = if let Ok(rang) = mot.parse::<i64>() {
            let Some(carte) = usize::try_from(rang).ok().and_then(|rang| cartes.get(rang)) else {
                break;
            };
            rangs_surs.then_some(carte)
        } else {
            // Son UUID, entier ou son début seulement.
            let debut = mot.to_ascii_lowercase();
            let mut pareilles = cartes
                .iter()
                .filter(|carte| uuid(&carte.id) && carte.id.to_ascii_lowercase().starts_with(&debut));
            pareilles.next().filter(|_| uuid(mot) && pareilles.next().is_none())
        };
        let Some(carte) = carte else { return Vec::new() };
        if !vues.contains(&carte.id) {
            vues.push(carte.id.clone());
        }
    }
    vues
}
