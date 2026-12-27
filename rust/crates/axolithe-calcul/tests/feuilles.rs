//! Des feuilles entières, telles qu'un modèle les écrit, et ce qui s'en affiche. Les résultats attendus sont ceux de livres ou de
//! calculs refaits à la main ; on compare ce qui se voit, jamais le dernier chiffre (il change d'un système à l'autre).

#![allow(clippy::panic, reason = "des essais : un échec fait tomber l'essai")]

use std::collections::BTreeSet;

use axolithe_calcul::calcul::{Corps, Groupes, Point, Preuve, Recoupement, Signe};
use axolithe_calcul::{Calcul, Cle, Essai, Faute, Feuille, Place, Raison, calculer, essayer};

fn feuille(texte: &str) -> Feuille {
    let (feuille, fautes) = Feuille::default().avec(texte);
    assert!(fautes.is_empty(), "{texte}\n{}", dites(&fautes));
    feuille
}
fn dites(fautes: &[Faute]) -> String {
    fautes.iter().map(Faute::au_modele).collect::<Vec<_>>().join("\n")
}
fn calcul(texte: &str) -> Calcul {
    let calcul =
        calculer(&feuille(texte), &BTreeSet::new()).unwrap_or_else(|fautes| panic!("{texte}\n{}", dites(&fautes)));
    assert!(calcul.fautes.is_empty(), "{texte}\n{}", dites(&calcul.fautes));
    calcul
}
/// Ce que le modèle lit d'une ligne qui ne se lit pas.
fn refus_de_lecture(texte: &str) -> String {
    dites(&Feuille::default().avec(texte).1)
}
/// Ce que le modèle lit d'une feuille qui ne va pas.
fn refus(texte: &str) -> String {
    match calculer(&feuille(texte), &BTreeSet::new()) {
        Err(fautes) => dites(&fautes),
        Ok(calcul) => {
            assert!(!calcul.fautes.is_empty(), "acceptée : {texte}");
            dites(&calcul.fautes)
        }
    }
}
fn nu(texte: &str) -> String {
    texte.replace(['\u{202f}', '\u{a0}'], " ")
}
fn corps<'a>(calcul: &'a Calcul, cle: &str) -> &'a Corps {
    let bloc = calcul.blocs.iter().find(|bloc| bloc.cle.to_string() == cle);
    &bloc.unwrap_or_else(|| panic!("pas de {cle}")).corps
}
fn etape<'a>(calcul: &'a Calcul, nom: &str) -> (String, &'a Preuve) {
    let Corps::Etape { valeur, preuve, .. } = corps(calcul, nom) else {
        panic!("{nom} n'est pas une étape")
    };
    (
        valeur
            .as_ref()
            .map_or_else(|raison| format!("{raison:?}"), |v| nu(&v.dite())),
        preuve,
    )
}

const POUTRE: &str = "title: Poutre sur deux appuis
q [kN/m] = 12 | Charge | Le poids posé sur chaque mètre
L [m] = 6 | Longueur | Entre les deux appuis
E [GPa] = 210 | Acier | La raideur du métal
I [cm4] = 8356 | Profil | La forme de la poutre : un IPE 300
Mx(x) [kN.m] = q*x*(L - x)/2 | Effort | L'effort à la distance x d'un appui
M [kN.m] = q*L^2/8 | Moment | L'effort au milieu, là où il est le plus fort
check M = max(Mx(x), x = 0..L)
f [mm] = 5*q*L^4/(384*E*I) | Flèche | De combien la poutre plie, au milieu
check f = integral(Mx(x)*x, x = 0..L/2)/(E*I)
limit f <= L/300 | Limite | Au-delà, elle plie trop
curve Mx(x), x = 0..L | Courbe | L'effort tout le long de la poutre
answer: La poutre passe : elle plie de {f}, sous la limite de {limit f}.
answer if broken: La poutre ne passe pas : elle plierait de {f}, la limite est de {limit f}.
not checked: le poids de la poutre, le cisaillement, le voilement";

const PRET: &str = "title: Prêt de la maison
C [€] = 220000 | Montant | Ce que vous empruntez
r [% (par an)] = 3.4 | Taux | Sans l'assurance
D [(ans)] = 20 in 1..50 | Durée | Un paiement par mois
n [(mois)] = 12*D | Paiements
t [%] = r/12 | Taux du mois | Le taux de l'année, partagé en douze
m [€] = round(C*t/(1 - (1 + t)^-n), 2) | Par mois | Ce que vous payez chaque mois
check C = sum(m/(1 + t)^k, k = 1..n)
table T: k = 1..n | Tableau
T.i [€] = round(prev(T.R, C)*t, 2) | Intérêts
T.c [€] = if(k = n, prev(T.R), m - T.i) | Rendu
T.p [€] = T.i + T.c | Payé
T.R [€] = prev(T.R) - T.c | Reste
group T by 12: sum T.i, T.c, T.p | Année
J [€] = sum(T.i) | Intérêts | Ce que le prêt coûte en plus du montant
check J = sum(T.p) - C
curve T.R | Courbe | Ce qu'il vous reste à rendre
answer: Vous payez {m} par mois pendant {D}. Les intérêts coûtent {J} en tout.";

