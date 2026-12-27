//! La réponse que le modèle écrit d'avance : des mots, et des nombres cités par leur nom (`{f}`, `{limit f}`). Elle suit ainsi
//! vos nombres sans lui, et ne peut pas en dire un autre que le calcul.

use crate::fautes::{Cle, Raison};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Morceau {
    Mots(String),
    Valeur(Cle),
}

pub fn morceaux(texte: &str) -> Result<Vec<Morceau>, Raison> {
    let (mut tous, mut reste) = (Vec::new(), texte);
    while let Some((avant, suite)) = reste.split_once('{') {
        let Some((cite, apres)) = suite.split_once('}') else {
            return Err(Raison::ReponseMalFermee);
        };
        if !avant.is_empty() {
            tous.push(Morceau::Mots(avant.to_owned()));
        }
        // (`{f:.1f}` : une habitude de programmeur ; la feuille sait déjà combien de chiffres montrer.)
        let cite = cite.split(':').next().unwrap_or_default().trim();
        let cle = match cite.strip_prefix("limit ") {
            Some(borne) => Cle::Limite(borne.trim().to_owned()),
            None => Cle::Nom(cite.to_owned()),
        };
        tous.push(Morceau::Valeur(cle));
        reste = apres;
    }
    if !reste.is_empty() {
        tous.push(Morceau::Mots(reste.to_owned()));
    }
    Ok(tous)
}

/// Les mots d'une réponse, chaque nombre cité remplacé par `dire` (sa valeur et son unité). « {f} mm » ne dit l'unité qu'une fois.
pub fn redigee(morceaux: &[Morceau], dire: impl Fn(&Cle) -> Option<(String, Vec<String>)>) -> Option<String> {
    let (mut texte, mut unites) = (String::new(), Vec::new());
    for morceau in morceaux {
        match morceau {
            Morceau::Mots(mots) => texte.push_str(sans_l_unite(mots, &unites)),
            Morceau::Valeur(cle) => {
                let (valeur, siennes) = dire(cle)?;
                texte.push_str(&valeur);
                unites = siennes;
                continue;
            }
        }
        unites.clear();
    }
    Some(texte)
}

/// `mots` sans l'unité par laquelle ils commencent, si c'en est une de celles-ci.
fn sans_l_unite<'a>(mots: &'a str, unites: &[String]) -> &'a str {
    let debut = mots.trim_start();
    unites
        .iter()
        .filter(|unite| !unite.is_empty())
        .filter_map(|unite| debut.strip_prefix(unite.as_str()))
        .find(|reste| !reste.starts_with(|c: char| c.is_alphanumeric()))
        .unwrap_or(mots)
}

/// Les nombres écrits en chiffres dans des mots : « 20 », « 1 264,64 ». Pas ceux d'un nom (« IPE300 »).
pub fn nombres(mots: &str) -> Vec<String> {
    let lettres: Vec<char> = mots.chars().collect();
    let voir = |rang: usize| lettres.get(rang).copied().unwrap_or(' ');
    let (mut tous, mut ici) = (Vec::new(), 0);
    while ici < lettres.len() {
        if !lettres[ici].is_ascii_digit() || ici > 0 && lettres[ici - 1].is_alphanumeric() {
            ici += 1;
            continue;
        }
        let mut dit = String::new();
        while voir(ici).is_ascii_digit()
            || (matches!(voir(ici), ',' | '.') || voir(ici).is_whitespace() && voir(ici + 3).is_ascii_digit())
                && voir(ici + 1).is_ascii_digit()
        {
            if !voir(ici).is_whitespace() {
                dit.push(if voir(ici) == '.' { ',' } else { voir(ici) });
            }
            ici += 1;
        }
        if !voir(ici).is_alphabetic() {
            tous.push(dit);
        }
    }
    tous
}

#[cfg(test)]
mod essais {
    use super::*;

    fn dire(cle: &Cle) -> Option<(String, Vec<String>)> {
        let (texte, unite) = match cle.to_string().as_str() {
            "f" => ("11,5 mm", "mm"),
            "limit f" => ("20 mm", "mm"),
            "D" => ("20 ans", "ans"),
            _ => return None,
        };
        Some((texte.into(), vec![unite.into()]))
    }

    #[test]
    fn cite_les_nombres_et_ne_dit_l_unite_qu_une_fois() {
        for (ecrite, voulue) in [
            ("Elle plie de {f}, sous {limit f}.", "Elle plie de 11,5 mm, sous 20 mm."),
            ("Elle plie de {f} mm.", "Elle plie de 11,5 mm."),
            ("Elle plie de {f:.1f}mm.", "Elle plie de 11,5 mm."),
            ("Pendant {D}.", "Pendant 20 ans."),
            ("{f} mmm", "11,5 mm mmm"),
            ("Rien.", "Rien."),
        ] {
            assert_eq!(
                redigee(&morceaux(ecrite).unwrap(), dire).as_deref(),
                Some(voulue),
                "{ecrite}"
            );
        }
        assert_eq!(redigee(&morceaux("{x}").unwrap(), dire), None);
        assert_eq!(morceaux("{f"), Err(Raison::ReponseMalFermee));
    }

    #[test]
    fn trouve_les_nombres_recopies() {
        assert_eq!(nombres("Elle plie de 11,5 mm, sous 20 mm."), ["11,5", "20"]);
        assert_eq!(nombres("1 264,64 € en 240 mois"), ["1264,64", "240"]);
        assert_eq!(nombres("1\u{202f}264.64 €"), ["1264,64"]);
        assert_eq!(nombres("un IPE300, le R410a, en 2e"), Vec::<String>::new());
        assert_eq!(nombres("en 2027."), ["2027"]);
    }
}
