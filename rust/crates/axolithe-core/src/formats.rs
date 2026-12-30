//! Les formats d'image et leurs tailles (public/formats.mjs, ce que le serveur en lit) : une liste courte et nette
//! par format. Chaque taille est un multiple de 32 (la grille latente des modèles de vidéo) et garde son rapport à
//! 1 % près, sauf 768 × 448 et 1344 × 768 (celles de certains modèles de vidéo), rangées en 16:9.
//!
//! La page garde sa copie (`public/formats.mjs`) tant qu'elle n'est pas générée d'ici : les deux listes se tiennent
//! pareilles, un essai de la page les compare (tests/formats.mjs).

use serde_json::Value;

/// Une taille d'image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taille {
    pub largeur: i64,
    pub hauteur: i64,
}

const fn t(largeur: i64, hauteur: i64) -> Taille {
    Taille { largeur, hauteur }
}

/// Un format : son nom (« 16:9 »), son rapport, ses tailles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Format {
    pub id: &'static str,
    pub rapport: f64,
    tailles: &'static [Taille],
    tournees: bool,
}

const PAYSAGE: [Taille; 6] = [
    t(512, 288),
    t(768, 448),
    t(1024, 576),
    t(1344, 768),
    t(1600, 896),
    t(1920, 1088),
];
const CLASSIQUE: [Taille; 7] = [
    t(384, 288),
    t(512, 384),
    t(640, 480),
    t(768, 576),
    t(1024, 768),
    t(1280, 960),
    t(1536, 1152),
];
const PHOTO: [Taille; 7] = [
    t(384, 256),
    t(576, 384),
    t(768, 512),
    t(960, 640),
    t(1152, 768),
    t(1344, 896),
    t(1536, 1024),
];
const CARRE: [Taille; 6] = [
    t(384, 384),
    t(512, 512),
    t(768, 768),
    t(1024, 1024),
    t(1280, 1280),
    t(1536, 1536),
];
const CINEMA: [Taille; 4] = [t(672, 288), t(896, 384), t(1344, 576), t(1792, 768)];

const fn format(id: &'static str, rapport: f64, tailles: &'static [Taille], tournees: bool) -> Format {
    Format {
        id,
        rapport,
        tailles,
        tournees,
    }
}

/// Les formats, dans l'ordre de la page (`FORMATS`).
pub const FORMATS: [Format; 8] = [
    format("16:9", 16.0 / 9.0, &PAYSAGE, false),
    format("9:16", 9.0 / 16.0, &PAYSAGE, true),
    format("1:1", 1.0, &CARRE, false),
    format("4:3", 4.0 / 3.0, &CLASSIQUE, false),
    format("3:4", 3.0 / 4.0, &CLASSIQUE, true),
    format("3:2", 3.0 / 2.0, &PHOTO, false),
    format("2:3", 2.0 / 3.0, &PHOTO, true),
    format("21:9", 21.0 / 9.0, &CINEMA, false),
];

fn tourner(liste: &[Taille], tournees: bool) -> Vec<Taille> {
    liste
        .iter()
        .map(|taille| {
            if tournees {
                t(taille.hauteur, taille.largeur)
            } else {
                *taille
            }
        })
        .collect()
}

impl Format {
    /// Ses tailles, de la plus petite à la plus grande.
    pub fn tailles(&self) -> Vec<Taille> {
        tourner(self.tailles, self.tournees)
    }
}

/// Le format de ce nom.
pub fn format_nomme(id: &str) -> Option<&'static Format> {
    FORMATS.iter().find(|format| format.id == id)
}

/// Les tailles qu'un modèle a à lui dans ce format (`sizes` de sa fiche) : la liste commune sans ses `skip` plus
/// petites, plus celles de `further` pour ce format, en couples [largeur, hauteur]. Une liste dite pour un paysage vaut,
/// tournée, pour son portrait.
pub fn tailles_a_lui(format: &Format, a_lui: &Value) -> Vec<Taille> {
    let laissees = a_lui.get("skip").and_then(Value::as_u64).unwrap_or(0) as usize;
    let dites = |id: &str| -> Option<Vec<Taille>> {
        let couples = a_lui.get("further")?.get(id)?.as_array()?;
        let lu = |couple: &Value| Some(t(couple.get(0)?.as_i64()?, couple.get(1)?.as_i64()?));
        Some(couples.iter().filter_map(lu).collect())
    };
    let du_paysage = || {
        let paysage = FORMATS
            .iter()
            .find(|autre| format.tournees && !autre.tournees && autre.tailles == format.tailles)?;
        Some(tourner(&dites(paysage.id)?, true))
    };
    let mut liste: Vec<Taille> = format.tailles().into_iter().skip(laissees).collect();
    liste.extend(dites(format.id).or_else(du_paysage).unwrap_or_default());
    liste
}

/// Un côté convient-il aux bornes d'un réglage (`min`, `max`, `multipleOf` d'une famille) ?
fn convient(valeur: i64, spec: Option<&Value>) -> bool {
    let borne = |cle: &str| spec.and_then(|spec| spec.get(cle)).and_then(Value::as_f64);
    let v = valeur as f64;
    borne("min").is_none_or(|min| v >= min)
        && borne("max").is_none_or(|max| v <= max)
        && borne("multipleOf")
            .filter(|pas| *pas != 0.0)
            .is_none_or(|pas| v % pas == 0.0)
}

