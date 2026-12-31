//! Où une caméra se tient autour du sujet, en mots : la table de la page (`public/camera/places.mjs`), la seule. L'outil du modèle
//! de chat en donne les identifiants ; ce qu'un modèle d'images ou de vidéo en fait se compte en degrés, ici seulement.

use std::sync::OnceLock;

use serde::Deserialize;

const TABLE: &str = include_str!("../../../../public/camera/places.mjs");

/// Un côté, une hauteur ou un plan.
#[derive(Debug, PartialEq, Deserialize)]
pub struct Mot {
    pub id: String,
    /// Son nom sous la boule.
    pub name: String,
    /// Dans le nom d'un angle ; vide quand l'ordinaire ne se dit pas.
    pub said: String,
    /// Ce que lit un modèle d'images.
    pub words: String,
    /// Des degrés, ou combien de fois la distance.
    pub at: f64,
}

#[derive(Debug, Deserialize)]
pub struct Table {
    pub sides: Vec<Mot>,
    pub heights: Vec<Mot>,
    pub shots: Vec<Mot>,
    /// Jusqu'où une image se remontre, en degrés de côté.
    pub turn: f64,
}

// Un fichier livré dans le programme, lu par un essai (`la_table_se_lit`) : jamais illisible ici.
#[allow(clippy::expect_used, reason = "fichier inclus dans le programme, lu par un essai")]
pub fn table() -> &'static Table {
    static CELLULE: OnceLock<Table> = OnceLock::new();
    CELLULE.get_or_init(|| {
        let donnee = TABLE.split_once("PLACES = ").map_or("", |(_, suite)| suite);
        serde_json::from_str(donnee.trim_end().trim_end_matches(';')).expect("table des places")
    })
}

pub fn mot<'a>(liste: &'a [Mot], id: &str) -> Option<&'a Mot> {
    liste.iter().find(|mot| mot.id == id)
}

/// Le même côté, sans les tours en trop : de -180 à 180.
pub fn sans_tour(degres: f64) -> f64 {
    (degres + 180.0).rem_euclid(360.0) - 180.0
}

/// Le mot le plus proche de cette valeur ; à égale distance, celui qui s'écarte de l'ordinaire. `tour` : elle fait le tour du sujet.
pub fn du_plus_pres(liste: &'static [Mot], valeur: f64, tour: bool) -> Option<&'static Mot> {
    let loin = |mot: &Mot| {
        let ecart = valeur - mot.at;
        (if tour { sans_tour(ecart) } else { ecart }).abs()
    };
    liste
        .iter()
        .min_by(|a, b| loin(a).total_cmp(&loin(b)).then(b.at.abs().total_cmp(&a.at.abs())))
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn la_table_se_lit() {
        let table = table();
        assert_eq!((table.sides.len(), table.heights.len(), table.shots.len()), (8, 4, 3));
        let nom = |liste: &'static [Mot], valeur, tour| du_plus_pres(liste, valeur, tour).map(|mot| mot.id.as_str());
        assert_eq!(nom(&table.sides, 179.0, true), Some("back"));
        assert_eq!(nom(&table.sides, -170.0, true), Some("back"));
        assert_eq!(nom(&table.sides, -80.0, true), Some("left"));
        // Les mêmes seuils que la boule (camera-gesture.mjs, `angleOfPose`).
        for (degres, id) in [(-15.0, "low"), (14.0, "level"), (15.0, "elevated"), (45.0, "high")] {
            assert_eq!(nom(&table.heights, degres, false), Some(id), "{degres}");
        }
    }
}
