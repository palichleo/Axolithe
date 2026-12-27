//! « curve perso(p), p = 1.5..2.5 » : un résultat de la feuille quand une de ses données varie. Il n'y a rien à réécrire : ses
//! formules se déplient jusqu'à cette donnée. Ce qui passe par un tableau ou une fonction ne se déplie pas, et se dit : la courbe
//! resterait plate sans prévenir.

use std::collections::BTreeSet;

use super::Sens;
use crate::fautes::{Cle, Raison};
use crate::formule::Expr;
use crate::ligne::{Contenu, Ligne};

/// Les noms qu'une courbe dépliée peut ouvrir, au plus.
const OUVERTURES_MAX: usize = 400;

/// `perso(p)`, quand `perso` est un résultat et non une fonction : `perso`.
pub fn resultats_cites(lignes: &mut [Ligne]) {
    let resultats: BTreeSet<Cle> = lignes
        .iter()
        .filter(|ligne| matches!(ligne.contenu, Contenu::Etape { .. }))
        .map(|ligne| ligne.cle.clone())
        .collect();
    for ligne in lignes {
        if let Contenu::Courbe {
            corps,
            plage: Some(plage),
        } = &mut ligne.contenu
            && let Expr::Appel(nom, dite) = &*corps
            && matches!(&**dite, Expr::Nom(variable) if *variable == plage.variable)
            && resultats.contains(&Cle::Nom(nom.clone()))
        {
            *corps = Expr::Nom(nom.clone());
        }
    }
}

/// La formule du résultat `nom`, où il ne reste que `variable` et ce qui n'en dépend pas.
pub fn depliee(sens: &Sens, nom: &str, variable: &str) -> Result<Expr, Raison> {
    let donnee = Cle::Nom(variable.to_owned());
    let suivies: BTreeSet<Cle> = sens
        .lignes()
        .iter()
        .filter(|ligne| sens.dependances(ligne).contains(&donnee))
        .map(|ligne| ligne.cle.clone())
        .collect();
    if !suivies.contains(&Cle::Nom(nom.to_owned())) || !est_une_donnee(sens, &donnee) {
        let dont = sens.nom(nom).map(|ligne| sens.dependances(ligne)).unwrap_or_default();
        let siennes = dont.iter().filter(|cle| est_une_donnee(sens, cle));
        return Err(Raison::NeVariePas {
            nom: nom.to_owned(),
            variable: variable.to_owned(),
            siennes: siennes.map(Cle::to_string).collect(),
        });
    }
    let mut depliage = Depliage {
        sens,
        suivies,
        liees: Vec::new(),
        ouvertes: 0,
    };
    let mut formule = Expr::Nom(nom.to_owned());
    depliage.ouvrir(&mut formule)?;
    Ok(formule)
}

fn est_une_donnee(sens: &Sens, cle: &Cle) -> bool {
    sens.ligne(cle)
        .is_some_and(|ligne| matches!(ligne.contenu, Contenu::Donnee { .. }))
}

struct Depliage<'a> {
    sens: &'a Sens,
    /// Les lignes qui changent avec la donnée.
    suivies: BTreeSet<Cle>,
    /// Ce qui varie déjà autour d'ici : `k`, dans une somme.
    liees: Vec<String>,
    ouvertes: usize,
}

impl Depliage<'_> {
    fn ouvrir(&mut self, expr: &mut Expr) -> Result<(), Raison> {
        if let Expr::Nom(nom) = &*expr {
            let cle = Cle::Nom(nom.clone());
            if self.liees.contains(nom) || !self.suivies.contains(&cle) {
                return Ok(());
            }
            let Some(Contenu::Etape { formule, .. }) = self.sens.ligne(&cle).map(|ligne| &ligne.contenu) else {
                return Err(Raison::VariationCoupee(cle.to_string()));
            };
            self.ouvertes += 1;
            // (Une somme sur k ne peut pas accueillir une formule qui parle d'un autre k.)
            let prise = formule.contient(|une| matches!(une, Expr::Nom(sien) if self.liees.contains(sien)));
            if prise || self.ouvertes > OUVERTURES_MAX {
                return Err(Raison::VariationCoupee(cle.to_string()));
            }
            *expr = formule.clone();
            return self.ouvrir(expr);
        }
        let par = if let Expr::Appel(nom, _) = &*expr {
            Some(Cle::Nom(nom.clone()))
        } else if let Expr::Cellule(table, colonne) | Expr::Avant { table, colonne, .. } = &*expr {
            Some(Cle::Colonne(table.clone(), colonne.clone()))
        } else {
            None
        };
        if let Some(cle) = par.filter(|cle| self.suivies.contains(cle)) {
            return Err(Raison::VariationCoupee(cle.to_string()));
        }
        let liee = if let Expr::Parcours(parcours) = &*expr {
            Some(parcours.plage.variable.clone())
        } else if let Expr::Pente { variable, .. } = &*expr {
            Some(variable.clone())
        } else {
            None
        };
        let combien = self.liees.len();
        self.liees.extend(liee);
        let mut dit = Ok(());
        expr.enfants_mut(&mut |enfant| {
            if dit.is_ok() {
                dit = self.ouvrir(enfant);
            }
        });
        self.liees.truncate(combien);
        dit
    }
}
