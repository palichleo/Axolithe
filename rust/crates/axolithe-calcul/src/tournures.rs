//! Des tournures que les modèles emploient et que la feuille n'a pas, dites avec ses lignes à elle : une étendue sur sa propre ligne
//! (`x = 0..L`), une courbe écrite avec sa formule (`curve y(x) = x^2`), une comparaison qui a un nom (`ok = f <= L/300`), un tableau
//! qui avance d'un pas ou d'une valeur à l'autre (`table T: x = 0..3000 step 100`).

use crate::lecture::est_un_nom;
use crate::nombre_ecrit::{Ecrit, nombre_ecrit};
use crate::noms::{a_son_mot, remplacer};

/// Une ligne coupée : ce qui se lit, puis le libellé et l'aide, leur barre comprise.
fn coupee(ligne: &str) -> (&str, &str) {
    ligne.split_at(ligne.find('|').unwrap_or(ligne.len()))
}

/// `x = 0..R` : la variable et son étendue. (« n = 20 in 1..50 » : un nombre et ses bornes.)
fn etendue(ligne: &str) -> Option<(&str, &str)> {
    let (formule, _) = coupee(ligne);
    let (nom, etendue) = formule.split_once('=')?;
    let nom = nom.split('[').next()?.trim();
    let un_nom = est_un_nom(nom)
        || nom
            .split_once(':')
            .is_some_and(|(table, rang)| est_un_nom(table.trim()) && est_un_nom(rang.trim()));
    (un_nom && etendue.contains("..") && !etendue.contains('(') && !etendue.contains(" in "))
        .then_some((nom, etendue.trim()))
}

/// `T_k = 1..12` ou `T: k = 1..12`, quand le texte a des colonnes `T.a` et aucune ligne `table T` : la ligne qui manque.
fn tableaux_oublies(texte: &str) -> String {
    let sans_tableau = |table: &str| {
        !texte
            .lines()
            .any(|ligne| ligne.trim_start().starts_with(&format!("table {table}")))
    };
    let refaites = texte.lines().map(|ligne| {
        let (formule, suite) = coupee(ligne);
        // `B.poste = Loyer, Courses` : une colonne de mots est la liste des rangs.
        let mots = formule.split_once('=').and_then(|(gauche, droite)| {
            let (table, _) = gauche.split('[').next()?.trim().split_once('.')?;
            let mots: Vec<&str> = droite.split(',').map(str::trim).collect();
            let des_mots = mots.len() > 1
                && mots
                    .iter()
                    .all(|mot| mot.starts_with(char::is_alphabetic) && !mot.contains(['*', '/', '+', '(']));
            (des_mots && est_un_nom(table) && sans_tableau(table))
                .then(|| format!("table {table}: {} {suite}", mots.join(", ")))
        });
        let comptee = etendue(ligne).and_then(|(nom, etendue)| {
            let (table, rang) = nom.split_once(':').or_else(|| nom.rsplit_once('_'))?;
            let (table, rang) = (table.trim(), rang.trim());
            let colonnes = texte
                .lines()
                .any(|autre| autre.trim_start().starts_with(&format!("{table}.")));
            (colonnes && est_un_nom(rang) && sans_tableau(table))
                .then(|| format!("table {table}: {rang} = {etendue} {suite}"))
        });
        mots.or(comptee)
            .map_or_else(|| ligne.to_owned(), |refaite| refaite.trim_end().to_owned())
    });
    refaites.collect::<Vec<_>>().join("\n")
}

/// Les valeurs que prend une variable de tableau : `a`, `a + pas`…, ou chacune écrite.
enum Valeurs {
    Pas { de: f64, pas: f64, combien: usize },
    Ecrites(Vec<String>),
}

fn nombre(texte: &str) -> Option<f64> {
    match nombre_ecrit(texte.trim())? {
        Ecrit::Nombre {
            valeur, unite: None, ..
        } => Some(valeur.valeur()),
        Ecrit::Nombre { unite: Some(_), .. } | Ecrit::Ambigu(_) => None,
    }
}

