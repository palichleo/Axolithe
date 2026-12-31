//! Une formule en LaTeX, pour la page. Le modèle n'en écrit pas : ce qui se dessine est ce qui a été compris et calculé.

use crate::fautes::Cle;
use crate::formule::{Bilan, Comparaison, Condition, Expr, Fonction, Operation, Paire, Parcours, Plage, Trajet};
use crate::nombre::Nombre;

/// Ce que le dessin demande autour de lui.
pub struct Dessin<'a> {
    /// Le libellé d'une colonne : `T.i` se lit « Intérêts ».
    pub colonne: &'a dyn Fn(&str, &str) -> String,
    /// Une ligne d'un tableau : son nom, ou son numéro.
    pub rang: &'a dyn Fn(&str, i64) -> String,
    /// La valeur à mettre à la place d'un nom, en LaTeX ; rien : son symbole.
    pub valeur: Option<Valeurs<'a>>,
}

pub type Valeurs<'a> = &'a dyn Fn(&Cle) -> Option<String>;

/// Ce qu'il faut entourer de parenthèses quand on le combine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Force {
    Somme,
    Produit,
    Puissance,
    Seul,
}

struct Trace {
    tex: String,
    force: Force,
}

impl Trace {
    fn seule(tex: impl Into<String>) -> Trace {
        Trace {
            tex: tex.into(),
            force: Force::Seul,
        }
    }

    fn au_moins(self, force: Force) -> String {
        if self.force < force {
            entoure(&self.tex)
        } else {
            self.tex
        }
    }
}

fn entoure(tex: &str) -> String {
    format!("\\left({tex}\\right)")
}

/// Un nombre exact, en français : `15{,}42`, `220\,000`.
pub fn nombre(texte: &str) -> String {
    texte
        .replace(',', "{,}")
        .replace(['\u{202f}', '\u{a0}'], "\\,")
        .replace('−', "-")
        .replace(" × 10", "\\cdot 10")
}

fn donnee(valeur: Nombre) -> String {
    nombre(&crate::ecrire::donnee(valeur))
}

/// Des mots dans une formule.
pub fn mots(texte: &str) -> String {
    let mut dit = String::from("\\text{");
    for c in texte.chars() {
        match c {
            '\\' | '{' | '}' | '^' | '~' => dit.push(' '),
            '%' | '&' | '#' | '_' | '$' => {
                dit.push('\\');
                dit.push(c);
            }
            _ => dit.push(c),
        }
    }
    dit.push('}');
    dit
}

const GRECQUES: [(&str, char); 24] = [
    ("alpha", 'α'),
    ("beta", 'β'),
    ("gamma", 'γ'),
    ("delta", 'δ'),
    ("epsilon", 'ε'),
    ("zeta", 'ζ'),
    ("eta", 'η'),
    ("theta", 'θ'),
    ("kappa", 'κ'),
    ("lambda", 'λ'),
    ("mu", 'μ'),
    ("nu", 'ν'),
    ("xi", 'ξ'),
    ("rho", 'ρ'),
    ("sigma", 'σ'),
    ("tau", 'τ'),
    ("phi", 'φ'),
    ("chi", 'χ'),
    ("psi", 'ψ'),
    ("omega", 'ω'),
    ("Delta", 'Δ'),
    ("Sigma", 'Σ'),
    ("Phi", 'Φ'),
    ("Omega", 'Ω'),
];

fn lettre(nom: &str) -> Option<String> {
    let mut lettres = nom.chars();
    let (premiere, reste) = (lettres.next()?, lettres.next());
    if let Some((grecque, _)) = GRECQUES
        .iter()
        .find(|(grecque, signe)| *grecque == nom || reste.is_none() && *signe == premiere)
    {
        return Some(format!("\\{grecque} "));
    }
    (reste.is_none() && premiere.is_ascii_alphabetic()).then(|| nom.to_owned())
}

