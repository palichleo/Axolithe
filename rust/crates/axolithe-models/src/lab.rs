//! Le Lab (Paramètres) : ce qu'un fichier de modèle est, ce que sa conversion écrirait (ici), ses couches (`couches`), et ce
//! qu'elle donnerait pour une carte (`prevision`). La conversion elle-même reste celle de `conversion`.

use std::fs;
use std::path::Path;

use axolithe_core::{Code, Probleme};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::conversion::cible;
use crate::fichiers::{
    Converti, composant_des_versions, convertis, decrire, familles_de, octets_convertis, original_convertible, prise,
};
use crate::gguf::nature::{Nature, fiche as fiche_gguf};
use crate::placement::GIO;

mod couches;
mod prevision;

pub use couches::Couches;
pub use prevision::{Place, Prevision, Travail, prevoir};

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
    /// Les mêmes en mots : « 16 bits ».
    pub precision: Option<String>,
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
    /// Ce que l'original charge à la fois (son plus gros fichier), et s'il sert tel quel : un GGUF de création, jamais.
    #[serde(skip)]
    pub original: u64,
    #[serde(skip)]
    pub sert: bool,
    /// La mémoire que sa famille prend à côté de lui ; rien : elle ne le dit pas, il doit tenir en entier.
    #[serde(skip)]
    pub travail: Option<Travail>,
}

/// « 16 bits », d'après le format d'un fichier (« BF16 », « GGUF Q4 ») ; rien d'un format qui ne se dit pas ainsi.
pub fn en_mots(format: &str) -> Option<String> {
    let bits = match format.trim_start_matches("GGUF ") {
        "FP32" | "F32" => 32,
        "BF16" | "FP16" | "F16" => 16,
        "INT8" | "FP8" => 8,
        "W4A8" | "NVFP4" => 4,
        autre => {
            let chiffres = autre.trim_start_matches('I').strip_prefix('Q')?;
            chiffres.split('_').next()?.parse().ok()?
        }
    };
    Some(format!("{bits}\u{a0}bits"))
}

/// Le poids que chaque précision prendra une fois converti : « 0,9 Go en 16 bits, 19,1 en 8 ».
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Precision {
    pub bits: u32,
    pub bytes: u64,
}

/// Ce que ses fichiers disent de plus près : les couches du premier, et les précisions de tous.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Detail {
    pub layers: Option<Couches>,
    pub precisions: Vec<Precision>,
}

/// Le détail des fichiers à convertir, le premier d'abord.
pub fn detail(chemins: &[&Path]) -> Detail {
    let fichiers: Vec<Vec<Converti>> = chemins.iter().filter_map(|chemin| convertis(chemin)).collect();
    let mut par_bits = std::collections::BTreeMap::new();
    for un in fichiers.iter().flatten() {
        *par_bits.entry(couches::bits_de(un)).or_insert(0u64) += un.apres;
    }
    let precisions = par_bits.into_iter().rev();
    Detail {
        layers: fichiers.first().and_then(|tenseurs| Couches::trouver(tenseurs)),
        precisions: precisions.map(|(bits, bytes)| Precision { bits, bytes }).collect(),
    }
}

/// La mémoire qu'une famille prend à côté de son modèle (`memory`, en Gio).
fn travail_de(manifeste: &Value) -> Option<Travail> {
    let gio = |nom: &str| manifeste.pointer(&format!("/memory/{nom}")).and_then(Value::as_f64);
    let octets = |gio: f64| (gio * GIO) as u64;
    Some(Travail {
        grand: octets(gio("works")?),
        petit: octets(gio("least")?),
    })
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
        original: infos.len(),
        ..Fiche::default()
    };
    let decrit = decrire(chemin, true).ok();
    fiche.bits = decrit
        .as_ref()
        .and_then(|d| d.get("format"))
        .and_then(Value::as_str)
        .map(str::to_string);
    fiche.precision = fiche.bits.as_deref().and_then(en_mots);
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
    fiche.travail = travail_de(manifeste);
    fiche.kind = manifeste.get("mediaType").and_then(Value::as_str).map(str::to_string);
    let comment = prise(spec, decrit);
    let comment = comment.get("how").and_then(Value::as_str);
    fiche.sert = comment == Some("direct");
    let convertible = match comment {
        Some("convert") => true,
        Some("direct") => original_convertible(spec, decrit),
        _ => false,
    };
    if let Some(octets) = convertible.then(|| octets_convertis(chemin)).flatten() {
        fiche.method = Some(Methode::Int8);
        fiche.converted_bytes = Some(octets);
        fiche.loaded_bytes = Some(octets);
    } else if let Some(deja) = fiche.deja() {
        fiche.why = Some(deja.texte());
    } else {
        fiche.why = refus(Code::ConversionPasEncore, chemin);
    }
    Ok(fiche)
}

impl Fiche {
    /// Il est déjà en 8 bits : il n'y a rien à convertir.
    pub fn deja(&self) -> Option<Probleme> {
        let bits = self.precision.as_ref()?;
        matches!(self.bits.as_deref(), Some("INT8" | "FP8")).then(|| {
            Probleme::new(Code::LabDeja)
                .avec("fichier", &self.file)
                .avec("bits", bits)
        })
    }

    /// Ajoute le second fichier de sa recette, converti avec lui.
    pub fn avec_second(&mut self, second: &Path) {
        let octets = fs::metadata(second).map_or(0, |infos| infos.len());
        self.bytes = self.bytes.saturating_add(octets);
        self.original = self.original.max(octets);
        if let (Some(premier), Some(sien)) = (self.converted_bytes, octets_convertis(second)) {
            self.converted_bytes = Some(premier.saturating_add(sien));
            self.loaded_bytes = Some(self.loaded_bytes.unwrap_or(premier).max(sien));
        }
    }
}

#[cfg(test)]
mod essais;
