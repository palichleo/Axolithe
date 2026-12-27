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
            if calcul.fautes.is_empty() && !brouillon.est_vide() {
                return Essai::Montrable {
                    feuille: brouillon,
                    calcul: Box::new(calcul),
                    sans,
                };
            }
            fautes = calcul.fautes;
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
