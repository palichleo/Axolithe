//! Ce que deviennent des lignes envoyées par le modèle : une feuille que l'on peut montrer, ou toutes ses fautes d'un coup. Rien ne
//! se montre à moitié ; les lignes lisibles attendent dans un brouillon que les autres soient corrigées.

use std::collections::BTreeSet;

use crate::calcul::{self, Calcul};
use crate::fautes::{Cle, Faute, Raison};
use crate::feuille::Feuille;
use crate::sens;

#[derive(Debug, Clone, PartialEq)]
pub enum Essai {
    /// `sans` : les contrôles que le modèle a mal écrits. Ils ne prouvent rien, et n'empêchent rien.
    Montrable {
        feuille: Feuille,
        calcul: Box<Calcul>,
        sans: Vec<Faute>,
    },
    Refuse {
        brouillon: Feuille,
        fautes: Vec<Faute>,
    },
}

/// `lignes` fondues dans `base`. `douteuses` : les données de la feuille que personne n'a données.
pub fn essayer(base: &Feuille, lignes: &str, douteuses: impl Fn(&Feuille) -> BTreeSet<Cle>) -> Essai {
    let (feuille, fautes) = base.avec(lignes);
    // Une ligne illisible ne laisse pas l'ancienne du même nom faire comme si de rien n'était.
    let mut brouillon = feuille.sans(&fautes);
    let (mut sans, mut fautes): (Vec<Faute>, Vec<Faute>) = fautes.into_iter().partition(est_un_controle);
    let sens = loop {
        match sens::comprendre(&brouillon) {
            Ok(sens) => break Ok(sens),
            Err(autres) => {
                let (controles, autres): (Vec<Faute>, Vec<Faute>) = autres.into_iter().partition(est_un_controle);
                if controles.is_empty() {
                    break Err(autres);
                }
                brouillon = brouillon.sans(&controles);
                sans.extend(controles);
            }
        }
    };
    match sens {
        Ok(sens) if fautes.is_empty() => {
            let mut calcul = calcul::calculer(&sens, &douteuses(&brouillon));
            if calcul.fautes.is_empty() && !calcul.citations.is_empty() {
                let phrases = calcul.citations.iter().map(|(cle, phrase)| format!("{cle}: {phrase}"));
                let (citee, _) = brouillon.avec(&phrases.collect::<Vec<_>>().join("\n"));
                if let Ok(sens) = sens::comprendre(&citee) {
                    calcul = calcul::calculer(&sens, &douteuses(&citee));
                    brouillon = citee;
                }
            }
            if calcul.fautes.is_empty() && calcul.montre_un_resultat() {
                return Essai::Montrable {
                    feuille: brouillon,
                    calcul: Box::new(calcul),
                    sans,
                };
            }
            fautes = calcul.fautes;
            if fautes.is_empty() && !brouillon.est_vide() {
                fautes.push(Faute {
                    cle: Cle::Titre,
                    ligne: "worksheet".into(),
                    raison: Raison::RienDeCalcule,
                });
            }
        }
        Ok(_) => {}
        Err(autres) => {
            let illisibles: Vec<String> = fautes.iter().map(|faute| faute.cle.to_string()).collect();
            fautes.extend(
                autres
                    .into_iter()
                    .filter(|autre| !vient_de(&autre.raison, &autre.cle, &illisibles)),
            );
        }
    }
    Essai::Refuse { brouillon, fautes }
}

/// Un contrôle mal écrit. (Celui qui contredit son étape se dit avec elle.)
fn est_un_controle(faute: &Faute) -> bool {
    matches!(faute.cle, Cle::Controle(_)) || matches!(faute.cle, Cle::Illisible(_)) && faute.ligne.starts_with("check")
}