#[test]
fn la_poutre_du_dessin() {
    let calcul = calcul(POUTRE);
    let (moment, preuve) = etape(&calcul, "M");
    assert_eq!(
        (moment.as_str(), preuve.signe()),
        ("54 kN·m", Signe::Plein),
        "{preuve:?}"
    );
    let (fleche, preuve) = etape(&calcul, "f");
    assert_eq!(
        (fleche.as_str(), preuve.signe()),
        ("11,5 mm", Signe::Plein),
        "{preuve:?}"
    );
    let Corps::Etape {
        tex, nombres, detail, ..
    } = corps(&calcul, "M")
    else {
        panic!()
    };
    assert_eq!(tex, r"M=\dfrac{qL^{2}}{8}");
    assert_eq!(nombres.as_deref(), Some(r"\dfrac{12\times 6^{2}}{8}"));
    assert_eq!(*detail, None);
    // Les nombres de la flèche ne donnent rien tels qu'on les voit : en unités de base.
    let Corps::Etape { nombres, detail, .. } = corps(&calcul, "f") else {
        panic!()
    };
    assert_eq!(*nombres, None);
    let voulu = r"\dfrac{5\times 12\,000\times 6^{4}}{384\times 210\cdot 10^{9}\times 83{,}56\cdot 10^{-6}}=0{,}01154\ \text{m}";
    assert_eq!(detail.as_deref(), Some(voulu));

    let Corps::Limite {
        tex,
        borne,
        tient,
        part,
    } = corps(&calcul, "limit f")
    else {
        panic!()
    };
    assert_eq!(tex, r"f\le \dfrac{L}{300}");
    assert_eq!(nu(&borne.as_ref().unwrap().dite()), "20 mm");
    assert_eq!(*tient, Some(true));
    assert!((part.unwrap() - 0.577).abs() < 1e-3);
    assert_eq!(
        calcul.reponse.as_deref().map(nu).as_deref(),
        Some("La poutre passe : elle plie de 11,5 mm, sous la limite de 20 mm.")
    );
    assert_eq!(
        calcul.pas_regarde.as_deref(),
        Some("le poids de la poutre, le cisaillement, le voilement")
    );
    let grand = calcul.grand.as_ref().unwrap();
    assert_eq!(
        (grand.libelle.as_str(), nu(&grand.valeur.dite())),
        ("Flèche", "11,5 mm".into())
    );
    assert!(
        grand
            .limite
            .as_ref()
            .is_some_and(|(borne, tient, _)| *tient && borne.texte == "20")
    );

    let Corps::Courbe(Ok(courbe)) = corps(&calcul, "curve Mx(x)") else {
        panic!()
    };
    assert_eq!(courbe.points.len(), 241);
    let sommet = courbe.points[courbe.repere].as_ref().unwrap();
    assert_eq!(
        (nu(&sommet.dit_x), nu(&sommet.dit_y), sommet.x),
        ("3 m".into(), "54 kN·m".into(), 0.5)
    );
    let bout = courbe.points[240].as_ref().unwrap();
    assert_eq!((nu(&bout.dit_x), nu(&bout.dit_y)), ("6 m".into(), "0 kN·m".into()));
}

#[test]
fn la_poutre_quand_vous_changez_un_nombre() {
    let base = feuille(POUTRE);
    let change = |nom: &str, texte: &str| {
        let feuille = base.changer(&Place::Nom(nom.into()), texte).unwrap();
        calculer(&feuille, &BTreeSet::new()).unwrap()
    };
    let lourde = change("q", "15");
    assert_eq!(
        (etape(&lourde, "M").0.as_str(), etape(&lourde, "f").0.as_str()),
        ("67,5 kN·m", "14,4 mm")
    );
    assert_eq!(etape(&lourde, "f").1.signe(), Signe::Plein);
    let longue = change("L", "7");
    assert_eq!(longue.tient, Some(true));
    assert_eq!(
        longue.reponse.as_deref().map(nu).as_deref(),
        Some("La poutre passe : elle plie de 21,4 mm, sous la limite de 23,3 mm.")
    );
    let trop_longue = change("L", "8");
    assert_eq!(trop_longue.tient, Some(false));
    assert_eq!(
        trop_longue.reponse.as_deref().map(nu).as_deref(),
        Some("La poutre ne passe pas : elle plierait de 36,5 mm, la limite est de 26,7 mm.")
    );
    // Une inertie nulle : la flèche n'existe plus, le moment si, et la réponse se tait.
    let nulle = change("I", "0");
    assert_eq!(etape(&nulle, "M").0, "54 kN·m");
    assert!(matches!(
        corps(&nulle, "f"),
        Corps::Etape {
            valeur: Err(Raison::DivisionParZero),
            ..
        }
    ));
    assert!(matches!(corps(&nulle, "limit f"), Corps::Limite { tient: None, .. }));
    assert_eq!((nulle.reponse, nulle.tient, nulle.grand), (None, None, None));
}

