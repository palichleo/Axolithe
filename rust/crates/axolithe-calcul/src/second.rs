//! Le second calcul : il refait tout « entre tant et tant » (`intervalle`), sans rien prendre au premier. Il ne va pas chercher un
//! nom quand il en a besoin : il repasse sur la feuille, calcule ce qui est prêt, et recommence. Les aires, les sommets, les
//! solutions et les pentes se cherchent par d'autres méthodes.

use std::cell::Cell;
use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::bornes::{LIGNES_DE_TABLE_MAX, OPERATIONS_MAX, TERMES_MAX, place};
use crate::fautes::{Cle, Raison};
use crate::formule::{Bilan, Condition, Expr, Fonction, Operation, Paire, Parcours, Plage, Trajet};
use crate::fraction::Fraction;
use crate::intervalle::{Intervalle, Rendu};
use crate::ligne::{Cellules, Contenu, Lignes};
use crate::nombre::Nombre;
use crate::premier::tient;
use crate::sens::Sens;
use crate::unites::Unite;

/// Il cherche plus longuement que le premier (deux précisions pour chaque aire) : il a droit à plus d'opérations.
const OPERATIONS: u64 = 4 * OPERATIONS_MAX;

/// Les variables et les lignes de tableau de l'endroit où l'on calcule, la plus proche en dernier.
#[derive(Clone, Default)]
struct Lieu<'b> {
    variables: Vec<(&'b str, Intervalle)>,
    lignes: Vec<(&'b str, usize)>,
}

impl<'b> Lieu<'b> {
    fn avec(&self, nom: &'b str, valeur: Intervalle) -> Lieu<'b> {
        let mut autre = self.clone();
        autre.variables.push((nom, valeur));
        autre
    }
}

pub struct Second<'a> {
    sens: &'a Sens,
    /// Garde aussi ce qu'un nombre valait avant d'être arrondi : deux routes dont une seule arrondit doivent pouvoir se rejoindre.
    large: bool,
    noms: BTreeMap<&'a str, Intervalle>,
    tables: BTreeMap<&'a str, (i64, usize)>,
    cases: BTreeMap<(&'a str, &'a str, usize), Intervalle>,
    operations: Cell<u64>,
}

impl<'a> Second<'a> {
    pub fn calculer(sens: &'a Sens, large: bool) -> Second<'a> {
        let mut second = Second {
            sens,
            large,
            noms: BTreeMap::new(),
            tables: BTreeMap::new(),
            cases: BTreeMap::new(),
            operations: Cell::new(0),
        };
        while second.une_passe() {}
        second
    }

    /// Vrai : quelque chose de plus est calculé, une autre passe peut en profiter.
    fn une_passe(&mut self) -> bool {
        let mut avance = false;
        for ligne in self.sens.lignes() {
            let Cle::Nom(nom) = &ligne.cle else {
                if let Cle::Table(table) = &ligne.cle {
                    avance |= self.un_tableau(table);
                }
                continue;
            };
            if self.noms.contains_key(nom.as_str()) {
                continue;
            }
            let rendu = if let Contenu::Donnee { valeur, unite, .. } = &ligne.contenu {
                en_base(*valeur, unite)
            } else if let Contenu::Etape { formule, .. } = &ligne.contenu {
                self.expr(formule, &Lieu::default())
            } else {
                continue;
            };
            if let Ok(valeur) = rendu {
                self.noms.insert(nom, valeur);
                avance = true;
            }
        }
        avance
    }

    /// Les cases d'un tableau, ligne après ligne ; dans chaque ligne, autant de tours qu'il en faut.
    fn un_tableau(&mut self, table: &'a str) -> bool {
        if !self.tables.contains_key(table) {
            let Ok(etendue) = self.mesurer(table) else { return false };
            self.tables.insert(table, etendue);
        }
        let Some((de, lignes)) = self.tables.get(table).copied() else {
            return false;
        };
        let colonnes: Vec<(&'a str, &'a Contenu)> = self
            .sens
            .colonnes(table)
            .into_iter()
            .map(|(nom, l)| (nom, &l.contenu))
            .collect();
        let mut avance = false;
        for rang in 0..lignes {
            for _ in 0..colonnes.len() {
                let mut ici = false;
                for (colonne, contenu) in &colonnes {
                    if self.cases.contains_key(&(table, *colonne, rang)) {
                        continue;
                    }
                    if let Ok(valeur) = self.une_case(table, contenu, (de, rang), colonne) {
                        self.cases.insert((table, *colonne, rang), valeur);
                        ici = true;
                    }
                }
                avance |= ici;
                if !ici {
                    break;
                }
            }
        }
        avance
    }

    fn une_case(&self, table: &'a str, contenu: &'a Contenu, (de, rang): (i64, usize), colonne: &str) -> Rendu {
        let Contenu::Colonne { cellules, .. } = contenu else {
            return Err(Raison::EtendueVide);
        };
        match cellules {
            Cellules::Formule(formule) => self.expr(formule, &self.sur_la_ligne(table, de, rang, &Lieu::default())?),
            Cellules::Valeurs(valeurs) => {
                let cle = Cle::Colonne(table.to_owned(), colonne.to_owned());
                let (valeur, _) = valeurs.get(rang).ok_or(Raison::EtendueVide)?;
                en_base(*valeur, &self.sens.unite(&cle))
            }
        }
    }

    fn sur_la_ligne<'b>(&'b self, table: &'b str, de: i64, rang: usize, lieu: &Lieu<'b>) -> Result<Lieu<'b>, Raison> {
        let mut ici = lieu.clone();
        if let Some(Lignes::Comptees(Plage { variable, .. })) = self.sens.table(table) {
            ici.variables
                .push((variable, entier(de + i64::try_from(rang).unwrap_or(0))?));
        }
        ici.lignes.push((table, rang));
        Ok(ici)
    }

    fn mesurer(&self, table: &str) -> Result<(i64, usize), Raison> {
        match self.sens.table(table).ok_or(Raison::EtendueVide)? {
            Lignes::Nommees(noms) => Ok((1, noms.len())),
            Lignes::Comptees(Plage { de, a, .. }) => {
                let (de, a) = (
                    self.un_entier(de, &Lieu::default())?,
                    self.un_entier(a, &Lieu::default())?,
                );
                let lignes = usize::try_from(a.saturating_sub(de).saturating_add(1)).unwrap_or(0);
                if (1..=LIGNES_DE_TABLE_MAX).contains(&lignes) {
                    Ok((de, lignes))
                } else {
                    Err(Raison::EtendueVide)
                }
            }
        }
    }

    fn un_entier(&self, expr: &Expr, lieu: &Lieu) -> Result<i64, Raison> {
        self.expr(expr, lieu)?.en_entier().ok_or(Raison::TropImprecis)
    }

    pub fn nom(&self, nom: &str) -> Option<Intervalle> {
        self.noms.get(nom).copied()
    }

    pub fn case(&self, table: &str, colonne: &str, rang: usize) -> Option<Intervalle> {
        self.cases.get(&(table, colonne, rang)).copied()
    }

    pub fn formule(&self, expr: &Expr) -> Rendu {
        self.expr(expr, &Lieu::default())
    }

    fn expr<'b>(&'b self, expr: &'b Expr, lieu: &Lieu<'b>) -> Rendu {
        self.operations.set(self.operations.get() + 1);
        if self.operations.get() > OPERATIONS {
            return Err(Raison::TropDeCalculs);
        }
        let ici = |expr: &'b Expr| self.expr(expr, lieu);
        let pas_pret = |nom: &str| Raison::Attend(nom.to_owned());
        let rang_dans = |table: &str| {
            lieu.lignes
                .iter()
                .rev()
                .find(|(sienne, _)| *sienne == table)
                .map(|(_, rang)| *rang)
        };
        match expr {
            Expr::Nombre {
                valeur,
                unite: Some(unite),
            } => en_base(*valeur, unite),
            Expr::Nombre { valeur, unite: None } => Intervalle::du_nombre(*valeur),
            Expr::Pi => Ok(Intervalle::pi()),
            Expr::Nom(nom) => {
                let variable = lieu
                    .variables
                    .iter()
                    .rev()
                    .find(|(sien, _)| sien == nom)
                    .map(|(_, valeur)| *valeur);
                variable.or_else(|| self.nom(nom)).ok_or_else(|| pas_pret(nom))
            }
            Expr::Cellule(table, colonne) => rang_dans(table)
                .and_then(|rang| self.case(table, colonne, rang))
                .ok_or_else(|| pas_pret(colonne)),
            Expr::Avant { table, colonne, depart } => {
                let rang = rang_dans(table).ok_or_else(|| pas_pret(table))?;
                match (rang.checked_sub(1), depart) {
                    (Some(rang), _) => self.case(table, colonne, rang).ok_or_else(|| pas_pret(colonne)),
                    (None, Some(depart)) => ici(depart),
                    (None, None) => self.depart(table, colonne, lieu),
                }
            }
            Expr::Appel(nom, a) => {
                let dedans = ici(a)?;
                let Some(Contenu::Fonction { variable, formule, .. }) = self.sens.nom(nom).map(|l| &l.contenu) else {
                    return Err(pas_pret(nom));
                };
                self.expr(formule, &Lieu::default().avec(variable, dedans))
            }
            Expr::Fonction(fonction, a) => appliquer(*fonction, ici(a)?),
            Expr::Paire(paire, a, b) => paire_de(*paire, ici(a)?, ici(b)?),
            Expr::Arrondi { corps, chiffres, unite } => {
                let valeur = ici(corps)?;
                let Some(unite) = unite else {
                    return valeur.arrondi(*chiffres, self.large);
                };
                let facteur = facteur_de(unite)?;
                valeur.sur(facteur)?.arrondi(*chiffres, self.large)?.fois(facteur)
            }
            Expr::Liste(bilan, tous) => resumer(*bilan, &tous.iter().map(ici).collect::<Result<Vec<_>, _>>()?),
            Expr::Colonne { bilan, table, corps } => {
                let (de, lignes) = self
                    .tables
                    .get(table.as_str())
                    .copied()
                    .ok_or_else(|| pas_pret(table))?;
                let une = |rang| self.expr(corps, &self.sur_la_ligne(table, de, rang, lieu)?);
                resumer(*bilan, &(0..lignes).map(une).collect::<Result<Vec<_>, _>>()?)
            }
            Expr::Ligne { table, corps, rang } => {
                let connue = self.tables.get(table.as_str()).copied();
                let (de, lignes) = connue.ok_or_else(|| pas_pret(table))?;
                let place = place(table, self.un_entier(rang, lieu)?, (de, lignes))?;
                self.expr(corps, &self.sur_la_ligne(table, de, place, lieu)?)
            }
            Expr::Parcours(parcours) => self.parcours(parcours, lieu),
            Expr::Pente { corps, variable, en } => {
                let la = match en {
                    Some(en) => ici(en)?,
                    None => lieu
                        .variables
                        .iter()
                        .rev()
                        .find(|(sien, _)| sien == variable)
                        .map(|(_, valeur)| *valeur)
                        .ok_or_else(|| pas_pret(variable))?,
                };
                pente(
                    &|x| self.expr(corps, &lieu.avec(variable, Intervalle::point(x)?)),
                    la.milieu(),
                )
            }
            Expr::Si(condition, a, b) => match self.condition(condition, lieu)? {
                Some(true) => ici(a),
                Some(false) => ici(b),
                None => Ok(ici(a)?.avec(ici(b)?)),
            },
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

    /// La valeur d'avant la première ligne, écrite dans une autre colonne.
    fn depart<'b>(&'b self, table: &str, colonne: &str, lieu: &Lieu<'b>) -> Rendu {
        let mut trouve: Option<&'b Expr> = None;
        for formule in self
            .sens
            .colonnes(table)
            .into_iter()
            .flat_map(|(_, ligne)| ligne.contenu.formules())
        {
            formule.visiter(&mut |une| {
                if let Expr::Avant {
                    table: sienne,
                    colonne: autre,
                    depart: Some(depart),
                } = une
                    && (sienne.as_str(), autre.as_str()) == (table, colonne)
                {
                    trouve = trouve.or(Some(depart));
                }
            });
        }
        self.expr(trouve.ok_or(Raison::EtendueVide)?, lieu)
    }

    /// Vrai, faux, ou pas sûr.
    fn condition<'b>(&'b self, condition: &'b Condition, lieu: &Lieu<'b>) -> Result<Option<bool>, Raison> {
        Ok(match condition {
            Condition::Compare(signe, a, b) => self
                .expr(a, lieu)?
                .compare(self.expr(b, lieu)?)
                .map(|ordre| tient(*signe, ordre)),
            Condition::Et(a, b) => match (self.condition(a, lieu)?, self.condition(b, lieu)?) {
                (Some(false), _) | (_, Some(false)) => Some(false),
                (Some(true), Some(true)) => Some(true),
                _ => None,
            },
            Condition::Ou(a, b) => match (self.condition(a, lieu)?, self.condition(b, lieu)?) {
                (Some(true), _) | (_, Some(true)) => Some(true),
                (Some(false), Some(false)) => Some(false),
                _ => None,
            },
            Condition::Non(a) => self.condition(a, lieu)?.map(|vrai| !vrai),
        })
    }

    fn parcours<'b>(&'b self, parcours: &'b Parcours, lieu: &Lieu<'b>) -> Rendu {
        let Parcours { trajet, corps, plage } = parcours;
        let Plage { variable, de, a } = plage;
        let f = |x: Intervalle| self.expr(corps, &lieu.avec(variable, x));
        if *trajet == Trajet::Somme {
            let (de, a) = (self.un_entier(de, lieu)?, self.un_entier(a, lieu)?);
            if a.saturating_sub(de) >= TERMES_MAX {
                return Err(Raison::TropDeTermes);
            }
            // (De la fin au début : l'autre sens que le premier calcul.)
            return (de..=a)
                .rev()
                .try_fold(Intervalle::ZERO, |somme, k| somme.plus(f(entier(k)?)?));
        }
        let (debut, fin) = (self.expr(de, lieu)?, self.expr(a, lieu)?);
        let g = |x: f64| f(Intervalle::point(x)?);
        match trajet {
            Trajet::Somme => Ok(Intervalle::ZERO),
            Trajet::Aire => aire(&g, debut, fin),
            Trajet::Racine => racine(&g, debut, fin),
            Trajet::Max => sommet(&g, debut.milieu(), fin.milieu()),
            Trajet::Min => Ok(sommet(&|x| Ok(g(x)?.oppose()), debut.milieu(), fin.milieu())?.oppose()),
        }
    }
}

