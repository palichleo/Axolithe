use super::*;

const POUTRE: &str = "q [kN/m] = 12\nL [m] = 6\nE [GPa] = 210\nI [cm4] = 8356\n";
const PRET: &str = "C [€] = 220000\nr [% (par an)] = 3.4\nD [(ans)] = 20\n";

fn sens(texte: &str) -> Result<Sens, Vec<Faute>> {
    let (feuille, fautes) = Feuille::default().avec(texte);
    assert!(
        fautes.is_empty(),
        "{texte}\n{:?}",
        fautes.iter().map(Faute::au_modele).collect::<Vec<_>>()
    );
    comprendre(&feuille)
}
fn bon(texte: &str) -> Sens {
    sens(texte).unwrap_or_else(|fautes| {
        panic!(
            "{texte}\n{}",
            fautes.iter().map(Faute::au_modele).collect::<Vec<_>>().join("\n")
        )
    })
}
/// Les fautes d'une feuille, telles que le modèle les lit.
fn dites(texte: &str) -> Vec<String> {
    sens(texte)
        .err()
        .unwrap_or_else(|| panic!("acceptée : {texte}"))
        .iter()
        .map(Faute::au_modele)
        .collect()
}

#[test]
fn les_unites_tombent_juste_ou_la_faute_se_dit() {
    bon(&format!("{POUTRE}M [kN.m] = q*L^2/8\nf [mm] = 5*q*L^4/(384*E*I)"));
    bon("m [kg] = 70\ng [m/s2] = 9.81\nP [N] = m*g\nh [m] = 2\nW [J] = P*h\nt [s] = 3\np [W] = W/t");
    bon("R [kohm] = 2.2\nC [nF] = 47\nf [Hz] = 1/(2*pi*R*C)");
    bon("a [m] = 3\nb [m] = 4\nc [m] = sqrt(a^2 + b^2)");
    bon("n [mol] = 2\nT [°C] = 25\nTk [K] = T\nV [L] = 10\nR [J/(mol.K)] = 8.314\np [kPa] = n*R*Tk/V");
    for (texte, voulu) in [
        (
            "M [kN.m] = q*L/8",
            "- M [kN.m] = q*L/8: the formula gives a force (N), not [kN.m]. Is L missing, or one too many?",
        ),
        ("M [kN.m] = q*L^2/8 + 3", "3 has no unit, the other side is"),
        ("x [m] = L + q", "cannot add or compare L [m] and q [kN/m]"),
        ("x = exp(L)", "exp needs a plain number, this is L [m]"),
        ("x = 2^L", "an exponent must be a plain number, this one is L [m]"),
        ("n = 3\nx [m2] = L^n", "fixed exponent"),
        ("x [m] = l*2", "l is not defined. Did you mean L?"),
        ("x = e^2", "write exp(x)"),
        ("x [m] = k*L", "k is not defined: add its line"),
        ("x [m] = L(3)", "L is not a function: write L*(...)"),
        ("g(x) = x\ny = g", "g is a function: write g(x)"),
        ("limit L <= q", "cannot add or compare L [m] and q [kN/m]"),
    ] {
        let dites = dites(&format!("{POUTRE}{texte}"));
        assert_eq!(dites.len(), 1, "{texte} : {dites:?}");
        assert!(dites[0].contains(voulu), "{texte} : {dites:?}");
    }
}

#[test]
fn une_unite_oubliee_se_trouve_meme_dans_une_donnee() {
    let dites = dites("q [kN/m] = 12\nL = 6\nM [kN.m] = q*L^2/8");
    assert!(
        dites[0].contains("the formula gives a force per length (N/m), not [kN.m]"),
        "{dites:?}"
    );
}

