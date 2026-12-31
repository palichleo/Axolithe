//! Les LoRA de l'utilisateur d'une création (lib/tool-runtime.mjs : `takesStyles`, `savedStylesNote`,
//! `missingStylesNote` ; lib/generation-service.mjs : `styles`, `heldStyles`, la part LoRA de `ownJob`) : ceux choisis
//! dans le Studio, ou gardés pour un modèle avec « Enregistrer », trouvés dans les dossiers des LoRA.

use std::path::{Path, PathBuf};

use axolithe_core::{Code, Probleme};
use axolithe_models::familles::Familles;
use serde_json::{Value, json};

/// Une famille qui prend les LoRA de l'utilisateur (`takesStyles`) : son manifeste le dit.
pub fn prend_les_styles(familles: &Familles, pipeline: &str) -> bool {
    axolithe_models::loras::pris(familles.manifestes.get(pipeline))
}

/// Un LoRA par son fichier seul, sans dossier ni « .safetensors ».
fn nom_seul(nom: &str) -> &str {
    let fichier = nom.rsplit(['\\', '/']).next().unwrap_or(nom);
    if fichier.to_lowercase().ends_with(".safetensors") {
        &fichier[..fichier.len() - ".safetensors".len()]
    } else {
        fichier
    }
}

/// « fichier · 0,8 » (`styleText`).
fn style_dit(style: &Value) -> String {
    let nom = axolithe_agent::valeur::dit(style.get("name"));
    let force = style
        .get("strength")
        .filter(|f| !f.is_null())
        .map_or_else(|| "1".to_string(), |f| axolithe_agent::valeur::dit(Some(f)));
    format!("{} · {}", nom_seul(&nom), force.replacen('.', ",", 1))
}

/// Ce qu'une proposition dit des LoRA pris des réglages gardés pour son modèle (`savedStylesNote`).
pub fn note_des_styles_gardes(workflow: &str, styles: &[Value]) -> String {
    let s = if styles.len() > 1 { "s" } else { "" };
    format!(
        "LoRA enregistré{s} pour {workflow} : {}.",
        styles.iter().map(style_dit).collect::<Vec<_>>().join(", ")
    )
}

/// Ce qu'une proposition dit des LoRA gardés dont le fichier n'est plus là (`missingStylesNote`).
pub fn note_des_styles_manquants(styles: &[Value]) -> String {
    let s = if styles.len() > 1 { "s" } else { "" };
    let noms: Vec<String> = styles
        .iter()
        .map(|style| {
            let nom = style.get("name").map_or_else(
                || axolithe_agent::valeur::dit(Some(style)),
                |n| axolithe_agent::valeur::dit(Some(n)),
            );
            nom_seul(&nom).to_string()
        })
        .collect();
    format!(
        "LoRA enregistré{s} introuvable{s} dans le dossier loras : {}.",
        noms.join(", ")
    )
}

/// Ce qu'une proposition dit des LoRA choisis pour un autre modèle que le sien.
pub fn note_des_styles_laisses(pour: &str, styles: &[Value]) -> String {
    let noms: Vec<String> = styles
        .iter()
        .map(|style| nom_seul(&axolithe_agent::valeur::dit(style.get("name"))).to_string())
        .collect();
    let (s, faits) = if noms.len() > 1 {
        ("s", "ils sont faits")
    } else {
        ("", "il est fait")
    };
    format!("LoRA laissé{s} de côté : {}, {faits} pour {pour}.", noms.join(", "))
}