fn entier(n: i64) -> Rendu {
    Intervalle::depuis(Fraction::entier(i128::from(n)))
}

fn facteur_de(unite: &Unite) -> Rendu {
    let facteur = Intervalle::depuis(unite.facteur)?;
    if unite.pi {
        facteur.fois(Intervalle::pi())
    } else {
        Ok(facteur)
    }
}

fn en_base(valeur: Nombre, unite: &Unite) -> Rendu {
    Intervalle::du_nombre(valeur)?
        .fois(facteur_de(unite)?)?
        .plus(Intervalle::depuis(unite.decalage)?)
}

/// Un intervalle en unités de base, dans cette unité.
pub fn vers(valeur: Intervalle, unite: &Unite) -> Rendu {
    valeur
        .moins(Intervalle::depuis(unite.decalage)?)?
        .sur(facteur_de(unite)?)
}

fn appliquer(fonction: Fonction, a: Intervalle) -> Rendu {
    match fonction {
        Fonction::Racine => a.racine(),
        Fonction::Absolu => Ok(a.absolu()),
        Fonction::Plancher => a.plancher(),
        Fonction::Plafond => Ok(a.oppose().plancher()?.oppose()),
        Fonction::Exponentielle => a.exponentielle(),
        Fonction::Logarithme => a.logarithme(),
        Fonction::LogarithmeDecimal => a.logarithme()?.sur(Intervalle::point(10.0)?.logarithme()?),
        Fonction::Sinus => a.sinus(),
        Fonction::Cosinus => a.cosinus(),
        Fonction::Tangente => a.tangente(),
        Fonction::ArcSinus => a.arc_sinus(),
        Fonction::ArcCosinus => a.arc_cosinus(),
        Fonction::ArcTangente => a.arc_tangente(),
        Fonction::Factorielle => {
            let n = a
                .en_entier()
                .filter(|n| (0..=170).contains(n))
                .ok_or(Raison::TropImprecis)?;
            (1..=n)
                .rev()
                .try_fold(Intervalle::UN, |produit, k| produit.fois(entier(k)?))
        }
    }
}

