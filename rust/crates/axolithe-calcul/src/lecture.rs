//! Lire une formule. Le modèle écrit comme il parle : `×`, `²`, `≤`, `**`, `2L` passent ; ce qui a deux sens est refusé, avec
//! la façon de l'écrire.

use crate::fautes::Raison;
use crate::formule::{Bilan, Comparaison, Condition, Expr, Fonction, Operation, Paire, Parcours, Plage, Trajet};
use crate::nombre::Nombre;
use crate::unites::{self, Lecture, Unite};

/// Une formule plus longue, ou des parenthèses plus profondes, ne sont pas d'une feuille que l'on lit.
const SIGNES_MAX: usize = 600;
const PROFONDEUR_MAX: usize = 32;

#[derive(Debug, Clone, PartialEq)]
enum Signe {
    Nombre(Nombre),
    Mot(String),
    /// `[mm]`, juste après un nombre.
    Unite(String),
    Op(Operation),
    Compare(Comparaison),
    Ouvre,
    Ferme,
    Virgule,
    Jusqua,
    Et,
    Ou,
    Non,
}

fn illisible<T>(dit: impl Into<String>) -> Result<T, Raison> {
    Err(Raison::Illisible(dit.into()))
}

pub fn est_debut_de_nom(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn est_dans_un_nom(c: char) -> bool {
    (c.is_alphanumeric() && en_l_air(c).is_none()) || c == '_'
}

/// Un exposant en l'air : `²`.
fn en_l_air(c: char) -> Option<i64> {
    let rang = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹']
        .iter()
        .position(|e| *e == c)?;
    i64::try_from(rang).ok()
}

/// `texte` est un nom que l'on peut donner à une grandeur.
pub fn est_un_nom(texte: &str) -> bool {
    texte.chars().next().is_some_and(est_debut_de_nom) && texte.chars().all(est_dans_un_nom)
}

/// Les mots que la feuille garde pour elle.
pub fn est_reserve(nom: &str) -> bool {
    matches!(nom, "pi" | "π" | "and" | "or" | "not" | "if" | "prev") || fonction(nom).is_some() || groupe(nom).is_some()
}

fn fonction(nom: &str) -> Option<Fonction> {
    Some(match nom {
        "sqrt" => Fonction::Racine,
        "abs" => Fonction::Absolu,
        "floor" => Fonction::Plancher,
        "ceil" => Fonction::Plafond,
        "exp" => Fonction::Exponentielle,
        "ln" => Fonction::Logarithme,
        "log10" => Fonction::LogarithmeDecimal,
        "sin" => Fonction::Sinus,
        "cos" => Fonction::Cosinus,
        "tan" => Fonction::Tangente,
        "asin" | "arcsin" => Fonction::ArcSinus,
        "acos" | "arccos" => Fonction::ArcCosinus,
        "atan" | "arctan" => Fonction::ArcTangente,
        "factorial" => Fonction::Factorielle,
        _ => return None,
    })
}

/// Les fonctions qui prennent plusieurs choses.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Groupe {
    Bilan(Bilan),
    Aire,
    Racine,
    Pente,
    Arrondi,
    Paire(Paire),
}

fn groupe(nom: &str) -> Option<Groupe> {
    Some(match nom {
        "sum" => Groupe::Bilan(Bilan::Somme),
        "mean" | "average" => Groupe::Bilan(Bilan::Moyenne),
        "median" => Groupe::Bilan(Bilan::Mediane),
        "min" => Groupe::Bilan(Bilan::Min),
        "max" => Groupe::Bilan(Bilan::Max),
        "first" => Groupe::Bilan(Bilan::Premier),
        "last" => Groupe::Bilan(Bilan::Dernier),
        "count" => Groupe::Bilan(Bilan::Compte),
        "integral" => Groupe::Aire,
        "root" => Groupe::Racine,
        "deriv" => Groupe::Pente,
        "round" => Groupe::Arrondi,
        "comb" => Groupe::Paire(Paire::Combinaisons),
        "mod" => Groupe::Paire(Paire::Reste),
        "gcd" => Groupe::Paire(Paire::Pgcd),
        _ => return None,
    })
}

