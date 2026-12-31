use super::*;
use crate::fraction::Fraction;
use crate::sens::constante;

fn lu(texte: &str) -> Expr {
    formule(texte, Lecture::Compte, None).unwrap_or_else(|raison| panic!("{texte} : {}", raison.au_modele()))
}
fn refus(texte: &str) -> String {
    match formule(texte, Lecture::Compte, None) {
        Err(raison) => raison.au_modele(),
        Ok(lue) => panic!("{texte} : {lue:?}"),
    }
}
fn vaut(texte: &str) -> Fraction {
    constante(&lu(texte)).unwrap_or_else(|| panic!("{texte}"))
}

#[test]
fn les_operations_se_font_dans_le_bon_ordre() {
    for (texte, haut, bas) in [
        ("1 + 2*3", 7, 1),
        ("(1 + 2)*3", 9, 1),
        ("10 - 4 - 3", 3, 1),
        ("24/4/2", 3, 1),
        ("24/(4/2)", 12, 1),
        ("2*3/4*2", 3, 1),
        ("-2^2", -4, 1),
        ("(-2)^2", 4, 1),
        ("2^3^2", 512, 1),
        ("2^-2", 1, 4),
        ("2^-1^2", 1, 2),
        ("-3*-2", 6, 1),
        ("3 - -2", 5, 1),
        ("+5", 5, 1),
        ("2**3", 8, 1),
        ("2²*3", 12, 1),
        ("6 ÷ 4 × 2", 3, 1),
        ("3/4 + 5/6 − 1/2", 13, 12),
        ("2(3 + 4)", 14, 1),
        ("1e3/4", 250, 1),
    ] {
        assert_eq!(Some(vaut(texte)), Fraction::new(haut, bas), "{texte}");
    }
}

#[test]
fn accepte_ce_que_les_modeles_ecrivent_vraiment() {
    for (une, autre) in [
        ("2L", "2*L"),
        ("Q/0,93", "Q/0.93"),
        ("20*log(H)", "20*log10(H)"),
        ("L*(1,3+0,1*i)", "L*(1.3+0.1*i)"),
        ("max(1,3)", "max(1, 3)"),
        ("12,5", "12.5"),
        ("a×b", "a*b"),
        ("a·b", "a*b"),
        ("x²", "x^2"),
        ("√(x)", "sqrt(x)"),
        ("2*π*r", "2*pi*r"),
        ("sum(1/k, k, 1, n)", "sum(1/k, k = 1..n)"),
        ("integral(x, x, 0, L)", "integral(x, x = 0..L)"),
        ("root(x^2 = 2, x = 0..2)", "root(x^2 - 2, x = 0..2)"),
        ("sum(T.i)", "sum( T.i )"),
        ("if(a ≤ b, 1, 2)", "if(a <= b, 1, 2)"),
        ("if(a = b and c > 0, 1, 2)", "if((a == b) && (c > 0), 1, 2)"),
        ("if((a + b)*c > d, 1, 2)", "if( (a+b) * c > d , 1 , 2 )"),
        ("max(1,2)", "max(1, 2)"),
        ("round(x,2)", "round(x, 2)"),
        ("arctan(x)", "atan(x)"),
    ] {
        assert_eq!(lu(une), lu(autre), "{une}");
    }
}

#[test]
fn dit_comment_l_ecrire() {
    for (texte, voulu) in [
        ("", "nothing after the ="),
        ("q*", "stops too early"),
        ("(q", "never closed"),
        ("q)", "left after the end"),
        ("q L", "a*L"),
        ("q*/2", "two operators"),
        ("220 000", "write 220000"),
        ("\\frac{a}{b}", "not LaTeX"),
        ("log(x)", "ln(x) or log10(x)"),
        ("sqrt", "write sqrt(...)"),
        ("integral(x)", "integral(formula, x = a..b)"),
        ("max(f, 0..L)", "name what varies"),
        ("if(a, b, c)", "if(a > b"),
        ("a > b", "one = only"),
        ("prev(R)", "prev(T.a, start)"),
        ("round(x, n)", "whole number of decimals"),
        ("1/2L", "write the *"),
        ("T.a [m]", "[m] must follow a number"),
        ("20 [planches/m2]", "in parentheses"),
        ("x ? 1 : 2", "means nothing"),
        ("a[1]", "must follow a number"),
        ("1..3", "left after the end"),
        ("1e999", "not a number this worksheet can hold"),
    ] {
        let dit = refus(texte);
        assert!(dit.contains(voulu), "{texte} : {dit}");
    }
}

