//! Le premier calcul : celui dont le résultat s'affiche. Chaque nom se calcule une fois, quand on le demande, en unités de base ;
//! exact tant que c'est possible (`nombre`).

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::f64::consts::PI;

use crate::bornes::{LIGNES_DE_TABLE_MAX, OPERATIONS_MAX, TERMES_MAX, place};
use crate::ecrire::au_modele;
use crate::fautes::{Cle, Raison};
use crate::formule::{Bilan, Comparaison, Condition, Expr, Fonction, Operation, Paire, Parcours, Plage, Trajet};
use crate::ligne::{Cellules, Contenu, Lignes};
use crate::nombre::{Nombre, Rendu};
use crate::sens::Sens;
use crate::unites::Unite;

/// Où l'on en est : la variable qui a une valeur ici, celles d'autour, et la ligne du tableau.
#[derive(Clone, Copy, Default)]
struct Portee<'b> {
    variable: Option<(&'b str, Nombre)>,
    table: Option<(&'b str, usize)>,
    autour: Option<&'b Portee<'b>>,
}

impl<'b> Portee<'b> {
    fn avec(&'b self, nom: &'b str, valeur: Nombre) -> Portee<'b> {
        Portee {
            variable: Some((nom, valeur)),
            table: None,
            autour: Some(self),
        }
    }

    fn variable(&self, nom: &str) -> Option<Nombre> {
        match self.variable {
            Some((sien, valeur)) if sien == nom => Some(valeur),
            _ => self.autour.and_then(|autour| autour.variable(nom)),
        }
    }

    fn rang(&self, table: &str) -> Option<usize> {
        match self.table {
            Some((sienne, rang)) if sienne == table => Some(rang),
            _ => self.autour.and_then(|autour| autour.rang(table)),
        }
    }
}

/// Les lignes d'un tableau : le compteur de la première, et combien elles sont.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Etendue {
    pub de: i64,
    pub lignes: usize,
}

type Cases = Vec<Option<Rendu>>;

pub struct Premier<'a> {
    sens: &'a Sens,
    noms: RefCell<BTreeMap<String, Option<Rendu>>>,
    tables: RefCell<BTreeMap<String, Result<Etendue, Raison>>>,
    colonnes: RefCell<BTreeMap<(String, String), Cases>>,
    operations: Cell<u64>,
}

