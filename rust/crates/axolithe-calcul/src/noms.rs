//! Les noms tels que les modèles les écrivent, ramenés à un seul mot chacun, partout où ils sont cités : « Surface à peindre = … », dont la
//! ligne garde les mots comme libellé ; `{total}` au milieu d'une formule ; et les cases d'un tableau données une par une
//! (`B.loyer = 820`), qui sont de simples données.

use std::collections::BTreeSet;

use crate::fautes::Cle;
use crate::feuille::Feuille;
use crate::lecture::{est_reserve, est_un_nom};
use crate::unites::{self, Lecture};

/// Les lignes qui commencent par un de ces mots ne nomment pas une grandeur.
const MOTS: [&str; 9] = [
    "title",
    "answer",
    "not checked",
    "remove",
    "check",
    "limit",
    "curve",
    "table",
    "group",
];

fn sans_puce(ligne: &str) -> &str {
    ligne.trim_start_matches(['-', '*', ' ', '\t'])
}

/// Elle commence par un des mots de la feuille, pas par le nom d'une grandeur.
pub fn a_son_mot(ligne: &str) -> bool {
    let bas = sans_puce(ligne).to_lowercase();
    MOTS.iter().any(|mot| {
        bas.strip_prefix(mot)
            .is_some_and(|suite| !suite.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
    })
}

fn en_un_mot(nom: &str) -> Option<String> {
    let mots: Vec<&str> = nom
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|mot| !mot.is_empty())
        .collect();
    let nom = mots.join("_");
    (mots.len() > 1 && est_un_nom(&nom) && !est_reserve(&nom)).then_some(nom)
}

/// Ce qui est à gauche du signe égal, sans l'unité.
fn gauche(ligne: &str) -> Option<&str> {
    let nue = sans_puce(ligne);
    Some(nue[..nue.find('=')?].split('[').next()?.trim())
}

/// Le nom de cette ligne, quand il a plusieurs mots.
fn long(ligne: &str) -> Option<(&str, String)> {
    if a_son_mot(ligne) {
        return None;
    }
    let nom = gauche(ligne)?;
    // (« f(x) », « T.a » : ce ne sont pas des mots.)
    if nom.contains(['.', '"', '{'])
        || !nom.contains(' ')
        || nom.split_once('(').is_some_and(|(avant, _)| est_un_nom(avant))
    {
        return None;
    }
    en_un_mot(nom).map(|un| (nom, un))
}

/// `texte` avec chaque nom en un seul mot. `feuille` : ceux qu'elle connaît déjà, par leur libellé.
pub fn en_un_seul_mot(texte: &str, feuille: &Feuille) -> String {
    let texte = sans_cases(&unites_entre_crochets(&sans_accolades(texte)), feuille);
    let mut noms: Vec<(String, String)> = texte
        .lines()
        .filter_map(long)
        .map(|(ecrit, nom)| (ecrit.to_owned(), nom))
        .collect();
    for ligne in feuille.lignes() {
        if let Some(nom) = en_un_mot(&ligne.libelle).filter(|nom| *nom == ligne.cle.to_string()) {
            noms.push((ligne.libelle.clone(), nom));
        }
    }
    // Le plus long d'abord : « prix du litre » avant « prix ».
    noms.sort_by_key(|(ecrit, _)| std::cmp::Reverse(ecrit.len()));
    let refaites = texte.lines().map(|ligne| {
        let (formule, suite) = ligne.split_at(ligne.find('|').unwrap_or(ligne.len()));
        let refaite = noms.iter().fold(formule.to_owned(), |formule, (ecrit, nom)| {
            remplacer(&formule, ecrit, nom)
        });
        match long(ligne) {
            Some((ecrit, _)) if suite.is_empty() => format!("{refaite} | {ecrit}"),
            _ => refaite + suite,
        }
    });
    refaites.collect::<Vec<_>>().join("\n")
}

/// « Énergie par mois (kWh) = … » : ce qui suit un nom en plusieurs mots, si c'est une unité que l'on connaît.
fn unites_entre_crochets(texte: &str) -> String {
    let refaites = texte.lines().map(|ligne| {
        let unite = gauche(ligne)
            .filter(|_| !a_son_mot(ligne))
            .and_then(|nom| nom.strip_suffix(')')?.rsplit_once(" ("))
            .filter(|(nom, unite)| {
                !ligne[..ligne.find('=').unwrap_or(0)].contains('[')
                    && !nom.is_empty()
                    && unites::lue(unite, Lecture::Compte).is_ok_and(|lue| !lue.dimension.est_aucune())
            });
        match unite {
            Some((nom, unite)) => ligne.replacen(&format!("{nom} ({unite})"), &format!("{nom} [{unite}]"), 1),
            None => ligne.to_owned(),
        }
    });
    refaites.collect::<Vec<_>>().join("\n")
}

