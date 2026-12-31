use super::*;

const POUTRE: [&str; 3] = [
    "q [kN/m] = 12 | Charge | Le poids posé sur chaque mètre",
    "M [kN.m] = q*L^2/8 | Moment",
    "Mx(x) [kN.m] = q*x*(L - x)/2 | Effort",
];

fn lue(texte: &str) -> Ligne {
    match lire(
        texte,
        Autour {
            etape: Some("M"),
            est_une_etape: &|nom| Some(nom == "M" || nom == "f"),
        },
        Lecture::Compte,
    ) {
        Ok(Ordre::Ligne(ligne)) => *ligne,
        autre => panic!("{texte} : {autre:?}"),
    }
}
fn refus(texte: &str) -> (Option<Cle>, String) {
    match lire(
        texte,
        Autour {
            etape: None,
            est_une_etape: &|_| None,
        },
        Lecture::Compte,
    ) {
        Err(refus) => (refus.cle, refus.raison.au_modele()),
        Ok(lue) => panic!("{texte} : {lue:?}"),
    }
}

#[test]
fn un_nombre_seul_est_une_donnee_le_reste_une_etape() {
    let charge = lue(POUTRE[0]);
    assert_eq!(
        (charge.libelle.as_str(), charge.aide.as_str()),
        ("Charge", "Le poids posé sur chaque mètre")
    );
    let Contenu::Donnee {
        chiffres,
        unite,
        bornes: None,
        ..
    } = &charge.contenu
    else {
        panic!("{charge:?}")
    };
    assert_eq!((chiffres.as_str(), unite.texte.as_str()), ("12", "kN/m"));
    assert!(matches!(lue(POUTRE[1]).contenu, Contenu::Etape { unite: Some(_), .. }));
    assert!(matches!(lue(POUTRE[2]).contenu, Contenu::Fonction { ref variable, .. } if variable == "x"));
}

#[test]
fn une_donnee_s_ecrit_de_plusieurs_facons() {
    for (texte, chiffres, unite) in [
        ("q = 12", "12", ""),
        ("q = 12 kN/m | Charge", "12", "kN/m"),
        ("q [kN/m] := 12", "12", "kN/m"),
        ("q [kN/m] = 12,5", "12.5", "kN/m"),
        ("C [€] = 220 000", "220000", "€"),
        ("r = 3.4 %", "3.4", "%"),
        ("r = 3.4%", "3.4", "%"),
        ("T [°C] = -5", "-5", "°C"),
        ("n [(ans)] = 20 in 1..50", "20", "ans"),
        ("n = 20 ans", "20", "ans"),
        // Deux unités : celle que le nombre porte.
        ("C [F] = 33 nF", "33", "nF"),
        ("n [mois] = 48 mensualités", "48", "mois"),
        ("M [€/mois] = 150 €", "150", "€/mois"),
    ] {
        let Contenu::Donnee {
            chiffres: lus,
            unite: lue,
            ..
        } = lue(texte).contenu
        else {
            panic!("{texte}")
        };
        assert_eq!((lus.as_str(), lue.texte.as_str()), (chiffres, unite), "{texte}");
    }
}

#[test]
fn deux_unites_qui_se_contredisent_ne_se_devinent_pas() {
    for texte in ["E [kWh] = 12 h", "r [1/an] = 5.2 %"] {
        let (_, dit) = refus(texte);
        assert!(dit.contains("two units"), "{texte} : {dit}");
    }
}

#[test]
fn chaque_mot_ouvre_sa_ligne_sauf_quand_c_est_un_nom() {
    for (texte, cle) in [
        ("title: Poutre", Cle::Titre),
        ("# Poutre", Cle::Titre),
        ("Title : Poutre", Cle::Titre),
        ("answer: {f}", Cle::Reponse),
        ("answer if broken: non", Cle::ReponseBrisee),
        ("Answer if f > 3 [mm]: non", Cle::ReponseSi("f > 3 [mm]".into())),
        ("not checked: le voilement", Cle::PasRegarde),
        ("limit f <= L/300 | Limite", Cle::Limite("f".into())),
        ("limit: f ≤ L/300", Cle::Limite("f".into())),
        ("limit f <= 20 mm", Cle::Limite("f".into())),
        ("curve Mx(x), x = 0..L", Cle::Courbe("Mx(x)".into())),
        ("curve T.R | Reste", Cle::Courbe("T.R".into())),
        ("table T: k = 1..n", Cle::Table("T".into())),
        ("table B: Loyer, Courses", Cle::Table("B".into())),
        ("T.i [€] = prev(T.R, C)*t", Cle::Colonne("T".into(), "i".into())),
        ("B.x [€] = 800, 350", Cle::Colonne("B".into(), "x".into())),
        ("group T by 12: sum T.i, T.p | Année", Cle::Groupe("T".into())),
        ("check M = integral(q*x, x = 0..L)", Cle::Controle("M".into())),
        ("check f = 3*M", Cle::Controle("f".into())),
        ("check C = sum(M, k = 1..n)", Cle::Controle("M".into())),
        ("check = 3*L", Cle::Controle("M".into())),
        ("limit [mm] = L/300", Cle::Nom("limit".into())),
        ("table = 12", Cle::Nom("table".into())),
    ] {
        assert_eq!(lue(texte).cle, cle, "{texte}");
    }
    assert_eq!(
        lire(
            "remove: f, curve T.R",
            Autour {
                etape: None,
                est_une_etape: &|_| None
            },
            Lecture::Compte
        ),
        Ok(Ordre::Retirer(vec!["f".into(), "curve T.R".into()]))
    );
}

#[test]
fn une_ligne_fausse_dit_laquelle_et_comment_l_ecrire() {
    for (texte, cle, voulu) in [
        ("n'importe quoi", None, "write name [unit]"),
        ("prix HT [€] = 12", None, "prix_HT"),
        ("q [kN/m = 12", None, "never closed"),
        ("q [KN/m] = 12", Some("q"), "Did you mean kN or kn?"),
        ("q [kN/m] = 12*", Some("q"), "stops too early"),
        ("sin = 3", Some("sin"), "choose another name"),
        ("f(x, y) = x*y", None, "one variable"),
        ("C [€] = 220,000", Some("C"), "two meanings"),
        ("n = 20 in 50..1", Some("n"), "bounds"),
        ("n = 2*k in 1..50", Some("n"), "only a number"),
        ("check 3 = 3", None, "right after the line"),
        ("limit f = 3", Some("limit f"), "<= or >="),
        ("table T", None, "table T: k = 1..n"),
        ("group T by an", Some("group T"), "by 12"),
        ("B.x [€] = 800, abc", Some("B.x"), "one number per row"),
        ("r = 3.4 % sur an", Some("r"), "unknown unit sur"),
    ] {
        let (sienne, dit) = refus(texte);
        assert_eq!(sienne.map(|cle| cle.to_string()).as_deref(), cle, "{texte}");
        assert!(dit.contains(voulu), "{texte} : {dit}");
    }
}

#[test]
fn les_habillages_du_modele_ne_comptent_pas() {
    assert_eq!(nue("  - q = 12  "), Some("q = 12"));
    assert_eq!(nue("```"), None);
    assert_eq!(nue("```text"), None);
    assert_eq!(nue("   "), None);
    assert_eq!(nue("---"), None);
}