impl<'a> Premier<'a> {
    /// Tout ce que la feuille tient, calculé dans l'ordre.
    pub fn calculer(sens: &'a Sens) -> Premier<'a> {
        let premier = Premier {
            sens,
            noms: RefCell::default(),
            tables: RefCell::default(),
            colonnes: RefCell::default(),
            operations: Cell::new(0),
        };
        for cle in sens.ordre() {
            if let Cle::Nom(nom) = cle
                && !matches!(
                    sens.nom(nom).map(|ligne| &ligne.contenu),
                    Some(Contenu::Fonction { .. })
                )
            {
                let _ = premier.nom(nom);
            } else if let Cle::Colonne(table, colonne) = cle {
                for rang in 0..premier.etendue(table).map_or(0, |etendue| etendue.lignes) {
                    let _ = premier.case(table, colonne, rang);
                }
            }
        }
        premier
    }

    /// Pour refaire une seule formule avec d'autres valeurs que les siennes.
    pub fn avec_ces_valeurs(sens: &'a Sens, valeurs: BTreeMap<String, Nombre>) -> Premier<'a> {
        Premier {
            sens,
            noms: RefCell::new(
                valeurs
                    .into_iter()
                    .map(|(nom, valeur)| (nom, Some(Ok(valeur))))
                    .collect(),
            ),
            tables: RefCell::default(),
            colonnes: RefCell::default(),
            operations: Cell::new(0),
        }
    }

    fn une_de_plus(&self) -> Result<(), Raison> {
        self.operations.set(self.operations.get() + 1);
        if self.operations.get() > OPERATIONS_MAX {
            Err(Raison::TropDeCalculs)
        } else {
            Ok(())
        }
    }

    /// La valeur d'un nom ; sa raison à lui, quand il n'en a pas.
    pub fn nom(&self, nom: &str) -> Rendu {
        if let Some(connue) = self.noms.borrow().get(nom) {
            return connue
                .clone()
                .unwrap_or_else(|| Err(Raison::Boucle(vec![nom.to_owned()])));
        }
        self.noms.borrow_mut().insert(nom.to_owned(), None);
        let rendu = match self.sens.nom(nom).map(|ligne| &ligne.contenu) {
            Some(Contenu::Donnee { valeur, unite, .. }) => en_base(*valeur, unite),
            Some(Contenu::Etape { formule, .. }) => self.expr(formule, &Portee::default()),
            _ => Err(Raison::NomInconnu {
                nom: nom.to_owned(),
                proche: None,
            }),
        };
        self.noms.borrow_mut().insert(nom.to_owned(), Some(rendu.clone()));
        rendu
    }

    /// Demandée par une autre ligne : celle-ci attend, la raison est chez celle qui n'a pas de valeur.
    fn attendue(rendu: Rendu, nom: impl Fn() -> String) -> Rendu {
        rendu.map_err(|raison| {
            if matches!(raison, Raison::Attend(_) | Raison::TropDeCalculs) {
                raison
            } else {
                Raison::Attend(nom())
            }
        })
    }

    pub fn etendue(&self, table: &str) -> Result<Etendue, Raison> {
        if let Some(connue) = self.tables.borrow().get(table) {
            return connue.clone();
        }
        let etendue = self.mesurer(table);
        self.tables.borrow_mut().insert(table.to_owned(), etendue.clone());
        etendue
    }

    fn mesurer(&self, table: &str) -> Result<Etendue, Raison> {
        let etendue = match self.sens.table(table) {
            None => return Err(Raison::TableInconnue(table.to_owned())),
            Some(Lignes::Nommees(noms)) => Etendue {
                de: 1,
                lignes: noms.len(),
            },
            Some(Lignes::Comptees(Plage { de, a, .. })) => {
                let bout = |expr: &Expr| self.entier(expr, &Portee::default());
                let (de, a) = (bout(de)?, bout(a)?);
                let lignes = a.saturating_sub(de).saturating_add(1);
                if lignes < 1 {
                    return Err(Raison::EtendueVide);
                }
                let trop = Raison::TropDeLignes {
                    lignes,
                    max: LIGNES_DE_TABLE_MAX,
                };
                let lignes = usize::try_from(lignes)
                    .ok()
                    .filter(|n| *n <= LIGNES_DE_TABLE_MAX)
                    .ok_or(trop)?;
                Etendue { de, lignes }
            }
        };
        for (_, ligne) in self.sens.colonnes(table) {
            if let Contenu::Colonne {
                cellules: Cellules::Valeurs(valeurs),
                ..
            } = &ligne.contenu
                && valeurs.len() != etendue.lignes
            {
                return Err(Raison::Illisible(format!(
                    "{}: {} numbers for {} rows",
                    ligne.cle,
                    valeurs.len(),
                    etendue.lignes
                )));
            }
        }
        Ok(etendue)
    }

    /// Une case ; `rang` à partir de 0.
    pub fn case(&self, table: &str, colonne: &str, rang: usize) -> Rendu {
        let etendue = self.etendue(table)?;
        let cle = (table.to_owned(), colonne.to_owned());
        {
            let mut colonnes = self.colonnes.borrow_mut();
            let cases = colonnes
                .entry(cle.clone())
                .or_insert_with(|| vec![None; etendue.lignes]);
            match cases.get_mut(rang) {
                None => return Err(Raison::EtendueVide),
                Some(Some(connue)) => return connue.clone(),
                // (Redemandée avant d'être finie : elle tourne en rond.)
                Some(vide) => *vide = Some(Err(Raison::Boucle(vec![format!("{table}.{colonne}")]))),
            }
        }
        let rendu = self.une_case(table, colonne, rang, etendue);
        if let Some(case) = self
            .colonnes
            .borrow_mut()
            .get_mut(&cle)
            .and_then(|cases| cases.get_mut(rang))
        {
            *case = Some(rendu.clone());
        }
        rendu
    }

    fn une_case(&self, table: &str, colonne: &str, rang: usize, etendue: Etendue) -> Rendu {
        let ligne = self
            .sens
            .colonne(table, colonne)
            .map(|ligne| (&ligne.contenu, self.sens.unite(&ligne.cle)));
        match ligne {
            Some((
                Contenu::Colonne {
                    cellules: Cellules::Valeurs(valeurs),
                    ..
                },
                unite,
            )) => {
                let (valeur, _) = valeurs.get(rang).ok_or(Raison::EtendueVide)?;
                en_base(*valeur, &unite)
            }
            Some((
                Contenu::Colonne {
                    cellules: Cellules::Formule(formule),
                    ..
                },
                _,
            )) => self.expr(formule, &self.dans_la_ligne(table, rang, etendue, &Portee::default())),
            _ => Err(Raison::NomInconnu {
                nom: format!("{table}.{colonne}"),
                proche: None,
            }),
        }
    }

    fn dans_la_ligne<'b>(
        &'b self,
        table: &'b str,
        rang: usize,
        etendue: Etendue,
        autour: &'b Portee<'b>,
    ) -> Portee<'b> {
        let compteur = etendue.de + i64::try_from(rang).unwrap_or(0);
        Portee {
            variable: match self.sens.table(table) {
                Some(Lignes::Comptees(Plage { variable, .. })) => Some((variable.as_str(), Nombre::entier(compteur))),
                _ => None,
            },
            table: Some((table, rang)),
            autour: Some(autour),
        }
    }

