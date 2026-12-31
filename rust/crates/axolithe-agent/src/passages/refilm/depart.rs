//! La taille à laquelle un clip est refilmé quand personne ne l'a choisie : celle dont le Studio part (`refilmSizes`, `refilmStart`
//! de public/camera-orbit.mjs). Aucune n'est refusée pour son temps : c'est un départ.

use axolithe_core::formats;
use serde_json::{Value, json};

use super::{Bornes, Format, Taille, taille};

/// Une taille de la liste presque aussi grande que la sienne ferait doublon.
const PRESQUE_LA_SIENNE: f64 = 0.85;

fn points(taille: Taille) -> f64 {
    (taille.largeur * taille.hauteur) as f64
}

/// Celles de sa forme, de la plus petite à la sienne.
fn tailles(fait: Taille, clip: &Value, bornes: &Bornes) -> Vec<Taille> {
    let format = formats::format_le_plus_proche(fait.largeur as f64, fait.hauteur as f64);
    format
        .map(formats::Format::tailles)
        .unwrap_or_default()
        .into_iter()
        .map(|t| Taille {
            largeur: t.largeur,
            hauteur: t.hauteur,
        })
        .filter(|t| points(*t) <= PRESQUE_LA_SIENNE * points(fait))
        .filter(|t| {
            taille(
                Some(&json!({ "width": t.largeur, "height": t.hauteur })),
                fait,
                clip,
                bornes,
            )
            .is_ok()
        })
        .chain([fait])
        .collect()
}

/// La plus grande que cet ordinateur refilme sans dépasser la patience de la fiche (tant de secondes par seconde de vidéo) ; tant
/// qu'il n'a rien refilmé, la plus grande sous la taille conseillée. `secondes` : ce qu'une taille prendrait ici, quand ça se sait.
pub fn taille_de_depart(
    fait: &Format,
    clip: &Value,
    bornes: &Bornes,
    secondes: impl Fn(Taille) -> Option<f64>,
) -> Taille {
    let patience = bornes.orbite.patience * fait.images as f64 / bornes.cadence;
    let bonne = |t: &Taille| match secondes(*t) {
        Some(prises) => prises <= patience,
        None => points(*t) <= bornes.orbite.conseille,
    };
    let liste = tailles(fait.taille, clip, bornes);
    liste
        .iter()
        .rfind(|t| bonne(t))
        .or(liste.first())
        .copied()
        .unwrap_or(fait.taille)
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::passages::refilm;

    #[test]
    fn un_grand_clip_part_d_une_taille_que_cet_ordinateur_refait_sans_attendre() {
        let bornes = refilm::bornes(crate::passages::essais_communs::manifestes().get("ltx25_refilm")).unwrap();
        let clip = json!({ "width": 1344, "height": 768, "frames": 121, "fps": 24 });
        let fait = refilm::format(&clip, &bornes).unwrap();
        let de = |secondes: &dyn Fn(Taille) -> Option<f64>| {
            let t = taille_de_depart(&fait, &clip, &bornes, secondes);
            (t.largeur, t.hauteur)
        };
        // Rien de fait ici : la plus grande sous la taille conseillée.
        assert_eq!(de(&|_| None), (1024, 576));
        assert_eq!(de(&|_| Some(10.0)), (1344, 768));
        assert_eq!(de(&|t| Some(points(t) / 1000.0)), (512, 288));
        assert_eq!(de(&|_| Some(1e6)), (512, 288));
        // Un petit clip garde sa taille.
        let petit = json!({ "width": 768, "height": 448, "frames": 121, "fps": 24 });
        let fait = refilm::format(&petit, &bornes).unwrap();
        assert_eq!(taille_de_depart(&fait, &petit, &bornes, |_| None), fait.taille);
    }
}