/// Les LoRA des dossiers (`styles`) : chaque `.safetensors`, deux dossiers de profondeur au plus, triés comme les
/// noms le sont (chiffres par leur valeur).
pub fn lister(dossiers: &[PathBuf]) -> Vec<String> {
    fn lire(dossier: &Path, prefixe: &str, profondeur: usize, trouves: &mut Vec<String>) {
        let Ok(entrees) = std::fs::read_dir(dossier) else {
            return;
        };
        for entree in entrees.flatten() {
            let nom = entree.file_name().to_string_lossy().into_owned();
            let Ok(genre) = entree.file_type() else { continue };
            if genre.is_dir() && profondeur < 2 {
                lire(
                    &entree.path(),
                    &format!("{prefixe}{nom}{}", std::path::MAIN_SEPARATOR),
                    profondeur + 1,
                    trouves,
                );
            } else if genre.is_file() && nom.to_lowercase().ends_with(".safetensors") {
                let complet = format!("{prefixe}{nom}");
                if !trouves.contains(&complet) {
                    trouves.push(complet);
                }
            }
        }
    }
    let mut trouves = Vec::new();
    for dossier in dossiers {
        lire(dossier, "", 0, &mut trouves);
    }
    trouves.sort_by(|a, b| axolithe_models::registre::ordre_naturel(a, b));
    trouves
}

/// Le fichier d'un LoRA nommé relativement à un dossier des LoRA, sans jamais en sortir.
pub fn trouver(dossiers: &[PathBuf], nom: &str) -> Option<PathBuf> {
    for dossier in dossiers {
        let base = std::path::absolute(dossier).unwrap_or_else(|_| dossier.clone());
        let candidat = std::path::absolute(base.join(nom)).unwrap_or_else(|_| base.join(nom));
        let dedans = candidat.starts_with(&base)
            && candidat != base
            && !Path::new(nom)
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir));
        if dedans && candidat.is_file() {
            return Some(candidat);
        }
    }
    None
}

/// Le travail tel que le moteur le lit (`ownJob`) : les LoRA du Studio deviennent des LoRA du travail pour une
/// famille qui les prend (« loras » dans son manifeste), les moitiés d'un même LoRA avec la même force ; la maquette
/// ajoute « Layout to Render ».
pub fn travail_du_moteur(
    mut travail: serde_json::Map<String, Value>,
    familles: &Familles,
    dossiers: &[PathBuf],
    lora_maquette: Option<PathBuf>,
    est_ic_lora: &dyn Fn(u64) -> Option<String>,
) -> Result<serde_json::Map<String, Value>, Probleme> {
    let styles = travail.shift_remove("styles");
    let maquette = travail.shift_remove("maquette");
    let pipeline = travail
        .get("pipeline")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if axolithe_store::js::vrai(maquette.as_ref()) {
        let Some(chemin) = lora_maquette else {
            let fiche = familles.manifestes.get(&pipeline);
            let lora = fiche.and_then(axolithe_agent::passages::maquette::lora_de_maquette);
            return Err(Probleme::new(Code::LoraLayoutIntrouvable)
                .avec("lora", axolithe_agent::valeur::dit(lora.and_then(|l| l.get("name"))))
                .statut(409));
        };
        let mut loras = travail
            .get("loras")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        loras.push(json!({ "id": "layout", "path": chemin.to_string_lossy(), "strength": 1 }));
        travail.insert("loras".into(), Value::Array(loras));
    }
    let styles = styles.and_then(|s| s.as_array().cloned()).unwrap_or_default();
    let manifeste = familles.manifestes.get(&pipeline);
    if styles.is_empty() || !axolithe_models::loras::pris(manifeste) {
        return Ok(travail);
    }
    let moities = axolithe_models::loras::Moities::de(manifeste).map(|m| (m, lister(dossiers)));
    let mut loras = travail
        .get("loras")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for (rang, style) in styles.iter().enumerate() {
        let nom = axolithe_agent::valeur::dit(style.get("name"));
        let fichiers = moities
            .as_ref()
            .map_or_else(|| vec![nom.clone()], |(m, noms)| m.fichiers_de(&nom, noms));
        for (moitie, nom) in fichiers.into_iter().enumerate() {
            let Some(chemin) = trouver(dossiers, &nom) else {
                return Err(Probleme::new(Code::LoraIntrouvable).avec("nom", nom).statut(409));
            };
            let taille = std::fs::metadata(&chemin).map(|m| m.len()).unwrap_or(0);
            if let Some(fiche) = est_ic_lora(taille) {
                return Err(Probleme::new(Code::IcLoraPasUnStyle).avec("nom", fiche).statut(409));
            }
            let suite = if moitie == 0 {
                String::new()
            } else {
                format!("-{moitie}")
            };
            loras.push(json!({
                "id": format!("style-{rang}{suite}"),
                "path": chemin.to_string_lossy(),
                "strength": style.get("strength").cloned().unwrap_or(json!(1)),
            }));
        }
    }
    travail.insert("loras".into(), Value::Array(loras));
    Ok(travail)
}