    fn entier(&self, expr: &Expr, portee: &Portee) -> Result<i64, Raison> {
        let valeur = self.expr(expr, portee)?;
        valeur
            .en_entier()
            .ok_or_else(|| Raison::PasEntier(au_modele(valeur.valeur())))
    }

    /// Une formule hors de toute ligne : une limite, un contrôle, un bout de courbe.
    pub fn formule(&self, expr: &Expr) -> Rendu {
        self.expr(expr, &Portee::default())
    }

    /// Une formule là où `variable` vaut `valeur`.
    pub fn en(&self, expr: &Expr, variable: &str, valeur: Nombre) -> Rendu {
        self.expr(expr, &Portee::default().avec(variable, valeur))
    }

    fn expr(&self, expr: &Expr, portee: &Portee) -> Rendu {
        self.une_de_plus()?;
        let ici = |expr: &Expr| self.expr(expr, portee);
        match expr {
            Expr::Nombre {
                valeur,
                unite: Some(unite),
            } => en_base(*valeur, unite),
            Expr::Nombre { valeur, unite: None } => Ok(*valeur),
            Expr::Pi => Nombre::ordinaire(PI),
            Expr::Nom(nom) => match portee.variable(nom) {
                Some(valeur) => Ok(valeur),
                None => Premier::attendue(self.nom(nom), || nom.clone()),
            },
            Expr::Cellule(table, colonne) => {
                let rang = portee
                    .rang(table)
                    .ok_or_else(|| Raison::HorsDuTableau(format!("{table}.{colonne}")))?;
                Premier::attendue(self.case(table, colonne, rang), || format!("{table}.{colonne}"))
            }
            Expr::Avant { table, colonne, depart } => self.avant(table, colonne, depart.as_deref(), portee),
            Expr::Appel(nom, a) => match self.sens.nom(nom).map(|ligne| &ligne.contenu) {
                Some(Contenu::Fonction { variable, formule, .. }) => self.en(formule, variable, ici(a)?),
                _ => Err(Raison::PasUneFonction(nom.clone())),
            },
            Expr::Fonction(fonction, a) => appliquer(*fonction, ici(a)?),
            Expr::Paire(paire, a, b) => self.paire(*paire, (a, b), portee),
            Expr::Arrondi { corps, chiffres, unite } => {
                let valeur = ici(corps)?;
                match unite {
                    Some(unite) => {
                        let dite = vers(valeur, unite)?.arrondi(*chiffres)?;
                        dite.fois(unite.facteur.into())?.fois(pi_de(unite)?)
                    }
                    None => valeur.arrondi(*chiffres),
                }
            }
            Expr::Liste(bilan, tous) => {
                let valeurs: Result<Vec<Nombre>, Raison> = tous.iter().map(ici).collect();
                resumer(*bilan, &valeurs?)
            }
            Expr::Colonne { bilan, table, corps } => {
                let etendue = Premier::attendre_la_table(self.etendue(table), table)?;
                if *bilan == Bilan::Compte {
                    return Ok(Nombre::entier(i64::try_from(etendue.lignes).unwrap_or(0)));
                }
                let une = |rang| self.expr(corps, &self.dans_la_ligne(table, rang, etendue, portee));
                // (Les deux bouts seuls se lisent sans passer par toutes les lignes.)
                let rangs = match bilan {
                    Bilan::Premier => 0..1,
                    Bilan::Dernier => etendue.lignes - 1..etendue.lignes,
                    Bilan::Somme | Bilan::Moyenne | Bilan::Mediane | Bilan::Min | Bilan::Max | Bilan::Compte => {
                        0..etendue.lignes
                    }
                };
                resumer(*bilan, &rangs.map(une).collect::<Result<Vec<_>, _>>()?)
            }
            Expr::Ligne { table, corps, rang } => {
                let etendue = Premier::attendre_la_table(self.etendue(table), table)?;
                let place = place(table, self.entier(rang, portee)?, (etendue.de, etendue.lignes))?;
                self.expr(corps, &self.dans_la_ligne(table, place, etendue, portee))
            }
            Expr::Parcours(parcours) => self.parcours(parcours, portee),
            Expr::Pente { corps, variable, en } => {
                let la = match en {
                    Some(en) => ici(en)?,
                    None => portee
                        .variable(variable)
                        .ok_or_else(|| Raison::Attend(variable.clone()))?,
                };
                let f = |x: f64| {
                    Ok(self
                        .expr(corps, &portee.avec(variable, Nombre::ordinaire(x)?))?
                        .valeur())
                };
                Nombre::ordinaire(pente(&f, la.valeur())?)
            }
            Expr::Si(condition, a, b) => {
                if self.condition(condition, portee)? {
                    ici(a)
                } else {
                    ici(b)
                }
            }
            Expr::Oppose(a) => Ok(ici(a)?.oppose()),
            Expr::Deux(operation, a, b) => {
                let (a, b) = (ici(a)?, ici(b)?);
                match operation {
                    Operation::Plus => a.plus(b),
                    Operation::Moins => a.moins(b),
                    Operation::Fois => a.fois(b),
                    Operation::Sur => a.sur(b),
                    Operation::Puissance => a.puissance(b),
                }
            }
        }
    }