/// Le symbole d'un nom (`Mx` : M indice x, `sigma_max`, `rho`) ; rien quand c'est un mot (`taux`).
pub fn symbole(nom: &str) -> Option<String> {
    if let Some(seule) = lettre(nom) {
        return Some(seule);
    }
    if let Some((base, indice)) = nom.split_once('_') {
        let indice = lettre(indice).unwrap_or_else(|| mots(&indice.replace('_', " ")));
        return Some(format!("{}_{{{indice}}}", symbole(base)?));
    }
    // `x1`, `rho2` : le nombre est un indice ; `Mx`, `Vy` : la seconde lettre aussi.
    let chiffres = nom.trim_end_matches(|c: char| c.is_ascii_digit());
    if chiffres.len() < nom.len() {
        return Some(format!("{}_{{{}}}", symbole(chiffres)?, &nom[chiffres.len()..]));
    }
    let deux: Vec<char> = nom.chars().collect();
    match deux[..] {
        [a, b] if a.is_ascii_uppercase() && b.is_ascii_lowercase() => Some(format!("{a}_{{{b}}}")),
        [a, b] if a.is_ascii_alphabetic() && b.is_ascii_uppercase() => Some(nom.to_owned()),
        _ => None,
    }
}

fn nomme(nom: &str) -> Trace {
    Trace::seule(symbole(nom).unwrap_or_else(|| mots(nom)))
}

pub fn comparaison(signe: Comparaison) -> &'static str {
    match signe {
        Comparaison::Egal => "=",
        Comparaison::Different => "\\ne ",
        Comparaison::Inferieur => "<",
        Comparaison::InferieurOuEgal => "\\le ",
        Comparaison::Superieur => ">",
        Comparaison::SuperieurOuEgal => "\\ge ",
    }
}

