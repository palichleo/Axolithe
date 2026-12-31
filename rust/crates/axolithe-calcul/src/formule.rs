//! Une formule, telle qu'elle a été comprise. C'est elle qui se calcule et c'est elle qui se dessine : ce que l'on voit est
//! toujours ce qui a été calculé.

use crate::nombre::Nombre;
use crate::unites::Unite;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Plus,
    Moins,
    Fois,
    Sur,
    Puissance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fonction {
    Racine,
    Absolu,
    Plancher,
    Plafond,
    Exponentielle,
    Logarithme,
    LogarithmeDecimal,
    Sinus,
    Cosinus,
    Tangente,
    ArcSinus,
    ArcCosinus,
    ArcTangente,
    Factorielle,
}

/// Deux nombres entiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paire {
    /// Combien de façons d'en choisir tant parmi tant.
    Combinaisons,
    Reste,
    Pgcd,
}

/// Ce qu'une liste ou une colonne donne en un seul nombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bilan {
    Somme,
    Moyenne,
    Mediane,
    Min,
    Max,
    Premier,
    Dernier,
    Compte,
}

/// Ce qui se fait le long d'une variable, d'un bout à l'autre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trajet {
    Somme,
    Aire,
    /// Où elle vaut zéro.
    Racine,
    Min,
    Max,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparaison {
    Egal,
    Different,
    Inferieur,
    InferieurOuEgal,
    Superieur,
    SuperieurOuEgal,
}

