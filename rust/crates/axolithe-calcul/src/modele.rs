//! Ce que le modèle lit de la feuille : à quoi elle sert, comment l'écrire, ce que ses lignes ont donné. En anglais, comme les
//! autres outils. Aucun de ces textes ne se change sans mesurer avant et après (`AGENTS.md`).

use crate::calcul::{Calcul, Corps, Preuve, Recoupement, Tableau};
use crate::changement::Changement;
use crate::fautes::{Cle, Faute};

/// À quoi elle sert : lu dans chaque conversation, il est court.
pub const DESCRIPTION: &str = "Show the user a live worksheet: linked calculations with their formulas, tables, curves, a limit and an answer. You write lines, Axolithe computes, checks and draws them, and the user can change any number without you. Use it when the numbers they give take several linked calculations, each feeding the next, or when they want those numbers year by year, in a curve or open to change. When they give no numbers, or when one operation is enough (a percentage, a conversion, a sum), just answer. It is not an Excel file. Call it once without lines to read how to write them.";
pub const LIGNES: &str = "The lines to add or change";

/// Comment l'écrire : rendu une fois, à qui s'en sert.
pub const GUIDE: &str = "One line each: name [unit] = number or formula | label | help. A name is one word (C, rate, total); the label is in the user's language.
title: Heater
P [kW] = 1.5 | Power
h [h/day] = 6 | Use
d [day] = 30 | Days
p [€/kWh] = 0.25 | Price
s [%] = 10 | Saving
C [€] = P*h*d*p*(1 - s) | Monthly cost
table T: k = 1..12 | Month by month
T.c [€] = C | Cost
T.t [€] = prev(T.t, 0) + T.c | Total
check C = last(T.t)/12
curve C(h), h = 0..24 [h/day] | Cost by use
limit C <= 80 | Budget
answer: It costs {C} a month, {last(T.t)} a year.
answer if broken: {C} a month is over {limit C}.

- A number alone is data the user can change.
- Give every quantity its unit, prices and constants too: 0.25 [€/kWh], 9.81 [m/s2], 3 [%/year]. Units then convert by themselves: never write 1000 or 3.6, nor *100 or /100 for a [%].
- check, right after a line, gets the same result another way: a sum, an integral, a table, or put back in its equation. The same formula again proves nothing.
- Rows with names: table B: Rent, Food | Budget, then one line per column, with all its rows: B.x [€] = 800, 350 | Amount. Then sum(B.x), or one row: B.x[Food].
- A table counts its rows: table T: k = 0..20, then T.x [m] = k/4; one row is T.x[6]. A curve needs no table: a result as one of its data varies, like C(h), or f(x) = ..., then curve f(x), x = 0..5 [m].
- group T by 6: sum T.c | Half-year.
- Also: not checked: ..., remove: name; sqrt abs min max(f, x = a..b) round(a, 2) exp ln log10 sin cos tan mean median if(a > b, c, d) sum(f, k = 1..n) integral(f, x = a..b) deriv(f, x) root(f, x = a..b).
- Send only the lines you add or change; the same title changes the same sheet. Never write a result yourself: use {name}.";

/// Au-delà, les résultats d'une feuille se comptent au lieu de se dire, et un tableau ne dit que ses groupes, ou sa dernière ligne.
const RESULTATS_MAX: usize = 20;

/// Ce que la feuille `titre` est devenue depuis que le modèle l'a écrite : ce que l'utilisateur a changé, ou la version à laquelle il
/// est revenu.
pub fn changee(titre: &str, version: u32, revenue: Option<u32>, changes: &[Changement], calcul: &Calcul) -> String {
    let mut faits: Vec<String> = revenue
        .map(|la| format!("went back to its version {la}"))
        .into_iter()
        .collect();
    if !changes.is_empty() {
        let dits: Vec<String> = changes.iter().map(Changement::au_modele).collect();
        faits.push(format!("changed {}", dits.join(", ")));
    }
    let sortis = Sortis::de(calcul);
    let mut dit = format!(
        "Worksheet “{titre}”: the user {} (version {version}).",
        faits.join(" and ")
    );
    if !sortis.resultats.is_empty() {
        dit.push_str(&format!(" Now {}.", sortis.resultats));
    }
    for ligne in sortis.lignes {
        dit.push_str(&format!(" {ligne}"));
    }
    dit
}

/// Ce qu'une feuille a donné.
struct Sortis {
    /// `M = 54 kN.m, f = 11.5 mm`.
    resultats: String,
    /// Sa réponse telle que l'utilisateur la lit, ses limites et ses tableaux, une phrase chacun.
    lignes: Vec<String>,
    recoupes: Vec<String>,
}