#[test]
fn le_pret_du_dessin() {
    let calcul = calcul(PRET);
    for (nom, voulu) in [
        ("n", "240 mois"),
        ("t", "0,283 %"),
        ("m", "1 264,64 €"),
        ("J", "83 512,02 €"),
    ] {
        assert_eq!(etape(&calcul, nom).0, voulu);
        assert!(etape(&calcul, nom).1.compte, "{nom}");
    }
    assert_eq!(
        etape(&calcul, "m").1.signe(),
        Signe::Plein,
        "{:?}",
        etape(&calcul, "m").1
    );
    assert_eq!(etape(&calcul, "J").1.signe(), Signe::Plein);
    assert_eq!(
        etape(&calcul, "t").1.signe(),
        Signe::Moitie,
        "personne n'a recoupé cette formule"
    );
    assert_eq!(
        calcul.reponse.as_deref().map(nu).as_deref(),
        Some("Vous payez 1 264,64 € par mois pendant 20 ans. Les intérêts coûtent 83 512,02 € en tout.")
    );
    let Corps::Tableau(Ok(tableau)) = corps(&calcul, "table T") else {
        panic!("{:?}", corps(&calcul, "table T"))
    };
    assert!(tableau.juste);
    assert_eq!((tableau.compte.as_str(), tableau.lignes.len()), ("mois", 240));
    let ligne = |cases: &[String]| cases.iter().map(|case| nu(case)).collect::<Vec<_>>();
    assert_eq!(
        ligne(&tableau.lignes[0]),
        ["1", "623,33", "641,31", "1 264,64", "219 358,69"]
    );
    assert_eq!(ligne(&tableau.lignes[239])[3..], ["1 263,06", "0,00"]);
    let Groupes {
        libelle,
        lignes: annees,
    } = tableau.groupes.as_ref().unwrap();
    assert_eq!((libelle.as_str(), annees.len()), ("Année", 20));
    // Les mêmes qu'au dessin validé.
    assert_eq!(
        ligne(&annees[0]),
        ["1", "7 358,93", "7 816,75", "15 175,68", "212 183,25"]
    );
    assert_eq!(
        ligne(&annees[1]),
        ["2", "7 088,98", "8 086,70", "15 175,68", "204 096,55"]
    );
    let Corps::Courbe(Ok(courbe)) = corps(&calcul, "curve T.R") else {
        panic!()
    };
    let dernier = courbe.points.last().unwrap().as_ref().unwrap();
    assert_eq!(
        (nu(&dernier.dit_x), nu(&dernier.dit_y)),
        ("240 mois".into(), "0 €".into())
    );
}

#[test]
fn le_pret_sur_toutes_les_durees_et_tous_les_taux() {
    let base = feuille(PRET);
    for annees in ["1", "7", "15", "30", "50"] {
        for taux in ["0,05", "1", "2,75", "3,4", "9", "20"] {
            let change =
                |feuille: &Feuille, nom: &str, texte: &str| feuille.changer(&Place::Nom(nom.into()), texte).unwrap();
            let calcul = calculer(&change(&change(&base, "D", annees), "r", taux), &BTreeSet::new()).unwrap();
            assert!(
                calcul.fautes.is_empty(),
                "{annees} ans à {taux} % : {}",
                dites(&calcul.fautes)
            );
            assert_eq!(
                etape(&calcul, "m").1.signe(),
                Signe::Plein,
                "{annees} ans à {taux} % : {:?}",
                etape(&calcul, "m").1
            );
            assert_eq!(
                etape(&calcul, "J").1.signe(),
                Signe::Plein,
                "{annees} ans à {taux} % : {:?}",
                etape(&calcul, "J").1
            );
            let Corps::Tableau(Ok(tableau)) = corps(&calcul, "table T") else {
                panic!()
            };
            assert!(tableau.juste, "{annees} ans à {taux} %");
            assert_eq!(tableau.lignes.last().unwrap().last().unwrap(), "0,00");
        }
    }
}