/// Découpe le texte en signes.
fn decouper(texte: &str) -> Result<Vec<Signe>, Raison> {
    let lettres: Vec<char> = texte.chars().collect();
    if lettres.len() > SIGNES_MAX {
        return illisible(format!(
            "the formula is too long (at most {SIGNES_MAX} characters): split it in steps"
        ));
    }
    let voir = |rang: usize| lettres.get(rang).copied().unwrap_or('\0');
    // Chaque parenthèse ouverte : celle d'une fonction, où une virgule sépare, ou non.
    let (mut signes, mut ici, mut ouvertes) = (Vec::new(), 0, Vec::new());
    while ici < lettres.len() {
        let c = lettres[ici];
        let suite = voir(ici + 1);
        // « 2L », « 2(x + 1) » : un nombre collé à ce qui le suit le multiplie. Derrière une barre, « 1/2L » aurait deux sens ;
        // détaché, « 20 mm » serait une unité.
        let colle = ici > 0 && !lettres[ici - 1].is_whitespace() && matches!(signes.last(), Some(Signe::Nombre(_)));
        if colle && (est_debut_de_nom(c) || matches!(c, '(' | '√')) {
            if matches!(
                signes.iter().rev().nth(1),
                Some(Signe::Op(Operation::Sur | Operation::Puissance))
            ) {
                return illisible("write the * between a number and what follows it");
            }
            signes.push(Signe::Op(Operation::Fois));
        }
        if c.is_whitespace() {
            ici += 1;
            continue;
        }
        if c.is_ascii_digit() || c == '.' && suite.is_ascii_digit() {
            let (nombre, fin) = un_nombre(&lettres, ici, ouvertes.last() == Some(&true))?;
            signes.push(Signe::Nombre(nombre));
            ici = fin;
            continue;
        }
        if est_debut_de_nom(c) && c != 'π' {
            let debut = ici;
            while est_dans_un_nom(voir(ici)) {
                ici += 1;
            }
            // Une colonne : `T.i`, sans blanc.
            if voir(ici) == '.' && est_debut_de_nom(voir(ici + 1)) {
                ici += 1;
                while est_dans_un_nom(voir(ici)) {
                    ici += 1;
                }
            }
            let mot: String = lettres[debut..ici].iter().collect();
            signes.push(match mot.as_str() {
                "and" => Signe::Et,
                "or" => Signe::Ou,
                "not" => Signe::Non,
                _ => Signe::Mot(mot),
            });
            continue;
        }
        if let Some(exposant) = en_l_air(c) {
            signes.push(Signe::Op(Operation::Puissance));
            signes.push(Signe::Nombre(Nombre::entier(exposant)));
            ici += 1;
            continue;
        }
        if c == '[' {
            let Some(fin) = lettres[ici..].iter().position(|c| *c == ']') else {
                return illisible("a [ is never closed");
            };
            signes.push(Signe::Unite(lettres[ici + 1..ici + fin].iter().collect()));
            ici += fin + 1;
            continue;
        }
        let (signe, large) = match (c, suite) {
            ('*', '*') => (Signe::Op(Operation::Puissance), 2),
            ('*' | '×' | '·' | '⋅', _) => (Signe::Op(Operation::Fois), 1),
            ('/' | '÷', _) => (Signe::Op(Operation::Sur), 1),
            ('+', _) => (Signe::Op(Operation::Plus), 1),
            ('-' | '−' | '–', _) => (Signe::Op(Operation::Moins), 1),
            ('^', _) => (Signe::Op(Operation::Puissance), 1),
            ('.', '.') => (Signe::Jusqua, if voir(ici + 2) == '.' { 3 } else { 2 }),
            ('…', _) => (Signe::Jusqua, 1),
            ('<', '=') => (Signe::Compare(Comparaison::InferieurOuEgal), 2),
            ('>', '=') => (Signe::Compare(Comparaison::SuperieurOuEgal), 2),
            ('≤', _) => (Signe::Compare(Comparaison::InferieurOuEgal), 1),
            ('≥', _) => (Signe::Compare(Comparaison::SuperieurOuEgal), 1),
            ('!', '=') | ('<', '>') => (Signe::Compare(Comparaison::Different), 2),
            ('≠', _) => (Signe::Compare(Comparaison::Different), 1),
            ('<', _) => (Signe::Compare(Comparaison::Inferieur), 1),
            ('>', _) => (Signe::Compare(Comparaison::Superieur), 1),
            ('=', '=') => (Signe::Compare(Comparaison::Egal), 2),
            ('=', _) => (Signe::Compare(Comparaison::Egal), 1),
            ('&', '&') => (Signe::Et, 2),
            ('(', _) => (Signe::Ouvre, 1),
            (')', _) => (Signe::Ferme, 1),
            (',' | ';', _) => (Signe::Virgule, 1),
            ('π', _) => (Signe::Mot("pi".into()), 1),
            ('√', _) => (Signe::Mot("sqrt".into()), 1),
            ('%', _) => (Signe::Unite("%".into()), 1),
            ('\\' | '$' | '{' | '}', _) => {
                return illisible("write plain text, not LaTeX: q*L^2/8, sqrt(x), a/b");
            }
            _ => return illisible(format!("\"{c}\" means nothing in a formula")),
        };
        match signe {
            Signe::Ouvre => ouvertes.push(matches!(signes.last(), Some(Signe::Mot(_)))),
            Signe::Ferme => {
                ouvertes.pop();
            }
            Signe::Nombre(_)
            | Signe::Mot(_)
            | Signe::Unite(_)
            | Signe::Op(_)
            | Signe::Compare(_)
            | Signe::Virgule
            | Signe::Jusqua
            | Signe::Et
            | Signe::Ou
            | Signe::Non => {}
        }
        signes.push(signe);
        ici += large;
    }
    Ok(signes)
}

