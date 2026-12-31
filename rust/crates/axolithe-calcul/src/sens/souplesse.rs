//! Ce qu'une feuille veut dire sans l'écrire tout à fait. Un nombre nu à côté d'une grandeur (« limit V >= 1300 », `loyer + 50`) a
//! l'unité de cette grandeur ; un calcul fait de nombres nus (`mo [€] = 12*48`) a celle de sa ligne, mais personne ne l'a contrôlée.

use std::collections::{BTreeMap, BTreeSet};

use super::constante;
use crate::calendrier::Etiquette;
use crate::dimension::Dimension;
use crate::fautes::Cle;
use crate::formule::{Condition, Expr, Fonction, Operation, Plage};
use crate::fraction::Fraction;
use crate::ligne::{Cellules, Contenu, Ligne, Lignes, Quand};
use crate::nombre::Nombre;
use crate::unites::{self, Lecture, Unite};

type Ecrites = BTreeMap<String, Unite>;

fn un(unite: Unite) -> Expr {
    Expr::Nombre {
        valeur: Nombre::from(Fraction::UN),
        unite: Some(Box::new(unite)),
    }
}

fn fois(a: Expr, b: Expr) -> Expr {
    Expr::Deux(Operation::Fois, Box::new(a), Box::new(b))
}

fn mesure(unite: &Unite) -> bool {
    !unite.dimension.est_aucune()
}

/// Donne aux nombres nus l'unité de ce à quoi ils s'ajoutent ou se comparent.
pub fn nombres_voisins(lignes: &mut [Ligne]) {
    let ecrites: Ecrites = lignes
        .iter()
        .filter_map(|ligne| Some((ligne.cle.to_string(), ligne.contenu.unite_ecrite()?.clone())))
        .collect();
    for ligne in lignes {
        match &mut ligne.contenu {
            Contenu::Etape { formule, .. }
            | Contenu::Fonction { formule, .. }
            | Contenu::Colonne {
                cellules: Cellules::Formule(formule),
                ..
            } => voisins(formule, &ecrites),
            Contenu::Courbe { corps, plage } => {
                voisins(corps, &ecrites);
                plage.iter_mut().for_each(|plage| bouts(plage, &ecrites));
            }
            Contenu::Controle { gauche, droite } | Contenu::Limite { gauche, droite, .. } => {
                voisins(gauche, &ecrites);
                voisins(droite, &ecrites);
                l_un_l_autre(gauche, droite, &ecrites);
            }
            Contenu::MotsSi {
                quand: Quand::Vrai(si), ..
            } => voisins(si, &ecrites),
            Contenu::Colonne { .. }
            | Contenu::Mots(_)
            | Contenu::MotsSi {
                quand: Quand::Tenue, ..
            }
            | Contenu::Donnee { .. }
            | Contenu::Table(_)
            | Contenu::Groupe { .. } => {}
        }
    }
}

fn voisins(expr: &mut Expr, ecrites: &Ecrites) {
    expr.enfants_mut(&mut |enfant| voisins(enfant, ecrites));
    if let Expr::Deux(Operation::Plus | Operation::Moins, a, b) = expr {
        l_un_l_autre(a, b, ecrites);
    } else if let Expr::Liste(_, tous) = expr {
        if let Some(unite) = tous.iter().find_map(|un| evidente(un, ecrites)) {
            tous.iter_mut().for_each(|un| donner(un, &unite));
        }
    } else if let Expr::Si(condition, a, b) = expr {
        conditions(condition, ecrites);
        l_un_l_autre(a, b, ecrites);
    } else if let Expr::Arrondi {
        corps, unite: sienne, ..
    } = expr
    {
        // « round(besoin) », en litres, sur une ligne en euros ou sans unité : à l'entier de litres.
        if let Some(unite) = evidente(corps, ecrites)
            && sienne.as_ref().is_none_or(|sienne| sienne.dimension != unite.dimension)
        {
            *sienne = Some(Box::new(unite));
        }
    } else if let Expr::Fonction(Fonction::Plafond | Fonction::Plancher, a) = expr
        && let Some(unite) = evidente(a, ecrites)
    {
        // « ceil(besoin) », en litres : des litres entiers.
        let grandeur = std::mem::replace(&mut **a, Expr::Pi);
        **a = Expr::Deux(Operation::Sur, Box::new(grandeur), Box::new(un(unite.clone())));
        *expr = fois(std::mem::replace(expr, Expr::Pi), un(unite));
    }
}

