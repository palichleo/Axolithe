//! Le tableau des parties d'un modèle, couche par couche : ce que la page dessine.

use std::collections::HashMap;

use super::{Dessin, Partie, Reste, Sert};
use crate::lab::chat::notes::familles::servent;
use crate::lab::chat::notes::recette::recette;
use crate::lab::chat::notes::{Notes, change};
use crate::lab::chat::original::Tenseur;
use crate::lab::chat::partage::{Partage, Plan};
use crate::lab::chat::types::Type;

/// Le tableau des parties, couche par couche : `lire` dit ce que vaut chacune.
pub(super) struct Tableau<'a> {
    partage: &'a Partage,
    nombre: usize,
    parties: Vec<String>,
    /// La case de chaque tenseur : sa couche, et sa partie parmi celles qui s'arrondissent.
    cases: Vec<Option<(usize, Option<usize>)>>,
}

impl<'a> Tableau<'a> {
    pub(super) fn new(partage: &'a Partage) -> Self {
        let couches = partage.original().couches();
        let rangs: HashMap<&str, usize> = couches
            .parties
            .iter()
            .enumerate()
            .map(|(rang, nom)| (nom.as_str(), rang))
            .collect();
        let cases = partage.original().tenseurs.iter().map(|un| {
            let (couche, partie) = couches.place(&un.nom)?;
            Some((couche, rangs.get(partie).copied()))
        });
        let cases = cases.collect();
        Tableau {
            partage,
            nombre: couches.nombre,
            parties: couches.parties,
            cases,
        }
    }

    pub(super) fn remplir<T: Clone + Default>(&self, valeur: impl Fn(usize) -> T) -> Vec<Vec<T>> {
        let mut tableau = vec![vec![T::default(); self.parties.len()]; self.nombre];
        for (rang, case) in self.cases.iter().enumerate() {
            if let Some((couche, Some(partie))) = case {
                tableau[*couche][*partie] = valeur(rang);
            }
        }
        tableau
    }

    /// Le type de chaque case, couche par couche.
    pub(super) fn genres(&self, plan: &Plan) -> Vec<Option<&'static Type>> {
        let mut cases = vec![None; self.nombre * self.parties.len()];
        for (case, genre) in self.cases.iter().zip(&plan.types) {
            if let Some((couche, Some(partie))) = case {
                cases[couche * self.parties.len() + partie] = Some(*genre);
            }
        }
        cases
    }

    /// Les bits de chaque couche : ceux de ses parties qui s'arrondissent, chacune comptée pour ses poids.
    pub(super) fn bits(&self, plan: &Plan) -> Vec<f64> {
        let mut couches = vec![(0u64, 0u64); self.nombre];
        let tenseurs = &self.partage.original().tenseurs;
        for ((un, genre), case) in tenseurs.iter().zip(&plan.types).zip(&self.cases) {
            if let Some((couche, Some(_))) = case {
                couches[*couche].0 += un.a(genre) * 8;
                couches[*couche].1 += un.valeurs;
            }
        }
        let moyenne = |(bits, valeurs): (u64, u64)| (bits as f64 / valeurs.max(1) as f64 * 10.0).round() / 10.0;
        couches.into_iter().map(moyenne).collect()
    }

    /// Combien il a de couches.
    pub(super) fn nombre(&self) -> usize {
        self.nombre
    }

    /// Ce que la carte porte de chaque couche, puis de ce qui n'est dans aucune.
    pub(super) fn portes(&self, plan: &Plan) -> (Vec<u64>, u64) {
        let (mut couches, mut reste) = (vec![0u64; self.nombre], 0);
        let tenseurs = self.partage.original().tenseurs.iter();
        for ((un, genre), case) in tenseurs.zip(&plan.types).zip(&self.cases) {
            if un.sur_la_carte() {
                let siens = Tenseur::sur_le_disque(un.a(genre));
                *case.map_or(&mut reste, |(couche, _)| &mut couches[couche]) += siens;
            }
        }
        (couches, reste)
    }

    /// Où finit chaque couche dans le fichier écrit : le moteur (`llama-quantize`) y met d'abord ce qui n'est dans aucune, puis
    /// les couches dans leur ordre.
    pub(super) fn ecrits(&self, plan: &Plan) -> Vec<u64> {
        let mut couches = vec![0u64; self.nombre];
        let mut fin = 0;
        let tenseurs = &self.partage.original().tenseurs;
        for ((un, genre), case) in tenseurs.iter().zip(&plan.types).zip(&self.cases) {
            match case {
                Some((couche, _)) => couches[*couche] += un.a(genre),
                None => fin += un.a(genre),
            }
        }
        for couche in &mut couches {
            fin += *couche;
            *couche = fin;
        }
        couches
    }

    pub(super) fn dessin(&self, notes: Option<&Notes>) -> Option<Dessin> {
        let tenseurs = &self.partage.original().tenseurs;
        // Ce qui change quand elle seule passe au type le plus léger ; `fois` : à une sorte de texte plutôt qu'en moyenne.
        let changes = |notes: &Notes, un: &Tenseur, fois: f64| {
            let siens = notes.mesures.get(&un.nom)?.iter();
            let perd = siens.map(|(_, perd)| *perd).max_by(f64::total_cmp)?;
            Some((change(perd * fois) * 10.0).round() / 10.0)
        };
        let mesuree = notes.filter(|notes| notes.mesuree);
        let serves = mesuree.filter(|notes| !notes.sortes.is_empty()).map(|notes| {
            let familles = &recette().familles;
            let servent = servent(notes, familles, &self.partage.original().couches());
            let sert = |un: &Tenseur| {
                let famille = servent.get(&un.nom).copied();
                let siennes = famille
                    .and_then(|famille| familles.get(famille))
                    .map(|famille| &famille.sortes);
                let fois = |sorte: &String| notes.sortes.get(sorte)?.tenseurs.get(&un.nom).copied();
                let fois: Vec<f64> = siennes.into_iter().flatten().filter_map(fois).collect();
                let fois = match fois.len() {
                    0 => 1.0,
                    nombre => fois.iter().sum::<f64>() / nombre as f64,
                };
                Some(Sert {
                    kind: famille.map(str::to_string),
                    changed: changes(notes, un, fois)?,
                })
            };
            self.remplir(|rang| sert(&tenseurs[rang]))
        });
        let reste = tenseurs.iter().zip(&self.cases).filter(|(_, case)| case.is_none());
        (self.nombre > 0 && !self.parties.is_empty()).then(|| Dessin {
            count: self.nombre,
            parts: self.parties.iter().cloned().map(|name| Partie { name }).collect(),
            cells: self.remplir(|rang| tenseurs[rang].octets),
            weights: self.remplir(|rang| tenseurs[rang].valeurs),
            changed: mesuree.map(|notes| self.remplir(|rang| changes(notes, &tenseurs[rang], 1.0))),
            serves,
            rest: Reste {
                bytes: reste.map(|(un, _)| un.octets).sum(),
            },
        })
    }
}