impl crate::Createur {
    /// Les LoRA des dossiers (`generation.styles()`).
    pub async fn styles_des_dossiers(&self) -> Vec<String> {
        let dossiers = self.monde().dossiers_lora();
        tokio::task::spawn_blocking(move || lister(&dossiers))
            .await
            .unwrap_or_default()
    }

    /// Ceux qui ne sont pas des styles (`heldStyles`) : un IC-LoRA qu'une fiche connaît par sa taille (celui de la
    /// maquette, qu'elle prend seule), grisé dans la liste du Studio, pourquoi dans sa bulle.
    pub async fn styles_retenus(&self, noms: &[String]) -> serde_json::Map<String, Value> {
        let fiches = axolithe_agent::passages::maquette::ic_loras(&self.monde().familles().manifestes);
        let dossiers = self.monde().dossiers_lora();
        let noms = noms.to_vec();
        tokio::task::spawn_blocking(move || {
            let mut retenus = serde_json::Map::new();
            for nom in &noms {
                let Some(chemin) = trouver(&dossiers, nom) else {
                    continue;
                };
                let taille = std::fs::metadata(&chemin).map(|m| m.len()).unwrap_or(0);
                if let Some(fiche) = axolithe_agent::passages::maquette::fiche_ic_de_taille(taille, &fiches) {
                    let nom_fiche = fiche.get("name").and_then(Value::as_str).unwrap_or_default();
                    retenus.insert(
                        nom.clone(),
                        json!(Probleme::new(Code::IcloraRetenu).avec("nom", nom_fiche).texte()),
                    );
                }
            }
            retenus
        })
        .await
        .unwrap_or_default()
    }

    /// Le fichier de chaque LoRA des workflows, par son identifiant dans le registre.
    pub fn noms_des_loras(&self) -> std::collections::HashMap<String, String> {
        self.monde().noms_des_loras()
    }