/// Une feuille courte, un nom, ce qui s'en affiche.
const CAS: &[(&str, &str, &str)] = &[
    // Le banc de l'étude : ce qu'une feuille sait faire sans calcul formel.
    ("x = 3/4 + 5/6 - 1/2", "x", "1,08"),
    ("P [€] = 64\nx [€] = P*0.85*1.15", "x", "62,56 €"),
    ("x = root(5*x - 7 = 2*x + 11, x = -100..100)", "x", "6"),
    ("a [cm] = 5.4\nb [cm] = 7.2\nx [cm] = sqrt(a^2 + b^2)", "x", "9 cm"),
    ("x = gcd(756, 441)", "x", "63"),
    ("d [km] = 45\nt [min] = 36\nx [km/h] = d/t", "x", "75 km/h"),
    ("r [cm] = 6\nh [cm] = 10\nx [cm3] = pi*r^2*h/3", "x", "377 cm³"),
    ("x = 5/36", "x", "0,139"),
    ("table N: k = 1..6\nN.v = 8, 12, 15, 9, 14, 8\nx = mean(N.v)", "x", "11"),
    (
        "table N: k = 1..6\nN.v = 8, 12, 15, 9, 14, 8\nx = median(N.v)",
        "x",
        "10,5",
    ),
    (
        "f(x) = x^3 - 3*x^2 - 9*x + 5\na = root(deriv(f(x), x), x = -5..0)\nx = f(a)",
        "x",
        "10",
    ),
    (
        "f(x) = x^3 - 3*x^2 - 9*x + 5\na = root(deriv(f(x), x), x = 0..5)\nx = f(a)",
        "x",
        "−22",
    ),
    (
        "table U: k = 1..10\nU.u = 0.5*prev(U.u, 2) + 3\nx = last(U.u)",
        "x",
        "5,99609375",
    ),
    ("x = integral(x*exp(x), x = 0..1)", "x", "1"),
    ("x = root(ln(x + 1) + ln(x - 2) = ln(4), x = 2.0001..50)", "x", "3"),
    ("x = root(cos(2*x) = 1/2, x = 0..1)/pi", "x", "0,167"),
    ("x = sum(comb(20, k)*0.3^k*0.7^(20 - k), k = 8..20)", "x", "0,228"),
    ("x = abs(2*1 - 2 + 2*(-1) + 3)/sqrt(2^2 + 1 + 2^2)", "x", "0,333"),
    ("x = ceil(ln(2)/ln(1.032))", "x", "23"),
    ("x = exp(-2*1)", "x", "0,135"),
    ("R [kohm] = 2.2\nC [nF] = 47\nx [Hz] = 1/(2*pi*R*C)", "x", "1 539 Hz"),
    (
        "rho [kg/m3] = 998\nmu [mPa.s] = 1.002\nv [m/s] = 1.5\nd [mm] = 50\nx = rho*v*d/mu",
        "x",
        "74 701",
    ),
    (
        "P [kW] = 15\nU [V] = 400\nc = 0.85\nx [A] = P/(sqrt(3)*U*c)",
        "x",
        "25,5 A",
    ),
    (
        "n [mol] = 2\nT [°C] = 25\nTk [K] = T\nV [L] = 10\nR [J/(mol.K)] = 8.314\nx [kPa] = n*R*Tk/V",
        "x",
        "496 kPa",
    ),
    (
        "Re = 100000\ne = 0.0002\nx = root(1/sqrt(x) = -2*log10(e/3.7 + 2.51/(Re*sqrt(x))), x = 0.005..0.1)",
        "x",
        "0,019",
    ),
    // La maison, les courses, la route.
    (
        "table B: Loyer, Courses, Essence\nB.x [€] = 800, 350, 120\nx [€] = sum(B.x)",
        "x",
        "1 270 €",
    ),
    (
        "table B: Loyer, Courses, Essence\nB.x [€] = 800, 350, 120\nB.p [%] = B.x/sum(B.x)\nx [%] = first(B.p)",
        "x",
        "63 %",
    ),
    (
        "table D: Peinture, Rouleau\nD.q = 3, 2\nD.p [€] = 24.9, 7.5\nx [€] = sum(D.q*D.p)*1.2",
        "x",
        "107,64 €",
    ),
    (
        "a [€/mois] = 800\nb [€/an] = 1200\nx [€/mois] = a + b/12",
        "x",
        "900 €/mois",
    ),
    (
        "a [€/mois] = 800\nb [€/an] = 1200\nx [€/mois] = a + b",
        "x",
        "900 €/mois",
    ),
    ("a [€/mois] = 50\nD [ans] = 2\nx [€] = a*D", "x", "1 200 €"),
    ("D [ans] = 20\nx [mois] = D", "x", "240 mois"),
    ("D [ans] = 20\nx [mois] = 12*D", "x", "240 mois"),
    ("a [€/mois] = 12.99\nx [€/an] = 12*a", "x", "155,88 €/an"),
    (
        "c [L/100km] = 6.5\nd [km] = 840\np [€/L] = 1.82\nx [€] = c*d*p",
        "x",
        "99,37 €",
    ),
    (
        "P [W] = 9\nh [h/j] = 5\nn [j/an] = 365\np [€/kWh] = 0.25\nx [€/an] = P*h*n*p",
        "x",
        "4,11 €/an",
    ),
    ("d [km] = 1200\nT [jours] = 5\nx [km/h] = d/T", "x", "10 km/h"),
    ("V [m3] = 50\nQ [L/min] = 10\nx [jours] = V/Q", "x", "3,47 jours"),
    (
        "l [m] = 4.2\nL [m] = 3.5\nh [m] = 2.5\ns [m2] = 2*(l + L)*h\nr [m2/L] = 10\nx [L] = 2*s/r",
        "x",
        "7,7 L",
    ),
    ("HT [€] = 249\ntva [%] = 20\nx [€] = HT*(1 + tva)", "x", "298,80 €"),
    ("a [€] = 80\nb [€] = 64\nx [%] = (b - a)/a", "x", "−20 %"),
    ("n = 22\nk = 7\nx = mod(n, k)", "x", "1"),
    ("p [€/kg] = 3.2\nm [g] = 450\nx [€] = p*m", "x", "1,44 €"),
    (
        "S [€] = 1000\nr [%] = 3\nN = 10\nx [€] = S*(1 + r)^N",
        "x",
        "1 343,92 €",
    ),
    ("k [€/(planche)] = 12.5\nn [(planches)] = 8\nx [€] = k*n", "x", "100 €"),
    ("x = factorial(5)", "x", "120"),
    ("x = factorial(20)/factorial(18)", "x", "380"),
    ("x = floor(-3.5)", "x", "−4"),
    ("x = round(2.675, 2)", "x", "2,68"),
    ("x = round(1234.5, -2)", "x", "1 200"),
    ("x = min(3, 1, 2) + max(3, 1, 2)", "x", "4"),
    ("x = if(3 > 2 and not (1 = 2), 10, 20)", "x", "10"),
    ("x = if(2 != 2 or 1 >= 2, 10, 20)", "x", "20"),
    // La physique.
    ("m [t] = 1.2\nv [km/h] = 90\nx [kJ] = m*v^2/2", "x", "375 kJ"),
    ("a [°C] = 60\nb [°C] = 15\ndT [°C] = a - b\nx [°C] = dT", "x", "45 °C"),
    (
        "a [°C] = 60\nb [°C] = 15\ndT [°C] = a - b\nc [kJ/(kg.K)] = 4.18\nm [kg] = 200\nx [kWh] = m*c*dT",
        "x",
        "10,5 kWh",
    ),
    ("T [°F] = 212\nx [°C] = T", "x", "100 °C"),
    ("T [°C] = 20\nx [°C] = T + 5 [K]", "x", "25 °C"),
    ("T [°C] = -5\nx [K] = T", "x", "268 K"),
    ("a [°] = 30\nx = sin(a)", "x", "0,5"),
    ("a [m] = 3\nb [m] = 3\nx [°] = atan(a/b)", "x", "45°"),
    ("x = sin(pi)", "x", "0"),
    ("x = cos(pi/2)", "x", "0"),
    (
        "v [m/s] = 20\ng [m/s2] = 9.81\na [°] = 40\nx [m] = v^2*sin(2*a)/g",
        "x",
        "40,2 m",
    ),
    ("N [tr/min] = 1500\nx [rad/s] = 2*pi*N", "x", "157 rad/s"),
    ("C [N.m] = 100\nN [tr/min] = 1500\nx [kW] = 2*pi*C*N", "x", "15,7 kW"),
    (
        "C [N.m] = 100\nN [rpm] = 1500\nw = 2*pi*N\nx [kW] = C*w",
        "x",
        "15,7 kW",
    ),
    ("N [tr/min] = 1500\nx = 2*pi*N", "x", "157 rad/s"),
    ("D [mm] = 80\nN [tr/min] = 1500\nx [m/min] = pi*D*N", "x", "377 m/min"),
    ("mo [€] = 12*48\nx [€] = mo + 24", "x", "600 €"),
    (
        "ΔT [°C] = 60 - 15\nx [kWh] = 1.163 [Wh/(kg.K)]*200 [kg]*ΔT",
        "x",
        "10,5 kWh",
    ),
    ("T [°C] = 20 + 1\nx [K] = T", "x", "294 K"),
    ("Prix du litre [€] = 6\nx [€] = Prix du litre * 7,5", "x", "45 €"),
    ("F [kN] = 45\nA [cm2] = 3\nx [MPa] = F/A", "x", "150 MPa"),
    (
        "rho [kg/m3] = 1000\ng [m/s2] = 9.81\nh [m] = 12\nx [bar] = rho*g*h",
        "x",
        "1,18 bar",
    ),
    ("P [kW] = 3\nU [V] = 230\nx [A] = P/U", "x", "13 A"),
    ("E [Wh] = 5000\nx [MJ] = E", "x", "18 MJ"),
    ("l [km] = 100\nx [mi] = l", "x", "62,1 mi"),
    ("V [L] = 5\nt [min] = 2\nx [m3/h] = V/t", "x", "0,15 m³/h"),
    ("L [m] = 1\ng [m/s2] = 9.81\nx [s] = 2*pi*sqrt(L/g)", "x", "2,01 s"),
    ("a [m2] = 27\nx [m3] = a^(3/2)", "x", "140 m³"),
    (
        "c [m/s] = 299792458\nl [nm] = 500\nh [J.s] = 6.62607015e-34\nx [eV] = h*c/l",
        "x",
        "2,48 eV",
    ),
    // Les nombres eux-mêmes.
    ("x = 0.1 + 0.2 - 0.3", "x", "0"),
    ("x = 1/3 + 1/3 + 1/3", "x", "1"),
    ("x = 2^10", "x", "1 024"),
    ("x = 2^0.5*2^0.5", "x", "2"),
    ("x = 10^15/7", "x", "142 857 142 857 143"),
    ("x = 1/10^9", "x", "1 × 10⁻⁹"),
    ("x = sum(1/k^2, k = 1..1000)", "x", "1,64"),
    ("x = sum(k, k = 1..100)", "x", "5 050"),
    ("x = integral(1/x, x = 1..10)/ln(10)", "x", "1"),
    ("x = integral(abs(x - 1), x = 0..3)", "x", "2,5"),
    ("x = min(x^2 - 4*x, x = 0..10)", "x", "−4"),
    ("x = deriv(sin(x), x = 0)", "x", "1"),
    ("x = tan(pi/4)", "x", "1"),
    ("x = log10(1000)", "x", "3"),
    ("x = (-8)^3", "x", "−512"),
];