/// `{total [€]} + 3` : les accolades d'une réponse, mises dans une formule.
fn sans_accolades(texte: &str) -> String {
    let refaites = texte.lines().map(|ligne| {
        let (formule, suite) = ligne.split_at(ligne.find('|').unwrap_or(ligne.len()));
        if !formule.contains('{') || formule.contains('\\') || a_son_mot(ligne) {
            return ligne.to_owned();
        }
        let mut morceaux = formule.split('{');
        let mut nue = morceaux.next().unwrap_or_default().to_owned();
        for morceau in morceaux {
            let (cite, apres) = morceau.split_once('}').unwrap_or((morceau, ""));
            nue.push_str(cite.split('[').next().unwrap_or_default().trim());
            nue.push_str(apres);
        }
        nue + suite
    });
    refaites.collect::<Vec<_>>().join("\n")
}

/// `table B: Loyer, Courses`, puis `B.Loyer [€] = 820` : une case par ligne, au lieu d'une colonne. Chacune devient une donnée, et le
/// tableau s'en va s'il n'a pas de colonne.
fn sans_cases(texte: &str, feuille: &Feuille) -> String {
    let mut refait = sans_tableau(texte, feuille);
    for ligne in texte.lines() {
        let Some((table, rangs)) = sans_puce(ligne)
            .strip_prefix("table ")
            .and_then(|suite| suite.split_once(':'))
        else {
            continue;
        };
        let table = table.trim();
        if rangs.contains("..") || !est_un_nom(table) {
            continue;
        }
        let rangs = rangs.split('|').next().unwrap_or_default();
        let siens: Vec<String> = rangs
            .split(',')
            .map(|rang| rang.trim().replace(' ', "_").to_lowercase())
            .collect();
        let (mut cases, mut colonnes) = (Vec::new(), 0);
        for nom in texte.lines().filter(|autre| !a_son_mot(autre)).filter_map(gauche) {
            let Some(case) = nom.strip_prefix(table).and_then(|suite| suite.strip_prefix('.')) else {
                continue;
            };
            let numero = !case.is_empty() && case.chars().all(|c| c.is_ascii_digit());
            if numero || siens.contains(&case.replace(' ', "_").to_lowercase()) {
                cases.push((nom.to_owned(), format!("{table}_{}", case.replace(' ', "_"))));
            } else {
                colonnes += 1;
            }
        }
        if cases.is_empty() {
            continue;
        }
        for (ecrit, nom) in &cases {
            refait = remplacer(&refait, ecrit, nom);
        }
        if colonnes == 0 {
            refait = refait
                .lines()
                .filter(|autre| *autre != ligne)
                .collect::<Vec<_>>()
                .join("\n");
        }
    }
    refait
}

/// `L.net = …` sans aucun tableau `L`, et dont une autre ligne se sert comme d'un nombre (`C = L.net*5`, « {L.net} litres ») : un simple
/// nom, écrit avec un point. Personne ne s'en sert : c'est une colonne dont le tableau manque.
fn sans_tableau(texte: &str, feuille: &Feuille) -> String {
    const DU_TABLEAU: [&str; 7] = ["prev", "sum", "last", "first", "max", "min", "mean"];
    let tables: BTreeSet<&str> = texte
        .lines()
        .filter(|ligne| !a_son_mot(ligne))
        .filter_map(gauche)
        .filter_map(|nom| nom.split_once('.'))
        .filter(|(table, colonne)| est_un_nom(table) && est_un_nom(colonne))
        .map(|(table, _)| table)
        .collect();
    let mut refait = texte.to_owned();
    for table in tables {
        let colonnes: BTreeSet<&str> = texte
            .lines()
            .filter_map(gauche)
            .filter_map(|nom| nom.strip_prefix(table)?.strip_prefix('.'))
            .collect();
        let ligne_du_tableau = format!("table {table}");
        let existe = feuille.ligne(&Cle::Table(table.to_owned())).is_some()
            || texte
                .lines()
                .any(|ligne| sans_puce(ligne).starts_with(&ligne_du_tableau));
        let voulu = DU_TABLEAU.iter().any(|mot| texte.contains(&format!("{mot}({table}.")))
            || texte.contains(&format!("curve {table}."))
            || colonnes
                .iter()
                .any(|colonne| droite_en_liste(texte, &format!("{table}.{colonne}")));
        let ailleurs = texte
            .lines()
            .filter(|ligne| gauche(ligne).is_none_or(|nom| !nom.starts_with(&format!("{table}."))))
            .any(|ligne| {
                colonnes
                    .iter()
                    .any(|colonne| remplacer(ligne, &format!("{table}.{colonne}"), "") != ligne)
            });
        if existe || voulu || !ailleurs {
            continue;
        }
        for colonne in colonnes {
            refait = remplacer(&refait, &format!("{table}.{colonne}"), &format!("{table}_{colonne}"));
        }
    }
    refait
}