/// Le nombre qui commence là, et où il finit. `dedans` : entre des parenthèses, une virgule sépare.
fn un_nombre(lettres: &[char], debut: usize, dedans: bool) -> Result<(Nombre, usize), Raison> {
    let voir = |rang: usize| lettres.get(rang).copied().unwrap_or('\0');
    let chiffres = |mut rang: usize| {
        while voir(rang).is_ascii_digit() {
            rang += 1;
        }
        rang
    };
    let mut fin = chiffres(debut);
    // « Q/0,93 » : hors d'une parenthèse, une virgule collée à ses chiffres n'a pas d'autre sens.
    if voir(fin) == ',' && voir(fin + 1).is_ascii_digit() && !dedans {
        fin = chiffres(fin + 1);
    }
    // (« 1..n » : deux points, pas une virgule.)
    if voir(fin) == '.' && voir(fin + 1) != '.' {
        fin = chiffres(fin + 1);
    }
    let exposant = usize::from(matches!(voir(fin + 1), '-' | '+'));
    if matches!(voir(fin), 'e' | 'E') && voir(fin + 1 + exposant).is_ascii_digit() {
        fin = chiffres(fin + 1 + exposant);
    }
    let dit: String = lettres[debut..fin]
        .iter()
        .map(|c| if *c == ',' { '.' } else { *c })
        .collect();
    if voir(fin).is_whitespace() && dit.len() <= 3 && !dit.contains('.') {
        let apres: String = lettres[fin + 1..].iter().take_while(|c| c.is_ascii_digit()).collect();
        if apres.len() == 3 {
            return illisible(format!("write {dit}{apres} without a space"));
        }
    }
    match Nombre::lu(&dit.replace('+', "")) {
        Some(nombre) => Ok((nombre, fin)),
        None => illisible(format!("{dit} is not a number this worksheet can hold")),
    }
}

enum Chose {
    Expr(Expr),
    Condition(Condition),
}

impl Chose {
    fn en_condition(self) -> Result<Condition, Raison> {
        match self {
            Chose::Condition(condition) => Ok(condition),
            Chose::Expr(_) => illisible("a condition needs a comparison, like a > b"),
        }
    }
}

/// Ce qu'une fonction a reçu, l'un après l'autre.
enum Recu {
    Expr(Expr),
    /// `x = 0..L`.
    Plage(Plage),
    /// `x = 3`, ou une condition.
    Condition(Condition),
}

struct Lecteur<'a> {
    signes: &'a [Signe],
    ici: usize,
    profondeur: usize,
    lecture: Lecture,
    /// L'unité de la ligne : c'est en elle que `round` compte les chiffres.
    ligne: Option<&'a Unite>,
    /// Un nombre entre parenthèses, déjà lu : le prochain à prendre.
    tenue: Option<Expr>,
}