#[test]
fn des_calculs_de_tous_les_jours_du_college_et_du_metier() {
    for (texte, nom, voulu) in CAS {
        let calcul = calcul(texte);
        let (dit, preuve) = etape(&calcul, nom);
        assert_eq!(dit, *voulu, "{texte}");
        assert!(preuve.compte, "le second calcul ne suit pas : {texte}\n{preuve:?}");
    }
}

/// Dix erreurs que les modèles font, une par feuille : aucune ne se montre.
#[test]
fn dix_fautes_glissees_expres_sont_toutes_vues() {
    let poutre = |de: &str, a: &str| {
        assert!(POUTRE.contains(de), "{de}");
        refus(&POUTRE.replacen(de, a, 1))
    };
    let pret = |de: &str, a: &str| {
        assert!(PRET.contains(de), "{de}");
        refus(&PRET.replacen(de, a, 1))
    };
    for (dit, voulu) in [
        // Le bon coefficient oublié : les unités ne voient rien, l'autre route si.
        (
            poutre("q*L^2/8", "q*L^2/2"),
            "the two ways disagree: 216 kN.m and 54 kN.m",
        ),
        (
            poutre("5*q*L^4/(384*E*I)", "5*q*L^4/(48*E*I)"),
            "the two ways disagree: 92.3 mm and 11.5 mm",
        ),
        // Un carré oublié.
        (poutre("q*L^2/8", "q*L/8"), "a force (N), not [kN.m]"),
        // Les conversions faites deux fois.
        (
            poutre("5*q*L^4/(384*E*I)", "5*q*1000*L^4/(384*E*1e9*I*1e-8)"),
            "converts by itself: remove 1000",
        ),
        (pret("r/12 |", "r/1200 |"), "remove 1200"),
        // Une unité oubliée, une unité inventée.
        (poutre("E [GPa] = 210", "E = 210"), "not [mm]"),
        // Le taux de l'année pris pour celui du mois : la somme des paiements ne redonne pas le prêt.
        (pret("round(C*t/(1", "round(C*r/(1"), "the two ways disagree"),
        // Une mensualité comptée sur les ans.
        (pret("(1 + t)^-n), 2)", "(1 + t)^-D), 2)"), "the two ways disagree"),
        // Deux choses qui s'attendent.
        (poutre("L [m] = 6 ", "L [m] = 300*f "), "depend on each other"),
    ] {
        assert!(dit.contains(voulu), "attendu « {voulu} », lu :\n{dit}");
    }
}

