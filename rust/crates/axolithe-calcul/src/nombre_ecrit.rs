//! Un nombre tel qu'un modèle l'écrit dans une donnée, ou tel que vous le tapez : `12`, `−6`, `3,4`, `220 000`, `1,5e3`,
//! `12 kN/m`. « 220,000 » a deux sens (deux cent vingt mille en anglais, deux cent vingt en français) : il est refusé.

use crate::nombre::Nombre;

#[derive(Debug, Clone, PartialEq)]
pub enum Ecrit {
    Nombre {
        valeur: Nombre,
        /// Ses chiffres seuls, avec un point : `-3.4`.
        chiffres: String,
        /// Ce qui le suit, si c'est autre chose.
        unite: Option<String>,
    },
    Ambigu(String),
}

/// Le nombre écrit `texte` ; rien quand ce n'en est pas un.
pub fn nombre_ecrit(texte: &str) -> Option<Ecrit> {
    let texte = texte.trim();
    let (signe, reste) = match texte.strip_prefix(['-', '−', '–']) {
        Some(reste) => ("-", reste.trim_start()),
        None => ("", texte.strip_prefix('+').unwrap_or(texte).trim_start()),
    };
    let lettres: Vec<char> = reste.chars().collect();
    if !lettres
        .first()
        .is_some_and(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
    {
        return None;
    }
    let voir = |rang: usize| lettres.get(rang).copied().unwrap_or('\0');
    let trois_chiffres =
        |rang: usize| (0..3).all(|k| voir(rang + k).is_ascii_digit()) && !voir(rang + 3).is_ascii_digit();
    let (mut dit, mut ici, mut virgule) = (String::new(), 0, None);
    while ici < lettres.len() {
        let c = lettres[ici];
        if c.is_ascii_digit() {
            dit.push(c);
        } else if matches!(c, '.' | ',')
            && virgule.is_none()
            && (voir(ici + 1).is_ascii_digit() || !dit.is_empty() && c == '.')
        {
            if c == ',' && (1..=3).contains(&dit.len()) && dit != "0" && trois_chiffres(ici + 1) {
                let entier: String = lettres[ici + 1..ici + 4].iter().collect();
                return Some(Ecrit::Ambigu(format!(
                    "{dit},{entier} has two meanings: write {dit}{entier} or {dit}.{entier}"
                )));
            }
            virgule = Some(c);
            dit.push('.');
        } else if c.is_whitespace() && virgule.is_none() && !dit.is_empty() && trois_chiffres(ici + 1) {
            // Une espace entre les milliers.
        } else if matches!(c, 'e' | 'E')
            && (voir(ici + 1).is_ascii_digit() || matches!(voir(ici + 1), '-' | '+') && voir(ici + 2).is_ascii_digit())
        {
            dit.push('e');
            if !voir(ici + 1).is_ascii_digit() {
                ici += 1;
                if lettres[ici] == '-' {
                    dit.push('-');
                }
            }
            ici += 1;
            while voir(ici).is_ascii_digit() {
                dit.push(voir(ici));
                ici += 1;
            }
            break;
        } else {
            break;
        }
        ici += 1;
    }
    let suite: String = lettres[ici.min(lettres.len())..].iter().collect();
    let suite = suite.trim();
    let suite = suite
        .strip_prefix('[')
        .and_then(|suite| suite.strip_suffix(']'))
        .unwrap_or(suite);
    // « 12 [h] * 48 [€/h] » : un calcul.
    if suite.contains('[') {
        return None;
    }
    // Une unité est détachée (« 2L » est une formule), ou commence par un signe (`5%`, `64€`).
    let detachee = voir(ici).is_whitespace() || voir(ici) == '[';
    let unite = match suite.chars().next() {
        None => None,
        Some(c)
            if (c.is_alphabetic() && detachee || "%‰°€$£¥".contains(c)) && !suite.contains(['+', '=', '^', '(']) =>
        {
            Some(suite.to_owned())
        }
        Some(_) => return None,
    };
    let valeur = Nombre::lu(&dit)?;
    let valeur = if signe.is_empty() { valeur } else { valeur.oppose() };
    Some(Ecrit::Nombre {
        valeur,
        chiffres: format!("{signe}{dit}"),
        unite,
    })
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn se_lit_comme_vous_l_ecrivez() {
        for (texte, chiffres, unite) in [
            ("12", "12", None),
            (" 12 ", "12", None),
            ("-6", "-6", None),
            ("−6", "-6", None),
            ("+3", "3", None),
            ("3,4", "3.4", None),
            ("3.4", "3.4", None),
            (",5", ".5", None),
            ("0,125", "0.125", None),
            ("220 000", "220000", None),
            ("220\u{202f}000", "220000", None),
            ("1 234 567,89", "1234567.89", None),
            ("1,5e3", "1.5e3", None),
            ("1e-7", "1e-7", None),
            ("12 kN/m", "12", Some("kN/m")),
            ("12 [kN/m]", "12", Some("kN/m")),
            ("5%", "5", Some("%")),
            ("3,4 % par an", "3.4", Some("% par an")),
            ("64 €", "64", Some("€")),
            ("1234,500", "1234.500", None),
        ] {
            let Some(Ecrit::Nombre {
                chiffres: lus,
                unite: lue,
                ..
            }) = nombre_ecrit(texte)
            else {
                panic!("{texte}")
            };
            assert_eq!((lus.as_str(), lue.as_deref()), (chiffres, unite), "{texte}");
        }
    }

    #[test]
    fn refuse_ce_qui_n_en_est_pas_un_ou_en_est_deux() {
        for texte in [
            "", "abc", "q*2", "12*3", "3/4", "1.2.3", "(3)", "-", ".", "2^3", "12 + 5", "1 2", "2L", "2L + 1",
        ] {
            assert_eq!(nombre_ecrit(texte), None, "{texte}");
        }
        assert!(matches!(nombre_ecrit("220,000"), Some(Ecrit::Ambigu(_))));
        assert!(matches!(nombre_ecrit("1,234 €"), Some(Ecrit::Ambigu(_))));
    }
}