impl Lecteur<'_> {
    fn voir(&self) -> Option<&Signe> {
        self.signes.get(self.ici)
    }

    fn prendre(&mut self, voulu: &Signe) -> bool {
        let la = self.voir() == Some(voulu);
        self.ici += usize::from(la);
        la
    }

    fn fermer(&mut self) -> Result<(), Raison> {
        if self.prendre(&Signe::Ferme) {
            Ok(())
        } else {
            illisible("a ( is never closed")
        }
    }

    fn descendre(&mut self) -> Result<(), Raison> {
        self.profondeur += 1;
        if self.profondeur > PROFONDEUR_MAX {
            return illisible("the formula is too deep: split it in steps");
        }
        Ok(())
    }

    /// Un nombre ou une condition : on ne le sait qu'en avançant, et on n'y revient jamais (chaque signe n'est lu qu'une fois).
    fn chose(&mut self) -> Result<Chose, Raison> {
        self.descendre()?;
        let mut gauche = self.chose_et()?;
        while self.prendre(&Signe::Ou) {
            let (a, b) = (gauche.en_condition()?, self.chose_et()?.en_condition()?);
            gauche = Chose::Condition(Condition::Ou(Box::new(a), Box::new(b)));
        }
        self.profondeur -= 1;
        Ok(gauche)
    }

    fn chose_et(&mut self) -> Result<Chose, Raison> {
        let mut gauche = self.chose_simple()?;
        while self.prendre(&Signe::Et) {
            let (a, b) = (gauche.en_condition()?, self.chose_simple()?.en_condition()?);
            gauche = Chose::Condition(Condition::Et(Box::new(a), Box::new(b)));
        }
        Ok(gauche)
    }

    fn chose_simple(&mut self) -> Result<Chose, Raison> {
        if self.prendre(&Signe::Non) {
            self.descendre()?;
            let dedans = self.chose_simple()?.en_condition()?;
            self.profondeur -= 1;
            return Ok(Chose::Condition(Condition::Non(Box::new(dedans))));
        }
        if self.prendre(&Signe::Ouvre) {
            let dedans = self.chose()?;
            self.fermer()?;
            match dedans {
                Chose::Condition(_) => return Ok(dedans),
                // Le début d'un nombre plus long : `(a + b)*c > d`.
                Chose::Expr(expr) => self.tenue = Some(expr),
            }
        }
        let gauche = self.somme()?;
        let Some(Signe::Compare(comparaison)) = self.voir().cloned() else {
            return Ok(Chose::Expr(gauche));
        };
        self.ici += 1;
        Ok(Chose::Condition(Condition::Compare(comparaison, gauche, self.somme()?)))
    }

    fn somme(&mut self) -> Result<Expr, Raison> {
        self.descendre()?;
        let mut gauche = self.produit()?;
        while let Some(Signe::Op(operation @ (Operation::Plus | Operation::Moins))) = self.voir().cloned() {
            self.ici += 1;
            gauche = Expr::Deux(operation, Box::new(gauche), Box::new(self.produit()?));
        }
        self.profondeur -= 1;
        // (Une longue suite de « + » est profonde sans parenthèses. Le calcul s'y enfonce autant : bornée, elle ne l'arrête pas.)
        if self.profondeur == 0 && gauche.profondeur() > PROFONDEUR_MAX {
            return illisible("the formula is too long: split it in steps");
        }
        Ok(gauche)
    }

    fn produit(&mut self) -> Result<Expr, Raison> {
        let mut gauche = self.signee()?;
        loop {
            match self.voir().cloned() {
                Some(Signe::Op(operation @ (Operation::Fois | Operation::Sur))) => {
                    self.ici += 1;
                    gauche = Expr::Deux(operation, Box::new(gauche), Box::new(self.signee()?));
                }
                _ => return Ok(gauche),
            }
        }
    }

    fn signee(&mut self) -> Result<Expr, Raison> {
        if self.tenue.is_some() {
            return self.puissance();
        }
        if self.prendre(&Signe::Op(Operation::Moins)) {
            self.descendre()?;
            let dedans = self.signee()?;
            self.profondeur -= 1;
            return Ok(Expr::Oppose(Box::new(dedans)));
        }
        if self.prendre(&Signe::Op(Operation::Plus)) {
            return self.signee();
        }
        self.puissance()
    }

    fn puissance(&mut self) -> Result<Expr, Raison> {
        let base = self.simple()?;
        if !self.prendre(&Signe::Op(Operation::Puissance)) {
            return Ok(base);
        }
        self.descendre()?;
        // `2^-n` ; et `a^b^c` se lit de droite à gauche.
        let exposant = if self.prendre(&Signe::Op(Operation::Moins)) {
            Expr::Oppose(Box::new(self.puissance()?))
        } else {
            self.puissance()?
        };
        self.profondeur -= 1;
        Ok(Expr::Deux(Operation::Puissance, Box::new(base), Box::new(exposant)))
    }

    fn simple(&mut self) -> Result<Expr, Raison> {
        if let Some(tenue) = self.tenue.take() {
            return Ok(tenue);
        }
        let Some(signe) = self.voir().cloned() else {
            return illisible("the formula stops too early");
        };
        self.ici += 1;
        match signe {
            Signe::Nombre(valeur) => {
                let Some(Signe::Unite(unite)) = self.voir().cloned() else {
                    return Ok(Expr::Nombre { valeur, unite: None });
                };
                self.ici += 1;
                let unite = Some(Box::new(unites::lue(&unite, self.lecture)?));
                Ok(Expr::Nombre { valeur, unite })
            }
            Signe::Ouvre => {
                let dedans = self.somme()?;
                self.fermer()?;
                Ok(dedans)
            }
            Signe::Mot(mot) => self.mot(&mot),
            Signe::Unite(unite) => illisible(format!("[{unite}] must follow a number, like 20 [{unite}]")),
            Signe::Op(_) => illisible("two operators in a row, or one too many"),
            Signe::Compare(_) => illisible("a comparison only goes in if(a > b, c, d) or in a limit line"),
            Signe::Ferme => illisible("a ) too many, or nothing before it"),
            Signe::Virgule => illisible("a comma out of place"),
            Signe::Jusqua => illisible(".. goes in a range, like x = 0..L"),
            Signe::Et | Signe::Ou | Signe::Non => illisible("and, or, not only go in if(...)"),
        }
    }

    fn mot(&mut self, mot: &str) -> Result<Expr, Raison> {
        if mot == "pi" {
            return Ok(Expr::Pi);
        }
        let appelee = self.voir() == Some(&Signe::Ouvre);
        if let Some((table, colonne)) = mot.split_once('.') {
            let cellule = Expr::Cellule(table.to_owned(), colonne.to_owned());
            return Ok(match self.un_rang()? {
                Some(rang) => Expr::Ligne {
                    table: table.to_owned(),
                    corps: Box::new(cellule),
                    rang: Box::new(rang),
                },
                None => cellule,
            });
        }
        if !appelee {
            return if est_reserve(mot) {
                illisible(format!("{mot} is a function: write {mot}(...)"))
            } else {
                Ok(Expr::Nom(mot.to_owned()))
            };
        }
        // « 20*log(H) » : des décibels, le logarithme décimal.
        let decibels = mot == "log"
            && self.ici >= 3
            && self.signes[self.ici - 2] == Signe::Op(Operation::Fois)
            && matches!(&self.signes[self.ici - 3], Signe::Nombre(n) if [10.0, 20.0].contains(&n.valeur()));
        self.ici += 1;
        self.descendre()?;
        let recus = self.recus()?;
        self.profondeur -= 1;
        self.appel(if decibels { "log10" } else { mot }, recus)
    }

    /// `[6]`, `(6)` ou `[12*y]`, juste après une colonne : une seule de ses lignes.
    fn un_rang(&mut self) -> Result<Option<Expr>, Raison> {
        if self.prendre(&Signe::Ouvre) {
            let rang = self.somme()?;
            self.fermer()?;
            return Ok(Some(rang));
        }
        // (« T.a [m] » : une unité de trop, qui se dit.)
        let Some(Signe::Unite(dite)) = self.voir().cloned() else {
            return Ok(None);
        };
        let rang = formule(&dite, self.lecture, None)
            .ok()
            .filter(|_| dite.trim().parse::<i64>().is_ok() || unites::lue(&dite, self.lecture).is_err());
        self.ici += usize::from(rang.is_some());
        Ok(rang)
    }

    /// Ce qui est entre les parenthèses d'une fonction, la première déjà passée.
    fn recus(&mut self) -> Result<Vec<Recu>, Raison> {
        let mut recus = Vec::new();
        if self.prendre(&Signe::Ferme) {
            return Ok(recus);
        }
        loop {
            recus.push(self.recu()?);
            if !self.prendre(&Signe::Virgule) {
                self.fermer()?;
                return Ok(recus);
            }
        }
    }

    fn recu(&mut self) -> Result<Recu, Raison> {
        match self.chose()? {
            Chose::Condition(Condition::Compare(Comparaison::Egal, Expr::Nom(variable), de))
                if self.prendre(&Signe::Jusqua) =>
            {
                Ok(Recu::Plage(Plage {
                    variable,
                    de,
                    a: self.somme()?,
                }))
            }
            Chose::Condition(condition) => Ok(Recu::Condition(condition)),
            Chose::Expr(_) if self.voir() == Some(&Signe::Jusqua) => {
                illisible("name what varies in the range, like x = 0..L")
            }
            Chose::Expr(expr) => Ok(Recu::Expr(expr)),
        }
    }

    fn appel(&self, nom: &str, recus: Vec<Recu>) -> Result<Expr, Raison> {
        if nom == "if" {
            let mut recus = recus.into_iter();
            return match (recus.next(), recus.next(), recus.next(), recus.next()) {
                (Some(Recu::Condition(condition)), Some(Recu::Expr(a)), Some(Recu::Expr(b)), None) => {
                    Ok(Expr::Si(Box::new(condition), Box::new(a), Box::new(b)))
                }
                _ => illisible("write if(a > b, value when true, value when false)"),
            };
        }
        if nom == "prev" {
            let mut recus = recus.into_iter();
            return match (recus.next(), recus.next(), recus.next()) {
                (Some(Recu::Expr(Expr::Cellule(table, colonne))), None, None) => Ok(Expr::Avant {
                    table,
                    colonne,
                    depart: None,
                }),
                (Some(Recu::Expr(Expr::Cellule(table, colonne))), Some(Recu::Expr(depart)), None) => Ok(Expr::Avant {
                    table,
                    colonne,
                    depart: Some(Box::new(depart)),
                }),
                _ => illisible(
                    "write prev(T.a, start): the row before in column T.a, and its value before the first row",
                ),
            };
        }
        if nom == "log" {
            return illisible("log has two meanings: write ln(x) or log10(x)");
        }
        if let Some(fonction) = fonction(nom) {
            return match <[Recu; 1]>::try_from(recus) {
                Ok([Recu::Expr(a)]) => Ok(Expr::Fonction(fonction, Box::new(a))),
                _ => illisible(format!("{nom} takes one value: {nom}(x)")),
            };
        }
        match groupe(nom) {
            Some(groupe) => self.groupe(nom, groupe, recus),
            None => match <[Recu; 1]>::try_from(recus) {
                Ok([Recu::Expr(a)]) => Ok(Expr::Appel(nom.to_owned(), Box::new(a))),
                _ => illisible(format!("{nom} takes one value: {nom}(x)")),
            },
        }
    }

    fn groupe(&self, nom: &str, groupe: Groupe, recus: Vec<Recu>) -> Result<Expr, Raison> {
        // `sum(f, k = 1..n)`, ou `sum(f, k, 1, n)` ; `root(a = b, x = 0..9)` cherche où a - b s'annule.
        let bornee = matches!(recus.last(), Some(Recu::Plage(_)));
        let trajet = match groupe {
            Groupe::Bilan(Bilan::Somme) => Some(Trajet::Somme),
            Groupe::Bilan(Bilan::Max) => bornee.then_some(Trajet::Max),
            Groupe::Bilan(Bilan::Min) => bornee.then_some(Trajet::Min),
            Groupe::Aire => Some(Trajet::Aire),
            Groupe::Racine => Some(Trajet::Racine),
            Groupe::Bilan(Bilan::Moyenne | Bilan::Mediane | Bilan::Premier | Bilan::Dernier | Bilan::Compte)
            | Groupe::Pente
            | Groupe::Arrondi
            | Groupe::Paire(_) => None,
        };
        // (`sum(a, b, c, d)` : quatre choses à additionner, rien n'y varie.)
        let quatre = matches!(recus.as_slice(), [Recu::Expr(corps), Recu::Expr(Expr::Nom(variable)), _, _]
            if corps.contient(|une| matches!(une, Expr::Nom(nom) if nom == variable)));
        if let Some(trajet) = trajet
            && (bornee || quatre)
        {
            let mut recus = recus.into_iter();
            let corps = match recus.next() {
                Some(Recu::Expr(corps)) => corps,
                Some(Recu::Condition(Condition::Compare(Comparaison::Egal, a, b))) if trajet == Trajet::Racine => {
                    Expr::Deux(Operation::Moins, Box::new(a), Box::new(b))
                }
                Some(Recu::Condition(_) | Recu::Plage(_)) | None => {
                    return illisible(format!("write {nom}(formula, x = a..b)"));
                }
            };
            let plage = match (recus.next(), recus.next(), recus.next(), recus.next()) {
                (Some(Recu::Plage(plage)), None, None, None) => plage,
                (Some(Recu::Expr(Expr::Nom(variable))), Some(Recu::Expr(de)), Some(Recu::Expr(a)), None) => {
                    Plage { variable, de, a }
                }
                _ => return illisible(format!("write {nom}(formula, x = a..b)")),
            };
            return Ok(Expr::Parcours(Box::new(Parcours { trajet, corps, plage })));
        }
        match groupe {
            Groupe::Aire | Groupe::Racine => illisible(format!("write {nom}(formula, x = a..b)")),
            Groupe::Pente => {
                let mut recus = recus.into_iter();
                let (variable, en, corps) = match (recus.next(), recus.next(), recus.next()) {
                    (Some(Recu::Expr(corps)), Some(Recu::Expr(Expr::Nom(variable))), None) => (variable, None, corps),
                    (
                        Some(Recu::Expr(corps)),
                        Some(Recu::Condition(Condition::Compare(Comparaison::Egal, Expr::Nom(variable), en))),
                        None,
                    ) => (variable, Some(Box::new(en)), corps),
                    _ => return illisible("write deriv(formula, x) or deriv(formula, x = 3)"),
                };
                let corps = Box::new(corps);
                Ok(Expr::Pente { corps, variable, en })
            }
            Groupe::Arrondi => {
                let mut recus = recus.into_iter();
                let (corps, chiffres) = match (recus.next(), recus.next(), recus.next()) {
                    (Some(Recu::Expr(corps)), None, None) => (corps, Some(0)),
                    (Some(Recu::Expr(corps)), Some(Recu::Expr(chiffres)), None) => {
                        let entier = chiffres.nombre_seul().and_then(Nombre::en_entier);
                        (corps, entier.and_then(|n| i32::try_from(n).ok()))
                    }
                    _ => return illisible("write round(x, 2)"),
                };
                match chiffres.filter(|n| (-12..=12).contains(n)) {
                    Some(chiffres) => Ok(Expr::Arrondi {
                        corps: Box::new(corps),
                        chiffres,
                        unite: self.ligne.cloned().map(Box::new),
                    }),
                    None => illisible("write round(x, 2): the second value is a whole number of decimals"),
                }
            }
            Groupe::Paire(paire) => match <[Recu; 2]>::try_from(recus) {
                Ok([Recu::Expr(a), Recu::Expr(b)]) => Ok(Expr::Paire(paire, Box::new(a), Box::new(b))),
                _ => illisible(format!("{nom} takes two values: {nom}(a, b)")),
            },
            Groupe::Bilan(bilan) => {
                let mut tous = Vec::new();
                for recu in recus {
                    match recu {
                        Recu::Expr(expr) => tous.push(expr),
                        Recu::Condition(_) | Recu::Plage(_) => {
                            return illisible(format!("write {nom}(a, b) or {nom}(T.a)"));
                        }
                    }
                }
                self.bilan(nom, bilan, tous)
            }
        }
    }

    fn bilan(&self, nom: &str, bilan: Bilan, mut tous: Vec<Expr>) -> Result<Expr, Raison> {
        // Seule entre les parenthèses, une formule qui a une colonne se fait sur toutes ses lignes.
        if tous.len() == 1 {
            let mut table = None;
            tous[0].visiter(&mut |une| {
                if let Expr::Cellule(sienne, _) = une {
                    table.get_or_insert_with(|| sienne.clone());
                }
            });
            if let Some(table) = table {
                let corps = Box::new(tous.remove(0));
                return Ok(Expr::Colonne { bilan, table, corps });
            }
        }
        match bilan {
            Bilan::Premier | Bilan::Dernier | Bilan::Compte => illisible(format!("{nom} reads a column: {nom}(T.a)")),
            Bilan::Somme | Bilan::Moyenne | Bilan::Mediane | Bilan::Min | Bilan::Max => {
                if tous.is_empty() {
                    illisible(format!("{nom} needs something: {nom}(a, b)"))
                } else {
                    Ok(Expr::Liste(bilan, tous))
                }
            }
        }
    }
}

