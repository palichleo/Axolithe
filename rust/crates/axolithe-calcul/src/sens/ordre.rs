//! L'ordre du calcul : chaque ligne après celles dont elle a besoin. Ce qui tourne en rond se dit ici ; lire la ligne d'avant
//! d'un tableau (`prev`) n'en est pas un tour.

use std::collections::BTreeMap;

use super::Sens;
use crate::fautes::{Cle, Faute, Raison};
use crate::formule::Expr;
use crate::ligne::Contenu;

/// Une fonction qui en appelle une autre, qui en appelle une autre… : au plus tant.
const APPELS_MAX: usize = 4;
/// Les colonnes d'un tableau, au plus.
const COLONNES_MAX: usize = 8;

pub(super) fn ordonner(sens: &Sens) -> Result<Vec<Cle>, Vec<Faute>> {
    let mut attendues: BTreeMap<&Cle, Vec<Cle>> = BTreeMap::new();
    for ligne in &sens.lignes {
        let mut siennes = sens.attendues(ligne, false);
        if let Cle::Colonne(table, _) = &ligne.cle {
            siennes.push(Cle::Table(table.clone()));
        }
        siennes.retain(|cle| sens.rangs.contains_key(cle));
        attendues.insert(&ligne.cle, siennes);
    }
    let mut ordre: Vec<Cle> = Vec::new();
    let mut reste: Vec<&Cle> = sens.lignes.iter().map(|ligne| &ligne.cle).collect();
    while !reste.is_empty() {
        let (pretes, autres): (Vec<&Cle>, Vec<&Cle>) = reste
            .into_iter()
            .partition(|cle| attendues[*cle].iter().all(|attendue| ordre.contains(attendue)));
        if pretes.is_empty() {
            return Err(vec![une_boucle(sens, &attendues, &autres)]);
        }
        ordre.extend(pretes.into_iter().cloned());
        reste = autres;
    }
    let fautes = trop_loin(sens, &ordre);
    if fautes.is_empty() { Ok(ordre) } else { Err(fautes) }
}

/// Parmi des lignes qui s'attendent les unes les autres : on en suit une jusqu'à la revoir.
fn une_boucle(sens: &Sens, attendues: &BTreeMap<&Cle, Vec<Cle>>, bloquees: &[&Cle]) -> Faute {
    let mut chemin: Vec<&Cle> = vec![bloquees[0]];
    let tour = loop {
        let derniere = chemin[chemin.len() - 1];
        let suivante = attendues[derniere]
            .iter()
            .find_map(|cle| bloquees.iter().find(|une| **une == cle));
        let Some(suivante) = suivante else { break &chemin[..] };
        if let Some(debut) = chemin.iter().position(|cle| cle == suivante) {
            break &chemin[debut..];
        }
        chemin.push(suivante);
    };
    faute(
        sens,
        tour[0],
        Raison::Boucle(tour.iter().map(|cle| cle.to_string()).collect()),
    )
}

fn faute(sens: &Sens, cle: &Cle, raison: Raison) -> Faute {
    Faute {
        cle: cle.clone(),
        ligne: sens.ligne(cle).map(|ligne| ligne.source.clone()).unwrap_or_default(),
        raison,
    }
}

/// Trop de fonctions les unes dans les autres, ou trop de colonnes : le calcul s'y enfoncerait.
fn trop_loin(sens: &Sens, ordre: &[Cle]) -> Vec<Faute> {
    let mut hauteurs: BTreeMap<String, usize> = BTreeMap::new();
    let mut fautes = Vec::new();
    for ligne in ordre.iter().filter_map(|cle| sens.ligne(cle)) {
        if let Contenu::Fonction { formule, .. } = &ligne.contenu {
            let mut hauteur = 1;
            formule.visiter(&mut |une| {
                if let Expr::Appel(nom, _) = une {
                    hauteur = hauteur.max(1 + hauteurs.get(nom).copied().unwrap_or(0));
                }
            });
            hauteurs.insert(ligne.cle.to_string(), hauteur);
            if hauteur > APPELS_MAX {
                let raison = Raison::TropGrosse {
                    quoi: "functions inside one another",
                    max: APPELS_MAX,
                };
                fautes.push(faute(sens, &ligne.cle, raison));
            }
        }
        if let Cle::Table(table) = &ligne.cle
            && sens.colonnes(table).len() > COLONNES_MAX
        {
            let raison = Raison::TropGrosse {
                quoi: "columns",
                max: COLONNES_MAX,
            };
            fautes.push(faute(sens, &ligne.cle, raison));
        }
    }
    fautes
}