    /// Le fichier d'une entrée (une pièce jointe, une prise, une référence), pour une création cloud.
    pub async fn fichier_de(
        &self,
        reference: &serde_json::Map<String, Value>,
        conversation: &str,
    ) -> Result<crate::entrees::Fichier, Probleme> {
        self.fichier(reference, conversation).await
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn les_notes_des_styles() {
        let styles = [
            json!({ "name": "styles\\aquarelle.safetensors", "strength": 0.8 }),
            json!({ "name": "nuit.SAFETENSORS" }),
        ];
        assert_eq!(
            note_des_styles_gardes("Krea 2", &styles),
            "LoRA enregistrés pour Krea 2 : aquarelle · 0,8, nuit · 1."
        );
        assert_eq!(
            note_des_styles_manquants(&styles[..1]),
            "LoRA enregistré introuvable dans le dossier loras : aquarelle."
        );
    }

    /// « Layout to Render » choisi comme un style (un réglage gardé d'avant) : refusé avant le moteur, avec la phrase de
    /// l'ancien serveur. Reconnu à sa taille, comme `execution.rs` le fait.
    #[test]
    fn un_ic_lora_choisi_comme_un_style_est_refuse() {
        let familles =
            axolithe_models::familles::lire(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../runner/families"))
                .unwrap();
        let dossier = tempfile::tempdir().unwrap();
        std::fs::write(dossier.path().join("relief.safetensors"), [0u8; 42]).unwrap();
        std::fs::write(dossier.path().join("aquarelle.safetensors"), [0u8; 7]).unwrap();
        let dossiers = [dossier.path().to_path_buf()];
        let est_ic_lora = |taille: u64| (taille == 42).then(|| "Layout to Render".to_string());
        let pour = |nom: &str| {
            let travail = json!({ "pipeline": "ltx25", "styles": [{ "name": nom, "strength": 1 }] });
            travail_du_moteur(
                travail.as_object().unwrap().clone(),
                &familles,
                &dossiers,
                None,
                &est_ic_lora,
            )
        };
        assert_eq!(pour("aquarelle.safetensors").unwrap()["loras"][0]["id"], "style-0");
        let refus = pour("relief.safetensors").unwrap_err();
        assert_eq!((refus.code, refus.statut), (Code::IcLoraPasUnStyle, 409));
        assert_eq!(
            refus.texte(),
            "« Layout to Render » guide une vidéo par le relief de son image : retirez-le de vos LoRA."
        );
    }

    /// Une famille à deux modèles : les deux moitiés d'un LoRA choisi en une ligne partent avec la même force, un fichier
    /// qui ne dit rien part seul (le moteur le donne aux deux).
    #[test]
    fn les_moities_d_un_lora_partent_ensemble() {
        let familles =
            axolithe_models::familles::lire(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../runner/families"))
                .unwrap();
        let pipeline = familles
            .manifestes
            .iter()
            .find(|(_, m)| m.pointer("/loras/parts").is_some())
            .map(|(nom, _)| nom.clone())
            .unwrap();
        let dossier = tempfile::tempdir().unwrap();
        for nom in ["encre_high_noise", "encre_low_noise", "grain"] {
            std::fs::write(dossier.path().join(format!("{nom}.safetensors")), [0u8; 7]).unwrap();
        }
        let travail = json!({ "pipeline": pipeline, "styles": [
            { "name": "encre_low_noise.safetensors", "strength": 0.6 }, { "name": "grain.safetensors", "strength": 1 },
        ] });
        let fait = travail_du_moteur(
            travail.as_object().unwrap().clone(),
            &familles,
            &[dossier.path().to_path_buf()],
            None,
            &|_| None,
        )
        .unwrap();
        let partis: Vec<(&str, &str, f64)> = fait["loras"]
            .as_array()
            .unwrap()
            .iter()
            .map(|lora| {
                let chemin = lora["path"].as_str().unwrap();
                let nom = chemin.rsplit(['/', '\\']).next().unwrap();
                (lora["id"].as_str().unwrap(), nom, lora["strength"].as_f64().unwrap())
            })
            .collect();
        assert_eq!(
            partis,
            [
                ("style-0", "encre_high_noise.safetensors", 0.6),
                ("style-0-1", "encre_low_noise.safetensors", 0.6),
                ("style-1", "grain.safetensors", 1.0),
            ]
        );
    }

    #[test]
    fn un_lora_reste_dans_son_dossier() {
        let dossier = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dossier.path().join("a")).unwrap();
        std::fs::write(dossier.path().join("a").join("b.safetensors"), b"x").unwrap();
        std::fs::write(dossier.path().join("c.safetensors"), b"x").unwrap();
        let dossiers = vec![dossier.path().to_path_buf()];
        assert_eq!(
            lister(&dossiers),
            vec![
                format!("a{}b.safetensors", std::path::MAIN_SEPARATOR),
                "c.safetensors".to_string()
            ]
        );
        assert!(trouver(&dossiers, "c.safetensors").is_some());
        assert!(trouver(&dossiers, "../c.safetensors").is_none());
        assert!(trouver(&dossiers, "absent.safetensors").is_none());
    }
}