/// Le modèle prend-il cette taille (`sizeFits`) ? `largeur`, `hauteur` : ses bornes.
pub fn taille_convient(taille: Taille, largeur: Option<&Value>, hauteur: Option<&Value>) -> bool {
    convient(taille.largeur, largeur) && convient(taille.hauteur, hauteur)
}

/// Les tailles d'un format que le modèle prend (`sizesFor`), dans les siennes quand sa fiche en dit (`a_lui`).
pub fn tailles_pour(
    format: &Format,
    largeur: Option<&Value>,
    hauteur: Option<&Value>,
    a_lui: Option<&Value>,
) -> Vec<Taille> {
    a_lui
        .map_or_else(|| format.tailles(), |a_lui| tailles_a_lui(format, a_lui))
        .into_iter()
        .filter(|taille| taille_convient(*taille, largeur, hauteur))
        .collect()
}

/// Le format d'une taille, à 4 % près de son rapport (`formatOf`).
pub fn format_de(largeur: f64, hauteur: f64) -> Option<&'static Format> {
    if !(largeur > 0.0 && hauteur > 0.0) {
        return None;
    }
    let mut meilleur: Option<(&'static Format, f64)> = None;
    for format in &FORMATS {
        let ecart = (largeur / hauteur / format.rapport - 1.0).abs();
        if ecart <= 0.04 && meilleur.is_none_or(|(_, avant)| ecart < avant) {
            meilleur = Some((format, ecart));
        }
    }
    meilleur.map(|(format, _)| format)
}

/// Le format le plus proche d'un rapport, même loin (`nearestFormat` sans liste).
pub fn format_le_plus_proche(largeur: f64, hauteur: f64) -> Option<&'static Format> {
    if !(largeur > 0.0 && hauteur > 0.0) {
        return None;
    }
    format_de(largeur, hauteur).or_else(|| {
        let distance = |format: &Format| (largeur / hauteur / format.rapport).ln().abs();
        FORMATS.iter().reduce(|meilleur, format| {
            if distance(format) < distance(meilleur) {
                format
            } else {
                meilleur
            }
        })
    })
}

/// Dans `liste`, la taille la plus proche de `points` sur une échelle de rapports (`nearestSize`).
pub fn taille_la_plus_proche(liste: &[Taille], points: f64) -> Option<Taille> {
    let mut meilleure: Option<(Taille, f64)> = None;
    for taille in liste {
        let distance = ((taille.largeur * taille.hauteur) as f64 / points).ln().abs();
        if meilleure.is_none_or(|(_, avant)| distance < avant) {
            meilleure = Some((*taille, distance));
        }
    }
    meilleure.map(|(taille, _)| taille)
}

#[cfg(test)]
mod essais {
    use super::*;
    use serde_json::json;

    #[test]
    fn chaque_taille_est_nette_dans_son_format() {
        for format in &FORMATS {
            let tailles = format.tailles();
            for taille in &tailles {
                let minimax = matches!(
                    (taille.largeur, taille.hauteur),
                    (768, 448) | (1344, 768) | (448, 768) | (768, 1344)
                );
                assert_eq!(taille.largeur % 32, 0);
                assert_eq!(taille.hauteur % 32, 0);
                let ecart = (taille.largeur as f64 / taille.hauteur as f64 / format.rapport - 1.0).abs();
                assert!(minimax || ecart <= 0.01, "{} {taille:?}", format.id);
                assert_eq!(
                    format_de(taille.largeur as f64, taille.hauteur as f64).map(|f| f.id),
                    Some(format.id)
                );
            }
        }
    }

    /// Les tailles qu'une fiche dit à elle, pour un modèle que le programme ne connaît pas.
    #[test]
    fn une_fiche_dit_ses_tailles_a_elle() {
        let a_lui =
            json!({ "skip": 4, "further": { "16:9": [[2240, 1248]], "4:3": [[1600, 1200]], "3:4": [[896, 1152]] } });
        let de = |id: &str| tailles_a_lui(format_nomme(id).unwrap(), &a_lui);
        assert_eq!(de("16:9"), vec![t(1600, 896), t(1920, 1088), t(2240, 1248)]);
        assert_eq!(de("9:16").last(), Some(&t(1248, 2240)));
        // Dite pour le portrait lui-même, sa liste l'emporte sur celle du paysage tournée.
        assert_eq!(de("3:4").last(), Some(&t(896, 1152)));
        assert_eq!(de("1:1"), vec![t(1280, 1280), t(1536, 1536)]);
        let carre = format_nomme("1:1").unwrap();
        assert_eq!(tailles_pour(carre, None, None, Some(&a_lui)), de("1:1"));
        assert_eq!(tailles_pour(carre, None, None, Some(&json!({}))), carre.tailles());
    }

    #[test]
    fn les_tailles_qu_un_modele_prend() {
        let carre = format_nomme("1:1").unwrap();
        let bornes = json!({ "min": 512, "max": 1024, "multipleOf": 64 });
        let prises = tailles_pour(carre, Some(&bornes), Some(&bornes), None);
        assert_eq!(prises, vec![t(512, 512), t(768, 768), t(1024, 1024)]);
        assert_eq!(taille_la_plus_proche(&prises, 700.0 * 700.0), Some(t(768, 768)));
        assert_eq!(format_de(1280.0, 800.0), None);
        assert_eq!(format_le_plus_proche(1280.0, 800.0).map(|f| f.id), Some("3:2"));
    }
}
