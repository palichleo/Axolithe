//! Une courbe : ses points, chacun avec ce qu'il vaut écrit d'avance.

use super::Atelier;
use crate::bornes::POINTS_MAX;
use crate::ecrire::{self, avec_unite};
use crate::fautes::{Cle, Raison};
use crate::formule::{Expr, Plage};
use crate::fraction::Fraction;
use crate::nombre::Nombre;
use crate::premier::vers;
use crate::unites::Unite;

#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    /// Sa place, de 0 (à gauche) à 1.
    pub x: f64,
    /// Sa hauteur, dans l'unité de la courbe.
    pub y: f64,
    pub dit_x: String,
    pub dit_y: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Courbe {
    /// Rien : la courbe n'existe pas là (1/x en zéro), elle s'interrompt.
    pub points: Vec<Option<Point>>,
    pub bas: f64,
    pub haut: f64,
    /// Le point que l'on montre au repos : le plus loin de zéro.
    pub repere: usize,
}

impl Atelier<'_> {
    pub(super) fn une_courbe(&self, cle: &Cle, corps: &Expr, plage: Option<&Plage>) -> Result<Courbe, Raison> {
        let (unite, axe) = (self.sens.unite(cle), self.sens.axe(cle));
        let bruts: Vec<(Nombre, Option<Nombre>)> = match (plage, corps) {
            (Some(Plage { variable, de, a }), _) => {
                let (de, a) = (self.premier.formule(de)?, self.premier.formule(a)?);
                if de.valeur() >= a.valeur() {
                    return Err(Raison::EtendueVide);
                }
                let mut bruts = Vec::new();
                for rang in 0..POINTS_MAX {
                    let part = Fraction::new(rang as i128, POINTS_MAX as i128 - 1).unwrap_or(Fraction::ZERO);
                    let x = de.plus(a.moins(de)?.fois(part.into())?)?;
                    let y = match self.premier.en(corps, variable, x) {
                        Ok(y) => Some(y),
                        Err(raison @ (Raison::Attend(_) | Raison::TropDeCalculs)) => return Err(raison),
                        Err(_) => None,
                    };
                    bruts.push((x, y));
                }
                bruts
            }
            (None, Expr::Cellule(table, colonne)) => {
                let etendue = self.premier.etendue(table)?;
                // Un long tableau : une ligne sur tant, et toujours la dernière.
                let saut = etendue.lignes.div_ceil(POINTS_MAX).max(1);
                let mut rangs: Vec<usize> = (0..etendue.lignes).step_by(saut).collect();
                if rangs.last() != Some(&(etendue.lignes - 1)) {
                    rangs.push(etendue.lignes - 1);
                }
                let compteur = |rang: usize| Nombre::entier(etendue.de + i64::try_from(rang).unwrap_or(0));
                let abscisse = self.sens.abscisse(table).filter(|axe| axe != colonne);
                let une = |rang: usize| {
                    let x = match abscisse {
                        Some(axe) => self.premier.case(table, axe, rang)?,
                        None => compteur(rang),
                    };
                    Ok((x, Some(self.premier.case(table, colonne, rang)?)))
                };
                rangs.into_iter().map(une).collect::<Result<_, Raison>>()?
            }
            (None, _) => return Err(Raison::EtendueVide),
        };
        self.poser(&bruts, &unite, &axe)
    }

    fn poser(&self, bruts: &[(Nombre, Option<Nombre>)], unite: &Unite, axe: &Unite) -> Result<Courbe, Raison> {
        let (Some((debut, _)), Some((fin, _))) = (bruts.first(), bruts.last()) else {
            return Err(Raison::EtendueVide);
        };
        let large = fin.valeur() - debut.valeur();
        let vus: Vec<Option<Nombre>> = bruts
            .iter()
            .map(|(_, y)| y.map(|y| vers(y, unite)).transpose())
            .collect::<Result<_, _>>()?;
        let plus_loin = vus.iter().flatten().copied().reduce(|a, b| {
            if b.absolu().valeur() > a.absolu().valeur() {
                b
            } else {
                a
            }
        });
        // Les mêmes chiffres le long de la courbe : ceux de son point le plus haut.
        let decimales = ecrire::decimales(plus_loin.ok_or(Raison::EtendueVide)?, unite);
        let mut courbe = Courbe {
            points: Vec::new(),
            bas: 0.0,
            haut: 0.0,
            repere: 0,
        };
        let mut record = -1.0;
        for ((x, _), y) in bruts.iter().zip(vus) {
            let place = if large > 0.0 {
                (x.valeur() - debut.valeur()) / large
            } else {
                0.5
            };
            let Some(y) = y else {
                courbe.points.push(None);
                continue;
            };
            let v = y.valeur();
            (courbe.bas, courbe.haut) = (courbe.bas.min(v), courbe.haut.max(v));
            if v.abs() > record {
                (record, courbe.repere) = (v.abs(), courbe.points.len());
            }
            courbe.points.push(Some(Point {
                x: place,
                y: v,
                dit_x: avec_unite(&ecrire::resultat(vers(*x, axe)?, axe).texte, &axe.texte),
                dit_y: avec_unite(&ecrire::a_decimales(y, decimales, false).texte, &unite.texte),
            }));
        }
        Ok(courbe)
    }
}