    fn attendre_la_table(etendue: Result<Etendue, Raison>, table: &str) -> Result<Etendue, Raison> {
        etendue.map_err(|raison| {
            if matches!(raison, Raison::Attend(_)) {
                raison
            } else {
                Raison::Attend(table.to_owned())
            }
        })
    }

    fn avant(&self, table: &str, colonne: &str, depart: Option<&Expr>, portee: &Portee) -> Rendu {
        let nom = || format!("{table}.{colonne}");
        let rang = portee.rang(table).ok_or_else(|| Raison::HorsDuTableau(nom()))?;
        if rang > 0 {
            return Premier::attendue(self.case(table, colonne, rang - 1), nom);
        }
        // Le départ s'écrit une seule fois : ici, ou dans une autre colonne.
        let ecrit = depart
            .or_else(|| self.sens.depart(table, colonne))
            .ok_or_else(|| Raison::SansDepart(nom()))?;
        self.expr(ecrit, portee)
    }

    fn condition(&self, condition: &Condition, portee: &Portee) -> Result<bool, Raison> {
        Ok(match condition {
            Condition::Compare(signe, a, b) => tient(*signe, self.expr(a, portee)?.compare(self.expr(b, portee)?)),
            Condition::Et(a, b) => self.condition(a, portee)? && self.condition(b, portee)?,
            Condition::Ou(a, b) => self.condition(a, portee)? || self.condition(b, portee)?,
            Condition::Non(a) => !self.condition(a, portee)?,
        })
    }