fn paire_de(paire: Paire, a: Intervalle, b: Intervalle) -> Rendu {
    if paire == Paire::Reste {
        return a.moins(b.fois(a.sur(b)?.plancher()?)?);
    }
    let (n, k) = a.en_entier().zip(b.en_entier()).ok_or(Raison::TropImprecis)?;
    if paire == Paire::Combinaisons {
        if k < 0 || k > n {
            return Ok(Intervalle::ZERO);
        }
        let k = k.min(n - k);
        return (0..k).try_fold(Intervalle::UN, |produit, i| {
            produit.fois(entier(n - i)?.sur(entier(k - i)?)?)
        });
    }
    // Des soustractions et des moitiés, au lieu de divisions.
    let (mut n, mut k) = (n.unsigned_abs(), k.unsigned_abs());
    if n == 0 || k == 0 {
        return entier(i64::try_from(n | k).unwrap_or(i64::MAX));
    }
    let deux = (n | k).trailing_zeros();
    n >>= n.trailing_zeros();
    while k != 0 {
        k >>= k.trailing_zeros();
        (n, k) = (n.min(k), n.abs_diff(k));
    }
    entier(i64::try_from(n << deux).unwrap_or(i64::MAX))
}

fn resumer(bilan: Bilan, valeurs: &[Intervalle]) -> Rendu {
    let combien = || entier(i64::try_from(valeurs.len()).unwrap_or(0));
    let somme = || {
        valeurs
            .iter()
            .rev()
            .try_fold(Intervalle::ZERO, |somme, un| somme.plus(*un))
    };
    let vide = Raison::EtendueVide;
    match bilan {
        Bilan::Somme => somme(),
        Bilan::Compte => combien(),
        Bilan::Moyenne => somme()?.sur(combien()?),
        Bilan::Min => valeurs.iter().copied().reduce(Intervalle::min).ok_or(vide),
        Bilan::Max => valeurs.iter().copied().reduce(Intervalle::max).ok_or(vide),
        Bilan::Premier => valeurs.first().copied().ok_or(vide),
        Bilan::Dernier => valeurs.last().copied().ok_or(vide),
        Bilan::Mediane => {
            // Le milieu des plus petits et celui des plus grands : la vraie médiane est entre les deux.
            let milieu = |prendre: fn(Intervalle) -> f64| {
                let mut tous: Vec<f64> = valeurs.iter().map(|un| prendre(*un)).collect();
                tous.sort_by(f64::total_cmp);
                let (a, b) = (tous.get(tous.len().saturating_sub(1) / 2)?, tous.get(tous.len() / 2)?);
                Some(a / 2.0 + b / 2.0)
            };
            let (bas, haut) = milieu(Intervalle::bas).zip(milieu(Intervalle::haut)).ok_or(vide)?;
            Ok(Intervalle::autour(bas, 0.0)?.avec(Intervalle::autour(haut, 0.0)?))
        }
    }
}