#[test]
fn ce_qui_ne_se_calcule_pas_dit_pourquoi() {
    for (texte, voulu) in [
        ("a = 0\nx = 1/a", "- x = 1/a: division by zero."),
        ("x = sqrt(-1)", "square root of a negative"),
        ("x = ln(0)", "logarithm of zero"),
        ("x = asin(2)", "from -1 to 1"),
        ("x = (-8)^(1/3)", "not whole"),
        ("x = 10^400", "too large"),
        ("x = root(x^2 + 1, x = -5..5)", "no solution in this range"),
        (
            "x = root(x^2 = 2, x = -5..5)",
            "several solutions in this range, near -1.41421, 1.41421",
        ),
        (
            "n = 2.5\ntable T: k = 1..n\nT.a = k",
            "- table T: k = 1..n: a whole number is needed here, this is 2.5.",
        ),
        (
            "n = 5000\ntable T: k = 1..n\nT.a = k",
            "the table would have 5000 rows, at most 1200",
        ),
        ("table T: k = 5..1\nT.a = k", "goes backwards"),
        ("x = sum(k, k = 1..10000000)", "too many terms"),
        ("x = sum(sum(k*j, j = 1..3000), k = 1..3000)", "too much to compute"),
        (
            "table T: k = 1..3\nT.a = prev(T.a) + 1",
            "there is no row before the first one: write its value once, like prev(T.a, 0)",
        ),
        ("table N: k = 1..4\nN.v = 1, 2, 3", "N.v: 3 numbers for 4 rows"),
    ] {
        let dit = refus(texte);
        assert!(dit.contains(voulu), "{texte}\n{dit}");
        assert_eq!(dit.lines().count(), 1, "une seule ligne porte la faute : {dit}");
    }
}