/// Des unités parfaites, un résultat cent fois trop grand : le piège que les unités seules ne voient pas.
#[test]
fn une_conversion_faite_deux_fois_se_refuse() {
    for (texte, voulu) in [
        (
            "f [m] = 5*q*1000*L^4/(384*E*1e9*I*1e-8)",
            "q is in kN/m and converts by itself: remove 1000.",
        ),
        (
            "f [m] = 5*q*L^4/(384*E*10^9*I)",
            "E is in GPa and converts by itself: remove 1000000000",
        ),
        ("f [m] = 5*q*L^4/(384*E*I/10^8)", "I is in cm4"),
        ("f [mm] = 5*q*L^4/(384*E*I)*1000", "remove 1000"),
        ("x [cm] = 100*L", "remove 100"),
        (
            "l [cm] = 5\nx [mm] = 10*l",
            "l is in cm and converts by itself: remove 10",
        ),
        ("x [m] = (L + L)*1000", "L is in m"),
        ("Mx(x) [kN.m] = q*1000*x\nM [kN.m] = Mx(L)", "q is in kN/m"),
    ] {
        let dites = dites(&format!("{POUTRE}{texte}"));
        assert!(dites[0].contains(voulu), "{texte} : {dites:?}");
    }
    for (texte, voulu) in [
        (
            "v [km/h] = 90\nx [m/s] = v/3.6",
            "v is in km/h and converts by itself: remove 3.6",
        ),
        ("v [km/h] = 90\nx [m/s] = v*1000/3600", "v is in km/h"),
        ("d [min] = 90\nx [h] = d/60", "remove 60"),
        (
            "r [%] = 20\nP [€] = 50\nx [€] = P*(1 - r/100)",
            "r is in % and converts by itself: remove 100",
        ),
        ("r [%] = 3.4\nt [%] = r/1200", "remove 1200"),
        (
            "a = 3\nb = 4\nx [%] = 100*a/b",
            "the result is in % and converts by itself: remove 100",
        ),
        ("c [L/100km] = 6\nd [km] = 300\nV [L] = c*d/100", "remove 100"),
        ("P [W] = 60\nt [h] = 5\nE [kWh] = P*t/1000", "remove 1000"),
        (
            "T [°C] = 25\nK [K] = T + 273.15 [K]",
            "T is in °C and converts by itself: remove 273.15",
        ),
        ("table B: a, b\nB.x [kN] = 1, 2\nB.y [N] = B.x*1000", "B.x is in kN"),
    ] {
        assert!(dites(texte)[0].contains(voulu), "{texte} : {:?}", dites(texte));
    }
    // Ce qui n'en est pas une passe.
    bon("L [m] = 6\nx [mm] = L/300\ny [m] = L/2\nz [m] = 12*L");
    bon("P [€] = 50\nn = 1000\nx [€] = P*n\ny [€] = P*1.2");
    bon("n = 3500\np = 60000\nx = n/p*1000");
    bon("d [km] = 300\nc [L/100km] = 6\nV [L] = c*d");
    bon("a = 3\nb = 4\nx [%] = a/b");
}

#[test]
fn des_mois_et_des_ans_ne_se_melangent_pas() {
    bon(&format!("{PRET}n [(mois)] = 12*D\nt [%] = r/12"));
    bon("D [ans] = 20\nn [mois] = 12*D\nr [%/an] = 3.4\nt [%/mois] = r/12\nk = (1 + t)^n");
    bon("a [€/mois] = 800\nb [€/an] = 1200\nx [€/mois] = a + b/12\ny [€/an] = 12*a + b");
    bon("a [€/mois] = 50\nD [ans] = 2\nx [€] = a*D*12");
    // Rien n'est ramené à la main : les mois et les ans se convertissent alors seuls, comme des heures.
    bon("a [€/mois] = 800\nb [€/an] = 1200\nx [€/mois] = a + b");
    bon("a [€/mois] = 50\nD [ans] = 2\nx [€] = a*D");
    // L'un ramené, l'autre non : aucune des deux lectures ne tient.
    let moitie = "a [€/mois] = 800\nb [€/an] = 1200\nc [€/an] = 600\nx [€/mois] = a + b/12 + c";
    assert!(
        dites(moitie)[0].contains("one side is per month, the other per year"),
        "{:?}",
        dites(moitie)
    );
}