type Courbe<'f> = &'f dyn Fn(f64) -> Rendu;

/// Cinq points et leurs poids, de -1 à 1 (Gauss).
const GAUSS: [(f64, f64); 5] = [
    (0.0, 0.568_888_888_888_888_9),
    (0.538_469_310_105_683_1, 0.478_628_670_499_366_47),
    (-0.538_469_310_105_683_1, 0.478_628_670_499_366_47),
    (0.906_179_845_938_664, 0.236_926_885_056_189_08),
    (-0.906_179_845_938_664, 0.236_926_885_056_189_08),
];

/// L'aire, en deux finesses : ce qui les sépare est l'écart gardé.
fn aire(f: Courbe, de: Intervalle, a: Intervalle) -> Rendu {
    let (debut, fin) = (de.milieu(), a.milieu());
    let en = |morceaux: u32| {
        let demie = (fin - debut) / f64::from(morceaux) / 2.0;
        (0..morceaux).try_fold(Intervalle::ZERO, |somme, rang| {
            let centre = debut + demie * f64::from(2 * rang + 1);
            GAUSS.iter().try_fold(somme, |somme, (place, poids)| {
                somme.plus(f(centre + demie * place)?.fois(Intervalle::point(poids * demie)?)?)
            })
        })
    };
    let (large, fine) = (en(37)?, en(74)?);
    // Des bouts eux-mêmes incertains déplacent l'aire d'autant.
    let bouts = f(debut)?.absolu().haut() * de.largeur() + f(fin)?.absolu().haut() * a.largeur();
    let ecart = (fine.milieu() - large.milieu()).abs() + bouts + 1e-13 * fine.absolu().haut();
    fine.plus(Intervalle::autour(0.0, ecart)?)
}