#[test]
fn une_formule_trop_longue_ou_trop_profonde_se_refuse_sans_tomber() {
    let profonde = format!("{}1{}", "(".repeat(200), ")".repeat(200));
    assert!(refus(&profonde).contains("too deep"));
    let suite = vec!["a"; 200].join("+");
    assert!(refus(&suite).contains("too long"));
    let moins = format!("{}1", "-".repeat(500));
    assert!(refus(&moins).contains("too deep"));
    let puissances = vec!["2"; 200].join("^");
    assert!(refus(&puissances).contains("too deep"));
    let si = format!("{}1{}", "if(a > b, 1, ".repeat(40), ")".repeat(40));
    assert!(refus(&si).contains("too deep"));
    let nons = format!("if({} a > b, 1, 2)", "not ".repeat(120));
    assert!(refus(&nons).contains("too deep"));
    assert!(refus(&"a*".repeat(400)).contains("too long"));
    // Trente termes passent.
    lu(&vec!["a"; 30].join(" + "));
}

/// Un autre lecteur, qui ne partage rien avec le premier : deux piles, et la priorité de chaque signe.
fn autrement(texte: &str) -> Option<Fraction> {
    fn appliquer(nombres: &mut Vec<Fraction>, signe: char) -> Option<()> {
        let b = nombres.pop()?;
        if signe == '~' {
            nombres.push(b.oppose()?);
            return Some(());
        }
        let a = nombres.pop()?;
        nombres.push(match signe {
            '+' => a.plus(b)?,
            '-' => a.moins(b)?,
            '*' => a.fois(b)?,
            '/' => a.sur(b)?,
            '^' => a.puissance(i32::try_from(b.haut()).ok().filter(|_| b.est_entiere())?)?,
            _ => return None,
        });
        Some(())
    }
    let force = |signe: char| match signe {
        '+' | '-' => 1,
        '*' | '/' => 2,
        '~' => 3,
        '^' => 4,
        _ => 0,
    };
    let (mut nombres, mut signes): (Vec<Fraction>, Vec<char>) = (Vec::new(), Vec::new());
    let mut attend = true;
    for c in texte.chars().filter(|c| *c != ' ') {
        match c {
            '0'..='9' => {
                nombres.push(Fraction::entier(i128::from(c.to_digit(10)?)));
                attend = false;
            }
            '(' => signes.push(c),
            ')' => {
                while *signes.last()? != '(' {
                    appliquer(&mut nombres, signes.pop()?)?;
                }
                signes.pop();
            }
            _ => {
                let signe = if attend && c == '-' { '~' } else { c };
                while signe != '~'
                    && let Some(dernier) = signes.last().copied()
                    && (force(dernier) > force(signe) || force(dernier) == force(signe) && signe != '^')
                {
                    appliquer(&mut nombres, dernier)?;
                    signes.pop();
                }
                signes.push(signe);
                attend = true;
            }
        }
    }
    while let Some(signe) = signes.pop() {
        appliquer(&mut nombres, signe)?;
    }
    (nombres.len() == 1).then(|| nombres[0])
}

/// Une formule tirée au hasard, toujours la même suite.
struct Hasard(u64);

impl Hasard {
    fn tirer(&mut self, combien: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % combien
    }

    fn formule(&mut self, profonde: u32) -> String {
        if profonde == 0 || self.tirer(4) == 0 {
            return self.tirer(10).to_string();
        }
        let a = self.formule(profonde - 1);
        match self.tirer(9) {
            0 | 1 => format!("{a} + {}", self.formule(profonde - 1)),
            2 | 3 => format!("{a} - {}", self.formule(profonde - 1)),
            4 | 5 => format!("{a}*{}", self.formule(profonde - 1)),
            6 => format!("{a}/{}", self.formule(profonde - 1)),
            7 => format!("({a})^{}", self.tirer(4)),
            _ => format!("({a})"),
        }
    }
}

#[test]
fn deux_lecteurs_comprennent_la_meme_chose() {
    let (mut hasard, mut compares) = (Hasard(7), 0);
    for _ in 0..4000 {
        let texte = hasard.formule(4);
        let (un, autre) = (constante(&lu(&texte)), autrement(&texte));
        assert_eq!(un, autre, "{texte}");
        compares += u32::from(un.is_some());
    }
    assert!(compares > 2500, "{compares}");
}

#[test]
fn n_importe_quoi_ne_fait_jamais_tomber_le_lecteur() {
    let signes: Vec<char> = "ab1. ,()[]{}^*/+-=<>!&|%π²√…·\\$\"'é;:_T.i e9 in sum(if(prev("
        .chars()
        .collect();
    let mut hasard = Hasard(99);
    for _ in 0..20_000 {
        let taille = hasard.tirer(40);
        let texte: String = (0..taille)
            .map(|_| signes[usize::try_from(hasard.tirer(signes.len() as u64)).unwrap()])
            .collect();
        let _ = formule(&texte, Lecture::Compte, None);
        let _ = comparaison(&texte, Lecture::Compte);
        let _ = trace(&texte, Lecture::Compte);
        let _ = plage(&texte, Lecture::Compte);
    }
}