/// Une feuille montrée, telle que le modèle la lit.
pub fn montree(calcul: &Calcul, version: u32, sans: &[Faute]) -> String {
    let sortis = Sortis::de(calcul);
    let mut dit = format!("Shown to the user, version {version}.");
    if !sortis.resultats.is_empty() {
        dit.push_str(&format!("\n{}.", sortis.resultats));
    }
    for ligne in sortis.lignes {
        dit.push_str(&format!("\n{ligne}"));
    }
    if !sortis.recoupes.is_empty() {
        dit.push_str(&format!("\nChecked another way: {}.", sortis.recoupes.join(", ")));
    }
    for faute in sans {
        dit.push_str(&format!("\nNot used {}", faute.au_modele()));
    }
    let douteuses: Vec<String> = calcul.douteuses.iter().map(Cle::to_string).collect();
    if !douteuses.is_empty() {
        let (sont, les) = if douteuses.len() == 1 {
            ("is", "it")
        } else {
            ("are", "them")
        };
        dit.push_str(&format!(
            "\n{} {sont} not in the conversation: the user sees {les} as unverified. Say it in your answer, or find {les}.",
            douteuses.join(" and ")
        ));
    }
    dit
}

impl Sortis {
    fn de(calcul: &Calcul) -> Sortis {
        let (mut resultats, mut recoupes, mut lignes) = (Vec::new(), Vec::new(), Vec::new());
        // Ses nombres ne sont parfois que là (`{last(T.t)}`) : sans eux, un modèle en inventait d'autres, à côté des vrais (mesuré).
        if let Some(reponse) = &calcul.reponse {
            lignes.push(format!("The answer shown: “{reponse}”"));
        }
        for bloc in &calcul.blocs {
            match &bloc.corps {
                Corps::Etape {
                    valeur: Ok(valeur),
                    preuve,
                    ..
                } => {
                    resultats.push(format!("{} = {}", bloc.cle, valeur.modele));
                    if est_recoupee(preuve) {
                        recoupes.push(bloc.cle.to_string());
                    }
                }
                Corps::Limite {
                    borne: Ok(borne),
                    tient: Some(tient),
                    ..
                } => {
                    let dit = if *tient { "holds" } else { "is broken" };
                    lignes.push(format!("{} ({}) {dit}.", majuscule(&bloc.cle), borne.modele));
                }
                Corps::Tableau(Ok(tableau)) => lignes.push(tableau_dit(&bloc.cle, tableau)),
                Corps::Etape { .. }
                | Corps::Limite { .. }
                | Corps::Tableau(_)
                | Corps::Donnee { .. }
                | Corps::Fonction { .. }
                | Corps::Courbe(_) => {}
            }
        }
        let tus = resultats.len().saturating_sub(RESULTATS_MAX);
        resultats.truncate(RESULTATS_MAX);
        if tus > 0 {
            resultats.push(format!("and {tus} more"));
        }
        Sortis {
            resultats: resultats.join(", "),
            lignes,
            recoupes,
        }
    }
}

/// Un tableau et ses nombres : `Table T, 2 rows. a [€] | b: 1 = 3 | 4; 2 = 5 | 6.`
fn tableau_dit(cle: &Cle, tableau: &Tableau) -> String {
    let groupes = tableau
        .groupes
        .as_ref()
        .map(|groupes| (groupes.libelle.as_str(), &groupes.lignes));
    let toutes = Some(("", &tableau.lignes));
    let entier = [toutes, groupes]
        .into_iter()
        .flatten()
        .find(|(_, lignes)| lignes.len() <= RESULTATS_MAX);
    let (de_quoi, montrees) = match entier {
        Some((libelle, lignes)) => (libelle.to_owned(), lignes.as_slice()),
        None => (
            "last row".to_owned(),
            tableau.lignes.last().map_or(&[][..], std::slice::from_ref),
        ),
    };
    let colonnes = tableau.colonnes.iter().map(|une| match une.unite.as_str() {
        "" => une.cle.to_string(),
        unite => format!("{} [{unite}]", une.cle),
    });
    let rangs = montrees.iter().filter_map(|ligne| {
        ligne
            .split_first()
            .map(|(nom, cases)| format!("{nom} = {}", cases.join(" | ")))
    });
    let quoi = if de_quoi.is_empty() {
        String::new()
    } else {
        format!(" {de_quoi},")
    };
    format!(
        "{}, {} rows.{quoi} {}: {}.",
        majuscule(cle),
        tableau.lignes.len(),
        colonnes.collect::<Vec<_>>().join(" | "),
        rangs.collect::<Vec<_>>().join("; ")
    )
}

fn est_recoupee(preuve: &Preuve) -> bool {
    preuve.compte && matches!(preuve.formule, Recoupement::Fait(_))
}

fn majuscule(cle: &Cle) -> String {
    let dit = cle.to_string();
    let mut lettres = dit.chars();
    lettres
        .next()
        .map_or_else(String::new, |premiere| premiere.to_uppercase().chain(lettres).collect())
}