    fn paire(&self, paire: Paire, (a, b): (&Expr, &Expr), portee: &Portee) -> Rendu {
        if paire == Paire::Reste {
            let (a, b) = (self.expr(a, portee)?, self.expr(b, portee)?);
            return a.moins(b.fois(a.sur(b)?.plancher()?)?);
        }
        let (n, k) = (self.entier(a, portee)?, self.entier(b, portee)?);
        if paire == Paire::Pgcd {
            let (mut n, mut k) = (n.unsigned_abs(), k.unsigned_abs());
            while k != 0 {
                (n, k) = (k, n % k);
            }
            return Ok(Nombre::entier(i64::try_from(n).unwrap_or(i64::MAX)));
        }
        if k < 0 || k > n {
            return Ok(Nombre::entier(0));
        }
        let k = k.min(n - k);
        if k > TERMES_MAX {
            return Err(Raison::TropDeTermes);
        }
        (1..=k).try_fold(Nombre::entier(1), |produit, i| {
            self.une_de_plus()?;
            produit.fois(Nombre::entier(n - k + i))?.sur(Nombre::entier(i))
        })
    }

    fn parcours(&self, parcours: &Parcours, portee: &Portee) -> Rendu {
        let Parcours { trajet, corps, plage } = parcours;
        let Plage { variable, de, a } = plage;
        if *trajet == Trajet::Somme {
            let (de, a) = (self.entier(de, portee)?, self.entier(a, portee)?);
            if a.saturating_sub(de) >= TERMES_MAX {
                return Err(Raison::TropDeTermes);
            }
            return (de..=a).try_fold(Nombre::entier(0), |somme, k| {
                somme.plus(self.expr(corps, &portee.avec(variable, Nombre::entier(k)))?)
            });
        }
        let (debut, fin) = (self.expr(de, portee)?, self.expr(a, portee)?);
        // (Aux deux bouts, la valeur exacte ; entre eux, un nombre ordinaire.)
        let bout = |x: Nombre| self.expr(corps, &portee.avec(variable, x));
        let f = |x: f64| Ok(bout(Nombre::ordinaire(x)?)?.valeur());
        let (x0, x1) = (debut.valeur(), fin.valeur());
        match trajet {
            Trajet::Somme => Ok(Nombre::entier(0)),
            Trajet::Aire => Nombre::ordinaire(aire(&f, x0, x1)?),
            Trajet::Racine => {
                if x0 >= x1 {
                    return Err(Raison::EtendueVide);
                }
                if bout(debut)?.est_nul() {
                    return Ok(debut);
                }
                if bout(fin)?.est_nul() {
                    return Ok(fin);
                }
                Nombre::ordinaire(racine(&f, x0, x1)?)
            }
            Trajet::Min | Trajet::Max => {
                if x0 > x1 {
                    return Err(Raison::EtendueVide);
                }
                let signe = if *trajet == Trajet::Max { 1.0 } else { -1.0 };
                let sommet = signe * sommet(&|x| Ok(signe * f(x)?), x0, x1)?;
                // Un bout aussi haut que le sommet : sa valeur exacte.
                for x in [debut, fin] {
                    let valeur = bout(x)?;
                    if signe * valeur.valeur() >= signe * sommet - 1e-12 * sommet.abs() {
                        return Ok(valeur);
                    }
                }
                Nombre::ordinaire(sommet)
            }
        }
    }
}

/// Un nombre dans son unité, en unités de base.
pub fn en_base(valeur: Nombre, unite: &Unite) -> Rendu {
    let nombre = valeur.fois(unite.facteur.into())?.fois(pi_de(unite)?)?;
    nombre.plus(unite.decalage.into())
}

/// Un nombre en unités de base, dans cette unité.
pub fn vers(nombre: Nombre, unite: &Unite) -> Rendu {
    nombre
        .moins(unite.decalage.into())?
        .sur(unite.facteur.into())?
        .sur(pi_de(unite)?)
}

fn pi_de(unite: &Unite) -> Rendu {
    if unite.pi {
        Nombre::ordinaire(PI)
    } else {
        Ok(Nombre::entier(1))
    }
}