#[test]
fn un_nombre_que_personne_n_a_donne_se_voit_jusqu_a_la_reponse() {
    let douteuses = BTreeSet::from([Cle::Nom("I".into())]);
    let calcul = calculer(&feuille(POUTRE), &douteuses).unwrap();
    assert!(matches!(corps(&calcul, "I"), Corps::Donnee { douteuse: true, .. }));
    assert!(matches!(corps(&calcul, "q"), Corps::Donnee { douteuse: false, .. }));
    assert_eq!(etape(&calcul, "M").1.signe(), Signe::Plein, "le moment n'en dépend pas");
    let (_, preuve) = etape(&calcul, "f");
    assert_eq!(
        (preuve.signe(), preuve.doutes.clone()),
        (Signe::Moitie, vec![Cle::Nom("I".into())])
    );
    // À travers un tableau aussi.
    let douteuses = BTreeSet::from([Cle::Nom("r".into())]);
    let calcul = calculer(&feuille(PRET), &douteuses).unwrap();
    assert_eq!(etape(&calcul, "J").1.doutes, [Cle::Nom("r".into())]);
    let Corps::Tableau(Ok(tableau)) = corps(&calcul, "table T") else {
        panic!()
    };
    assert_eq!(tableau.doutes, [Cle::Nom("r".into())]);
}

#[test]
fn un_controle_trop_flou_ne_recoupe_rien() {
    // Arrondi à la centaine, le premier côté ne dit presque rien.
    let calcul = calculer(
        &feuille("a = 1234\nx = round(a/7, -2)\ncheck x = sum(a/7000, k = 1..1000)"),
        &BTreeSet::new(),
    )
    .unwrap();
    assert_eq!(
        etape(&calcul, "x").1.formule,
        Recoupement::Aucun,
        "{:?}",
        etape(&calcul, "x").1
    );
}

#[test]
fn une_limite_se_lit_dans_les_deux_sens() {
    for (limite, tient) in [
        ("limit f <= 20 mm", true),
        ("limit f <= 20", true),
        ("limit f <= 5", false),
        ("limit 5 <= f", true),
        ("limit 20 [mm] >= f", true),
        ("limit f < 5 mm", false),
        ("limit f >= 5 mm", true),
        ("limit f*2 <= 20 mm", true),
    ] {
        let calcul = calcul(&format!("f [mm] = 5 + 5 [mm]\n{limite}").replace("5 + 5 [mm]", "5 [mm] + 4 [mm]"));
        assert_eq!(calcul.tient, Some(tient), "{limite}");
    }
    // Égal à la limite : elle tient, même quand le calcul n'est pas exact.
    let calcul = calcul("x = sqrt(2)^2\nlimit x <= 2");
    assert_eq!(calcul.tient, Some(true));
}

/// Des lignes abîmées au hasard : jamais une chute, jamais une feuille sans titre ni raison.
#[test]
fn mille_feuilles_abimees_ne_font_rien_tomber() {
    let mut graine = 2026u64;
    let mut tirer = |combien: usize| {
        graine = graine
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from((graine >> 33) % combien as u64).unwrap()
    };
    let signes: Vec<char> = "0123456789.,()[]{}^*/+-=<>|:% €°²_TqLMkfxe".chars().collect();
    let (mut montrees, mut refusees) = (0, 0);
    for tour in 0..1000 {
        let mut lettres: Vec<char> = if tour % 2 == 0 { POUTRE } else { PRET }.chars().collect();
        for _ in 0..=tirer(4) {
            let ici = tirer(lettres.len());
            match tirer(3) {
                0 => lettres[ici] = signes[tirer(signes.len())],
                1 => {
                    lettres.remove(ici);
                }
                _ => lettres.insert(ici, signes[tirer(signes.len())]),
            }
        }
        let texte: String = lettres.into_iter().collect();
        let (gardee, fautes) = Feuille::default().avec(&texte);
        for faute in &fautes {
            assert!(faute.au_modele().starts_with("- ") && faute.au_modele().len() > 10);
        }
        match calculer(&gardee, &BTreeSet::new()) {
            Ok(calcul) if fautes.is_empty() && calcul.fautes.is_empty() => montrees += 1,
            Ok(_) => refusees += 1,
            Err(fautes) => {
                assert!(!fautes.is_empty());
                refusees += 1;
            }
        }
        // Sa source se relit et refait la même.
        assert_eq!(Feuille::default().avec(&gardee.source()).0.source(), gardee.source());
    }
    // (Une lettre changée dans une aide ne gêne personne.)
    assert!(
        montrees > 200 && refusees > 200,
        "{montrees} montrées, {refusees} refusées"
    );
}

/// Un nombre recopié dans la réponse suit quand même les vôtres.
#[test]
fn un_nombre_recopie_est_cite() {
    let texte = "C [€] = 1000 | Dépôt\nD [ans] = 20 | Durée\nV [€] = C*2 | Total\nanswer: 2 000 € au bout de 20 ans.";
    let Essai::Montrable { feuille, calcul, .. } = essayer(&Feuille::default(), texte, |_| BTreeSet::new()) else {
        panic!()
    };
    assert_eq!(
        calcul.reponse.unwrap().replace(['\u{202f}', '\u{a0}'], " "),
        "2 000 € au bout de 20 ans."
    );
    assert!(
        feuille.source().ends_with("answer: {V} € au bout de {D} ans."),
        "{}",
        feuille.source()
    );
}