fn avec<T>(
    texte: &str,
    lecture: Lecture,
    ligne: Option<&Unite>,
    lire: impl FnOnce(&mut Lecteur) -> Result<T, Raison>,
) -> Result<T, Raison> {
    let signes = decouper(texte)?;
    if signes.is_empty() {
        return illisible("nothing after the =");
    }
    let mut lecteur = Lecteur {
        signes: &signes,
        ici: 0,
        profondeur: 0,
        lecture,
        ligne,
        tenue: None,
    };
    let lue = lire(&mut lecteur)?;
    match lecteur.voir() {
        None => Ok(lue),
        Some(Signe::Mot(mot)) => illisible(format!(
            "write the operator before {mot}, like a*{mot}, or [{mot}] if it is a unit"
        )),
        Some(Signe::Ouvre) => illisible("write the operator before (, like a*(b + c)"),
        Some(Signe::Unite(unite)) => illisible(format!("[{unite}] must follow a number, or go right after the name")),
        Some(Signe::Compare(_)) => illisible("one = only; a comparison goes in if(a > b, c, d) or in a limit line"),
        Some(Signe::Virgule) => illisible("a comma out of place; for decimals write a point"),
        Some(Signe::Nombre(_) | Signe::Op(_) | Signe::Ferme | Signe::Jusqua | Signe::Et | Signe::Ou | Signe::Non) => {
            illisible("something is left after the end of the formula")
        }
    }
}

