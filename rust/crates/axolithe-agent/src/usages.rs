//! Ce qu'on demande à Axolithe (`textes/usages.json`), et ce qu'une fiche dit savoir en faire (`usages` de runner/families) :
//! `{"with_text": {"rang": 20, "source": "…", "date": "2026-12-30"}}`. Le plus grand rang passe devant ; il ordonne et ne se
//! montre jamais ; sans le sien, celui de l'usage plus large compte. Une fiche qui ne dit rien d'un usage le sert quand même si ses entrées le permettent, après les autres.
//!
//! Un usage peut en préciser un autre (`in`) : une affiche est une image. Qui fait l'un fait l'autre, et le modèle choisi pour
//! l'image vaut pour l'affiche.

use serde::Deserialize;
use serde_json::Value;

use crate::valeur::{champ, liste, possede, vrai};

/// Une chose qu'Axolithe sait faire, avec le verbe qui la fait et l'entrée qu'il faut savoir prendre.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Usage {
    pub id: String,
    pub verb: String,
    /// L'usage qu'il précise.
    #[serde(default, rename = "in")]
    pub dans: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub from_text: bool,
    /// Ses entrées ne suffisent pas à le deviner : seule une fiche qui le dit le sert.
    #[serde(default)]
    pub told: bool,
    pub label: String,
    /// Après « ne » : ce qu'un modèle qui ne le sert pas ne fait pas.
    pub can: String,
    /// Avant le nom du modèle que l'utilisateur vient de prendre.
    pub next: String,
    /// Dit au modèle de chat.
    pub english: String,
    /// Dit au modèle de chat quand il doit choisir entre deux usages des mêmes entrées (l'argument `use`).
    #[serde(default)]
    pub when: Option<String>,
}

/// Tous, dans leur ordre.
pub fn usages() -> &'static [Usage] {
    crate::textes::usages()
}

pub fn usage_de(id: &str) -> Option<&'static Usage> {
    usages().iter().find(|usage| usage.id == id)
}

/// Celui d'un verbe sans rien de donné : le premier qui ne demande pas d'entrée.
pub fn usage_du_verbe(verbe: &str) -> Option<&'static Usage> {
    usages()
        .iter()
        .find(|usage| usage.verb == verbe && usage.role.is_none())
}

impl Usage {
    /// Les mêmes entrées suffisent aux deux : seule la fiche dit lequel elle sert.
    fn semblable(&self, autre: &Usage) -> bool {
        self.verb == autre.verb && self.role == autre.role && self.from_text == autre.from_text
    }

    fn dit_par(&self, dits: Option<&Value>) -> bool {
        possede(dits, &self.id) || !self.told && self.dans.as_deref().is_some_and(|large| possede(dits, large))
    }

    /// Un modèle le sert : ses entrées (`sien`, ce qu'il prend pour ce verbe) le permettent, et sa fiche (`dits`, ses
    /// `usages`) ne dit pas qu'elle est faite pour un autre du même genre.
    pub fn servi(&self, sien: &Value, dits: Option<&Value>) -> bool {
        let prend = self
            .role
            .as_deref()
            .is_none_or(|role| vrai(champ(champ(Some(sien), "roles"), role)));
        let seul = !self.from_text || liste(Some(sien), "needs").is_empty();
        let ailleurs = usages()
            .iter()
            .any(|autre| self.semblable(autre) && !autre.told && autre.dit_par(dits));
        prend && seul && (self.dit_par(dits) || !ailleurs && !self.told)
    }

    /// Le rang d'une fiche pour cet usage, puis pour celui qu'il précise ; le plus bas quand elle n'en dit rien.
    pub fn rang(&self, dits: Option<&Value>) -> [f64; 2] {
        let lu = |id: &str| {
            champ(champ(dits, id), "rang")
                .and_then(Value::as_f64)
                .unwrap_or(f64::NEG_INFINITY)
        };
        [lu(&self.id), self.dans.as_deref().map_or(f64::NEG_INFINITY, lu)]
    }
}

#[cfg(test)]
mod essais {
    use serde_json::json;

    use super::*;

    #[test]
    fn un_usage_en_precise_un_du_meme_verbe_et_chaque_nom_est_unique() {
        for (rang, usage) in usages().iter().enumerate() {
            assert!(crate::textes::taches().contains_key(&usage.verb), "{}", usage.id);
            assert!(
                !usages()[..rang].iter().any(|autre| autre.id == usage.id),
                "{}",
                usage.id
            );
            if let Some(large) = &usage.dans {
                let large = usage_de(large).unwrap();
                assert!(large.verb == usage.verb && large.dans.is_none(), "{}", usage.id);
            }
        }
    }

    #[test]
    fn la_fiche_dit_lequel_de_deux_usages_semblables_elle_sert() {
        let (musique, bruitages) = (usage_de("music").unwrap(), usage_de("sound").unwrap());
        let sien = json!({"roles": {}, "needs": []});
        let dits = json!({"music": {"rang": 10}});
        assert!(musique.servi(&sien, Some(&dits)) && !bruitages.servi(&sien, Some(&dits)));
        // Muette, elle reste choisissable pour les deux.
        assert!(musique.servi(&sien, None) && bruitages.servi(&sien, None));
        // Qui fait une image fait une affiche ; l'inverse n'est pas dit.
        let (image, affiche) = (usage_de("image").unwrap(), usage_de("with_text").unwrap());
        let une_image = json!({"image": {"rang": 20}});
        assert!(affiche.servi(&sien, Some(&une_image)));
        assert!(!image.servi(&sien, Some(&json!({"with_text": {"rang": 20}}))));
        assert_eq!(affiche.rang(Some(&une_image)), [f64::NEG_INFINITY, 20.0]);
        // Choisir la caméra ne se devine pas.
        let (camera, debut) = (usage_de("camera_move").unwrap(), json!({"roles": {"start_image": 1}}));
        assert!(!camera.servi(&debut, None) && !camera.servi(&debut, Some(&json!({"animate": {}}))));
        assert!(camera.servi(&debut, Some(&json!({"camera_move": {}}))));
    }
}