/// « 1200 km en 5 jours » : les jours sont alors un vrai temps.
#[test]
fn des_jours_deviennent_un_temps_quand_il_le_faut() {
    bon("d [km] = 1200\nT [jours] = 5\nv [km/h] = d/T");
    bon("V [m3] = 50\nQ [L/min] = 10\nT [jours] = V/Q");
}

#[test]
fn une_temperature_ne_se_multiplie_pas() {
    bon("a [°C] = 60\nb [°C] = 15\ndT [°C] = a - b\nc [kJ/(kg.K)] = 4.18\nm [kg] = 200\nQ [kWh] = m*c*dT");
    bon("T [°C] = 25\nU [°F] = T\nx [°C] = max(T, 30 [°C])\ny [°C] = mean(T, 30 [°C])\nz [°C] = T + 5 [K]");
    for (texte, voulu) in [
        (
            "m [kg] = 2\nc [kJ/(kg.K)] = 4.18\ndT [°C] = 45\nQ [kJ] = m*c*dT",
            "dT is in °C: for a difference write it in K, for a temperature add a line dTk [K] = dT",
        ),
        ("T [°C] = 20\nx [°C] = T + T", "two temperatures do not add"),
        ("T [°C] = 20\nx [°C] = T + 5", "5 has no unit"),
    ] {
        assert!(dites(texte)[0].contains(voulu), "{texte} : {:?}", dites(texte));
    }
}

#[test]
fn un_controle_passe_par_une_autre_route() {
    let avec = |controle: &str| format!("{POUTRE}M [kN.m] = q*L^2/8\ncheck {controle}");
    bon(&avec("M = max(q*x*(L - x)/2, x = 0..L)"));
    bon(&avec("M = integral(q*L/2 - q*x, x = 0..L/2)"));
    bon(&avec("8*M/L^2 = q"));
    for (controle, voulu) in [
        ("M = q*L*L/8", "this is the same formula again"),
        ("q = 12 [kN/m]", "this check does not use M"),
        ("M = q*L", "cannot add or compare M [kN.m] and a force (N)"),
    ] {
        assert!(
            dites(&avec(controle))[0].contains(voulu),
            "{controle} : {:?}",
            dites(&avec(controle))
        );
    }
    // Une fonction qui cache le même parcours n'en fait pas un nouveau ; une autre, si.
    let cachee = "g(x) = sum(k, k = 1..x)\na = g(10)\ncheck a = ";
    assert!(dites(&format!("{cachee}g(10)"))[0].contains("same formula"));
    bon(&format!("{cachee}10*11/2"));
}

#[test]
fn ce_qui_tourne_en_rond_se_dit_sans_y_tourner() {
    assert!(dites("a = b + 1\nb = c\nc = a")[0].contains("these depend on each other: a, b, c"));
    assert!(dites("a = a + 1")[0].contains("depend on each other: a"));
    assert!(dites("f(x) = g(x)\ng(x) = f(x)\ny = f(1)")[0].contains("depend on each other"));
    assert!(dites("table T: k = 1..3\nT.a = T.b\nT.b = T.a")[0].contains("T.a, T.b"));
    assert!(dites("table T: k = 1..n\nT.a = k\nn = sum(T.a)")[0].contains("depend on each other"));
    // La ligne d'avant n'est pas un tour.
    bon("table T: k = 1..3\nT.a = prev(T.b, 1)\nT.b = T.a + prev(T.b)");
}

