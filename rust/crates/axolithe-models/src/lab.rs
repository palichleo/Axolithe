//! Le Lab (Paramètres) : ce qu'un fichier de modèle est, ce que sa conversion écrirait, et ce qu'elle donnerait pour une
//! carte. La conversion elle-même reste celle de `conversion`.

use std::fs;
use std::path::Path;

use axolithe_core::{Code, Probleme};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::conversion::{cible, place_voulue};
use crate::fichiers::{composant_des_versions, decrire, familles_de, octets_convertis, original_convertible, prise};
use crate::gguf::nature::{Nature, fiche as fiche_gguf};
use crate::placement::marge_de_carte;

const GO: u64 = 1 << 30;

/// Comment convertir. Aujourd'hui l'INT8 ConvRot des modèles de création ; une autre méthode (des bits choisis par couche,
/// un modèle de chat) s'ajoute ici, et ce que les routes disent ne change pas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Methode {
    Int8,
}

/// Un fichier tel que le Lab le dit.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fiche {
    pub path: String,
    pub file: String,
    /// `image`, `video`, `audio`, `3d` (celui de sa famille) ou `llm` ; rien d'un fichier pas reconnu.
    pub kind: Option<String>,
    pub family: Option<String>,
    pub bits: Option<String>,
    /// Son poids sur le disque, avec son second fichier.
    pub bytes: u64,
    /// Rien : il ne se convertit pas, et `why` dit pourquoi.
    pub method: Option<Methode>,
    /// Ce que la conversion écrit, et le plus gros de ses fichiers convertis : ce qui doit tenir sur la carte.
    pub converted_bytes: Option<u64>,
    pub loaded_bytes: Option<u64>,
    /// Sa version convertie, déjà là à côté.
    pub converted: Option<String>,
    pub why: Option<String>,
}