/// Une feuille refusée : toutes ses fautes, et ce qu'il reste à envoyer. `deja` : une version d'elle est à l'écran.
pub fn refusee(fautes: &[Faute], deja: bool) -> String {
    let fautes: Vec<String> = fautes.iter().map(Faute::au_modele).collect();
    let etat = if deja { "Not changed yet." } else { "Nothing shown yet." };
    format!(
        "{etat} The other lines are kept: send only these again, corrected.\n{}",
        fautes.join("\n")
    )
}

#[cfg(test)]
mod essais {
    use std::collections::BTreeSet;

    use super::*;
    use crate::{Feuille, calculer};

    #[test]
    fn dit_ce_qui_est_sorti_et_ce_que_personne_n_a_donne() {
        let texte = "q [kN/m] = 12\nL [m] = 6\nE [GPa] = 210\nI [cm4] = 8356\nM [kN.m] = q*L^2/8\ncheck M = max(q*x*(L - x)/2, x = 0..L)\nf [mm] = 5*q*L^4/(384*E*I)\nlimit f <= L/300\ntable T: k = 1..12\nT.a = k";
        let (feuille, fautes) = Feuille::default().avec(texte);
        assert!(fautes.is_empty());
        let douteuses = BTreeSet::from([Cle::Nom("E".into()), Cle::Nom("I".into())]);
        assert_eq!(
            montree(&calculer(&feuille, &douteuses).unwrap(), 1, &[]),
            "Shown to the user, version 1.\nM = 54 kN.m, f = 11.5 mm.\nLimit f (20 mm) holds.\nTable T, 12 rows. T.a: 1 = 1; 2 = 2; 3 = 3; 4 = 4; 5 = 5; 6 = 6; 7 = 7; 8 = 8; 9 = 9; 10 = 10; 11 = 11; 12 = 12.\nChecked another way: M.\nE and I are not in the conversation: the user sees them as unverified. Say it in your answer, or find them."
        );
    }

    #[test]
    fn dit_la_reponse_montree_et_d_un_long_tableau_ses_groupes_ou_sa_fin() {
        let dit = |suite: &str| {
            let (feuille, _) = Feuille::default().avec(&format!(
                "table T: k = 1..24\nT.a = k\nT.s = prev(T.s, 0) + T.a\n{suite}answer: {{last(T.s)}} en tout"
            ));
            montree(&calculer(&feuille, &BTreeSet::new()).unwrap(), 1, &[])
        };
        let seul = dit("");
        assert!(seul.contains("The answer shown: “300 en tout”"), "{seul}");
        assert!(
            seul.contains("Table T, 24 rows. last row, T.a | T.s: 24 = 24 | 300."),
            "{seul}"
        );
        let groupe = dit("group T by 12: sum T.a | Année\n");
        assert!(
            groupe.contains("Année, T.a | T.s: 1 = 78 | 78; 2 = 222 | 300."),
            "{groupe}"
        );
    }

    #[test]
    fn dit_ce_que_l_utilisateur_a_change() {
        let feuille = |q: &str| {
            Feuille::default()
                .avec(&format!("q [kN/m] = {q}\nL [m] = 6\nM [kN.m] = q*L^2/8\nlimit M <= 60"))
                .0
        };
        let (avant, apres) = (feuille("12"), feuille("15"));
        let calcul = calculer(&apres, &BTreeSet::new()).unwrap();
        assert_eq!(
            changee("Poutre", 2, None, &apres.changements(&avant), &calcul),
            "Worksheet “Poutre”: the user changed q from 12 to 15 kN/m (version 2). Now M = 67.5 kN.m. Limit M (60 kN.m) is broken."
        );
        assert!(
            changee("Poutre", 4, Some(1), &[], &calcul)
                .starts_with("Worksheet “Poutre”: the user went back to its version 1 (version 4). Now M")
        );
    }

    #[test]
    fn dit_toutes_les_fautes_et_garde_le_reste() {
        let (_, fautes) = Feuille::default().avec("q [KN/m] = 12\nL [m] = 6\nM = q*");
        assert_eq!(
            refusee(&fautes, false),
            "Nothing shown yet. The other lines are kept: send only these again, corrected.\n- q [KN/m] = 12: unknown unit KN. Did you mean kN or kn?\n- M = q*: the formula stops too early."
        );
    }

    /// L'exemple que le modèle lit est une vraie feuille : il se calcule.
    #[test]
    fn l_exemple_du_guide_se_calcule_et_se_recoupe() {
        let exemple = GUIDE.split("\n\n").next().unwrap().split_once('\n').unwrap().1;
        let (feuille, fautes) = Feuille::default().avec(exemple);
        assert!(fautes.is_empty(), "{fautes:?}");
        let calcul = calculer(&feuille, &BTreeSet::new()).unwrap();
        assert!(calcul.fautes.is_empty(), "{:?}", calcul.fautes);
        assert!(montree(&calcul, 1, &[]).contains("Checked another way: C"));
        assert_eq!(
            calcul.reponse.unwrap().replace(['\u{202f}', '\u{a0}'], " "),
            "It costs 60,75 € a month, 729 € a year."
        );
    }
}