/// Une comparaison tient-elle, d'après l'ordre des deux nombres ?
pub fn tient(signe: Comparaison, ordre: Ordering) -> bool {
    match signe {
        Comparaison::Egal => ordre == Ordering::Equal,
        Comparaison::Different => ordre != Ordering::Equal,
        Comparaison::Inferieur => ordre == Ordering::Less,
        Comparaison::InferieurOuEgal => ordre != Ordering::Greater,
        Comparaison::Superieur => ordre == Ordering::Greater,
        Comparaison::SuperieurOuEgal => ordre != Ordering::Less,
    }
}

fn appliquer(fonction: Fonction, a: Nombre) -> Rendu {
    // Le sinus de π n'est pas tout à fait nul pour un nombre ordinaire ; pour vous, si.
    let onde = |f: fn(f64) -> f64| {
        let valeur = f(a.valeur());
        Nombre::ordinaire(if valeur.abs() <= 4.0 * f64::EPSILON * (1.0 + a.valeur().abs()) {
            0.0
        } else {
            valeur
        })
    };
    let de_un_a_un = |f: fn(f64) -> f64| {
        if a.valeur().abs() > 1.0 {
            Err(Raison::HorsDeUnAUn)
        } else {
            a.par(f)
        }
    };
    let positif = |f: fn(f64) -> f64| {
        if a.valeur() <= 0.0 {
            Err(Raison::LogarithmeDUnNegatif)
        } else {
            a.par(f)
        }
    };
    match fonction {
        Fonction::Racine => a.racine(),
        Fonction::Absolu => Ok(a.absolu()),
        Fonction::Plancher => a.plancher(),
        Fonction::Plafond => Ok(a.oppose().plancher()?.oppose()),
        Fonction::Exponentielle if a.est_nul() => Ok(Nombre::entier(1)),
        Fonction::Exponentielle => a.par(f64::exp),
        Fonction::Logarithme => positif(f64::ln),
        Fonction::LogarithmeDecimal => positif(f64::log10),
        Fonction::Sinus => onde(f64::sin),
        Fonction::Cosinus => onde(f64::cos),
        Fonction::Tangente => onde(f64::tan),
        Fonction::ArcSinus => de_un_a_un(f64::asin),
        Fonction::ArcCosinus => de_un_a_un(f64::acos),
        Fonction::ArcTangente => a.par(f64::atan),
        Fonction::Factorielle => match a.en_entier() {
            Some(n @ 0..=170) => (1..=n).try_fold(Nombre::entier(1), |produit, k| produit.fois(Nombre::entier(k))),
            Some(171..) => Err(Raison::TropGrand),
            _ => Err(Raison::PasEntier(au_modele(a.valeur()))),
        },
    }
}

fn resumer(bilan: Bilan, valeurs: &[Nombre]) -> Rendu {
    let vide = Raison::EtendueVide;
    let combien = Nombre::entier(i64::try_from(valeurs.len()).unwrap_or(0));
    let somme = || valeurs.iter().try_fold(Nombre::entier(0), |somme, un| somme.plus(*un));
    let choisie = |voulu: Ordering| {
        let garder = |a: Nombre, b: Nombre| if b.compare(a) == voulu { b } else { a };
        valeurs.iter().copied().reduce(garder).ok_or(Raison::EtendueVide)
    };
    match bilan {
        Bilan::Somme => somme(),
        Bilan::Compte => Ok(combien),
        Bilan::Moyenne if valeurs.is_empty() => Err(vide),
        Bilan::Moyenne => somme()?.sur(combien),
        Bilan::Min => choisie(Ordering::Less),
        Bilan::Max => choisie(Ordering::Greater),
        Bilan::Premier => valeurs.first().copied().ok_or(vide),
        Bilan::Dernier => valeurs.last().copied().ok_or(vide),
        Bilan::Mediane => {
            let mut rangees = valeurs.to_vec();
            rangees.sort_by(|a, b| a.compare(*b));
            let milieu = rangees.len() / 2;
            let haute = *rangees.get(milieu).ok_or(vide)?;
            if rangees.len() % 2 == 1 {
                Ok(haute)
            } else {
                haute.plus(rangees[milieu - 1])?.sur(Nombre::entier(2))
            }
        }
    }
}

