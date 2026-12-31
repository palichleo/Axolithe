//! Une formule écrite comme dans un tableur : `h/100` à côté d'un pourcentage, `Q/3600` pour des kWh. Les unités se convertissent
//! seules : ces nombres-là compteraient deux fois. Retirés, ils laissent la même formule si les deux façons de compter donnent
//! toujours la même chose, la formule telle quelle avec les nombres que l'on voit, et la formule sans eux avec leurs unités. C'est
//! essayé sur des nombres pris au hasard : sinon, le modèle doit dire ce qu'il a voulu.

use std::collections::BTreeSet;

use super::{Sens, constante};
use crate::conversions;
use crate::fautes::Cle;
use crate::formule::{Bilan, Expr, Operation};
use crate::fraction::Fraction;
use crate::nombre::Nombre;
use crate::premier::{Premier, vers};
use crate::unites::Unite;

type Unites<'a> = &'a dyn Fn(&Cle) -> Option<Unite>;

/// Les nombres d'une formule que l'on essaie de retirer, au plus.
const NOMBRES_MAX: usize = 8;
const ESSAIS: u64 = 3;

/// `formule` sans ses conversions faites à la main ; rien si les retirer changeait ce qu'elle veut dire.
pub fn sans_conversions(formule: &Expr, sortie: Option<&Unite>, unites: Unites) -> Option<Expr> {
    let mut nombres = 0;
    retirer(&mut formule.clone(), &mut nombres, 0);
    let nombres = nombres.min(NOMBRES_MAX);
    // Le moins possible d'abord.
    let mut essais: Vec<u32> = (1..1u32 << nombres).collect();
    essais.sort_by_key(|essai| (essai.count_ones(), *essai));
    essais.into_iter().find_map(|essai| {
        let mut refaite = formule.clone();
        retirer(&mut refaite, &mut 0, essai);
        let juste = conversions::en_trop(&refaite, sortie, unites).is_none()
            && disent_pareil(formule, &refaite, sortie, unites);
        juste.then_some(refaite)
    })
}

/// Retire d'un produit les nombres écrits que `lesquels` désigne, comptés dans l'ordre où ils viennent.
fn retirer(expr: &mut Expr, rang: &mut usize, lesquels: u32) {
    let Expr::Deux(operation @ (Operation::Fois | Operation::Sur), a, b) = expr else {
        return expr.enfants_mut(&mut |enfant| retirer(enfant, rang, lesquels));
    };
    let mut part = |facteur: &mut Expr| {
        // (π compris : « angle*pi/180 ».)
        if constante(facteur).is_none() && !matches!(facteur, Expr::Pi) {
            retirer(facteur, rang, lesquels);
            return false;
        }
        *rang += 1;
        *rang <= NOMBRES_MAX && lesquels >> (*rang - 1) & 1 == 1
    };
    let (sans_a, sans_b) = (part(a), part(b));
    let prendre = |facteur: &mut Expr| std::mem::replace(facteur, Expr::Pi);
    if sans_b {
        *expr = if sans_a { Expr::entier(1) } else { prendre(a) };
    } else if sans_a {
        *expr = if *operation == Operation::Fois {
            prendre(b)
        } else {
            Expr::Deux(Operation::Sur, Box::new(Expr::entier(1)), Box::new(prendre(b)))
        };
    }
}

fn disent_pareil(ecrite: &Expr, refaite: &Expr, sortie: Option<&Unite>, unites: Unites) -> bool {
    let sans_unite = Unite::aucune();
    let sortie = sortie.unwrap_or(&sans_unite);
    let vide = Sens::vide();
    (0..ESSAIS).all(|essai| {
        let compter = Premier::calculer(&vide);
        let (vue, mesuree) = (tiree(ecrite, essai, unites, false), tiree(refaite, essai, unites, true));
        let (Ok(vue), Ok(mesuree)) = (compter.formule(&vue), compter.formule(&mesuree)) else {
            return false;
        };
        let Ok(mesuree) = vers(mesuree, sortie) else {
            return false;
        };
        let (a, b) = (vue.valeur(), mesuree.valeur());
        (a - b).abs() <= 1e-9 * a.abs().max(b.abs())
    })
}

/// `formule` avec un nombre à la place de chaque nom, le même à chaque fois qu'il y revient. `mesuree` : avec son unité, sinon tel
/// qu'on le lit.
fn tiree(formule: &Expr, essai: u64, unites: Unites, mesuree: bool) -> Expr {
    let mut lies = BTreeSet::new();
    formule.visiter(&mut |une| {
        if let Expr::Parcours(parcours) = une {
            lies.insert(parcours.plage.variable.clone());
        } else if let Expr::Pente { variable, .. } = une {
            lies.insert(variable.clone());
        }
    });
    let mut tiree = formule.clone();
    remplacer(&mut tiree, &mut |une| {
        let colonne = |de: &Expr| {
            if let Expr::Cellule(table, colonne) | Expr::Avant { table, colonne, .. } = de {
                Some(Cle::Colonne(table.clone(), colonne.clone()))
            } else {
                None
            }
        };
        // Tel qu'on le lit, « 5 [%] » est un 5.
        if let Expr::Nombre {
            valeur, unite: Some(_), ..
        } = une
            && !mesuree
        {
            return Some(Expr::Nombre {
                valeur: *valeur,
                unite: None,
            });
        }
        let cle = if let Expr::Nom(nom) | Expr::Appel(nom, _) = une {
            // (Ce que rend une fonction : une grandeur comme une autre.)
            (!lies.contains(nom)).then(|| Cle::Nom(nom.clone()))
        } else if let Expr::Colonne { corps, bilan, .. } = une {
            colonne(corps).filter(|_| *bilan != Bilan::Compte)
        } else if let Expr::Ligne { corps, .. } = une {
            colonne(corps)
        } else {
            colonne(une)
        }?;
        let unite = unites(&cle).filter(|unite| !unite.texte.is_empty());
        let hasard = hasard(&cle.to_string(), essai);
        // Un nombre sans unité compte souvent quelque chose : un entier.
        let valeur = if unite.is_some() {
            Fraction::new(hasard, 1000)
        } else {
            Some(Fraction::entier(2 + hasard % 7))
        };
        Some(Expr::Nombre {
            valeur: Nombre::from(valeur.unwrap_or(Fraction::UN)),
            unite: unite.filter(|_| mesuree).map(Box::new),
        })
    });
    if !mesuree {
        sans_unites_d_arrondi(&mut tiree);
    }
    tiree
}

/// Un nombre lu tel quel s'arrondit tel quel.
fn sans_unites_d_arrondi(expr: &mut Expr) {
    if let Expr::Arrondi { unite, .. } = expr {
        *unite = None;
    }
    expr.enfants_mut(&mut sans_unites_d_arrondi);
}

fn remplacer(expr: &mut Expr, par: &mut dyn FnMut(&Expr) -> Option<Expr>) {
    match par(expr) {
        Some(autre) => *expr = autre,
        None => expr.enfants_mut(&mut |enfant| remplacer(enfant, par)),
    }
}

/// De 1000 à 9999, toujours le même pour ce nom et cet essai.
fn hasard(nom: &str, essai: u64) -> i128 {
    let melange = nom.bytes().fold(0xcbf2_9ce4_8422_2325 ^ essai, |garde, octet| {
        (garde ^ u64::from(octet)).wrapping_mul(0x0100_0000_01b3)
    });
    i128::from(1000 + (melange >> 7) % 9000)
}