/// Une solution : on coupe en deux tant que le signe est sûr de chaque côté.
fn racine(f: Courbe, de: Intervalle, a: Intervalle) -> Rendu {
    const PAS: u32 = 401;
    let signe = |x: f64| Ok::<_, Raison>(f(x)?.compare(Intervalle::ZERO));
    for bout in [de, a] {
        if f(bout.milieu())?.contient(0.0) {
            return Ok(bout);
        }
    }
    let x = |rang: u32| de.milieu() + (a.milieu() - de.milieu()) * f64::from(rang) / f64::from(PAS);
    for rang in 0..PAS {
        let (mut bas, mut haut) = (x(rang), x(rang + 1));
        let (Ok(Some(avant)), Ok(Some(apres))) = (signe(bas), signe(haut)) else {
            continue;
        };
        if avant == apres {
            continue;
        }
        let grandeur = f(bas)?.absolu().haut().max(f(haut)?.absolu().haut());
        while haut - bas > (1e-13 * bas.abs().max(haut.abs())).max(1e-18 * (a.milieu() - de.milieu()).abs()) {
            let milieu = f64::midpoint(bas, haut);
            match signe(milieu) {
                Ok(Some(ici)) if ici == avant => bas = milieu,
                Ok(Some(ici)) if ici != Ordering::Equal => haut = milieu,
                _ => break,
            }
        }
        // (Un saut, « 1/x » en zéro, change de signe en s'éloignant.)
        if f(bas).is_ok_and(|y| y.absolu().bas() <= grandeur) {
            return Ok(Intervalle::autour(bas, 0.0)?.avec(Intervalle::autour(haut, 0.0)?));
        }
    }
    Err(Raison::RacineIntrouvable)
}