fn valeurs(ecrites: &str) -> Option<Valeurs> {
    let Some((de, suite)) = ecrites.split_once("..") else {
        let toutes: Vec<&str> = ecrites.split(',').map(str::trim).collect();
        let nombres = toutes.len() > 1 && toutes.iter().all(|une| nombre(une).is_some());
        return nombres.then(|| Valeurs::Ecrites(toutes.into_iter().map(str::to_owned).collect()));
    };
    let suite = suite.trim();
    let fin = suite.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-')) || suite.starts_with('.'))?;
    let (a, reste) = suite.split_at(fin);
    let a = a.trim_end_matches('.');
    let reste = reste.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '/' | ',' | '.'));
    let reste = ["step", "by", "pas", "par"]
        .iter()
        .find_map(|mot| reste.strip_prefix(mot))
        .unwrap_or(reste);
    let (de, a, pas) = (
        nombre(de)?,
        nombre(a)?,
        nombre(reste.trim_start_matches([' ', '=', ':']))?,
    );
    let combien = (a - de) / pas;
    // (La feuille dit elle-même qu'un tableau est trop long.)
    (pas > 0.0 && (1.0..=100_000.0).contains(&combien)).then_some(Valeurs::Pas {
        de,
        pas,
        combien: (combien + 1e-9) as usize,
    })
}

/// `table T: x = 0..3000 step 100` : des rangs comptés, et `x` en première colonne, avec l'unité que `x` a déjà ailleurs.
fn tableaux_a_pas(texte: &str) -> String {
    let mut lignes: Vec<String> = texte.lines().map(str::to_owned).collect();
    let mut rang = 0;
    while rang < lignes.len() {
        let ligne = lignes[rang].clone();
        rang += 1;
        let (formule, suite) = coupee(&ligne);
        let lue = formule.trim_start().strip_prefix("table ").and_then(|dite| {
            let (table, dite) = dite.split_once(':')?;
            let (variable, ecrites) = dite.split_once('=')?;
            let (ecrites, unite) = match ecrites.trim().strip_suffix(']').and_then(|dite| dite.rsplit_once('[')) {
                Some((ecrites, unite)) => (ecrites.trim(), Some(unite.to_owned())),
                None => (ecrites.trim(), None),
            };
            let (table, variable) = (table.trim(), variable.trim());
            let valeurs = valeurs(ecrites)?;
            (est_un_nom(table) && est_un_nom(variable)).then(|| (table.to_owned(), variable.to_owned(), valeurs, unite))
        });
        let Some((table, variable, valeurs, unite)) = lue else {
            continue;
        };
        let colonne = format!("{table}.{variable}");
        let compteur = if variable == "k" { "i" } else { "k" };
        let ailleurs = || {
            lignes.iter().find_map(|autre| {
                // `f [Hz] = 5000`, ou `f = 5000 [Hz]`.
                let (gauche, droite) = coupee(autre).0.split_once('=')?;
                let (nom, unite) = gauche.split_once('[').unwrap_or((gauche, ""));
                let unite = unite.trim().trim_end_matches(']');
                let unite = if unite.is_empty() {
                    droite.trim().strip_suffix(']')?.split_once('[')?.1
                } else {
                    unite
                };
                (nom.trim() == variable).then(|| unite.to_owned())
            })
        };
        let unite = unite
            .or_else(ailleurs)
            .map(|unite| format!(" [{unite}]"))
            .unwrap_or_default();
        let (compte, dites) = match valeurs {
            Valeurs::Pas { de, pas, combien } => (format!("0..{combien}"), format!("{de} + {pas}*{compteur}")),
            Valeurs::Ecrites(toutes) => (format!("1..{}", toutes.len()), toutes.join(", ")),
        };
        for autre in &mut lignes {
            if autre.trim_start().starts_with(&format!("{table}.")) {
                let (formule, suite) = coupee(autre);
                *autre =
                    remplacer(formule, &variable, &colonne).replace(&format!("{table}.{colonne}"), &colonne) + suite;
            }
        }
        lignes[rang - 1] = format!("table {table}: {compteur} = {compte} {suite}")
            .trim_end()
            .to_owned();
        lignes.insert(rang, format!("{colonne}{unite} = {dites} | {variable}"));
        rang += 1;
    }
    lignes.join("\n")
}

