//! Lesquelles restent : trois au plus.
//!
//! - la dernière, quel que soit son âge ;
//! - la plus vieille de la semaine (de 1 à 7 jours) ;
//! - la plus vieille du mois (de 8 à 30 jours). Trente jours est le temps de la corbeille : passé ce temps, plus rien ne garde ce
//!   que l'utilisateur a changé.
//!
//! Garder la plus vieille de chaque tranche en laisse toujours une entrer dans la suivante, sans en garder une par jour. Ce qui
//! était là avant un retour (deux au plus) compte dans les trois, et passe avant celle de la semaine et du mois.
//!
//! Trois, parce qu'un choix n'en a pas plus à l'écran, et parce qu'une copie compressée pèse moins de la moitié de la base : à trois, elles
//! prennent à peu près sa place, de dix mégaoctets comme d'un gigaoctet.

use jiff::civil::Date;

pub(super) const AU_PLUS: usize = 3;
const RETOURS: usize = 2;
const LA_SEMAINE: std::ops::RangeInclusive<i32> = 1..=7;
const LE_MOIS: std::ops::RangeInclusive<i32> = 8..=30;

/// Ce que la règle regarde d'une copie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Gardable {
    pub jour: Date,
    pub retour: bool,
}

/// Pour chacune, si elle reste. (Du même jour : la dernière de la liste.)
pub(super) fn qui_restent(copies: &[Gardable], aujourd_hui: Date) -> Vec<bool> {
    let age = |rang: usize| (aujourd_hui - copies[rang].jour).get_days().max(0);
    let rangs = |retour: bool| {
        let mut rangs: Vec<usize> = (0..copies.len())
            .filter(|rang| copies[*rang].retour == retour)
            .collect();
        // La plus récente d'abord.
        rangs.sort_by(|un, autre| copies[*autre].jour.cmp(&copies[*un].jour).then(autre.cmp(un)));
        rangs
    };
    let jours = rangs(false);
    let dans = |tranche: &std::ops::RangeInclusive<i32>| {
        jours.iter().rev().copied().find(|rang| tranche.contains(&age(*rang)))
    };
    let retours = rangs(true);
    let mut voulues: Vec<usize> = retours
        .into_iter()
        .filter(|rang| age(*rang) <= *LE_MOIS.end())
        .take(RETOURS)
        .collect();
    for une in [jours.first().copied(), dans(&LA_SEMAINE), dans(&LE_MOIS)]
        .into_iter()
        .flatten()
    {
        if !voulues.contains(&une) {
            voulues.push(une);
        }
    }
    voulues.truncate(AU_PLUS);
    (0..copies.len()).map(|rang| voulues.contains(&rang)).collect()
}

#[cfg(test)]
mod essais {
    use super::*;
    use jiff::ToSpan as _;

    fn jour(texte: &str) -> Date {
        texte.parse().unwrap()
    }

    /// Axolithe servi les jours `servis`, une copie chaque fois : les âges de celles qui restent, chaque jour.
    fn vivre(servis: impl Fn(i32) -> bool, jours: i32) -> Vec<Vec<i32>> {
        let debut = jour("2026-01-01");
        let mut la: Vec<Gardable> = Vec::new();
        (0..jours)
            .map(|n| {
                let aujourd_hui = debut + n.days();
                if servis(n) {
                    la.push(Gardable {
                        jour: aujourd_hui,
                        retour: false,
                    });
                }
                let restent = qui_restent(&la, aujourd_hui);
                let mut restent = restent.into_iter();
                la.retain(|_| restent.next().unwrap());
                la.iter().map(|une| (aujourd_hui - une.jour).get_days()).collect()
            })
            .collect()
    }

    #[test]
    fn servi_chaque_jour_il_y_a_toujours_la_derniere_une_de_la_semaine_et_une_du_mois() {
        for (jour, ages) in vivre(|_| true, 200).iter().enumerate() {
            assert!(ages.len() <= AU_PLUS, "jour {jour} : {ages:?}");
            assert!(ages.contains(&0), "jour {jour} : {ages:?}");
            assert!(
                jour < 2 || ages.iter().any(|age| LA_SEMAINE.contains(age)),
                "jour {jour} : {ages:?}"
            );
            assert!(ages.iter().all(|age| *age <= 30), "jour {jour} : {ages:?}");
        }
        // Celle du mois : absente le temps qu'une de la semaine y arrive, jamais plus d'une semaine.
        let sans = vivre(|_| true, 200)
            .iter()
            .skip(8)
            .map(|ages| ages.iter().any(|age| LE_MOIS.contains(age)))
            .collect::<Vec<_>>();
        assert!(sans.split(|la| *la).all(|absente| absente.len() <= 7));
    }

    #[test]
    fn servi_de_temps_en_temps_la_derniere_reste_meme_vieille() {
        let ages = vivre(|n| n == 0, 90);
        assert_eq!(ages[89], [89], "la seule reste");
        assert!(
            vivre(|n| n % 9 == 0, 200)
                .iter()
                .all(|ages| !ages.is_empty() && ages.len() <= AU_PLUS)
        );
    }

    #[test]
    fn celle_d_avant_un_retour_compte_dans_les_trois() {
        let une = |jour_: &str, retour| Gardable {
            jour: jour(jour_),
            retour,
        };
        let copies = [
            une("2026-12-01", false),
            une("2026-12-25", false),
            une("2026-12-28", true),
            une("2026-12-29", true),
            une("2026-12-30", true),
            une("2026-12-30", false),
        ];
        let restent = qui_restent(&copies, jour("2026-12-31"));
        assert_eq!(restent, [false, false, false, true, true, true]);
        // Un seul retour laisse sa place à celle de la semaine ; passé trente jours, il part.
        assert_eq!(qui_restent(&copies[..3], jour("2026-12-31")), [true, true, true]);
        assert_eq!(qui_restent(&copies[2..3], jour("2027-02-01")), [false]);
    }

    #[test]
    fn du_meme_jour_une_seule_et_une_montre_en_retard_n_efface_rien() {
        let une = |jour_: &str| Gardable {
            jour: jour(jour_),
            retour: false,
        };
        assert_eq!(
            qui_restent(&[une("2026-12-30"), une("2026-12-30")], jour("2026-12-30")),
            [false, true]
        );
        assert_eq!(qui_restent(&[une("2026-12-30")], jour("2026-12-01")), [true]);
        assert_eq!(qui_restent(&[], jour("2026-12-01")), Vec::<bool>::new());
    }
}