/// « p = 1.5..2.5 [€/L] » : l'unité vaut pour les deux bouts. Sans aucune, celle de la donnée qui varie.
fn bouts(plage: &mut Plage, ecrites: &Ecrites) {
    let lue = |bout: &Expr| {
        if let Expr::Nombre { unite: Some(unite), .. } = bout {
            // (Un thermomètre aussi : « T = 10..30 [°C] ».)
            Some((**unite).clone())
        } else {
            evidente(bout, ecrites)
        }
    };
    let unite = lue(&plage.a)
        .or_else(|| lue(&plage.de))
        .or_else(|| ecrites.get(&plage.variable).cloned());
    let Some(unite) = unite.filter(mesure) else {
        return;
    };
    for bout in [&mut plage.de, &mut plage.a] {
        if let Some(valeur) = bout.nombre_seul() {
            *bout = Expr::Nombre {
                valeur,
                unite: Some(Box::new(unite.clone())),
            };
        }
    }
}

fn conditions(condition: &mut Condition, ecrites: &Ecrites) {
    match condition {
        Condition::Compare(_, a, b) => l_un_l_autre(a, b, ecrites),
        Condition::Et(a, b) | Condition::Ou(a, b) => {
            conditions(a, ecrites);
            conditions(b, ecrites);
        }
        Condition::Non(a) => conditions(a, ecrites),
    }
}

fn l_un_l_autre(a: &mut Expr, b: &mut Expr, ecrites: &Ecrites) {
    if let Some(unite) = evidente(b, ecrites) {
        donner(a, &unite);
    } else if let Some(unite) = evidente(a, ecrites) {
        donner(b, &unite);
    }
}

/// L'unité qui se lit sur une grandeur, sans rien calculer. Pas celle d'un thermomètre : « T + 273,15 » a sa propre faute.
fn evidente(expr: &Expr, ecrites: &Ecrites) -> Option<Unite> {
    let trouvee = match expr {
        Expr::Nom(nom) => ecrites.get(nom).cloned(),
        Expr::Cellule(table, colonne) => ecrites.get(&format!("{table}.{colonne}")).cloned(),
        Expr::Nombre { unite, .. } => unite.as_deref().cloned(),
        Expr::Deux(Operation::Plus | Operation::Moins, a, b) => evidente(a, ecrites).or_else(|| evidente(b, ecrites)),
        Expr::Oppose(a) | Expr::Arrondi { corps: a, .. } | Expr::Ligne { corps: a, .. } => evidente(a, ecrites),
        // « ceil(x) », tel que `voisins` le refait : des litres entiers.
        Expr::Deux(Operation::Fois, _, b) => {
            if let Expr::Nombre {
                valeur,
                unite: Some(unite),
            } = &**b
                && valeur.valeur() == 1.0
            {
                Some((**unite).clone())
            } else {
                None
            }
        }
        Expr::Pi
        | Expr::Avant { .. }
        | Expr::Appel(..)
        | Expr::Fonction(..)
        | Expr::Paire(..)
        | Expr::Liste(..)
        | Expr::Colonne { .. }
        | Expr::Parcours(_)
        | Expr::Pente { .. }
        | Expr::Si(..)
        | Expr::Deux(..) => None,
    };
    trouvee.filter(|unite| mesure(unite) && !unite.est_un_thermometre())
}

/// Un nombre nu, zéro à part (il va avec tout), reçoit `unite`.
fn donner(expr: &mut Expr, unite: &Unite) {
    if !constante(expr).is_some_and(|valeur| !valeur.est_nulle()) {
        return;
    }
    if let Expr::Nombre {
        unite: sienne @ None, ..
    } = expr
    {
        *sienne = Some(Box::new(unite.clone()));
    } else {
        let nu = std::mem::replace(expr, Expr::Pi);
        *expr = fois(nu, un(unite.clone()));
    }
}

/// Donne l'unité de sa ligne à un calcul fait de nombres nus. Rend les formules telles qu'elles étaient écrites, par ligne : leur
/// unité n'est pas contrôlée, et elles se montrent sans ce qui vient de leur être ajouté.
pub fn unites_posees(lignes: &mut [Ligne]) -> BTreeMap<Cle, Expr> {
    let posees: Vec<usize> = {
        let par_cle: BTreeMap<&Cle, &Ligne> = lignes.iter().map(|ligne| (&ligne.cle, ligne)).collect();
        let nue = |ligne: &Ligne| {
            let formule = formule_de(&ligne.contenu)?;
            let unite = ligne.contenu.unite_ecrite()?;
            // De l'argent n'a rien à convertir. Une grandeur physique, si : « f [mm] = 5*q*L^4/(384*E*I) » sans aucune unité tombe
            // mille fois à côté, et rien ne le dirait. Elle ne passe que faite de nombres écrits : « V [m3] = 4*5*2 ».
            // (« angle [°] = atan(a/b) » : des radians, qui se convertissent.)
            let ecrite = constante(formule).is_some() || !unite.pi && compte_ses_lignes(ligne, formule, &par_cle);
            let voulue = unite.dimension.est_de_l_argent() || ecrite && (mesure(unite) || unite.pi);
            voulue.then(|| est_nue(formule, &par_cle, &mut BTreeSet::new()))
        };
        lignes
            .iter()
            .enumerate()
            .filter(|(_, ligne)| nue(ligne) == Some(true))
            .map(|(rang, _)| rang)
            .collect()
    };
    let mut ecrites = BTreeMap::new();
    for rang in posees {
        let ligne = &mut lignes[rang];
        let cle = ligne.cle.clone();
        let (Contenu::Etape {
            formule,
            unite: Some(unite),
        }
        | Contenu::Colonne {
            cellules: Cellules::Formule(formule),
            unite: Some(unite),
        }) = &mut ligne.contenu
        else {
            continue;
        };
        let ecrite = formule.clone();
        *formule = if unite.est_un_thermometre() {
            let Ok(kelvin) = unites::lue("K", Lecture::Compte) else {
                continue;
            };
            if matches!(formule, Expr::Deux(Operation::Moins, ..)) {
                // « 60 − 15 » : un écart, il se dit en kelvins et se multiplie.
                *unite = kelvin.clone();
                fois(ecrite.clone(), un(kelvin))
            } else {
                let sienne = Expr::Nombre {
                    valeur: Nombre::from(unite.facteur),
                    unite: Some(Box::new(kelvin.clone())),
                };
                let zero = Expr::Nombre {
                    valeur: Nombre::from(unite.decalage),
                    unite: Some(Box::new(kelvin)),
                };
                Expr::Deux(Operation::Plus, Box::new(fois(ecrite.clone(), sienne)), Box::new(zero))
            }
        } else {
            fois(ecrite.clone(), un(unite.clone()))
        };
        ecrites.insert(cle, ecrite);
    }
    ecrites
}

