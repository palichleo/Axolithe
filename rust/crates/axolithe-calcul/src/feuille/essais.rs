use super::*;

const POUTRE: &str = "title: Poutre
q [kN/m] = 12 | Charge | Le poids
L [m] = 6 | Longueur
M [kN.m] = q*L^2/8 | Moment
check M = max(q*x*(L - x)/2, x = 0..L)
limit M <= 80 [kN.m] | Limite
answer: {M}";

fn feuille(texte: &str) -> Feuille {
    let (feuille, fautes) = Feuille::default().avec(texte);
    assert!(fautes.is_empty(), "{fautes:?}");
    feuille
}
fn noms(feuille: &Feuille) -> Vec<String> {
    feuille.lignes().iter().map(|ligne| ligne.cle.to_string()).collect()
}

#[test]
fn une_ligne_du_meme_nom_se_remplace_une_autre_s_ajoute_a_sa_place() {
    let base = feuille(POUTRE);
    let (suite, fautes) =
        base.avec("q [kN/m] = 15 | Charge\ng [kN/m] = 0.42 | Poids\nM [kN.m] = (q + g)*L^2/8 | Moment");
    assert!(fautes.is_empty());
    assert_eq!(
        noms(&suite),
        ["title", "q", "g", "L", "M", "check M", "limit M", "answer"]
    );
    assert!(suite.source().contains("q [kN/m] = 15 | Charge\ng"));
    assert_eq!(noms(&base).len(), 7, "l'ancienne ne bouge pas");
}

#[test]
fn les_bonnes_lignes_attendent_que_les_fausses_se_corrigent() {
    let (gardee, fautes) = Feuille::default()
        .avec("q [kN/m] = 12\nL [m] = 6*\nM [kN.m] = q*L^2/8\ncheck M = max(q*x*(L - x)/2, x = 0..L)");
    assert_eq!(fautes.len(), 1);
    assert_eq!(fautes[0].cle, Cle::Nom("L".into()));
    assert_eq!(fautes[0].au_modele(), "- L [m] = 6*: the formula stops too early.");
    assert_eq!(noms(&gardee), ["q", "M", "check M"]);
    let (entiere, fautes) = gardee.avec("L [m] = 6");
    assert!(fautes.is_empty());
    assert_eq!(noms(&entiere).len(), 4);
}

#[test]
fn retirer_une_etape_emporte_son_controle_et_un_tableau_ses_colonnes() {
    let base = feuille(POUTRE);
    assert_eq!(
        noms(&base.avec("remove: M").0),
        ["title", "q", "L", "limit M", "answer"]
    );
    assert_eq!(
        noms(&base.avec("remove: check M, limit M").0),
        ["title", "q", "L", "M", "answer"]
    );
    let table = feuille("table T: k = 1..3\nT.a = k\ngroup T by 2 | Deux\nx = sum(T.a)");
    assert_eq!(noms(&table.avec("remove: table T").0), ["x"]);
    assert_eq!(noms(&table.avec("remove: T").0), ["x"]);
    assert_eq!(noms(&table.avec("remove: T.a").0), ["table T", "group T", "x"]);
}

#[test]
fn changer_un_nombre_ne_touche_que_lui() {
    let base = feuille(
        "q [kN/m] = 12 | Charge | Le poids\nn [(ans)] = 20 in 1..50 | Durée\nr = 3.4 % | Taux\nT [°C] = 20\nx = 3\ntable B: Loyer, Courses\nB.x [€] = 800, 350 | Montant",
    );
    let change = |nom: &str, texte: &str| {
        base.changer(&Place::Nom(nom.into()), texte)
            .map(|feuille| feuille.source())
    };
    let ligne = |source: String, rang: usize| source.lines().nth(rang).unwrap_or_default().to_owned();
    assert_eq!(
        ligne(change("q", "15,5").unwrap(), 0),
        "q [kN/m] = 15.5 | Charge | Le poids"
    );
    assert_eq!(ligne(change("n", "25").unwrap(), 1), "n [(ans)] = 25 in 1..50 | Durée");
    assert_eq!(ligne(change("r", "3").unwrap(), 2), "r = 3 % | Taux");
    let case = base.changer(&Place::Case("B".into(), "x".into(), 1), "400").unwrap();
    assert_eq!(ligne(case.source(), 6), "B.x [€] = 800, 400 | Montant");
    // Relue, la source refait la même feuille.
    assert_eq!(feuille(&case.source()), case);

    assert_eq!(change("q", "abc"), Err(Raison::PasUnNombre));
    assert_eq!(change("q", ""), Err(Raison::PasUnNombre));
    assert_eq!(
        change("q", "-6"),
        Err(Raison::HorsBornes {
            min: Some("0".into()),
            max: None
        })
    );
    assert_eq!(
        change("n", "51"),
        Err(Raison::HorsBornes {
            min: Some("1".into()),
            max: Some("50".into())
        })
    );
    assert!(
        change("T", "-5").is_ok() && change("x", "-5").is_ok(),
        "une température, un nombre sans unité"
    );
    assert!(base.changer(&Place::Case("B".into(), "x".into(), 9), "1").is_err());
    assert!(change("inconnue", "1").is_err());
}

#[test]
fn tirer_un_nombre_avance_d_un_pas_a_sa_taille() {
    let base = feuille("q [kN/m] = 12\nL [m] = 6\nI [cm4] = 8356\nr [%] = 3.4\nn = 20 in 1..50\nz = 0\nx = -3");
    let pousser = |nom: &str, crans: i64| {
        let poussee = base.pousser(&Place::Nom(nom.into()), crans).unwrap();
        poussee
            .lignes()
            .iter()
            .find(|ligne| ligne.cle.to_string() == nom)
            .map(|ligne| ligne.source.split('=').nth(1).unwrap().trim().to_owned())
            .unwrap()
    };
    assert_eq!(pousser("q", 1), "13");
    assert_eq!(pousser("L", -2), "4");
    assert_eq!(pousser("L", -50), "0", "jamais sous zéro");
    assert_eq!(pousser("I", 1), "9000");
    assert_eq!(pousser("r", 1), "3.6");
    assert_eq!(pousser("n", 100), "50 in 1..50", "jamais au-delà de sa borne");
    assert_eq!(pousser("z", 2), "2");
    assert_eq!(pousser("x", -1), "-4");
    assert_eq!(pousser("q", 0), "12");
}

#[test]
fn une_feuille_trop_grosse_se_refuse() {
    let texte: String = (0..80).map(|rang| format!("x{rang} = 1\n")).collect();
    let (gardee, fautes) = Feuille::default().avec(&texte);
    assert_eq!(gardee.lignes().len(), LIGNES_MAX);
    assert_eq!(fautes.len(), 1);
    assert!(fautes[0].au_modele().contains("too many lines, at most 60"));
    let longue = format!("x = 1 | {}", "a".repeat(2000));
    assert!(
        Feuille::default().avec(&longue).1[0]
            .au_modele()
            .contains("too many characters")
    );
}

#[test]
fn les_fins_de_ligne_de_windows_ne_changent_rien() {
    assert_eq!(feuille(&POUTRE.replace('\n', "\r\n")), feuille(POUTRE));
}
