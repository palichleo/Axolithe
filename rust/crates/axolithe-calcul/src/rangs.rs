//! Une seule ligne d'un tableau, citée par son nom : `B.x[Loyer]`, `B.x.Loyer`, `B.x(Loyer)`. La feuille les numérote, `B.x[1]` :
//! c'est ainsi qu'elle se lit ensuite partout.

use std::collections::BTreeMap;

use crate::fautes::Cle;
use crate::feuille::Feuille;
use crate::ligne::{Contenu, Lignes};

fn est_dans_un_nom(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Ce qui fait reconnaître un nom de ligne : ni guillemets, ni majuscules, ni blancs.
fn reconnu(nom: &str) -> String {
    let nu = nom.trim_matches(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '“' | '”'));
    nu.replace(' ', "_").to_lowercase()
}

/// Les tableaux dont les lignes ont un nom, ceux du texte d'abord.
fn tableaux(texte: &str, feuille: &Feuille) -> BTreeMap<String, Vec<String>> {
    let mut tous: BTreeMap<String, Vec<String>> = feuille
        .lignes()
        .iter()
        .filter_map(|ligne| match (&ligne.cle, &ligne.contenu) {
            (Cle::Table(nom), Contenu::Table(Lignes::Nommees(noms))) => {
                Some((nom.clone(), noms.iter().map(|nom| reconnu(nom)).collect()))
            }
            _ => None,
        })
        .collect();
    for ligne in texte.lines() {
        let Some((nom, rangs)) = ligne
            .trim_start_matches(['-', '*', ' ', '\t'])
            .strip_prefix("table ")
            .and_then(|suite| suite.split_once(':'))
        else {
            continue;
        };
        let rangs = rangs.split('|').next().unwrap_or_default();
        if rangs.contains('=') || rangs.contains("..") {
            tous.remove(nom.trim());
        } else {
            tous.insert(nom.trim().to_owned(), rangs.split(',').map(reconnu).collect());
        }
    }
    tous
}

/// `texte`, chaque ligne citée par son nom citée par son numéro. `feuille` : les tableaux qu'elle tient déjà.
pub fn numerotes(texte: &str, feuille: &Feuille) -> String {
    let tableaux = tableaux(texte, feuille);
    let refaites = texte.lines().map(|ligne| {
        tableaux.iter().fold(ligne.to_owned(), |ligne, (table, rangs)| {
            une_ligne(&ligne, table, rangs)
        })
    });
    refaites.collect::<Vec<_>>().join("\n")
}

fn une_ligne(ligne: &str, table: &str, rangs: &[String]) -> String {
    let (mut refaite, mut reste) = (String::new(), ligne);
    while let Some(ou) = reste.find(&format!("{table}.")) {
        let (avant, ici) = reste.split_at(ou);
        refaite.push_str(avant);
        // (À gauche du signe égal, `B.x[h] = …` : une unité.)
        let a_gauche = refaite.trim_start_matches(['-', '*', ' ', '\t']).is_empty();
        let colonne = ici[table.len() + 1..]
            .find(|c| !est_dans_un_nom(c))
            .map_or(ici.len(), |fin| table.len() + 1 + fin);
        let (nommee, suite) = ici.split_at(colonne);
        refaite.push_str(nommee);
        reste = suite;
        if a_gauche || avant.ends_with(est_dans_un_nom) {
            continue;
        }
        let Some((nom, apres)) = nom_cite(suite) else { continue };
        if let Some(rang) = rangs.iter().position(|sien| *sien == reconnu(nom)) {
            refaite.push_str(&format!("[{}]", rang + 1));
            reste = apres;
        }
    }
    refaite + reste
}

/// `[Loyer]`, `(Loyer)` ou `.Loyer` : le nom, et ce qui le suit.
fn nom_cite(suite: &str) -> Option<(&str, &str)> {
    if let Some(dedans) = suite.strip_prefix('[') {
        dedans.split_once(']')
    } else if let Some(dedans) = suite.strip_prefix('(') {
        dedans.split_once(')')
    } else {
        let nom = suite.strip_prefix('.')?;
        Some(nom.split_at(nom.find(|c| !est_dans_un_nom(c)).unwrap_or(nom.len())))
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn une_ligne_citee_par_son_nom_l_est_par_son_numero() {
        let base = "table B: Loyer, Courses du mois | Budget\nB.x [€] = 820, 380 | Montant\n";
        for (ecrite, voulue) in [
            ("a = B.x[Loyer] + B.x.Courses_du_mois", "a = B.x[1] + B.x[2]"),
            ("a = B.x(\"courses du mois\")*2", "a = B.x[2]*2"),
            ("answer: {B.x[Loyer]} de loyer", "answer: {B.x[1]} de loyer"),
            // Ni une unité, ni un autre tableau, ni une ligne qui n'existe pas.
            ("B.y[Loyer] = 1, 2", "B.y[Loyer] = 1, 2"),
            ("a = AB.x.Loyer", "a = AB.x.Loyer"),
            ("a = B.x[Essence]", "a = B.x[Essence]"),
            ("a = sum(B.x) + last(B.x)", "a = sum(B.x) + last(B.x)"),
        ] {
            let refait = numerotes(&format!("{base}{ecrite}"), &Feuille::default());
            assert_eq!(refait.lines().last(), Some(voulue), "{ecrite}");
            // Le tableau envoyé la fois d'avant.
            let (feuille, _) = Feuille::default().avec(base);
            assert_eq!(numerotes(ecrite, &feuille), voulue, "{ecrite}");
        }
    }
}