/// `x = 0..L` : ce qui varie, et ses deux bouts.
#[derive(Debug, Clone, PartialEq)]
pub struct Plage {
    pub variable: String,
    pub de: Expr,
    pub a: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Parcours {
    pub trajet: Trajet,
    pub corps: Expr,
    pub plage: Plage,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Nombre {
        valeur: Nombre,
        unite: Option<Box<Unite>>,
    },
    Pi,
    Nom(String),
    /// `T.i` : la ligne où l'on est, du tableau `T`.
    Cellule(String, String),
    /// `prev(T.R, C)` : la ligne d'avant ; à la première, `depart`.
    Avant {
        table: String,
        colonne: String,
        depart: Option<Box<Expr>>,
    },
    /// Une fonction de la feuille : `Mx(x)`.
    Appel(String, Box<Expr>),
    Fonction(Fonction, Box<Expr>),
    Paire(Paire, Box<Expr>, Box<Expr>),
    /// À tant de chiffres après la virgule, comptés dans l'unité de sa ligne.
    Arrondi {
        corps: Box<Expr>,
        chiffres: i32,
        unite: Option<Box<Unite>>,
    },
    Liste(Bilan, Vec<Expr>),
    /// `sum(T.i)` : sur toutes les lignes de `table`.
    Colonne {
        bilan: Bilan,
        table: String,
        corps: Box<Expr>,
    },
    /// `T.a[6]`, `T.s[12*y]` : `corps` à la ligne que le compteur numérote `rang` ; la sixième, quand les lignes ont un nom.
    Ligne {
        table: String,
        corps: Box<Expr>,
        rang: Box<Expr>,
    },
    Parcours(Box<Parcours>),
    /// La pente de `corps` le long de `variable`, là où elle est, ou en `en`.
    Pente {
        corps: Box<Expr>,
        variable: String,
        en: Option<Box<Expr>>,
    },
    Si(Box<Condition>, Box<Expr>, Box<Expr>),
    Oppose(Box<Expr>),
    Deux(Operation, Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Condition {
    Compare(Comparaison, Expr, Expr),
    Et(Box<Condition>, Box<Condition>),
    Ou(Box<Condition>, Box<Condition>),
    Non(Box<Condition>),
}

impl Condition {
    pub fn enfants<'a>(&'a self, voir: &mut dyn FnMut(&'a Expr)) {
        match self {
            Condition::Compare(_, a, b) => {
                voir(a);
                voir(b);
            }
            Condition::Et(a, b) | Condition::Ou(a, b) => {
                a.enfants(voir);
                b.enfants(voir);
            }
            Condition::Non(a) => a.enfants(voir),
        }
    }

    fn enfants_mut(&mut self, voir: &mut dyn FnMut(&mut Expr)) {
        match self {
            Condition::Compare(_, a, b) => {
                voir(a);
                voir(b);
            }
            Condition::Et(a, b) | Condition::Ou(a, b) => {
                a.enfants_mut(voir);
                b.enfants_mut(voir);
            }
            Condition::Non(a) => a.enfants_mut(voir),
        }
    }
}

impl Expr {
    pub fn entier(n: i64) -> Expr {
        Expr::Nombre {
            valeur: Nombre::entier(n),
            unite: None,
        }
    }

    /// Un nombre écrit seul (et son signe) : une donnée, que l'utilisateur peut changer.
    pub fn nombre_seul(&self) -> Option<Nombre> {
        match self {
            Expr::Nombre { valeur, unite: None } => Some(*valeur),
            Expr::Oppose(dedans) => dedans.nombre_seul().map(Nombre::oppose),
            Expr::Nombre { unite: Some(_), .. }
            | Expr::Pi
            | Expr::Nom(_)
            | Expr::Cellule(..)
            | Expr::Avant { .. }
            | Expr::Appel(..)
            | Expr::Fonction(..)
            | Expr::Paire(..)
            | Expr::Arrondi { .. }
            | Expr::Liste(..)
            | Expr::Colonne { .. }
            | Expr::Ligne { .. }
            | Expr::Parcours(_)
            | Expr::Pente { .. }
            | Expr::Si(..)
            | Expr::Deux(..) => None,
        }
    }

    /// Elle, puis tout ce qu'elle contient.
    pub fn visiter<'a>(&'a self, voir: &mut dyn FnMut(&'a Expr)) {
        voir(self);
        self.enfants(&mut |enfant| enfant.visiter(voir));
    }

    /// Ce qu'elle contient directement.
    pub fn enfants<'a>(&'a self, voir: &mut dyn FnMut(&'a Expr)) {
        match self {
            Expr::Nombre { .. } | Expr::Pi | Expr::Nom(_) | Expr::Cellule(..) => {}
            Expr::Avant { depart, .. } => depart.iter().for_each(|depart| voir(depart)),
            Expr::Appel(_, a) | Expr::Fonction(_, a) | Expr::Oppose(a) => voir(a),
            Expr::Colonne { corps, .. } | Expr::Arrondi { corps, .. } => voir(corps),
            Expr::Ligne { corps: a, rang: b, .. } | Expr::Paire(_, a, b) | Expr::Deux(_, a, b) => {
                voir(a);
                voir(b);
            }
            Expr::Liste(_, tous) => tous.iter().for_each(voir),
            Expr::Parcours(parcours) => {
                voir(&parcours.corps);
                voir(&parcours.plage.de);
                voir(&parcours.plage.a);
            }
            Expr::Pente { corps, en, .. } => {
                voir(corps);
                en.iter().for_each(|en| voir(en));
            }
            Expr::Si(condition, a, b) => {
                condition.enfants(voir);
                voir(a);
                voir(b);
            }
        }
    }

    /// Ce qu'elle contient directement, à changer.
    pub fn enfants_mut(&mut self, voir: &mut dyn FnMut(&mut Expr)) {
        match self {
            Expr::Nombre { .. } | Expr::Pi | Expr::Nom(_) | Expr::Cellule(..) => {}
            Expr::Avant { depart, .. } => depart.iter_mut().for_each(|depart| voir(depart)),
            Expr::Appel(_, a) | Expr::Fonction(_, a) | Expr::Oppose(a) => voir(a),
            Expr::Colonne { corps, .. } | Expr::Arrondi { corps, .. } => voir(corps),
            Expr::Ligne { corps: a, rang: b, .. } | Expr::Paire(_, a, b) | Expr::Deux(_, a, b) => {
                voir(a);
                voir(b);
            }
            Expr::Liste(_, tous) => tous.iter_mut().for_each(voir),
            Expr::Parcours(parcours) => {
                voir(&mut parcours.corps);
                voir(&mut parcours.plage.de);
                voir(&mut parcours.plage.a);
            }
            Expr::Pente { corps, en, .. } => {
                voir(corps);
                en.iter_mut().for_each(|en| voir(en));
            }
            Expr::Si(condition, a, b) => {
                condition.enfants_mut(voir);
                voir(a);
                voir(b);
            }
        }
    }

    /// Combien de formules y sont les unes dans les autres : `a + b + c` en a trois.
    pub fn profondeur(&self) -> usize {
        let mut enfants = Vec::new();
        self.enfants(&mut |enfant| enfants.push(enfant));
        1 + enfants.into_iter().map(Expr::profondeur).max().unwrap_or(0)
    }

    /// Elle contient une chose qui répond à `voulue`.
    pub fn contient(&self, voulue: impl Fn(&Expr) -> bool) -> bool {
        let mut trouvee = false;
        self.visiter(&mut |une| trouvee |= voulue(une));
        trouvee
    }

    /// Une route de plus qu'un simple calcul : une somme, une aire, un tableau, un maximum cherché, une pente.
    pub fn parcours(&self) -> Vec<&Expr> {
        let mut trouves = Vec::new();
        self.visiter(&mut |une| {
            if matches!(
                une,
                Expr::Parcours(_) | Expr::Colonne { .. } | Expr::Ligne { .. } | Expr::Pente { .. }
            ) {
                trouves.push(une);
            }
        });
        trouves
    }
}