type Courbe<'f> = &'f dyn Fn(f64) -> Result<f64, Raison>;

/// L'aire sous une courbe : la règle de Simpson, resserrée là où elle hésite.
fn aire(f: Courbe, de: f64, a: f64) -> Result<f64, Raison> {
    /// D'abord tant de morceaux, pour ne pas prendre une vague pour une droite.
    const MORCEAUX: u32 = 16;
    let pas = (a - de) / f64::from(MORCEAUX);
    let mut bords = Vec::new();
    for rang in 0..=2 * MORCEAUX {
        bords.push(f(de + pas * f64::from(rang) / 2.0)?);
    }
    let grandeur = bords.iter().fold(0.0f64, |max, y| max.max(y.abs())) * pas.abs();
    let mut total = 0.0;
    for rang in 0..MORCEAUX {
        let (x, ici) = (de + pas * f64::from(rang), 2 * rang as usize);
        let y = [bords[ici], bords[ici + 1], bords[ici + 2]];
        total += un_morceau(f, x, pas, y, grandeur * 1e-13, 24)?;
    }
    Ok(total)
}

fn un_morceau(f: Courbe, x: f64, large: f64, [a, m, b]: [f64; 3], ecart: f64, encore: u32) -> Result<f64, Raison> {
    let entier = large / 6.0 * (a + 4.0 * m + b);
    let (g, d) = (f(x + large / 4.0)?, f(x + large * 0.75)?);
    let demie = large / 2.0;
    let deux = demie / 6.0 * (a + 4.0 * g + 2.0 * m + 4.0 * d + b);
    if encore == 0 || (deux - entier).abs() <= 15.0 * ecart {
        return Ok(deux + (deux - entier) / 15.0);
    }
    Ok(un_morceau(f, x, demie, [a, g, m], ecart / 2.0, encore - 1)?
        + un_morceau(f, x + demie, demie, [m, d, b], ecart / 2.0, encore - 1)?)
}

/// Où une courbe passe par zéro, entre deux bouts. Une seule fois : s'il y en a plusieurs, on le dit.
fn racine(f: Courbe, de: f64, a: f64) -> Result<f64, Raison> {
    const PAS: u32 = 400;
    let x = |rang: u32| de + (a - de) * f64::from(rang) / f64::from(PAS);
    let mut passages: Vec<(f64, f64)> = Vec::new();
    let mut avant = f(de)?;
    for rang in 1..=PAS {
        // (Un trou au milieu, « 1/x » en 0, ne se traverse pas : le morceau suivant repart.)
        let Ok(ici) = f(x(rang)) else {
            avant = f64::NAN;
            continue;
        };
        if ici == 0.0 {
            passages.push((x(rang), x(rang)));
            avant = f64::NAN;
            continue;
        }
        if avant * ici < 0.0 {
            passages.push((x(rang - 1), x(rang)));
        }
        avant = ici;
    }
    let mut trouvees = Vec::new();
    for (mut bas, mut haut) in passages {
        let (depart, debut) = (haut - bas, f(bas)?);
        let grandeur = debut.abs().max(f(haut)?.abs());
        while haut - bas > 2.0 * f64::EPSILON * bas.abs().max(haut.abs()) && haut - bas > depart * 1e-17 {
            let milieu = f64::midpoint(bas, haut);
            if milieu <= bas || milieu >= haut {
                break;
            }
            if f(milieu)? * debut > 0.0 {
                bas = milieu
            } else {
                haut = milieu
            }
        }
        // Un saut (tan x en π/2) change de signe sans passer par zéro.
        if f(bas)?.abs().min(f(haut)?.abs()) <= grandeur {
            trouvees.push(f64::midpoint(bas, haut));
        }
    }
    match trouvees[..] {
        [] => Err(Raison::RacineIntrouvable),
        [seule] => Ok(seule),
        _ => Err(Raison::PlusieursRacines(
            trouvees.iter().take(4).map(|x| au_modele(*x)).collect(),
        )),
    }
}

