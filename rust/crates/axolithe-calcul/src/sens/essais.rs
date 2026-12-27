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

/// Ce que le modèle lit doit nommer la vraie coupable, et dire quoi écrire.
#[test]
fn une_faute_d_unite_dit_quoi_ecrire() {
    let pot = "s [m2] = 77\nr [m2/L] = 10\n";
    let eau = "V [L] = 200\nTh [°C] = 60\nTc [°C] = 15\n";
    for (texte, voulu) in [
        (
            format!("{pot}x [m2] = s/r"),
            "Or write [L] if that is what this line is",
        ),
        (
            format!("{eau}E [kWh] = V*(Th - Tc)/860"),
            "Is 860 in L.K/kWh? Then write that unit: 860 [L.K/kWh]",
        ),
        (format!("{eau}E [kWh/day] = V*(Th - Tc)/860"), "860 [L.K/(kWh/day)]"),
        (
            "fc [Hz] = 1000\nH = 1/sqrt(1 + (5000/fc)^2)".into(),
            "Give 5000 its unit",
        ),
        (
            "C [€] = 100\ni [€/mois] = 5\nn = 48\nm [€] = C*i/(1 - (1 + i)^-n)".into(),
            "a quantity with a unit needs a fixed exponent, like 2 or 1/2. Is i really in [€/mois]?",
        ),
    ] {
        let dites = dites(&texte);
        assert!(dites[0].contains(voulu), "{texte} : {dites:?}");
    }
    bon(&format!("{eau}E [kWh] = V*(Th - Tc)/860 [L.K/kWh]"));
    bon(&format!("{pot}v [L] = s/r\nn [L] = if(v >= 1, ceil(v), 1)"));
    bon("t [€] = 161.37\nn [people] = 4\np [€/person] = t/n");
}