/// Le plus haut : des points plus serrés que le premier, puis le sommet de la parabole qui passe par les trois meilleurs.
fn sommet(f: Courbe, de: f64, a: f64) -> Rendu {
    const PAS: u32 = 997;
    let (mut debut, mut fin, mut pas) = (de, a, PAS);
    let (mut meilleur, mut ecart, mut grandeur) = (f64::NEG_INFINITY, f64::INFINITY, 0.0f64);
    for _ in 0..8 {
        let x = |rang: u32| debut + (fin - debut) * f64::from(rang) / f64::from(pas);
        let mut la = 0;
        let avant = meilleur;
        for rang in 0..=pas {
            let y = f(x(rang))?.milieu();
            grandeur = grandeur.max(y.abs());
            if y > meilleur {
                (meilleur, la) = (y, rang);
            }
        }
        ecart = if avant.is_finite() { meilleur - avant } else { ecart };
        (debut, fin) = (x(la.saturating_sub(1)), x((la + 1).min(pas)));
        pas = 20;
        if ecart <= 1e-12 * grandeur {
            break;
        }
    }
    Intervalle::autour(meilleur, ecart.min(grandeur) + 1e-11 * grandeur)
}

/// La pente : quatre points autour, en deux finesses.
fn pente(f: Courbe, x: f64) -> Rendu {
    let echelle = if x == 0.0 { 1.0 } else { x.abs() };
    let en = |pas: f64| {
        let y = |combien: f64| f(x + combien * pas);
        let pres = y(1.0)?.moins(y(-1.0)?)?.fois(Intervalle::point(8.0)?)?;
        let loin = y(2.0)?.moins(y(-2.0)?)?;
        pres.moins(loin)?.sur(Intervalle::point(12.0 * pas)?)
    };
    let (large, fine) = (en(4e-3 * echelle)?, en(2e-3 * echelle)?);
    let ecart = (large.milieu() - fine.milieu()).abs();
    fine.plus(Intervalle::autour(0.0, ecart)?)
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Le vrai résultat est dedans, et l'écart est petit.
    fn cerne(rendu: Rendu, vrai: f64) {
        let rendu = rendu.unwrap();
        assert!(rendu.contient(vrai), "{rendu:?} sans {vrai}");
        assert!(
            rendu.largeur() <= 1e-8 * vrai.abs().max(1.0),
            "{rendu:?} trop large pour {vrai}"
        );
    }
    fn p(x: f64) -> Intervalle {
        Intervalle::point(x).unwrap()
    }

    #[test]
    fn aires_racines_sommets_et_pentes() {
        cerne(aire(&|x| p(x).fois(p(x).exponentielle()?), p(0.0), p(1.0)), 1.0);
        cerne(aire(&|x| p(x).sinus(), p(0.0), p(std::f64::consts::PI)), 2.0);
        cerne(
            racine(&|x| p(x).fois(p(x))?.moins(p(2.0)), p(0.0), p(5.0)),
            std::f64::consts::SQRT_2,
        );
        assert_eq!(
            racine(&|x| p(1.0).sur(p(x)), p(-1.0), p(1.001)),
            Err(Raison::RacineIntrouvable)
        );
        cerne(sommet(&|x| p(x).fois(p(6.0).moins(p(x))?), 0.0, 6.0), 9.0);
        cerne(pente(&|x| p(x).puissance(p(3.0)), 2.0), 12.0);
        cerne(pente(&|x| p(x).exponentielle(), 0.0), 1.0);
    }

    #[test]
    fn listes_et_paires() {
        let v = [8.0, 12.0, 15.0, 9.0, 14.0, 8.0].map(p);
        cerne(resumer(Bilan::Moyenne, &v), 11.0);
        cerne(resumer(Bilan::Mediane, &v), 10.5);
        cerne(resumer(Bilan::Max, &v), 15.0);
        cerne(paire_de(Paire::Combinaisons, p(20.0), p(8.0)), 125_970.0);
        cerne(paire_de(Paire::Pgcd, p(756.0), p(441.0)), 63.0);
        cerne(paire_de(Paire::Pgcd, p(0.0), p(12.0)), 12.0);
        cerne(paire_de(Paire::Reste, p(-7.0), p(3.0)), 2.0);
    }
}