/// Le plus haut d'une courbe : le meilleur de points réguliers, puis resserré autour de lui.
fn sommet(f: Courbe, de: f64, a: f64) -> Result<f64, Raison> {
    const PAS: u32 = 240;
    let x = |rang: u32| de + (a - de) * f64::from(rang) / f64::from(PAS);
    let (mut meilleur, mut la) = (f64::NEG_INFINITY, 0);
    for rang in 0..=PAS {
        let y = f(x(rang))?;
        if y > meilleur {
            (meilleur, la) = (y, rang);
        }
    }
    let or = (5f64.sqrt() - 1.0) / 2.0;
    let (mut bas, mut haut) = (x(la.saturating_sub(1)), x((la + 1).min(PAS)));
    for _ in 0..60 {
        let (g, d) = (haut - or * (haut - bas), bas + or * (haut - bas));
        let (yg, yd) = (f(g)?, f(d)?);
        meilleur = meilleur.max(yg).max(yd);
        if yg > yd { haut = d } else { bas = g }
    }
    Ok(meilleur)
}

/// La pente d'une courbe en un point : des cordes de plus en plus courtes, et ce vers quoi elles vont (Ridders).
fn pente(f: Courbe, x: f64) -> Result<f64, Raison> {
    let mut pas = 0.02 * if x == 0.0 { 1.0 } else { x.abs() };
    let corde = |pas: f64| Ok::<f64, Raison>((f(x + pas)? - f(x - pas)?) / (2.0 * pas));
    let mut avant = vec![corde(pas)?];
    let (mut meilleure, mut ecart) = (avant[0], f64::INFINITY);
    for _ in 1..10 {
        pas /= 1.5;
        let mut ligne = vec![corde(pas)?];
        let mut poids = 1.0;
        for (rang, ancienne) in avant.iter().enumerate() {
            poids *= 1.5 * 1.5;
            ligne.push((poids * ligne[rang] - ancienne) / (poids - 1.0));
            let doute = (ligne[rang + 1] - ligne[rang])
                .abs()
                .max((ligne[rang + 1] - ancienne).abs());
            if doute < ecart {
                (meilleure, ecart) = (ligne[rang + 1], doute);
            }
        }
        avant = ligne;
    }
    Ok(meilleure)
}

#[cfg(test)]
mod essais {
    use super::*;

    fn pres(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-10 * b.abs().max(1.0), "{a} et {b}");
    }

    #[test]
    fn aires_racines_sommets_et_pentes() {
        pres(aire(&|x| Ok(x * x.exp()), 0.0, 1.0).unwrap(), 1.0);
        pres(aire(&|x| Ok(x.sin()), 0.0, PI).unwrap(), 2.0);
        pres(aire(&|x| Ok(x.sin()), PI, 0.0).unwrap(), -2.0);
        pres(aire(&|x| Ok(x.sqrt()), 0.0, 1.0).unwrap(), 2.0 / 3.0);
        pres(aire(&|_| Ok(3.0), 2.0, 2.0).unwrap(), 0.0);
        pres(racine(&|x| Ok(x * x - 2.0), 0.0, 5.0).unwrap(), 2f64.sqrt());
        assert!(
            matches!(racine(&|x| Ok(x * x - 2.0), -5.0, 5.0), Err(Raison::PlusieursRacines(deux)) if deux.len() == 2)
        );
        assert_eq!(racine(&|x| Ok(x * x + 1.0), -5.0, 5.0), Err(Raison::RacineIntrouvable));
        assert_eq!(racine(&|x| Ok(1.0 / x), -1.0, 1.001), Err(Raison::RacineIntrouvable));
        pres(sommet(&|x| Ok(x * (6.0 - x)), 0.0, 6.0).unwrap(), 9.0);
        pres(sommet(&|x| Ok(-(x - 1.234).powi(2)), 0.0, 6.0).unwrap(), 0.0);
        pres(pente(&|x| Ok(x.powi(3)), 2.0).unwrap(), 12.0);
        pres(pente(&|x| Ok(x.exp()), 0.0).unwrap(), 1.0);
    }
}