fn formule_de(contenu: &Contenu) -> Option<&Expr> {
    if let Contenu::Etape { formule, .. }
    | Contenu::Colonne {
        cellules: Cellules::Formule(formule),
        ..
    } = contenu
    {
        Some(formule)
    } else {
        None
    }
}

/// « T.x [m] = k/4 » : des nombres écrits et le compteur du tableau, sans aucune grandeur.
fn compte_ses_lignes(ligne: &Ligne, formule: &Expr, lignes: &BTreeMap<&Cle, &Ligne>) -> bool {
    let Cle::Colonne(table, _) = &ligne.cle else {
        return false;
    };
    let compteur = match lignes.get(&Cle::Table(table.clone())).map(|ligne| &ligne.contenu) {
        Some(Contenu::Table(Lignes::Comptees(plage))) => &plage.variable,
        _ => return false,
    };
    !formule.contient(|une| match une {
        Expr::Nom(nom) => nom != compteur,
        Expr::Nombre { .. } | Expr::Pi | Expr::Oppose(_) | Expr::Arrondi { .. } | Expr::Deux(..) => false,
        Expr::Cellule(..)
        | Expr::Avant { .. }
        | Expr::Appel(..)
        | Expr::Fonction(..)
        | Expr::Paire(..)
        | Expr::Liste(..)
        | Expr::Colonne { .. }
        | Expr::Ligne { .. }
        | Expr::Parcours(_)
        | Expr::Pente { .. }
        | Expr::Si(..) => true,
    })
}

/// Rien, dans cette formule ni dans ce dont elle part, n'a d'unité à soi. `vues` : une colonne peut partir de sa ligne d'avant.
fn est_nue(formule: &Expr, lignes: &BTreeMap<&Cle, &Ligne>, vues: &mut BTreeSet<Cle>) -> bool {
    let (mut noms, mut nue) = (Vec::new(), true);
    formule.visiter(&mut |une| match une {
        Expr::Nom(nom) | Expr::Appel(nom, _) => noms.push(Cle::Nom(nom.clone())),
        Expr::Cellule(table, colonne) | Expr::Avant { table, colonne, .. } => {
            noms.push(Cle::Colonne(table.clone(), colonne.clone()));
        }
        Expr::Nombre { unite: Some(unite), .. } => nue &= !mesure(unite),
        Expr::Nombre { unite: None, .. }
        | Expr::Pi
        | Expr::Fonction(..)
        | Expr::Paire(..)
        | Expr::Arrondi { .. }
        | Expr::Liste(..)
        | Expr::Colonne { .. }
        | Expr::Ligne { .. }
        | Expr::Parcours(_)
        | Expr::Pente { .. }
        | Expr::Si(..)
        | Expr::Oppose(_)
        | Expr::Deux(..) => {}
    });
    nue && noms.into_iter().all(|cle| {
        let Some(ligne) = lignes.get(&cle) else { return true };
        if !vues.insert(cle) {
            return true;
        }
        match (ligne.contenu.unite_ecrite(), formule_de(&ligne.contenu)) {
            (Some(unite), _) => unite.dimension == Dimension::AUCUNE && unite.etiquette == Etiquette::default(),
            (None, Some(formule)) => est_nue(formule, lignes, vues),
            (None, None) => {
                if let Contenu::Fonction { formule, .. } = &ligne.contenu {
                    est_nue(formule, lignes, vues)
                } else {
                    true
                }
            }
        }
    })
}