/// Une faute qui n'est là que parce qu'une autre ligne n'a pas pu être lue : elle partira avec elle.
fn vient_de(raison: &Raison, cle: &Cle, illisibles: &[String]) -> bool {
    let manque = |nom: &String| illisibles.contains(nom);
    if let Raison::NomInconnu { nom, .. } | Raison::ReponseInconnue { nom, .. } = raison {
        manque(nom)
    } else if let Raison::TableInconnue(table) = raison {
        manque(&format!("table {table}"))
    } else if let (Raison::ControleSansEtape, Cle::Controle(etape)) = (raison, cle) {
        manque(etape)
    } else if let (Raison::Illisible(_), Cle::Table(table)) = (raison, cle) {
        // Un tableau dont toutes les colonnes sont illisibles.
        illisibles.iter().any(|nom| nom.starts_with(&format!("{table}.")))
    } else {
        false
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn sur(base: &Feuille, lignes: &str) -> Essai {
        essayer(base, lignes, |_| BTreeSet::new())
    }
    fn refuse(essai: Essai) -> (Feuille, Vec<String>) {
        match essai {
            Essai::Refuse { brouillon, fautes } => (brouillon, fautes.iter().map(Faute::au_modele).collect()),
            Essai::Montrable { feuille, .. } => panic!("montrée : {}", feuille.source()),
        }
    }

    #[test]
    fn toutes_les_fautes_d_un_coup_sans_celles_qui_en_viennent() {
        let (brouillon, dites) = refuse(sur(
            &Feuille::default(),
            "q [KN/m] = 12\nL [m] = 6\nM [kN.m] = q*L^2/8\ncheck M = max(q*x*(L - x)/2, x = 0..L)\nx [m] = L*L\nanswer: {M}",
        ));
        assert_eq!(dites.len(), 2, "{dites:?}");
        assert!(
            dites[0].contains("unknown unit KN") && dites[1].contains("not [m]"),
            "{dites:?}"
        );
        // Les deux lignes corrigées suffisent.
        let Essai::Montrable { calcul, .. } = sur(&brouillon, "q [kN/m] = 12\nx [m] = L + 3") else {
            panic!()
        };
        assert_eq!(calcul.reponse.as_deref(), Some("54\u{a0}kN·m"));
    }

    #[test]
    fn une_reponse_ne_dit_pas_une_autre_unite_que_son_nombre() {
        let feuille = "P [W] = 1500\nd [h] = 2\nE [kWh] = P*d\nanswer: ";
        let (_, dites) = refuse(sur(&Feuille::default(), &format!("{feuille}Il faut {{E}} kW.")));
        assert!(dites.len() == 1 && dites[0].contains("[kW]"), "{dites:?}");
        let Essai::Montrable { calcul, .. } = sur(&Feuille::default(), &format!("{feuille}Il faut {{E}} kWh.")) else {
            panic!()
        };
        assert_eq!(calcul.reponse.as_deref(), Some("Il faut 3\u{a0}kWh."));
    }

    /// Ce que la feuille répond, et ce qu'elle répond quand `nom` vaut `autre`.
    fn reponses(lignes: &str, nom: &str, autre: &str) -> [String; 2] {
        let Essai::Montrable { feuille, .. } = sur(&Feuille::default(), lignes) else {
            panic!("refusée : {lignes}")
        };
        let place = crate::feuille::Place::Nom(nom.into());
        let changee = feuille.changer(&place, autre).unwrap();
        [feuille, changee].map(|feuille| {
            let calcul = calcul::calculer(&sens::comprendre(&feuille).unwrap(), &BTreeSet::new());
            calcul.reponse.unwrap_or_default().replace('\u{a0}', " ")
        })
    }

    #[test]
    fn une_reponse_sous_condition_ne_se_dit_que_quand_elle_est_vraie() {
        let budget = "G [€] = 2150\nD [€] = 1405\nR [€] = G - D\n";
        // Avec une réponse de tous les jours, ou deux qui se partagent les cas.
        for tenue in ["answer", "answer if R >= 0"] {
            let lignes = format!("{budget}{tenue}: Il reste {{R}}.\nanswer if R < 0: Il manque {{-R}}.");
            assert_eq!(reponses(&lignes, "G", "1200"), ["Il reste 745 €.", "Il manque 205 €."]);
        }
        let limite = format!(
            "{budget}limit R >= 500 [€]\nanswer: Il reste {{R}}.\nanswer if ok: Ça va, {{R}}.\nanswer if broken: C'est peu, {{R}}.\nanswer if R < 0: Il manque {{-R}}."
        );
        assert_eq!(reponses(&limite, "G", "1500"), ["Ça va, 745 €.", "C'est peu, 95 €."]);
        assert_eq!(reponses(&limite, "G", "1200")[1], "Il manque 205 €.");
        // Son unité se lit d'elle-même ; une autre nature, un nom absent ou une condition qui n'en est pas une se disent.
        let vitesse = "n [tr/min] = 1000\nd = n*2\nanswer: Lent.\nanswer if n > 1500: Vite.";
        assert_eq!(reponses(vitesse, "n", "2000"), ["Lent.", "Vite."]);
        for (condition, dit) in [
            ("R > 3 [m]", "€"),
            ("X < 0", "X is not defined"),
            ("R is low", "answer if a > b"),
        ] {
            let (_, dites) = refuse(sur(
                &Feuille::default(),
                &format!("{budget}answer if {condition}: Non."),
            ));
            assert!(dites.len() == 1 && dites[0].contains(dit), "{condition} : {dites:?}");
        }
    }

    #[test]
    fn deux_reponses_d_un_envoi_font_deux_phrases_un_autre_envoi_les_remplace() {
        let lignes =
            "a [min] = 52\nb [min] = a*2\nanswer: Le premier : {a} | Premier\nanswer: Le second : {b} | Second";
        let Essai::Montrable { feuille, calcul, .. } = sur(&Feuille::default(), lignes) else {
            panic!()
        };
        assert_eq!(
            calcul.reponse.as_deref(),
            Some("Le premier : 52\u{a0}min. Le second : 104\u{a0}min")
        );
        let Essai::Montrable { calcul, .. } = sur(&feuille, "answer: {b} | en tout {a}") else {
            panic!()
        };
        assert_eq!(calcul.reponse.as_deref(), Some("104\u{a0}min | en tout 52\u{a0}min"));
    }

    #[test]
    fn une_conversion_a_la_main_se_refuse_aussi_dans_la_phrase() {
        let duree = "t [min] = 110\nd [min] = t*2\nanswer: Il faut ";
        let (_, dites) = refuse(sur(&Feuille::default(), &format!("{duree}{{d/60}} h.")));
        assert!(dites.len() == 1 && dites[0].contains("remove 60"), "{dites:?}");
        let juste = "h [h] = d\nanswer: Il faut {h}.";
        let Essai::Montrable { calcul, .. } = sur(&Feuille::default(), &format!("{duree}{{d}}.\n{juste}")) else {
            panic!()
        };
        assert!(calcul.reponse.unwrap_or_default().contains("3,67\u{a0}h"));
    }

    #[test]
    fn une_ligne_d_un_tableau_se_cite_et_une_colonne_entiere_ne_se_devine_pas() {
        let table = "L [€] = 780\ntable T: k = 1..6\nT.a [€] = L*1.02^(k - 1)*12 | Loyer\n";
        let tableau = "table B: Semi, Marathon\nB.d [km] = 21, 42\nB.t [min] = B.d*5 [min/km]\n";
        for (lignes, dite) in [
            (
                format!("{table}answer: {{T.a[1]}} puis {{T.a(6)}}"),
                "9 360 € puis 10 334,20 €",
            ),
            (format!("{table}x [€] = T.a[6] - T.a[1]\nanswer: {{x}}"), "974,20 €"),
            (
                format!("{tableau}answer: {{B.t[Semi]}}, {{B.t.Marathon}}"),
                "105 min, 210 min",
            ),
        ] {
            let Essai::Montrable { calcul, .. } = sur(&Feuille::default(), &lignes) else {
                panic!("{lignes}")
            };
            let reponse = calcul
                .reponse
                .as_deref()
                .unwrap_or_default()
                .replace(['\u{a0}', '\u{202f}'], " ");
            assert_eq!(reponse, dite, "{lignes}");
        }
        // L'unité est celle de la colonne, pas la première de la feuille ; des mois ajoutés ne sont plus « par mois ».
        let loyer = "m [€/mois] = 780\ntable T: k = 1..12\nT.m [€/mois] = m\nT.c [€] = prev(T.c, 0) + T.m\n";
        let postes = "table B: Loyer, Courses\nB.m [€/mois] = 780, 300\n";
        for (lignes, dite) in [
            (
                format!("{loyer}answer: {{last(T.c)}} et {{sum(T.m)}}"),
                "9 360 € et 9 360 €",
            ),
            (
                format!("{loyer}answer: {{m}}, {{m*12}} par an, {{last(T.c)/12}}"),
                "780 €/mois, 9 360 € par an, 780 €",
            ),
            (format!("{postes}answer: {{sum(B.m)}}"), "1 080 €/mois"),
        ] {
            let Essai::Montrable { calcul, .. } = sur(&Feuille::default(), &lignes) else {
                panic!("{lignes}")
            };
            let reponse = calcul
                .reponse
                .as_deref()
                .unwrap_or_default()
                .replace(['\u{a0}', '\u{202f}'], " ");
            assert_eq!(reponse, dite, "{lignes}");
        }
        // D'un tableau à l'autre : la fin de chaque année, prise dans les mois.
        let annees = "m [€] = 150\ntable T: k = 1..96\nT.s [€] = prev(T.s, 0)*(1 + 0.025/12) + m\ntable U: y = 1..8 | Année\nU.s [€] = T.s[12*y] | Capital\ncheck last(U.s) = last(T.s)\nanswer: {U.s[1]} puis {U.s[8]}";
        let Essai::Montrable { calcul, .. } = sur(&Feuille::default(), annees) else {
            panic!()
        };
        let reponse = calcul
            .reponse
            .as_deref()
            .unwrap_or_default()
            .replace(['\u{a0}', '\u{202f}'], " ");
        assert_eq!(reponse, "1 820,77 € puis 15 922,70 €");
        for (cite, dit) in [
            ("T.a", "T.a[2]"),
            ("T.a[9]", "from 1 to 6"),
            ("T.a[k]", "k is not defined"),
            ("T.a[sum(T.a)]", "a plain number"),
        ] {
            let (_, dites) = refuse(sur(&Feuille::default(), &format!("{table}answer: {{{cite}}}")));
            assert!(dites.len() == 1 && dites[0].contains(dit), "{cite} : {dites:?}");
        }
    }

    #[test]
    fn une_feuille_ou_rien_n_est_calcule_ne_se_montre_pas() {
        for lignes in ["title: Filtre", "title: Filtre\nR [ohm] = 4700\nC [F] = 33 nF"] {
            let (brouillon, dites) = refuse(sur(&Feuille::default(), lignes));
            assert!(
                dites.len() == 1 && dites[0].contains("nothing is calculated yet"),
                "{dites:?}"
            );
            // Ce qui est écrit attend la formule.
            let suite = sur(&brouillon, "R [ohm] = 4700\nC [F] = 33 nF\ntau [s] = R*C");
            assert!(matches!(suite, Essai::Montrable { .. }));
        }
    }

    #[test]
    fn un_pourcentage_ecrit_dans_la_formule_ne_compte_pas_cent_deux_fois() {
        let Essai::Montrable { calcul, .. } =
            sur(&Feuille::default(), "S [€] = 2250\nr [€] = S*5 [%]/100\nanswer: {r}")
        else {
            panic!()
        };
        assert_eq!(calcul.reponse.as_deref(), Some("112,50\u{a0}€"));
    }

    #[test]
    fn un_nombre_nu_se_mesure_dans_une_unite_que_la_feuille_emploie_deja() {
        let feuille = "M [N.m] = 100\ntable T: k = 0..3\nT.n [tr/min] = 1000*k\nT.P [kW] = 2*pi*M*T.n\n";
        for formule in ["P [kW] = M*2*pi*1500/60/1000", "w [rad/s] = 2*pi*1500/60"] {
            let (_, dites) = refuse(sur(&Feuille::default(), &format!("{feuille}{formule}")));
            assert!(dites.len() == 1 && dites[0].contains("1500 [tr/min]"), "{dites:?}");
        }
        let juste = format!("{feuille}P [kW] = M*2*pi*1500 [tr/min]/60/1000\nanswer: {{P}}");
        let Essai::Montrable { calcul, .. } = sur(&Feuille::default(), &juste) else {
            panic!()
        };
        assert_eq!(calcul.reponse.as_deref(), Some("15,7\u{a0}kW"));
    }

    #[test]
    fn une_formule_contredite_se_corrige_d_un_cote_ou_de_l_autre() {
        let base = "q [kN/m] = 12\nL [m] = 6\nM [kN.m] = q*L^2/2\ncheck M = max(q*x*(L - x)/2, x = 0..L)";
        let (brouillon, dites) = refuse(sur(&Feuille::default(), base));
        assert!(dites[0].contains("the two ways disagree"), "{dites:?}");
        assert!(matches!(sur(&brouillon, "M [kN.m] = q*L^2/8"), Essai::Montrable { .. }));
        assert!(matches!(
            sur(&brouillon, "check M = integral(q*x, x = 0..L)"),
            Essai::Montrable { .. }
        ));
        assert!(matches!(sur(&brouillon, "remove: check M"), Essai::Montrable { .. }));
        assert!(matches!(sur(&brouillon, "title: Rien de changé"), Essai::Refuse { .. }));
    }

    #[test]
    fn une_ligne_devenue_illisible_ne_laisse_pas_l_ancienne() {
        let Essai::Montrable { feuille, .. } = sur(&Feuille::default(), "a = 1\nb = a*2") else {
            panic!()
        };
        let (brouillon, dites) = refuse(sur(&feuille, "a = 2*"));
        assert_eq!(dites.len(), 1, "{dites:?}");
        assert_eq!(brouillon.source(), "b = a*2");
    }

    #[test]
    fn rien_ne_se_montre_pas() {
        assert!(refuse(sur(&Feuille::default(), "")).1.is_empty());
    }
}