/// `B.x = 800, 350` : une colonne, même sans son tableau.
fn droite_en_liste(texte: &str, nom: &str) -> bool {
    texte.lines().filter(|ligne| gauche(ligne) == Some(nom)).any(|ligne| {
        let formule = ligne.split('|').next().unwrap_or_default();
        formule.contains(',') && !formule.contains('(')
    })
}

/// `ecrit`, là où il est seul : pas au milieu d'un autre mot.
pub fn remplacer(texte: &str, ecrit: &str, nom: &str) -> String {
    let dans_un_mot = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let (mut refait, mut reste) = (String::new(), texte);
    while let Some(rang) = reste.find(ecrit) {
        let (avant, suite) = reste.split_at(rang);
        let suite = &suite[ecrit.len()..];
        refait.push_str(avant);
        let seul = !dans_un_mot(refait.chars().next_back()) && !dans_un_mot(suite.chars().next());
        refait.push_str(if seul { nom } else { ecrit });
        reste = suite;
    }
    refait + reste
}

#[cfg(test)]
mod essais {
    use super::*;

    fn refait(texte: &str) -> String {
        en_un_seul_mot(texte, &Feuille::default())
    }

    #[test]
    fn un_nom_en_plusieurs_mots_devient_un_seul() {
        let texte = refait(
            "title: Peinture\nPrix du litre [€] = 6 | Prix\nPrix du litre TTC [€] = Prix du litre * 1.2\nSurface (2 couches) = 3\nanswer: {Prix du litre TTC} le litre.",
        );
        assert_eq!(
            texte,
            "title: Peinture\nPrix_du_litre [€] = 6 | Prix\nPrix_du_litre_TTC [€] = Prix_du_litre * 1.2 | Prix du litre TTC\nSurface_2_couches = 3 | Surface (2 couches)\nanswer: {Prix_du_litre_TTC} le litre."
        );
        // Plus tard, il est cité comme il s'affiche.
        let feuille = Feuille::default().avec(&texte).0;
        assert_eq!(
            en_un_seul_mot("x = 2*Prix du litre TTC", &feuille),
            "x = 2*Prix_du_litre_TTC"
        );
        assert_eq!(
            refait("Taux net = 3\nx = Taux nette + Taux net"),
            "Taux_net = 3 | Taux net\nx = Taux nette + Taux_net"
        );
        for pareil in ["f(x) = 2*x\nT.a = 3", "limit V <= 3\nanswer: {a b} = 3", "checkup = 3"] {
            assert_eq!(refait(pareil), pareil);
        }
    }

    #[test]
    fn des_accolades_et_des_cases_se_lisent_quand_meme() {
        assert_eq!(
            refait("t [€] = {c [€]} + {p}*2 | T\nanswer: {t}"),
            "t [€] = c + p*2 | T\nanswer: {t}"
        );
        assert_eq!(
            refait(
                "table B: Loyer, Frais fixes | Budget\nB.loyer [€] = 820\nB.frais_fixes [€] = 65\ntotal [€] = B.loyer + B.frais_fixes"
            ),
            "B_loyer [€] = 820\nB_frais_fixes [€] = 65\ntotal [€] = B_loyer + B_frais_fixes"
        );
        assert_eq!(
            refait("table D: Poste\nD.1 = 3\nD.x = 2"),
            "table D: Poste\nD_1 = 3\nD.x = 2"
        );
        assert_eq!(
            refait("Énergie par mois (kWh) = 3*Prix (€)"),
            "Énergie_par_mois [kWh] = 3*Prix (€) | Énergie par mois"
        );
        assert_eq!(
            refait("L.brut [L] = 3\nL.net [L] = L.brut*2\nC [€] = L.net*5"),
            "L_brut [L] = 3\nL_net [L] = L_brut*2\nC [€] = L_net*5"
        );
        let oublie = "T.a = prev(T.a, 0) + 1\nB.x [€] = 800, 350";
        assert_eq!(refait(oublie), oublie);
        let colonne = "table B: Loyer, Courses\nB.x [€] = 820, 380";
        assert_eq!(refait(colonne), colonne);
    }
}