/// Un second chemin ne suffit pas quand l'unité est celle que le modèle a écrite : elle, personne ne l'a contrôlée.
#[test]
fn une_unite_posee_laisse_un_signe_a_moitie() {
    let signe = |texte: &str| {
        let calcul = calcul(texte);
        let (_, preuve) = etape(&calcul, "x");
        (preuve.signe(), preuve.unite_posee)
    };
    let controle = "check x = sum(48 [€], k = 1..12)";
    assert_eq!(signe(&format!("x [€] = 12*48\n{controle}")), (Signe::Moitie, true));
    assert_eq!(
        signe(&format!("p [€] = 48\nx [€] = 12*p\n{controle}")),
        (Signe::Plein, false)
    );
}

/// Un arrondi se compte dans l'unité que l'on voit : 7,7 L font 8 L, pas 0 parce qu'un mètre cube arrondi vaut zéro.
#[test]
fn un_arrondi_se_compte_dans_l_unite_que_l_on_voit() {
    let depart = "v [L] = 7.7\np [€/L] = 12\n";
    for (lignes, nom, voulu) in [
        ("n = round(v)", "n", "8 L"),
        ("n [L] = round(v)", "n", "8 L"),
        ("n = ceil(v)", "n", "8 L"),
        ("c [€] = round(v)*p", "c", "96 €"),
        ("n = round(v)\nc [€] = n*p", "c", "96 €"),
        ("n [cL] = round(v)", "n", "770 cL"),
        ("k = 2.4\nc [€] = round(k)*12 [€]", "c", "24 €"),
    ] {
        let texte = format!("{depart}{lignes}");
        assert_eq!(etape(&calcul(&texte), nom).0, voulu, "{texte}");
    }
    for lignes in ["n = round(2*v/3)", "c [€] = round(2*v/3)*p"] {
        assert!(
            refus(&format!("{depart}{lignes}")).contains("on its own line, with its unit"),
            "{lignes}"
        );
    }
}

/// « [4] = 4 » : le nombre à la place de l'unité multipliait tout par quatre.
#[test]
fn un_nombre_n_est_pas_une_unite() {
    assert!(refus_de_lecture("t [€] = 161.37\nn [4] = 4\np [€] = t/n").contains("[4] is not a unit"));
}

/// Une colonne se lit le long de ce que son tableau parcourt, et le long de ses rangs quand il ne parcourt rien.
#[test]
fn la_courbe_d_un_tableau_suit_sa_premiere_colonne() {
    let bouts = |texte: &str| {
        let calcul = calcul(texte);
        let Corps::Courbe(Ok(courbe)) = corps(&calcul, "curve T.P") else {
            panic!("{texte}")
        };
        let dits: Vec<String> = courbe.points.iter().flatten().map(|point| nu(&point.dit_x)).collect();
        (dits[0].clone(), dits[dits.len() - 1].clone())
    };
    assert_eq!(
        bouts("n [tr/min] = 1500\nC [N.m] = 100\ntable T: n = 0..3000 step 100\nT.P [kW] = 2*pi*n*C\ncurve T.P"),
        ("0 tr/min".into(), "3 000 tr/min".into())
    );
    assert_eq!(
        bouts("table T: k = 1..12\nT.P [€] = 50 [€]*k\ncurve T.P"),
        ("1".into(), "12".into())
    );
}

/// « Le coût selon le prix » : la courbe passe par le résultat affiché, là où la donnée a sa valeur.
#[test]
fn la_courbe_d_un_resultat_quand_une_donnee_varie() {
    let route = "d [km] = 840\nc [L/100 km] = 6.5\np [€/L] = 1.8\npeage [€] = 62\nn = 4\n\
                 litres [L] = d*c/100\ncout [€] = litres*p\npart [€] = (cout + peage)/n\n";
    let bouts = |courbe: &str, cle: &str| {
        let texte = format!("{route}{courbe}");
        let calcul = calcul(&texte);
        let Corps::Courbe(Ok(courbe)) = corps(&calcul, cle) else {
            panic!("{texte}")
        };
        let dit = |point: &Option<Point>| point.as_ref().map(|p| (nu(&p.dit_x), nu(&p.dit_y))).unwrap();
        (dit(&courbe.points[0]), dit(courbe.points.last().unwrap()))
    };
    let dits = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    for courbe in [
        "curve part(p), p = 1..1.8 [€/L]",
        "curve part, p = 1 [€/L]..1.8 [€/L]",
        "curve part(p), p = 1..1.8",
    ] {
        let cle = courbe.split(',').next().unwrap();
        assert_eq!(
            bouts(courbe, cle),
            (dits("1 €/L", "29,15 €"), dits("1,8 €/L", "40,07 €")),
            "{courbe}"
        );
    }
    assert_eq!(etape(&calcul(route), "part").0, "40,07 €");
}