pub fn dites_autrement(texte: &str) -> String {
    let texte = &tableaux_a_pas(&tableaux_oublies(texte));
    let etendues: Vec<(&str, &str)> = texte.lines().filter_map(etendue).collect();
    let mut lignes = Vec::new();
    for ligne in texte.lines() {
        if etendue(ligne).is_some() {
            continue;
        }
        match ligne.trim_start().strip_prefix("curve ") {
            Some(courbe) => lignes.extend(une_courbe(courbe, &etendues)),
            None => lignes.push(une_comparaison(ligne).unwrap_or_else(|| ligne.to_owned())),
        }
    }
    lignes.join("\n")
}

/// `courbe` : ce qui suit `curve`. Sa formule va sur sa propre ligne, et son étendue la suit.
fn une_courbe(courbe: &str, etendues: &[(&str, &str)]) -> Vec<String> {
    let (corps, suite) = coupee(courbe);
    let (corps, dite) = match corps.rsplit_once(',').filter(|(_, fin)| fin.contains("..")) {
        Some((corps, etendue)) => (corps.trim(), Some(etendue.trim().to_owned())),
        None => (corps.trim(), None),
    };
    let fonction = corps.split_once('=').and_then(|(gauche, formule)| {
        let (nom, variable) = gauche.split('[').next()?.trim().strip_suffix(')')?.split_once('(')?;
        (est_un_nom(nom) && est_un_nom(variable.trim())).then_some((
            gauche.trim(),
            nom,
            variable.trim(),
            formule.trim(),
        ))
    });
    // `curve T.P(x), x = 0..3000` : une colonne a déjà ses lignes.
    if let Some((colonne, _)) = corps.split_once('(')
        && let Some((table, sienne)) = colonne.trim().split_once('.')
        && est_un_nom(table)
        && est_un_nom(sienne)
    {
        return vec![format!("curve {} {suite}", colonne.trim()).trim_end().to_owned()];
    }
    let connue = |variable: &str| {
        etendues
            .iter()
            .find(|(nom, _)| *nom == variable)
            .map(|(_, etendue)| format!("{variable} = {etendue}"))
    };
    let (avant, corps, dite) = match fonction {
        Some((gauche, nom, variable, formule)) => (
            Some(format!("{gauche} = {formule}")),
            format!("{nom}({variable})"),
            dite.or_else(|| connue(variable)),
        ),
        None => {
            let sienne = etendues
                .iter()
                .find(|(nom, _)| cite(corps, nom))
                .and_then(|(nom, _)| connue(nom));
            (None, corps.to_owned(), dite.or(sienne))
        }
    };
    let etendue = dite.map(|dite| format!(", {dite}")).unwrap_or_default();
    let courbe = format!("curve {corps}{etendue} {suite}").trim_end().to_owned();
    avant.into_iter().chain([courbe]).collect()
}

/// `texte` contient ce nom, entier.
fn cite(texte: &str, nom: &str) -> bool {
    texte
        .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '.')
        .any(|mot| mot == nom)
}

