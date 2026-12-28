//! Une conversation ouverte telle que le modèle la lit : entière quand elle tient en un résultat, sinon autour du passage demandé.

use std::ops::Range;

use axolithe_outils::taille::MAX_LIGNES;

use super::{OUVERT_MAX, dit};

/// Les messages en `place` octets : l'échange `ici` d'abord, puis ce qui l'entoure, de proche en proche, et combien manquent de chaque
/// côté.
pub(super) fn autour(messages: &[(bool, String)], ici: &Range<usize>, place: usize) -> Vec<String> {
    let manque = |combien: usize, ou: &str| format!("[{combien} {ou} messages not shown]");
    // Les deux lignes de ce qui manque gardent leur place, comme elles la ligne de la date que l'appelant met en tête.
    let gardee: usize = ["earlier", "later"]
        .map(|ou| manque(messages.len(), ou).len() + 1)
        .iter()
        .sum();
    let (mut octets, mut lignes) = (place.saturating_sub(gardee), MAX_LIGNES - 3);
    let ligne = |rang: usize| {
        let (lui, texte) = &messages[rang];
        // Ceux de l'échange demandé, presque entiers : jusqu'au quart du résultat chacun.
        let max = if ici.contains(&rang) {
            OUVERT_MAX.max(place / 4)
        } else {
            OUVERT_MAX
        };
        dit(*lui, texte, max)
    };
    let mut prend = |texte: &str| {
        let reste = octets
            .checked_sub(texte.len() + 1)
            .zip(lignes.checked_sub(texte.split('\n').count()));
        reste.map(|reste| (octets, lignes) = reste).is_some()
    };
    let debut = ici.start.min(messages.len());
    let (mut avant, mut apres) = (Vec::new(), Vec::new());
    // Le premier de chaque côté qui ne tient pas y met fin : ce qui est montré se suit.
    let (mut encore_avant, mut encore_apres) = (true, true);
    while encore_avant || encore_apres {
        let suivant = debut + apres.len();
        encore_apres = encore_apres && suivant < messages.len();
        if encore_apres {
            let texte = ligne(suivant);
            encore_apres = prend(&texte);
            if encore_apres {
                apres.push(texte);
            }
        }
        // Ce qui précède attend que l'échange demandé soit là.
        if encore_apres && debut + apres.len() < ici.end {
            continue;
        }
        encore_avant = encore_avant && avant.len() < debut;
        if encore_avant {
            let texte = ligne(debut - 1 - avant.len());
            encore_avant = prend(&texte);
            if encore_avant {
                avant.push(texte);
            }
        }
    }
    let (plus_tot, plus_tard) = (debut - avant.len(), messages.len() - debut - apres.len());
    let dits = avant.into_iter().rev().chain(apres);
    (plus_tot > 0)
        .then(|| manque(plus_tot, "earlier"))
        .into_iter()
        .chain(dits)
        .chain((plus_tard > 0).then(|| manque(plus_tard, "later")))
        .collect()
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Une longue conversation s'ouvre là où est le passage demandé, au début, au milieu ou à la fin ; tout ce qui est montré se suit et
    /// tient dans sa place.
    #[test]
    fn une_longue_conversation_s_ouvre_autour_du_passage() {
        for (combien, long, place) in [
            (120, 700, 8192),
            (120, 700, 50 * 1024),
            (9, 5000, 8192),
            (3000, 1, 50 * 1024),
        ] {
            let un = |rang: usize| (rang.is_multiple_of(2), format!("m{rang} {}", "é".repeat(long)));
            let tous: Vec<(bool, String)> = (0..combien).map(un).collect();
            for debut in [0, combien / 4 * 2, (combien - 1) / 2 * 2] {
                let ici = debut..(debut + 2).min(combien);
                let dits = autour(&tous, &ici, place);
                let texte = dits.join("\n");
                assert!(
                    texte.len() <= place && dits.len() < MAX_LIGNES,
                    "{} {}",
                    texte.len(),
                    dits.len()
                );
                assert!(texte.contains(&format!("m{debut} ")), "{debut} : {dits:?}");
                let rangs: Vec<usize> = dits
                    .iter()
                    .filter_map(|dit| dit.split_once(": m")?.1.split(' ').next()?.parse().ok())
                    .collect();
                assert!(rangs.windows(2).all(|deux| deux[1] == deux[0] + 1), "{rangs:?}");
                let (premier, dernier) = (rangs[0], rangs[rangs.len() - 1]);
                let manque = |combien: usize, ou: &str| texte.contains(&format!("[{combien} {ou} messages not shown]"));
                assert_eq!(manque(premier, "earlier"), premier > 0);
                assert_eq!(manque(combien - 1 - dernier, "later"), dernier + 1 < combien);
            }
        }
    }
}
