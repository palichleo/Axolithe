//! Les durées qu'on propose d'une création : rondes et utiles, jamais toutes les valeurs possibles.

/// Une liste ne va pas plus loin, celle de maintenant comprise.
const DUREES_MAX: usize = 12;
/// Les durées qu'on demande vraiment, en secondes.
const RONDES: [f64; 26] = [
    1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 12.0, 15.0, 20.0, 25.0, 30.0, 45.0, 60.0, 90.0, 120.0, 150.0,
    180.0, 240.0, 300.0, 420.0, 600.0, 900.0,
];
/// Celles qui partent d'abord quand il y en a trop, la moins utile en tête.
const LES_MOINS_UTILES: [f64; 15] = [
    900.0, 420.0, 150.0, 25.0, 7.0, 9.0, 12.0, 45.0, 6.0, 240.0, 4.0, 90.0, 20.0, 180.0, 3.0,
];
/// Un clip plus court ne se propose pas.
const LA_PLUS_COURTE: f64 = 0.5;

/// Une durée telle que l'interface l'écrit (public/durees.mjs) : « 1,4 s », « 6 s », « 1 min 26 », « 2 min ».
pub fn mot(secondes: f64) -> String {
    let dixiemes = (secondes * 10.0).round().max(0.0);
    if dixiemes < 600.0 {
        return format!("{} s", dixiemes / 10.0).replace('.', ",");
    }
    // (Arrondie avant d'être coupée en minutes : 119,6 s dit « 2 min », jamais « 1 min 60 ».)
    let total = (dixiemes / 10.0).round() as u64;
    let (heures, minutes, reste) = (total / 3600, total / 60 % 60, total % 60);
    match (heures, minutes, reste) {
        (0, _, 0) => format!("{minutes} min"),
        (0, _, _) => format!("{minutes} min {reste:02}"),
        (_, 0, _) => format!("{heures} h"),
        _ => format!("{heures} h {minutes:02}"),
    }
}

/// Les durées rondes entre ces bornes, `n` au plus.
fn rondes(plus_courte: f64, plus_longue: f64, n: usize) -> Vec<f64> {
    let mut gardees: Vec<f64> = RONDES
        .into_iter()
        .filter(|r| *r >= plus_courte && *r <= plus_longue)
        .collect();
    for de_trop in LES_MOINS_UTILES {
        if gardees.len() <= n {
            break;
        }
        gardees.retain(|r| *r != de_trop);
    }
    gardees
}

/// Les durées à proposer parmi celles possibles (`(valeur, secondes)`, de la plus courte à la plus longue), `actuelle`
/// comprise.
pub fn parmi(possibles: &[(f64, f64)], actuelle: (f64, f64)) -> Vec<(f64, f64)> {
    let mut gardees: Vec<(f64, f64)> = possibles
        .iter()
        .copied()
        .filter(|(_, secondes)| *secondes >= LA_PLUS_COURTE)
        .collect();
    if gardees.len() >= DUREES_MAX {
        let (Some(premiere), Some(derniere)) = (gardees.first().copied(), gardees.last().copied()) else {
            return vec![actuelle];
        };
        let mut utiles: Vec<(f64, f64)> = Vec::new();
        for ronde in rondes(premiere.1 - 0.5, derniere.1 + 0.5, DUREES_MAX - 2) {
            let proche = gardees.iter().copied().reduce(|mieux, autre| {
                if (autre.1 - ronde).abs() < (mieux.1 - ronde).abs() {
                    autre
                } else {
                    mieux
                }
            });
            utiles.extend(proche.filter(|p| !utiles.contains(p)));
        }
        if utiles.last() != Some(&derniere) {
            utiles.push(derniere);
        }
        gardees = utiles;
    }
    avec_l_actuelle(gardees, actuelle)
}

/// Les durées à proposer entre deux bornes, quand toutes sont possibles.
pub fn entre(plus_courte: f64, plus_longue: f64, actuelle: f64) -> Vec<f64> {
    let rondes = rondes(plus_courte, plus_longue, DUREES_MAX - 1);
    avec_l_actuelle(rondes.into_iter().map(|r| (r, r)).collect(), (actuelle, actuelle))
        .into_iter()
        .map(|(secondes, _)| secondes)
        .collect()
}

fn avec_l_actuelle(mut gardees: Vec<(f64, f64)>, actuelle: (f64, f64)) -> Vec<(f64, f64)> {
    // Deux durées qui s'écrivent pareil : une seule ligne, celle de maintenant d'abord.
    gardees.retain(|(_, secondes)| mot(*secondes) != mot(actuelle.1));
    gardees.push(actuelle);
    gardees.sort_by(|a, b| a.1.total_cmp(&b.1));
    gardees.dedup_by(|a, b| mot(a.1) == mot(b.1));
    gardees
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn une_duree_s_ecrit_comme_sur_la_page() {
        // Les mêmes cas que tests/durees.mjs.
        for (secondes, dit) in [
            (145.0 / 24.0, "6 s"),
            (1.37, "1,4 s"),
            (0.0, "0 s"),
            (59.96, "1 min"),
            (86.0, "1 min 26"),
            (119.6, "2 min"),
            (125.0, "2 min 05"),
            (3900.0, "1 h 05"),
            (7200.0, "2 h"),
        ] {
            assert_eq!(mot(secondes), dit, "{secondes}");
        }
    }

    #[test]
    fn une_douzaine_de_durees_au_plus_celle_de_maintenant_comprise() {
        let possibles: Vec<(f64, f64)> = (1..=60)
            .map(|n| (f64::from(n * 8 + 1), f64::from(n * 8 + 1) / 24.0))
            .collect();
        let proposees = parmi(&possibles, possibles[17]);
        assert!(proposees.len() <= 12, "{proposees:?}");
        assert!(proposees.contains(&possibles[17]));
        assert!(proposees.contains(possibles.last().unwrap()));
        assert!(proposees.iter().all(|p| p.1 >= 0.5));
        let courtes = [(33.0, 33.0 / 16.0), (49.0, 49.0 / 16.0)];
        assert_eq!(parmi(&courtes, courtes[1]), courtes);
        assert_eq!(entre(1.0, 30.0, 11.5).len(), 12);
        assert_eq!(
            entre(10.0, 600.0, 60.0),
            [10.0, 15.0, 20.0, 30.0, 60.0, 90.0, 120.0, 180.0, 240.0, 300.0, 600.0]
        );
    }
}