impl Dessin<'_> {
    pub fn tracer(&self, expr: &Expr) -> String {
        self.trace(expr, false).tex
    }

    /// `petite` : déjà dans une fraction, les suivantes sont petites.
    fn trace(&self, expr: &Expr, petite: bool) -> Trace {
        let ici = |expr: &Expr| self.trace(expr, petite);
        match expr {
            Expr::Nombre { valeur, unite } => {
                let dit = donnee(*valeur);
                match unite {
                    Some(unite) => Trace::seule(format!("{dit}\\,{}", mots(&unite.texte))),
                    None => Trace::seule(dit),
                }
            }
            Expr::Pi => Trace::seule("\\pi "),
            Expr::Nom(nom) => self.a_la_place(&Cle::Nom(nom.clone())).unwrap_or_else(|| nomme(nom)),
            Expr::Cellule(table, colonne) => Trace::seule(mots(&(self.colonne)(table, colonne))),
            Expr::Avant { table, colonne, .. } => {
                Trace::seule(format!("{}_{{\\text{{avant}}}}", mots(&(self.colonne)(table, colonne))))
            }
            Expr::Appel(nom, a) => Trace::seule(format!("{}{}", nomme(nom).tex, entoure(&ici(a).tex))),
            Expr::Fonction(fonction, a) => self.fonction(*fonction, a, petite),
            Expr::Paire(paire, a, b) => {
                let (a, b) = (ici(a), ici(b));
                match paire {
                    Paire::Combinaisons => Trace::seule(format!("\\binom{{{}}}{{{}}}", a.tex, b.tex)),
                    Paire::Reste => Trace {
                        tex: format!(
                            "{}\\bmod {}",
                            a.au_moins(Force::Puissance),
                            b.au_moins(Force::Puissance)
                        ),
                        force: Force::Produit,
                    },
                    Paire::Pgcd => Trace::seule(format!("\\operatorname{{pgcd}}\\left({};\\,{}\\right)", a.tex, b.tex)),
                }
            }
            // (L'arrondi se dit dans la bulle : la formule reste celle que l'on connaît.)
            Expr::Arrondi { corps, .. } => ici(corps),
            Expr::Liste(bilan, tous) => {
                let tous: Vec<String> = tous.iter().map(|un| ici(un).tex).collect();
                if *bilan == Bilan::Somme {
                    return Trace {
                        tex: tous.join("+"),
                        force: Force::Somme,
                    };
                }
                Trace::seule(format!("{}\\left({}\\right)", bilan_dit(*bilan), tous.join(";\\,")))
            }
            Expr::Ligne { table, corps, rang } => {
                let nom = rang.nombre_seul().and_then(Nombre::en_entier);
                let nom = nom.map(|rang| mots(&(self.rang)(table, rang)));
                let rang = nom.unwrap_or_else(|| self.trace(rang, true).tex);
                Trace::seule(format!("{}_{{{rang}}}", ici(corps).tex))
            }
            Expr::Colonne { bilan, corps, .. } => self.bilan(*bilan, corps, petite),
            Expr::Parcours(parcours) => self.parcours(parcours, petite),
            Expr::Pente { corps, variable, en } => {
                let pente = format!("\\frac{{d}}{{d{}}}{}", nomme(variable).tex, entoure(&ici(corps).tex));
                Trace {
                    tex: match en {
                        Some(en) => format!("\\left.{pente}\\right|_{{{}={}}}", nomme(variable).tex, ici(en).tex),
                        None => pente,
                    },
                    force: Force::Produit,
                }
            }
            Expr::Si(condition, a, b) => Trace::seule(format!(
                "\\begin{{cases}}{}&\\text{{si }}{}\\\\{}&\\text{{sinon}}\\end{{cases}}",
                ici(a).tex,
                self.condition(condition),
                ici(b).tex
            )),
            Expr::Oppose(a) => Trace {
                tex: format!("-{}", ici(a).au_moins(Force::Produit)),
                force: Force::Somme,
            },
            Expr::Deux(operation, a, b) => self.deux(*operation, a, b, petite),
        }
    }

    fn a_la_place(&self, cle: &Cle) -> Option<Trace> {
        let tex = self.valeur?(cle)?;
        let force = if tex.starts_with('-') {
            Force::Somme
        } else if tex.contains("\\cdot") {
            Force::Produit
        } else {
            Force::Seul
        };
        Some(Trace { tex, force })
    }

    fn deux(&self, operation: Operation, a: &Expr, b: &Expr, petite: bool) -> Trace {
        // « -2*x » est lu (-2)·x ; on l'écrit -2x.
        if let Expr::Oppose(a) = a
            && matches!(operation, Operation::Fois | Operation::Sur)
        {
            return Trace {
                tex: format!("-{}", self.deux(operation, a, b, petite).tex),
                force: Force::Somme,
            };
        }
        let (tex, force) = match operation {
            Operation::Plus => {
                let droite = self.trace(b, petite);
                let droite = if droite.tex.starts_with('-') {
                    entoure(&droite.tex)
                } else {
                    droite.tex
                };
                (format!("{}+{droite}", self.trace(a, petite).tex), Force::Somme)
            }
            Operation::Moins => {
                let droite = self.trace(b, petite).au_moins(Force::Produit);
                (format!("{}-{droite}", self.trace(a, petite).tex), Force::Somme)
            }
            Operation::Fois => {
                let (gauche, droite) = (self.trace(a, petite), self.trace(b, petite));
                let (gauche, droite) = (gauche.au_moins(Force::Produit), droite.au_moins(Force::Produit));
                (
                    format!("{gauche}{}{droite}", self.entre(&gauche, &droite)),
                    Force::Produit,
                )
            }
            Operation::Sur => {
                let barre = if petite { "\\frac" } else { "\\dfrac" };
                let (haut, bas) = (self.trace(a, true).tex, self.trace(b, true).tex);
                (format!("{barre}{{{haut}}}{{{bas}}}"), Force::Produit)
            }
            Operation::Puissance => {
                let base = self.trace(a, petite);
                let simple = matches!(a, Expr::Nom(_) | Expr::Nombre { .. } | Expr::Pi | Expr::Cellule(..));
                let base = if simple {
                    base.au_moins(Force::Seul)
                } else {
                    entoure(&base.tex)
                };
                (format!("{base}^{{{}}}", self.trace(b, true).tex), Force::Puissance)
            }
        };
        Trace { tex, force }
    }

    /// Ce qui se met entre deux facteurs : rien entre deux lettres (`qL`), une croix entre deux nombres ou deux mots.
    fn entre(&self, gauche: &str, droite: &str) -> &'static str {
        let des_mots = gauche.ends_with('}') && gauche.contains("\\text") || droite.starts_with("\\text");
        if self.valeur.is_some() || des_mots || droite.starts_with(|c: char| c.is_ascii_digit()) {
            "\\times "
        } else if gauche.ends_with("\\right)") && !droite.starts_with("\\left(") || droite.starts_with("\\dfrac") {
            "\\,"
        } else {
            ""
        }
    }

    fn fonction(&self, fonction: Fonction, a: &Expr, petite: bool) -> Trace {
        let dedans = self.trace(a, petite);
        let nom = match fonction {
            Fonction::Racine => return Trace::seule(format!("\\sqrt{{{}}}", dedans.tex)),
            Fonction::Absolu => return Trace::seule(format!("\\left|{}\\right|", dedans.tex)),
            Fonction::Plancher => return Trace::seule(format!("\\left\\lfloor {}\\right\\rfloor ", dedans.tex)),
            Fonction::Plafond => return Trace::seule(format!("\\left\\lceil {}\\right\\rceil ", dedans.tex)),
            Fonction::Exponentielle => {
                return Trace {
                    tex: format!("e^{{{}}}", self.trace(a, true).tex),
                    force: Force::Puissance,
                };
            }
            Fonction::Factorielle => return Trace::seule(format!("{}!", dedans.au_moins(Force::Seul))),
            Fonction::Logarithme => "\\ln",
            Fonction::LogarithmeDecimal => "\\log",
            Fonction::Sinus => "\\sin",
            Fonction::Cosinus => "\\cos",
            Fonction::Tangente => "\\tan",
            Fonction::ArcSinus => "\\arcsin",
            Fonction::ArcCosinus => "\\arccos",
            Fonction::ArcTangente => "\\arctan",
        };
        Trace::seule(format!("{nom}{}", entoure(&dedans.tex)))
    }

    fn bilan(&self, bilan: Bilan, corps: &Expr, petite: bool) -> Trace {
        let dedans = self.trace(corps, petite).au_moins(Force::Produit);
        match bilan {
            Bilan::Somme => Trace {
                tex: format!("\\sum {dedans}"),
                force: Force::Produit,
            },
            Bilan::Dernier => Trace::seule(format!("{dedans}_{{\\text{{à la fin}}}}")),
            Bilan::Premier => Trace::seule(format!("{dedans}_{{\\text{{au début}}}}")),
            Bilan::Moyenne | Bilan::Mediane | Bilan::Min | Bilan::Max | Bilan::Compte => {
                Trace::seule(format!("{}{}", bilan_dit(bilan), entoure(&dedans)))
            }
        }
    }

    fn parcours(&self, parcours: &Parcours, petite: bool) -> Trace {
        let ici = |expr: &Expr| self.trace(expr, petite);
        let Plage { variable, de, a } = &parcours.plage;
        let (variable, de, a) = (nomme(variable).tex, self.trace(de, true).tex, self.trace(a, true).tex);
        let corps = &parcours.corps;
        let tex = match parcours.trajet {
            Trajet::Somme => format!(
                "\\sum_{{{variable}={de}}}^{{{a}}}{}",
                ici(corps).au_moins(Force::Produit)
            ),
            Trajet::Aire => {
                format!(
                    "\\int_{{{de}}}^{{{a}}}{}\\,d{variable}",
                    ici(corps).au_moins(Force::Produit)
                )
            }
            Trajet::Min | Trajet::Max => {
                let quoi = if parcours.trajet == Trajet::Min {
                    "\\min"
                } else {
                    "\\max"
                };
                format!(
                    "{quoi}_{{{de}\\le {variable}\\le {a}}}{}",
                    ici(corps).au_moins(Force::Produit)
                )
            }
            Trajet::Racine => {
                let equation = if let Expr::Deux(Operation::Moins, a, b) = corps {
                    format!("{}={}", ici(a).tex, ici(b).tex)
                } else {
                    format!("{}=0", ici(corps).tex)
                };
                return Trace::seule(format!("{variable}\\ \\text{{tel que}}\\ {equation}"));
            }
        };
        Trace {
            tex,
            force: Force::Produit,
        }
    }

    fn condition(&self, condition: &Condition) -> String {
        match condition {
            Condition::Compare(signe, a, b) => {
                format!(
                    "{}{}{}",
                    self.trace(a, true).tex,
                    comparaison(*signe),
                    self.trace(b, true).tex
                )
            }
            Condition::Et(a, b) => format!("{}\\text{{ et }}{}", self.condition(a), self.condition(b)),
            Condition::Ou(a, b) => format!("{}\\text{{ ou }}{}", self.condition(a), self.condition(b)),
            Condition::Non(a) => format!("\\text{{non }}{}", entoure(&self.condition(a))),
        }
    }
}