/// Une formule entière ; `ligne` : l'unité de sa ligne.
pub fn formule(texte: &str, lecture: Lecture, ligne: Option<&Unite>) -> Result<Expr, Raison> {
    avec(texte, lecture, ligne, |lecteur| lecteur.somme())
}

/// Deux formules et le signe entre elles : `f <= L/300`, `C = sum(…)`.
pub fn comparaison(texte: &str, lecture: Lecture) -> Result<(Expr, Comparaison, Expr), Raison> {
    avec(texte, lecture, None, |lecteur| {
        let gauche = lecteur.somme()?;
        let Some(Signe::Compare(comparaison)) = lecteur.voir().cloned() else {
            return illisible("compare two things, like a = b or a <= b");
        };
        lecteur.ici += 1;
        Ok((gauche, comparaison, lecteur.somme()?))
    })
}

/// `f(x), x = 0..L` : ce qui se trace, sa variable et ses bouts ; sans étendue, une colonne.
pub fn trace(texte: &str, lecture: Lecture) -> Result<(Expr, Option<Plage>), Raison> {
    avec(texte, lecture, None, |lecteur| {
        let corps = lecteur.somme()?;
        if !lecteur.prendre(&Signe::Virgule) {
            return Ok((corps, None));
        }
        match lecteur.recu()? {
            Recu::Plage(plage) => Ok((corps, Some(plage))),
            Recu::Expr(_) | Recu::Condition(_) => illisible("write curve f(x), x = 0..L, one curve per line"),
        }
    })
}

/// `k = 1..n` : la variable, et ses bouts.
pub fn plage(texte: &str, lecture: Lecture) -> Result<Plage, Raison> {
    avec(texte, lecture, None, |lecteur| match lecteur.recu()? {
        Recu::Plage(plage) => Ok(plage),
        Recu::Expr(_) | Recu::Condition(_) => illisible("write k = 1..n"),
    })
}

#[cfg(test)]
#[path = "lecture/essais.rs"]
mod essais;
