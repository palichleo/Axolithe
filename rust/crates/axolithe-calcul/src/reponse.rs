//! La réponse que le modèle écrit d'avance : des mots, et des nombres cités par leur nom (`{f}`, `{limit f}`). Elle suit ainsi
//! vos nombres sans lui, et ne peut pas en dire un autre que le calcul.

use crate::fautes::{Cle, Raison};
use crate::formule::{Bilan, Expr};
use crate::lecture::{est_un_nom, formule};
use crate::unites::Lecture;

#[derive(Debug, Clone, PartialEq)]
pub enum Morceau {
    Mots(String),
    Valeur(Cle),
    /// Un petit calcul fait dans la phrase, `{V - C}`, et ce qui en est écrit.
    Calcul(String, Expr),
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
        tous.push(match cite.strip_prefix("limit ") {
            Some(borne) => Morceau::Valeur(Cle::Limite(borne.trim().to_owned())),
            None => citation(cite),
        });
        reste = apres;
    }
    if !reste.is_empty() {
        tous.push(Morceau::Mots(reste.to_owned()));
    }
    Ok(tous)
}

fn citation(cite: &str) -> Morceau {
    let nom = |nom: &str| Morceau::Valeur(Cle::Nom(nom.to_owned()));
    if est_un_nom(cite) {
        return nom(cite);
    }
    let calcul = |lue: Expr| Morceau::Calcul(cite.to_owned(), lue);
    // (`{round(f, 1)}` : la feuille sait déjà combien de chiffres montrer.)
    let lue = match formule(cite, Lecture::Compte, None) {
        Err(_) => return nom(cite),
        Ok(lue) => {
            if let Expr::Arrondi { corps, .. } = lue {
                *corps
            } else {
                lue
            }
        }
    };
    if let Expr::Nom(cite) = &lue {
        nom(cite)
    } else if let Expr::Cellule(table, _) = &lue {
        // `{T.total}` : là où finit la colonne.
        let (bilan, table) = (Bilan::Dernier, table.clone());
        calcul(Expr::Colonne {
            bilan,
            table,
            corps: Box::new(lue),
        })
    } else {
        calcul(lue)
    }
}

/// Les mots d'une réponse, chaque nombre cité remplacé par `dire` (sa valeur et son unité). « {f} mm » ne dit l'unité qu'une fois.
pub fn redigee(morceaux: &[Morceau], dire: impl Fn(&Morceau) -> Option<(String, Vec<String>)>) -> Option<String> {
    let (mut texte, mut unites) = (String::new(), Vec::new());
    for morceau in morceaux {
        match morceau {
            Morceau::Mots(mots) => texte.push_str(sans_l_unite(mots, &unites)),
            Morceau::Valeur(_) | Morceau::Calcul(..) => {
                let (valeur, siennes) = dire(morceau)?;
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

/// `texte` où chaque nombre recopié d'une valeur de la feuille est cité à la place : il suivra vos nombres au lieu de devenir faux.
/// `connus` : ce que les valeurs affichent, sans espace, avec leur nom et leur libellé. Un petit entier se trouve partout : il ne
/// compte que devant le mot qu'il compte (« 2 couches »). Rien : aucun n'est recopié.
pub fn citer(texte: &str, connus: &[(String, String, String)]) -> Option<String> {
    let lettres: Vec<char> = texte.chars().collect();
    let voir = |rang: usize| lettres.get(rang).copied().unwrap_or(' ');
    let (mut refait, mut ici, mut change, mut dedans) = (String::new(), 0, false, false);
    while ici < lettres.len() {
        dedans = (dedans || lettres[ici] == '{') && lettres[ici] != '}';
        if dedans || !lettres[ici].is_ascii_digit() || ici > 0 && lettres[ici - 1].is_alphanumeric() {
            refait.push(lettres[ici]);
            ici += 1;
            continue;
        }
        let (debut, mut dit) = (ici, String::new());
        while voir(ici).is_ascii_digit()
            || (matches!(voir(ici), ',' | '.') || voir(ici).is_whitespace() && voir(ici + 3).is_ascii_digit())
                && voir(ici + 1).is_ascii_digit()
        {
            if !voir(ici).is_whitespace() {
                dit.push(if voir(ici) == '.' { ',' } else { voir(ici) });
            }
            ici += 1;
        }
        let mot: String = lettres[ici..]
            .iter()
            .skip_while(|c| c.is_whitespace())
            .take_while(|c| c.is_alphabetic())
            .collect();
        let compte = |nom: &str| mot.chars().count() > 2 && nom.to_lowercase().contains(&mot.to_lowercase());
        let mut memes = connus
            .iter()
            .filter(|(valeur, nom, libelle)| *valeur == dit && (dit.len() > 1 || compte(nom) || compte(libelle)));
        match (memes.next(), memes.next()) {
            (Some((_, nom, _)), None) if !voir(ici).is_alphabetic() => {
                refait.push_str(&format!("{{{nom}}}"));
                change = true;
            }
            _ => refait.extend(&lettres[debut..ici]),
        }
    }
    change.then_some(refait)
}

#[cfg(test)]
mod essais {
    use super::*;

    fn dire(morceau: &Morceau) -> Option<(String, Vec<String>)> {
        let Morceau::Valeur(cle) = morceau else { return None };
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
        let cites = |texte: &str| morceaux(texte).unwrap();
        assert_eq!(cites("{round(f, 1)}"), cites("{f}"));
        assert!(matches!(&cites("{V - C}")[0], Morceau::Calcul(ecrit, _) if ecrit == "V - C"));
    }

    #[test]
    fn cite_les_nombres_recopies() {
        let connus: Vec<(String, String, String)> = [
            ("11,5", "f", "Flèche"),
            ("20", "limit f", ""),
            ("1264,64", "M", "Mensualité"),
            ("2", "n", "Nombre de couches"),
            ("300", "a", ""),
            ("300", "b", ""),
        ]
        .map(|(valeur, nom, libelle)| (valeur.into(), nom.into(), libelle.into()))
        .into();
        for (ecrite, voulue) in [
            (
                "Elle plie de 11.5 mm, sous 20 mm.",
                Some("Elle plie de {f} mm, sous {limit f} mm."),
            ),
            ("1\u{202f}264,64 € par mois", Some("{M} € par mois")),
            ("En 2 couches.", Some("En {n} couches.")),
            ("En 2 étapes, {f} puis 7.", None),
            ("Un IPE300, le R20a, 20e : 300 ou 300.", None),
            ("{f:.20f}", None),
        ] {
            assert_eq!(citer(ecrite, &connus).as_deref(), voulue, "{ecrite}");
        }
    }
}
