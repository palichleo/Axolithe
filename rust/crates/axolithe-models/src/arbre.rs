//! Les dossiers d'un dossier de modèles (lib/model-tree.mjs). Axolithe range ses fichiers de génération comme ComfyUI,
//! sous les mêmes noms : un seul dossier sert aux deux, et les réglages n'ont qu'un chemin à donner. Les modèles de
//! chat gardent leurs dossiers à eux à côté (`LLMs`, `vision`), que ComfyUI n'a pas.

use std::path::{Path, PathBuf};

/// Le dossier des petits modèles qui devinent les mots d'un autre (DFLASH, tête MTP livrée à part). Rien n'y est un LLM à
/// ouvrir ; `gguf::dflash` dit à qui chacun va.
pub const DEVINEURS: &str = "mtp_dflash";

/// Ce dossier-là dans chacun de ces dossiers de modèles, chacun une fois.
pub fn devineurs(modeles: &[&Path]) -> Vec<PathBuf> {
    let mut dossiers: Vec<PathBuf> = Vec::new();
    for dossier in modeles.iter().map(|modeles| modeles.join(DEVINEURS)) {
        if !dossiers.contains(&dossier) {
            dossiers.push(dossier);
        }
    }
    dossiers
}

/// Les dossiers `loras` de ces dossiers de modèles, sous chacun de leurs noms, chacun une fois.
pub fn loras(modeles: &[&Path]) -> Vec<PathBuf> {
    let mut dossiers: Vec<PathBuf> = Vec::new();
    for modeles in modeles {
        for dossier in noms_pour("loras").iter().map(|nom| modeles.join(nom)) {
            if !dossiers.contains(&dossier) {
                dossiers.push(dossier);
            }
        }
    }
    dossiers
}

/// Les dossiers qu'un dossier de modèles tient, un par sorte de fichier lue. Seul `DEVINEURS` est fait d'avance : pour les
/// autres, un téléchargement fait celui qu'il remplit.
pub const ARBRE: &[&str] = &[
    "diffusion_models",
    "text_encoders",
    "vae",
    "loras",
    "upscale_models",
    "latent_upscale_models",
    "frame_interpolation",
    // Le modèle de profondeur de « Changer la caméra » (MoGe-2).
    "geometry_estimation",
    "diffusers",
    "checkpoints",
    "clip_vision",
    DEVINEURS,
];

/// Les autres dossiers où ComfyUI lit la même sorte de fichier.
pub fn alias(nom: &str) -> &'static [&'static str] {
    match nom {
        "diffusion_models" => &["unet", "checkpoints"],
        "text_encoders" => &["clip"],
        _ => &[],
    }
}

/// Le nom qu'Axolithe donnait à ces dossiers avant de prendre ceux de ComfyUI : les fichiers laissés là sont trouvés.
pub fn ancien(nom: &str) -> Option<&'static str> {
    match nom {
        "diffusion_models" => Some("checkpoints"),
        "text_encoders" => Some("LLMs"),
        "vae" => Some("VAE"),
        "loras" => Some("LoRa"),
        "diffusers" => Some("audio"),
        "latent_upscale_models" => Some("upscale_models"),
        _ => None,
    }
}

/// Tous les noms qui ont un alias ou un ancien nom (`ALIASES`, `FORMER`).
const AVEC_AUTRES_NOMS: &[&str] = &[
    "diffusion_models",
    "text_encoders",
    "vae",
    "loras",
    "diffusers",
    "latent_upscale_models",
];

/// Chaque nom sous lequel une sorte de fichier peut être rangée, celui attendu d'abord (`namesFor`).
pub fn noms_pour(nom: &str) -> Vec<String> {
    let mut noms: Vec<String> = vec![nom.to_string()];
    for autre in alias(nom).iter().copied().chain(ancien(nom)) {
        if !noms.iter().any(|deja| deja == autre) {
            noms.push(autre.to_string());
        }
    }
    noms
}

/// Tous les noms de l'arbre, de ses alias et de ses anciens noms (ce que la recherche des LLM saute).
pub fn tous_les_noms() -> Vec<&'static str> {
    let mut noms: Vec<&'static str> = ARBRE.to_vec();
    for nom in AVEC_AUTRES_NOMS {
        noms.extend(alias(nom));
        noms.extend(ancien(nom));
    }
    noms
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn les_noms_d_une_sorte_viennent_dans_l_ordre_de_l_ancien_code() {
        assert_eq!(
            noms_pour("diffusion_models"),
            ["diffusion_models", "unet", "checkpoints"]
        );
        assert_eq!(noms_pour("text_encoders"), ["text_encoders", "clip", "LLMs"]);
        assert_eq!(
            noms_pour("latent_upscale_models"),
            ["latent_upscale_models", "upscale_models"]
        );
        assert_eq!(noms_pour("frame_interpolation"), ["frame_interpolation"]);
    }

    #[test]
    fn les_devineurs_ont_leur_dossier_dans_chaque_dossier_de_modeles() {
        assert!(tous_les_noms().contains(&"mtp_dflash"));
        let (choisi, propre) = (Path::new("comfy"), Path::new("axolithe"));
        assert_eq!(
            devineurs(&[choisi, propre, choisi]),
            [choisi.join("mtp_dflash"), propre.join("mtp_dflash")]
        );
    }

    #[test]
    fn tous_les_noms_comptent_les_alias_et_les_anciens() {
        let noms = tous_les_noms();
        for attendu in ["unet", "clip", "VAE", "LoRa", "audio", "LLMs", "clip_vision"] {
            assert!(noms.contains(&attendu), "{attendu}");
        }
    }
}