/// `ok = f <= L/300 | Passe ?` : une limite.
fn une_comparaison(ligne: &str) -> Option<String> {
    let (formule, suite) = coupee(ligne);
    let (nom, comparee) = formule.split_once('=')?;
    let comparee = comparee.replace('≤', "<=").replace('≥', ">=");
    let seule = comparee.matches(['<', '>']).count() == 1 && !comparee.contains("if");
    (!a_son_mot(ligne) && est_un_nom(nom.split('[').next()?.trim()) && seule)
        .then(|| format!("limit {} {suite}", comparee.trim()).trim_end().to_owned())
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn une_courbe_avec_sa_formule_et_son_etendue_a_part() {
        for (ecrite, voulue) in [
            (
                "R [m] = 40\nx = 0..R | Position\ncurve y(x) = x*(R - x) | Trajectoire",
                "R [m] = 40\ny(x) = x*(R - x)\ncurve y(x), x = 0..R | Trajectoire",
            ),
            (
                "curve y(x) [m] = 2*x, x = 0..5 [s]",
                "y(x) [m] = 2*x\ncurve y(x), x = 0..5 [s]",
            ),
            ("x = 0..3\ncurve 2*x^2", "curve 2*x^2, x = 0..3"),
            (
                "f(x) = 2*x\ncurve f(x), x = 0..5 | F",
                "f(x) = 2*x\ncurve f(x), x = 0..5 | F",
            ),
            ("curve T.a | Reste", "curve T.a | Reste"),
            ("curve T.P(x), x = 0..3000 [rpm] | P", "curve T.P | P"),
            (
                "table T: k = 1..3\nn = 20 in 1..50",
                "table T: k = 1..3\nn = 20 in 1..50",
            ),
        ] {
            assert_eq!(dites_autrement(ecrite), voulue, "{ecrite}");
        }
    }

    #[test]
    fn un_tableau_avance_d_un_pas_ou_d_une_valeur_a_l_autre() {
        for (ecrite, voulue) in [
            (
                "n [tr/min] = 1500\ntable T: n = 0..3000 step 100 | Vitesses\nT.P [kW] = 2*pi*n*C",
                "n [tr/min] = 1500\ntable T: k = 0..30 | Vitesses\nT.n [tr/min] = 0 + 100*k | n\nT.P [kW] = 2*pi*T.n*C",
            ),
            (
                "table T: f = 0..5000 25\nT.g = f*T.f",
                "table T: k = 0..200\nT.f = 0 + 25*k | f\nT.g = T.f*T.f",
            ),
            (
                "f = 5000 [Hz]\ntable T: f = 0..100 25\nT.g = f",
                "f = 5000 [Hz]\ntable T: k = 0..4\nT.f [Hz] = 0 + 25*k | f\nT.g = T.f",
            ),
            (
                "T: k = 20..50 | Balayage\nT.f [Hz] = 10*k",
                "table T: k = 20..50 | Balayage\nT.f [Hz] = 10*k",
            ),
            (
                "table T: k = 0..3 / 0.5 [m]",
                "table T: i = 0..6\nT.k [m] = 0 + 0.5*i | k",
            ),
            (
                "p [€/L] = 1.82\ntable P: p = 1.70, 1.82, 1.95 | Prix\nP.c [€] = 50*P.p",
                "p [€/L] = 1.82\ntable P: k = 1..3 | Prix\nP.p [€/L] = 1.70, 1.82, 1.95 | p\nP.c [€] = 50*P.p",
            ),
            ("T_k = 1..12\nT.a = k*2", "table T: k = 1..12\nT.a = k*2"),
            (
                "B.poste = Loyer, Courses | Dépenses\nB.x [€] = 820, 380",
                "table B: Loyer, Courses | Dépenses\nB.x [€] = 820, 380",
            ),
        ] {
            assert_eq!(dites_autrement(ecrite), voulue, "{ecrite}");
        }
        for pareil in [
            "table T: k = 1..n",
            "table T: k = 1..12 | Mois",
            "table B: Loyer, Courses",
            "B.x = 1, 2",
            "table T: k = 0..L/2",
        ] {
            assert_eq!(dites_autrement(pareil), pareil);
        }
    }

    #[test]
    fn une_comparaison_nommee_est_une_limite() {
        assert_eq!(
            dites_autrement("verif [ ] = MEd <= MRd | Passe ?"),
            "limit MEd <= MRd | Passe ?"
        );
        assert_eq!(dites_autrement("ok = f ≤ L/300"), "limit f <= L/300");
        for pareille in [
            "a = if(b > c, 1, 2)",
            "limit f <= L/300",
            "answer: a = b < c",
            "a = b*2 | b < c",
        ] {
            assert_eq!(dites_autrement(pareille), pareille);
        }
    }
}