/// Une courbe selon une donnée ne se devine pas : la donnée doit compter, et rien ne doit couper le chemin.
#[test]
fn une_courbe_d_un_resultat_varie_vraiment() {
    for (texte, voulu) in [
        (
            "a = 2\nb = 3\ny = a*2\ncurve y(b), b = 0..5",
            "y does not depend on b: draw it along one of its data (a)",
        ),
        (
            "a [Hz] = 2\ny = a/3 [Hz]\ncurve y(x), x = 0..5",
            "y does not depend on x: draw it along one of its data (a)",
        ),
        (
            "a = 2\ntable T: k = 1..3\nT.x = a*k\ny = sum(T.x)\ncurve y(a), a = 0..5",
            "this curve goes through T.x: write one formula",
        ),
        (
            "a = 2\nf(x) = a*x\ny = f(3)\ncurve y(a), a = 0..5",
            "this curve goes through f",
        ),
        (
            "p [€/L] = 2\ny [€] = p*3 [L]\ncurve y(p), p = 0..5 [m]",
            "cannot add or compare",
        ),
        // Le k de la somme n'est pas celui de c.
        (
            "p = 3\nk = 2\nc = p*k\ny = sum(c + k, k = 1..3)\ncurve y(p), p = 0..5",
            "this curve goes through c",
        ),
    ] {
        let dites = dites(texte);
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

/// Des unités parfaites, un résultat cent fois trop grand : le piège que les unités seules ne voient pas. Écrite comme dans un tableur,
/// une conversion s'en va seule quand les deux façons de compter disent toujours la même chose.
#[test]
fn une_conversion_faite_a_la_main_s_en_va_ou_se_refuse() {
    let refaite = |texte: &str| {
        let sens = bon(texte);
        let derniere = sens.lignes().last().unwrap();
        format!("{:?}", derniere.contenu.formules())
    };
    for (ecrite, voulue) in [
        ("f [m] = 5*q*1000*L^4/(384*E*1e9*I*1e-8)", "f [m] = 5*q*L^4/(384*E*I)"),
        (
            "Mx(x) = q*x\nM [kN.m] = q*L*1000*L/1000",
            "Mx(x) = q*x\nM [kN.m] = q*L*L",
        ),
        ("x [cm] = 100*L", "x [cm] = L"),
        ("l [cm] = 5\nx [mm] = 10*l", "l [cm] = 5\nx [mm] = l"),
        ("v [km/h] = 90\nx [m/s] = v/3.6", "v [km/h] = 90\nx [m/s] = v"),
        ("v [km/h] = 90\nx [m/s] = v*1000/3600", "v [km/h] = 90\nx [m/s] = v"),
        ("d [min] = 90\nx [h] = d/60", "d [min] = 90\nx [h] = d"),
        (
            "r [%] = 20\nP [€] = 50\nx [€] = P*(1 - r/100)",
            "r [%] = 20\nP [€] = 50\nx [€] = P*(1 - r)",
        ),
        (
            "a = 3\nb = 4\nx [%] = round(100*a/b, 1)",
            "a = 3\nb = 4\nx [%] = round(a/b, 1)",
        ),
        (
            "c [L/100km] = 6\nd [km] = 300\nV [L] = c*d/100",
            "c [L/100km] = 6\nd [km] = 300\nV [L] = c*d",
        ),
        (
            "P [W] = 60\nt [h] = 5\nE [kWh] = P*t/1000",
            "P [W] = 60\nt [h] = 5\nE [kWh] = P*t",
        ),
        (
            "table B: a, b\nB.x [kN] = 1, 2\nB.y [N] = B.x*1000",
            "table B: a, b\nB.x [kN] = 1, 2\nB.y [N] = B.x",
        ),
        ("H(x) = 1/x\na = 3\np [%] = H(a)*100", "H(x) = 1/x\na = 3\np [%] = H(a)"),
    ] {
        let avec = |texte: &str| format!("{POUTRE}{texte}");
        assert_eq!(refaite(&avec(ecrite)), refaite(&avec(voulue)), "{ecrite}");
    }
    // Retirés, ces nombres-là changeraient le résultat : au modèle de dire ce qu'il a voulu.
    for (texte, voulu) in [
        ("f [mm] = 5*q*L^4/(384*E*I)*1000", "remove 1000"),
        (
            "f [m] = 5*q*L^4/(384*E*10^9*I)",
            "E is in GPa and converts by itself: remove 1000000000",
        ),
        ("f [m] = 5*q*L^4/(384*E*I/10^8)", "I is in cm4"),
        ("x [m] = (L + L)*1000", "L is in m"),
        ("r [%] = 3.4\nt [%] = r/1200", "remove 1200"),
        (
            "r [%] = 20\nx = 100*r",
            "r is in % and converts by itself: remove 100. If 100 is a real quantity",
        ),
        (
            "T [°C] = 25\nK [K] = T + 273.15 [K]",
            "T is in °C and converts by itself: remove 273.15",
        ),
    ] {
        let dites = dites(&format!("{POUTRE}{texte}"));
        assert!(dites[0].contains(voulu), "{texte} : {dites:?}");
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
    // Ce que l'on compte dans une période, sans l'écrire par jour : « 2 €, 30 jours », en € par mois.
    bon("p [€] = 2\nj [jours] = 30\nx [€/mois] = p*j");
    bon("p [€] = 2\nj [jours/mois] = 30\nx [€/mois] = p*j");
    bon("p [€] = 2\nn [mois] = 12\nx [€/an] = p*n");
    assert!(dites("p [€] = 2\nD [ans] = 3\nx [€/mois] = p*D")[0].contains("in years"));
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

/// La faute la plus courante d'un élève ingénieur : P = C·N, avec N en tr/min.
#[test]
fn des_tours_ne_sont_pas_des_radians() {
    let moteur = "C [N.m] = 100\nN [tr/min] = 1500\nD [mm] = 80\n";
    for bonne in [
        "P [kW] = 2*pi*N*C",
        "w [rad/s] = 2*pi*N\nP [kW] = C*w",
        "w = 2*pi*N\nP [kW] = C*w",
        "v [m/min] = pi*D*N",
        "v [m/s] = 2*pi*(D/2)*N",
        "a [mm/tr] = 0.2\nv [mm/min] = a*N",
        "t [min] = 3\nn [tr] = N*t",
        "t [min] = 3\nn = N*t",
        "f [Hz] = 2*N",
        "T [ms] = 1/N",
        "J [kg.m2] = 0.5\nE [J] = J*(2*pi*N)^2/2",
        "t [s] = 0.01\nx = sin(2*pi*N*t)",
        "r = 12\nM [tr/min] = N/r",
        "f [Hz] = 50\nt [s] = 0.01\nw [rad/s] = 2*pi*f\nx = sin(w*t)",
        "R [kohm] = 2.2\nK [nF] = 47\nf [Hz] = 1/(2*pi*R*K)\ng = 1/sqrt(1 + (2*pi*f*R*K)^2)",
        "c [m/s] = 340\nf [Hz] = 440\nl [m] = c/f",
        "h [J.s] = 6.62607015e-34\nf [THz] = 500\nE [eV] = h*f",
        "a [°] = 30\nx = sin(a)",
        "n [tr] = 2\na [°] = 2*pi*n",
    ] {
        bon(&format!("{moteur}{bonne}"));
    }
    for (texte, voulu) in [
        (
            "P [kW] = C*N",
            "N is in tr/min, it counts turns: write 2*pi*N where a formula needs radians",
        ),
        ("P [kW] = pi*C*N", "write 2*pi*N"),
        ("w [rad/s] = N", "write 2*pi*N"),
        ("w [rad/s] = pi*N", "write 2*pi*N"),
        (
            "w [rad/s] = pi*N/30",
            "N is in tr/min and converts by itself: remove 30",
        ),
        ("v [m/s] = N*D/2", "write 2*pi*N"),
        (
            "w [rad/s] = 100\nx [rad/s] = w + N",
            "one side counts turns, the other radians",
        ),
        ("t [s] = 0.01\nx = sin(N*t)", "write 2*pi*N"),
        ("f [Hz] = 50\nw [rad/s] = f", "f is in Hz: an angular speed is 2*pi*f"),
        ("f [Hz] = 50\nt [s] = 0.01\nx = cos(f*t)", "an angular speed is 2*pi*f"),
        ("n [tr] = 2\na [°] = n", "write 2*pi*n"),
        ("J [kg.m2] = 0.5\nE [J] = J*N^2/2", "write 2*pi*N"),
    ] {
        let dites = dites(&format!("{moteur}{texte}"));
        assert!(dites[0].contains(voulu), "{texte} : {dites:?}");
    }
}

#[test]
fn un_controle_passe_par_une_autre_route() {
    let avec = |controle: &str| format!("{POUTRE}M [kN.m] = q*L^2/8\ncheck {controle}");
    bon(&avec("M = max(q*x*(L - x)/2, x = 0..L)"));
    bon(&avec("M = integral(q*L/2 - q*x, x = 0..L/2)"));
    bon(&avec("8*M/L^2 = q"));
    // La même formule redite ne prouve rien : elle ne compte pas, et n'arrête personne.
    for controle in ["M = q*L*L/8", "M = q*L", "M = 54"] {
        let sens = bon(&avec(controle));
        assert!(sens.controle("M").is_none(), "{controle}");
    }
    for (controle, voulu) in [
        ("q = 12 [kN/m]", "this check does not use M"),
        (
            "M = max(q*x, x = 0..L)",
            "cannot add or compare M [kN.m] and a force (N)",
        ),
    ] {
        assert!(
            dites(&avec(controle))[0].contains(voulu),
            "{controle} : {:?}",
            dites(&avec(controle))
        );
    }
    // Une fonction qui cache le même parcours n'en fait pas un nouveau ; une autre, si.
    let cachee = "g(x) = sum(k, k = 1..x)\na = g(10)\ncheck a = ";
    assert!(bon(&format!("{cachee}g(10)")).controle("a").is_none());
    assert!(bon(&format!("{cachee}10*11/2")).controle("a").is_some());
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
            "rows are counted: table T: k = 0..20",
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

/// Ce que les modèles écrivent vraiment (mesuré le 27/12/2026 avec Qwen 4) : des nombres nus à côté de grandeurs.
#[test]
fn un_nombre_nu_prend_l_unite_de_ce_qui_l_entoure() {
    for (texte, voulue) in [
        ("mo [€] = 12*48", true),
        ("a = 3\nb = a*2\nx [€] = b*1.2", true),
        ("V [m3] = 4*5*2", true),
        ("angle [°] = 90/2", true),
        ("dT [°C] = 60 - 15\nQ [kJ] = 4.18 [kJ/(kg.K)]*2 [kg]*dT", true),
        ("T [°C] = 20 + 1", true),
        ("table T: k = 1..3\nT.a [€] = 100*k", true),
        ("table T: k = 0..20\nT.x [m] = k/4", true),
        ("table T: k = 20..50\nT.f [Hz] = 10^(k/10)", true),
        ("L [€] = 800\nt [€] = L + 50", false),
        ("L [€] = 800\nm [€] = max(L, 900)", false),
        ("L [€] = 800\nm [€] = if(L > 500, L, 0)", false),
        ("r [%] = 1/4", false),
        ("a = 1\nx [°] = atan(a)", false),
    ] {
        let sens = bon(texte);
        let posee = sens.lignes().iter().any(|ligne| sens.posee(&ligne.cle).is_some());
        assert_eq!(posee, voulue, "{texte}");
    }
    // Une grandeur physique se contrôle, et dès qu'une grandeur a son unité aussi.
    for (texte, voulu) in [
        (
            "V = 200\ndT = 45\nQ [kWh] = V*dT*1.163/1000",
            "the formula gives a plain number, not [kWh]. Give V its unit",
        ),
        ("L [m] = 6\nx [kWh] = L*2", "not [kWh]"),
        ("a = 3\ntable T: k = 1..3\nT.x [m] = k*a", "not [m]"),
        (
            "c [Hz] = 1000\ntable T: k = 1..3\nT.f = 10*k\nT.H = 1/(1 + T.f/c)",
            "1 has no unit, the other side is a time (s). Give T.f its unit",
        ),
        (
            "E [kWh] = 11\nx [€] = E*0.25",
            "Is 0.25 in €/kWh? Then write that unit: 0.25 [€/kWh]",
        ),
        ("E [kWh] = 11\nc = 0.25\nx [€] = c*E", "Is c in €/kWh?"),
        (
            "V [L] = 200
d [K] = 45
Q [kWh] = V*d*1.163/1000",
            "Is 1.163 in kWh/(L.K)?",
        ),
    ] {
        let dites = dites(texte);
        assert!(dites[0].contains(voulu), "{texte} : {dites:?}");
    }
}