fn nom_de(chemin: &Path) -> String {
    chemin.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn refus(code: Code, chemin: &Path) -> Option<String> {
    Some(Probleme::new(code).avec("fichier", nom_de(chemin)).texte())
}

/// Un modèle de chat en safetensors : ses couches portent l'attention d'un LLM.
fn poids_de_chat(decrit: &Value) -> bool {
    decrit.get("shapes").and_then(Value::as_object).is_some_and(|formes| {
        formes
            .keys()
            .any(|cle| cle.contains("layers.") && cle.contains(".self_attn."))
    })
}

/// La fiche du fichier à `chemin` (un chemin entier, `.safetensors` ou `.gguf`), pour les familles de `manifestes` ;
/// `famille` : celle dont il est déjà une version.
pub fn fiche(chemin: &Path, manifestes: &Map<String, Value>, famille: Option<&str>) -> Result<Fiche, Probleme> {
    let extension = chemin.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let infos = fs::metadata(chemin)
        .ok()
        .filter(|infos| {
            infos.is_file() && chemin.is_absolute() && ["safetensors", "gguf"].contains(&extension.as_str())
        })
        .ok_or_else(|| Probleme::new(Code::VersionAbsente))?;
    let convertie = cible(chemin);
    let mut fiche = Fiche {
        path: chemin.to_string_lossy().into_owned(),
        file: nom_de(chemin),
        bytes: infos.len(),
        converted: convertie.is_file().then(|| convertie.to_string_lossy().into_owned()),
        ..Fiche::default()
    };
    let decrit = decrire(chemin, true).ok();
    fiche.bits = decrit
        .as_ref()
        .and_then(|d| d.get("format"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let famille = famille.map(str::to_string).or_else(|| {
        decrit
            .as_ref()
            .and_then(|d| familles_de(d, manifestes).into_iter().next())
    });
    let manifeste = famille.as_ref().and_then(|nom| manifestes.get(nom));
    let spec = manifeste.and_then(composant_des_versions).map(|(_, spec)| spec);
    let (Some(decrit), Some(manifeste), Some(spec)) = (decrit.as_ref(), manifeste, spec) else {
        let chat = extension == "gguf" && fiche_gguf(chemin).nature == Nature::Discussion
            || decrit.as_ref().is_some_and(poids_de_chat);
        fiche.kind = chat.then(|| "llm".to_string());
        fiche.why = refus(if chat { Code::LabChat } else { Code::LabInconnu }, chemin);
        return Ok(fiche);
    };
    fiche.family = famille;
    fiche.kind = manifeste.get("mediaType").and_then(Value::as_str).map(str::to_string);
    let comment = prise(spec, decrit);
    let convertible = match comment.get("how").and_then(Value::as_str) {
        Some("convert") => true,
        Some("direct") => original_convertible(spec, decrit),
        _ => false,
    };
    if let Some(octets) = convertible.then(|| octets_convertis(chemin)).flatten() {
        fiche.method = Some(Methode::Int8);
        fiche.converted_bytes = Some(octets);
        fiche.loaded_bytes = Some(octets);
    } else if matches!(fiche.bits.as_deref(), Some("INT8" | "FP8")) {
        let bits = fiche.bits.clone().unwrap_or_default();
        let dit = Probleme::new(Code::LabDeja)
            .avec("fichier", &fiche.file)
            .avec("bits", bits);
        fiche.why = Some(dit.texte());
    } else {
        fiche.why = refus(Code::ConversionPasEncore, chemin);
    }
    Ok(fiche)
}

impl Fiche {
    /// Ajoute le second fichier de sa recette, converti avec lui.
    pub fn avec_second(&mut self, second: &Path) {
        let octets = fs::metadata(second).map_or(0, |infos| infos.len());
        self.bytes = self.bytes.saturating_add(octets);
        if let (Some(premier), Some(sien)) = (self.converted_bytes, octets_convertis(second)) {
            self.converted_bytes = Some(premier.saturating_add(sien));
            self.loaded_bytes = Some(self.loaded_bytes.unwrap_or(premier).max(sien));
        }
    }
}

/// La place du disque qu'une conversion demande, et celle qui reste.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Disque {
    pub needed: u64,
    pub free: u64,
    pub enough: bool,
}

/// Ce que donnerait la conversion pour une mémoire visée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Prevision {
    pub method: Option<Methode>,
    /// Le poids final, et le plus gros fichier à charger.
    pub bytes: Option<u64>,
    pub loaded: Option<u64>,
    /// La mémoire visée, et ce qui y est gardé libre.
    pub card: Option<u64>,
    pub keep: u64,
    pub fits: Option<bool>,
    /// Quand il ne tient pas : la taille de carte qu'il lui faut, en Go.
    pub advised: Option<u64>,
    /// D'après la dernière conversion réussie ici ; rien avant la première.
    pub seconds: Option<u64>,
    pub disk: Option<Disque>,
}

/// La prévision de `fiche` pour `carte` octets de mémoire, `garde` laissés libres (rien : la marge habituelle d'une carte),
/// à `vitesse` octets par seconde ; `disque` : la place libre, et ce qu'un téléchargement doit encore écrire.
pub fn prevoir(
    fiche: &Fiche,
    carte: Option<u64>,
    garde: Option<u64>,
    vitesse: Option<f64>,
    disque: Option<(u64, u64)>,
) -> Prevision {
    let marge = |carte: u64| garde.unwrap_or_else(|| marge_de_carte(carte as f64) as u64);
    let keep = carte.map_or(garde.unwrap_or_default(), marge);
    let fits = carte
        .zip(fiche.loaded_bytes)
        .map(|(carte, charge)| charge.saturating_add(keep) <= carte);
    // La plus petite carte, en Go entiers, où il tient avec sa place gardée.
    let advised = fiche.loaded_bytes.filter(|_| fits == Some(false)).map(|charge| {
        let mut taille = charge.saturating_add(garde.unwrap_or_default()).div_ceil(GO).max(1);
        while charge.saturating_add(marge(taille * GO)) > taille * GO {
            taille += 1;
        }
        taille
    });
    Prevision {
        method: fiche.method,
        bytes: fiche.converted_bytes,
        loaded: fiche.loaded_bytes,
        card: carte,
        keep,
        fits,
        advised,
        seconds: fiche
            .converted_bytes
            .zip(vitesse)
            .map(|(octets, vitesse)| (octets as f64 / vitesse).ceil() as u64),
        disk: fiche.converted_bytes.zip(disque).map(|(octets, (free, reserve))| {
            let needed = place_voulue(octets, reserve);
            Disque {
                needed,
                free,
                enough: free >= needed,
            }
        }),
    }
}

#[cfg(test)]
mod essais;