#[test]
fn les_tableaux_disent_ce_qui_leur_manque() {
    for (texte, voulu) in [
        ("table T: k = 1..3", "add its columns: T.a"),
        ("T.a = 3", "there is no table T"),
        (
            "table T: k = 1..3\nT.a = k\nx = T.a",
            "T.a has one value per row: write last(T.a)",
        ),
        ("table B: a, b, c\nB.x = 1, 2", "2 numbers for 3 rows"),
        (
            "table T: k = 1..3\nT.a = k\ngroup T by 2: sum T.b",
            "T.b is not defined",
        ),
        (
            "table T: k = 1..3\nT.a = k\nx = prev(T.a, 1)",
            "prev only goes in a column of table T",
        ),
        (
            "L [m] = 3\ntable T: k = 1..L\nT.a = k",
            "a range of rows needs a plain number",
        ),
        ("table T: k = 1..3\nT.a = k\nx = T + 1", "T is a table"),
    ] {
        assert!(dites(texte)[0].contains(voulu), "{texte} : {:?}", dites(texte));
    }
}

#[test]
fn la_reponse_ne_cite_que_ce_qui_existe() {
    bon("a = 3\nb = a*2\nlimit b <= 7\nanswer: {b}, sous {limit b}\nanswer if broken: {a}");
    let dites = dites("a = 3\nb = a*2\nlimit b <= 7\nanswer: {c}");
    assert!(
        dites[0].contains("{c} is not in the worksheet. Known: {a} {b} {limit b}"),
        "{dites:?}"
    );
}

#[test]
fn toutes_les_fautes_se_disent_d_un_coup_dans_l_ordre_ecrit() {
    let dites = dites(&format!("{POUTRE}M [kN.m] = q*L/8\nf [mm] = M*2\nx = zz\ny = x + 1"));
    assert_eq!(dites.len(), 3, "{dites:?}");
    assert!(
        dites[0].starts_with("- M [") && dites[1].starts_with("- f [") && dites[2].starts_with("- x ="),
        "{dites:?}"
    );
}

/// Soixante lignes qui s'appellent, chacune au plus profond : le calcul ne s'enfonce pas, même avec la moitié de la pile d'un fil.
#[test]
fn la_plus_profonde_des_feuilles_tient_dans_un_fil() {
    let mut texte = String::from("a0 = 1\n");
    let longue = |autre: &str| format!("{autre}{}", "+1".repeat(29));
    for rang in 1..45 {
        texte.push_str(&format!("a{rang} = {}\n", longue(&format!("a{}", rang - 1))));
    }
    texte.push_str(&format!("f0(x) = {}\n", longue("x")));
    for rang in 1..4 {
        texte.push_str(&format!("f{rang}(x) = {}\n", longue(&format!("f{}(x)", rang - 1))));
    }
    texte.push_str("b = f3(a44)\ntable T: k = 1..20\n");
    // Huit colonnes dont la première attend la dernière, à la ligne d'avant : elles se calculent les unes dans les autres.
    texte.push_str("T.c0 = f3(prev(T.c7, 1))/10^9\n");
    for rang in 1..8 {
        texte.push_str(&format!("T.c{rang} = {}\n", longue(&format!("T.c{}", rang - 1))));
    }
    // Un fil du serveur a 2 Mio de pile. Sans optimisation, le même calcul en prend quatre fois plus.
    let pile = if cfg!(debug_assertions) { 4 } else { 1 } * 1024 * 1024;
    let calcul = std::thread::Builder::new()
        .stack_size(pile)
        .spawn(move || crate::calcul::calculer(&bon(&texte), &BTreeSet::new()))
        .unwrap()
        .join()
        .unwrap();
    assert!(calcul.fautes.is_empty(), "{:?}", calcul.fautes);
    // Une fonction de plus : refusée.
    let trop: String = (0..5)
        .map(|rang| {
            if rang == 0 {
                "f0(x) = x\n".into()
            } else {
                format!("f{rang}(x) = f{}(x)\n", rang - 1)
            }
        })
        .collect();
    assert!(dites(&trop)[0].contains("too many functions inside one another"));
}