fn bilan_dit(bilan: Bilan) -> &'static str {
    match bilan {
        Bilan::Somme => "\\sum ",
        Bilan::Moyenne => "\\operatorname{moyenne}",
        Bilan::Mediane => "\\operatorname{médiane}",
        Bilan::Min => "\\min",
        Bilan::Max => "\\max",
        Bilan::Premier => "\\operatorname{début}",
        Bilan::Dernier => "\\operatorname{fin}",
        Bilan::Compte => "\\operatorname{nombre}",
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::lecture::formule;
    use crate::unites::Lecture;

    fn tex(texte: &str) -> String {
        let dessin = Dessin {
            colonne: &|_, colonne| {
                if colonne == "i" {
                    "Intérêts".into()
                } else {
                    colonne.into()
                }
            },
            rang: &|table, rang| {
                if table == "B" { "Loyer".into() } else { rang.to_string() }
            },
            valeur: None,
        };
        dessin.tracer(&formule(texte, Lecture::Compte, None).unwrap())
    }

    #[test]
    fn se_dessine_comme_dans_un_livre() {
        for (ecrite, voulue) in [
            ("q*L^2/8", r"\dfrac{qL^{2}}{8}"),
            ("5*q*L^4/(384*E*I)", r"\dfrac{5qL^{4}}{384EI}"),
            ("q*x*(L - x)/2", r"\dfrac{qx\left(L-x\right)}{2}"),
            ("(q + g)*L", r"\left(q+g\right)\,L"),
            ("a - (b - c)", r"a-\left(b-c\right)"),
            ("a - b*c", r"a-bc"),
            ("-2^2", r"-2^{2}"),
            ("(-2)^2", r"\left(-2\right)^{2}"),
            ("2^-n", r"2^{-n}"),
            ("C*t/(1 - (1 + t)^-n)", r"\dfrac{Ct}{1-\left(1+t\right)^{-n}}"),
            ("sqrt(a^2 + b^2)", r"\sqrt{a^{2}+b^{2}}"),
            ("taux/12", r"\dfrac{\text{taux}}{12}"),
            ("prix*2", r"\text{prix}\times 2"),
            ("sigma_max*2.5", r"\sigma _{\text{max}}\times 2{,}5"),
            ("Mx(x)*x", r"M_{x}\left(x\right)\,x"),
            ("sum(T.i)", r"\sum \text{Intérêts}"),
            ("sum(1/k, k = 1..n)", r"\sum_{k=1}^{n}\dfrac{1}{k}"),
            ("integral(x^2, x = 0..1)", r"\int_{0}^{1}x^{2}\,dx"),
            ("exp(-2*x)", r"e^{-2x}"),
            ("round(a/b, 2)", r"\dfrac{a}{b}"),
            ("a/b/c", r"\dfrac{\frac{a}{b}}{c}"),
            ("root(x^2 = 2, x = 0..2)", r"x\ \text{tel que}\ x^{2}=2"),
            (
                "if(a > b, 1, 2)",
                r"\begin{cases}1&\text{si }a>b\\2&\text{sinon}\end{cases}",
            ),
        ] {
            assert_eq!(tex(ecrite), voulue, "{ecrite}");
        }
    }

    #[test]
    fn les_valeurs_prennent_la_place_des_noms() {
        let valeur = |cle: &Cle| {
            Some(if cle.to_string() == "q" {
                "15".into()
            } else {
                "-6".to_owned()
            })
        };
        let dessin = Dessin {
            colonne: &|_, colonne| colonne.into(),
            rang: &|_, rang| rang.to_string(),
            valeur: Some(&valeur),
        };
        let formule = formule("q*L^2/8", Lecture::Compte, None).unwrap();
        assert_eq!(dessin.tracer(&formule), r"\dfrac{15\times \left(-6\right)^{2}}{8}");
    }

    #[test]
    fn une_ligne_d_un_tableau_porte_son_nom_ou_son_numero() {
        assert_eq!(tex("T.i[12]"), r"\text{Intérêts}_{\text{12}}");
        assert_eq!(tex("B.x[1]*2"), r"\text{x}_{\text{Loyer}}\times 2");
        assert_eq!(tex("T.i[12*y]"), r"\text{Intérêts}_{12y}");
    }

    #[test]
    fn un_libelle_ne_peut_rien_commander() {
        assert_eq!(mots(r"\href{x}{50 %} & _"), r"\text{ href x  50 \%  \& \_}");
        assert_eq!(symbole("taux"), None);
        assert_eq!(symbole("x1").as_deref(), Some("x_{1}"));
        assert_eq!(symbole("EI").as_deref(), Some("EI"));
        assert_eq!(symbole("ρ").as_deref(), Some("\\rho "));
    }
}
