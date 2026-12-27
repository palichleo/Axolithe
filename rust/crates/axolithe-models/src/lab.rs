//! Le Lab (Paramètres) : ce qu'un fichier de modèle est, ce que sa conversion écrirait (ici), ses couches (`couches`), et ce
//! qu'elle donnerait pour une carte (`prevision`). La conversion elle-même reste celle de `conversion`.

use std::fs;
use std::path::Path;

use axolithe_core::{Code, Probleme};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::conversion::cible;
use crate::fichiers::{
    composant_des_versions, convertis, decrire, familles_de, lit_l_int8, octets_convertis, original, prise,
};
use crate::gguf::nature::{Nature, fiche as fiche_gguf};
use crate::placement::GIO;
use crate::versions::nom_de_version;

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
    /// Son nom à l'écran : celui du modèle et de sa version, ou celui du fichier quand Axolithe ne le connaît pas.
    pub name: String,
    pub version: Option<String>,
    /// `image`, `video`, `audio`, `3d` (celui de sa famille) ou `llm` ; rien d'un fichier pas reconnu.
    pub kind: Option<String>,
    pub family: Option<String>,
    pub bits: Option<String>,
    /// Les mêmes en mots : « 16 bits ».
    pub precision: Option<String>,
    /// Son poids sur le disque, avec son second fichier.
    pub bytes: u64,
    /// Celui du fichier seul : un fichier déposé dans la page se reconnaît à son nom et à lui.
    pub size: u64,
    /// Axolithe sait faire tourner sa version convertie. Sinon elle s'écrit pareil (ComfyUI l'ouvre), et la page n'en dit que
    /// le poids et les couches.
    pub runs: bool,
    /// Rien : il ne se convertit pas, et `why` dit pourquoi.
    pub method: Option<Methode>,
    /// Ce que la conversion écrit, et le plus gros de ses fichiers convertis : ce qui doit tenir sur la carte.
    pub converted_bytes: Option<u64>,
    pub loaded_bytes: Option<u64>,
    /// Sa version convertie, déjà là à côté.
    pub converted: Option<String>,
    pub why: Option<Pourquoi>,
    /// Ce que l'original charge à la fois (son plus gros fichier), et s'il sert tel quel : un GGUF de création, jamais.
    #[serde(skip)]
    pub original: u64,
    #[serde(skip)]
    pub sert: bool,
    /// La mémoire que sa famille prend à côté de lui ; rien : elle ne le dit pas, et seul « il tient en entier » se sait.
    #[serde(skip)]
    pub travail: Option<Travail>,
}

/// Pourquoi un fichier ne se convertit pas, et quoi faire : un titre et sa suite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pourquoi {
    pub title: String,
    pub said: String,
}

/// Les bits d'un poids, d'après le format d'un fichier (« BF16 », « GGUF Q4 ») ; rien d'un format qui ne se dit pas ainsi.
fn bits_du_format(format: &str) -> Option<u32> {
    Some(match format.trim_start_matches("GGUF ") {
        "FP32" | "F32" => 32,
        "BF16" | "FP16" | "F16" => 16,
        "INT8" | "FP8" | "MXFP8" => 8,
        "W4A8" | "NVFP4" => 4,
        autre => {
            let chiffres = autre.trim_start_matches('I').strip_prefix('Q')?;
            chiffres.split('_').next()?.parse().ok()?
        }
    })
}

/// « 16 bits ».
fn en_mots(bits: u32) -> String {
    format!("{bits}\u{a0}bits")
}

/// Les couches de ce fichier et ce que la conversion en fait ; rien d'un fichier sans couches.
pub fn couches(chemin: &Path) -> Option<Couches> {
    Couches::trouver(&convertis(chemin)?)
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
        name: chemin.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
        bytes: infos.len(),
        size: infos.len(),
        converted: convertie.is_file().then(|| convertie.to_string_lossy().into_owned()),
        original: infos.len(),
        ..Fiche::default()
    };
    let Ok(decrit) = decrire(chemin, true) else {
        fiche.why = Some(fiche.pourquoi());
        return Ok(fiche);
    };
    fiche.bits = decrit.get("format").and_then(Value::as_str).map(str::to_string);
    fiche.precision = fiche.bits.as_deref().and_then(bits_du_format).map(en_mots);
    let famille = famille
        .map(str::to_string)
        .or_else(|| familles_de(&decrit, manifestes).into_iter().next());
    let manifeste = famille.as_ref().and_then(|nom| manifestes.get(nom));
    let spec = manifeste.and_then(composant_des_versions).map(|(_, spec)| spec);
    // Un GGUF ne se réécrit que pour une famille qui le demande ; un original en 16 ou 32 bits, toujours.
    let mut convertible = original(&decrit);
    if let (Some(manifeste), Some(spec)) = (manifeste, spec) {
        let comment = prise(spec, &decrit);
        let comment = comment.get("how").and_then(Value::as_str);
        convertible |= comment == Some("convert");
        fiche.sert = comment == Some("direct");
        fiche.runs = lit_l_int8(spec);
        fiche.travail = travail_de(manifeste);
        fiche.kind = manifeste.get("mediaType").and_then(Value::as_str).map(str::to_string);
        if let Some(nom) = manifeste.pointer("/model/name").and_then(Value::as_str) {
            fiche.name = nom.to_string();
            fiche.version = Some(nom_de_version(&fiche.path, Some(manifeste)));
        }
        fiche.family = famille;
    } else if extension == "gguf" && fiche_gguf(chemin).nature == Nature::Discussion || poids_de_chat(&decrit) {
        fiche.kind = Some("llm".to_string());
        convertible = false;
    }
    if let Some(octets) = convertible.then(|| octets_convertis(chemin)).flatten() {
        fiche.method = Some(Methode::Int8);
        fiche.converted_bytes = Some(octets);
        fiche.loaded_bytes = Some(octets);
    } else {
        fiche.why = Some(fiche.pourquoi());
    }
    Ok(fiche)
}

impl Fiche {
    /// Il est déjà en 8 bits ou moins : une version convertie, ou un modèle publié ainsi. Un format qui ne se dit pas en bits
    /// l'est aussi : ce qui n'est ni en 16 ni en 32 est déjà réduit.
    pub fn deja(&self) -> bool {
        self.bits
            .as_deref()
            .is_some_and(|format| bits_du_format(format).is_none_or(|bits| bits <= 8))
    }

    /// Pourquoi il ne se convertit pas.
    pub fn refus(&self) -> Probleme {
        self.phrases().0
    }

    fn pourquoi(&self) -> Pourquoi {
        let (refus, suite) = self.phrases();
        Pourquoi {
            title: refus.texte().trim_end_matches('.').to_string(),
            said: Probleme::new(suite).texte(),
        }
    }

    fn phrases(&self) -> (Probleme, Code) {
        let (code, suite) = if self.bits.is_none() {
            (Code::LabIllisible, Code::LabIllisibleSuite)
        } else if self.kind.as_deref() == Some("llm") {
            (Code::LabChat, Code::LabChatSuite)
        } else if self.deja() {
            (Code::LabDeja, Code::LabDejaSuite)
        } else {
            (Code::LabRien, Code::LabRienSuite)
        };
        let refus = Probleme::new(code).avec("fichier", &self.name).avec(
            "bits",
            self.precision.as_deref().or(self.bits.as_deref()).unwrap_or_default(),
        );
        (refus, suite)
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
