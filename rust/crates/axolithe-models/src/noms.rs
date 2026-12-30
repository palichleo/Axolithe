//! Le nom de chaque réglage d'un workflow tel que Paramètres › Modèles le montre (public/setting-names.mjs, ce que le
//! serveur en lit) : une valeur refusée, ou attendue et pas donnée, est dite sous ce nom, jamais par sa clé
//! anglaise (« steps is required »). La page garde sa copie tant qu'elle n'est pas générée d'ici. Les réglages propres à
//! un modèle sont nommés par sa fiche (`label` d'un réglage).

use serde_json::{Map, Value};

/// `SETTING_NAMES`.
pub fn nom_du_reglage(cle: &str) -> Option<&'static str> {
    Some(match cle {
        "prompt" => "Prompt",
        "negative_prompt" => "Prompt négatif",
        "seed" => "Seed",
        "width" => "Largeur",
        "height" => "Hauteur",
        "steps" => "Étapes",
        "cfg" => "Guidage",
        "denoise" => "Débruitage",
        "expandPrompt" => "Prompt enrichi",
        "frames" => "Images vidéo",
        "fps" => "Images par seconde",
        "audio" => "Son",
        "stage" => "Brouillon / finale",
        "start_strength" => "Influence de l’image de début",
        "end_strength" => "Influence de l’image de fin",
        "image_compression" => "Compression des images (CRF)",
        "overlap_frames" => "Images de chevauchement",

        "tile" => "Taille des tuiles (px, 0 = entière)",
        "max_side" => "Plus grand côté de sortie (px, 0 = libre)",
        "multiplier" => "Multiplicateur d’images",
        "mode" => "Mode",
        "lyrics" => "Paroles",
        "seconds" => "Durée (secondes)",
        "language" => "Langue des paroles",
        "guidance_scale" => "Guidage",
        "shift" => "Décalage (shift)",
        "attention" => "Attention",

        "scale" => "Agrandissement par passe",
        "passes" => "Passes",
        "color_correction" => "Correction des couleurs",
        "subject" => "Qui remplacer (en anglais)",
        "reference_subject" => "Qui est le personnage (en anglais)",
        "step_lora_strength" => "Intensité du LoRA d’étapes",
        "identity_lora_strength" => "Intensité du LoRA d’identité",
        "hfov" => "Angle de champ supposé (degrés)",

        "detail" => "Finesse",
        "texture" => "Texture",
        "quality" => "Qualité",
        "edition" => "Version du modèle",
        _ => return None,
    })
}

/// Un réglage par son nom : celui que la fiche de son modèle lui donne (`label`), sinon le nom commun, sinon sa clé
/// (`nameOf`).
pub fn nom_dans<'a>(spec: Option<&'a Map<String, Value>>, cle: &'a str) -> &'a str {
    spec.and_then(|spec| spec.get("label")?.as_str())
        .or_else(|| nom_du_reglage(cle))
        .unwrap_or(cle)
}

/// `CHOICE_NAMES` : les valeurs dites par un mot.
pub fn nom_du_choix(valeur: &str) -> Option<&'static str> {
    Some(match valeur {
        "draft" => "Brouillon",
        "final" => "Vidéo finale",
        "smooth" => "Fluide",
        "slow_motion" => "Ralenti",
        "light" => "Légère",
        "normal" => "Normale",
        "fine" => "Fine",
        "max" => "Maximale",
        "file" => "Dite par le fichier",
        "2509" => "2509 ou avant",
        _ => return None,
    })
}

/// Ce qui fait partie d'une demande (`ASKED`) : écrit ou choisi à chaque création, par l'utilisateur dans le Studio
/// ou par Axolithe dans le chat. Tout autre réglage d'un modèle est à l'utilisateur seul (décisions du 19/11).
pub const DEMANDES: [&str; 17] = [
    "prompt",
    "lyrics",
    "language",
    "seconds",
    "seed",
    "width",
    "height",
    "frames",
    "denoise",
    "stage",
    "subject",
    "reference_subject",
    "scale",
    "passes",
    "max_side",
    "multiplier",
    "mode",
];

/// Un réglage du modèle, et non une part de la demande (`isSetting`).
pub fn est_reglage(cle: &str) -> bool {
    !DEMANDES.contains(&cle)
}

#[cfg(test)]
mod essais {
    use serde_json::json;

    /// Un réglage qu'un modèle nomme lui-même se dit sous ce nom, y compris dans un refus.
    #[test]
    fn la_fiche_nomme_le_reglage_propre_a_son_modele() {
        let spec = json!({ "type": "boolean", "label": "Lueur creuse" });
        let refus =
            crate::workflows::regles::convient(Some(&json!(3)), spec.as_object().unwrap(), "lueur").unwrap_err();
        assert!(refus.texte().contains("Lueur creuse"), "{}", refus.texte());
    }
}
