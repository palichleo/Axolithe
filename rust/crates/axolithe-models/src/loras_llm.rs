//! Les LoRA ajoutés à un LLM : de petits GGUF (`general.type = adapter`, `adapter.type = lora`) qui corrigent des matrices
//! de son modèle sans le réécrire. L'en-tête et les tenseurs décident, jamais un nom ni une liste de modèles : les règles
//! sont celles de `llama-adapter.cpp` (llama.cpp b13712), dites avant d'ouvrir, la partie en cause nommée. Seule la force
//! de l'utilisateur est donnée à llama.cpp : il lit lui-même `adapter.lora.alpha` et le divise par le rang de chaque paire.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::SystemTime;

use axolithe_core::{Code, Probleme};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::bibliotheque::{absolu_partout, nettoye};
use crate::gguf::{self, Formes};
use crate::reglages::Nombre;

/// La force d'un LoRA, de 0 à 2, au centième.
pub type Force = Nombre<100, 200>;

/// Un LoRA des réglages d'un LLM : une ligne de sa page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lora {
    #[serde(deserialize_with = "chemin")]
    pub path: String,
    #[serde(default = "une_force")]
    pub strength: Force,
    #[serde(default = "en_marche")]
    pub on: bool,
}

impl Lora {
    /// La force à laquelle le modèle s'en sert ; 0 : coupé.
    pub fn force(&self) -> f64 {
        if self.on { self.strength.ou(1.0) } else { 0.0 }
    }
}

fn une_force() -> Force {
    Force::choisi(100)
}

fn en_marche() -> bool {
    true
}

fn chemin<'de, D: Deserializer<'de>>(depuis: D) -> Result<String, D::Error> {
    let chemin = nettoye(&String::deserialize(depuis)?);
    if !absolu_partout(&chemin) || chemin.len() > 4096 || chemin.contains(['\0', '\r', '\n']) {
        return Err(D::Error::custom("le chemin entier d'un fichier est attendu"));
    }
    Ok(chemin)
}

/// Les LoRA d'un LLM, dans l'ordre où l'utilisateur les a ajoutés ; un même fichier n'y est qu'une fois.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Loras(pub Vec<Lora>);

impl<'de> Deserialize<'de> for Loras {
    fn deserialize<D: Deserializer<'de>>(depuis: D) -> Result<Self, D::Error> {
        let mut vus = BTreeSet::new();
        let mut liste = Vec::<Lora>::deserialize(depuis)?;
        liste.retain(|lora| vus.insert(lora.path.clone()));
        Ok(Loras(liste))
    }
}

/// Ce qu'un modèle dit de ses tenseurs, lu une fois pour vérifier ses LoRA.
pub struct Base {
    architecture: String,
    tenseurs: BTreeMap<String, Vec<u64>>,
}

/// Ce qu'un LoRA ajoute à chaque tenseur qu'il corrige, en octets : sa place va avec celle de ce tenseur.
pub type Ajouts = BTreeMap<String, u64>;

impl Base {
    pub fn lire(modele: &Path) -> Result<Base, Probleme> {
        let formes =
            entete(modele).ok_or_else(|| Probleme::new(Code::GgufInvalide).avec("chemin", modele.to_string_lossy()))?;
        Ok(Base {
            architecture: mot(&formes.metadonnees, "general.architecture"),
            tenseurs: formes.tenseurs.clone(),
        })
    }

    /// Ce que `fichier` ajoute à ce modèle ; sinon, pourquoi il ne lui va pas.
    pub fn accepte(&self, fichier: &Path) -> Result<Ajouts, Probleme> {
        let nom = fichier.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let refus = |code| Probleme::new(code).avec("nom", &nom);
        let en_cause = |code, tenseur: &str| refus(code).avec("tenseur", tenseur);
        if !fichier.is_file() {
            return Err(refus(Code::LlmLoraAbsent));
        }
        let Some(lu) = entete(fichier) else {
            // Un début de GGUF qui ne se lit pas jusqu'au bout : abîmé ; autre chose : pas un LoRA.
            let debut = File::open(fichier).and_then(|mut ouvert| gguf::lire_debut(&mut ouvert, 4));
            let gguf = debut.is_ok_and(|debut| debut == b"GGUF");
            return Err(refus(if gguf { Code::LlmLoraAbime } else { Code::LlmLoraAttendu }));
        };
        if !est_un_lora(&lu) {
            return Err(refus(Code::LlmLoraAttendu));
        }
        // Un aLoRA ne s'applique qu'après ses mots d'appel, que nos demandes n'écrivent pas : seul, il ne ferait rien ; deux
        // feraient échouer chaque demande (`server-context.cpp`) ; avec un LoRA ordinaire, llama.cpp l'appliquerait partout.
        let appel = lu.metadonnees.get("adapter.alora.invocation_tokens");
        if appel.and_then(Value::as_array).is_some_and(|mots| !mots.is_empty()) {
            return Err(refus(Code::LlmLoraAlora));
        }
        if !lu.entier {
            return Err(refus(Code::LlmLoraAbime));
        }
        let architecture = mot(&lu.metadonnees, "general.architecture");
        if architecture != self.architecture {
            return Err(refus(Code::LlmLoraAutreModele).avec("architecture", architecture));
        }
        let mut paires: BTreeMap<&str, [Option<&[u64]>; 2]> = BTreeMap::new();
        for (tenseur, forme) in &lu.tenseurs {
            let (cible, rang) = match (tenseur.strip_suffix(".lora_a"), tenseur.strip_suffix(".lora_b")) {
                (Some(cible), _) => (cible, 0),
                (None, Some(cible)) => (cible, 1),
                // llama.cpp les passe sans les appliquer.
                (None, None) if tenseur.ends_with("_norm.weight") => continue,
                (None, None) => return Err(en_cause(Code::LlmLoraIncomplet, tenseur)),
            };
            paires.entry(cible).or_default()[rang] = Some(forme);
        }
        if paires.is_empty() {
            return Err(refus(Code::LlmLoraVide));
        }
        for (cible, paire) in &paires {
            let [Some(a), Some(b)] = paire else {
                return Err(en_cause(Code::LlmLoraIncomplet, cible));
            };
            let Some(base) = self.tenseurs.get(*cible) else {
                return Err(en_cause(Code::LlmLoraTenseurAbsent, cible));
            };
            if !aux_tailles(cible, base, a, b) {
                return Err(en_cause(Code::LlmLoraTaille, cible));
            }
        }
        let octets = |nom: String| lu.octets.get(&nom).copied().unwrap_or(0);
        Ok(paires
            .keys()
            .map(|cible| {
                let paire = octets(format!("{cible}.lora_a")) + octets(format!("{cible}.lora_b"));
                ((*cible).to_string(), paire)
            })
            .collect())
    }
}

/// La paire `a`, `b` corrige-t-elle un tenseur de ces dimensions ? `a` est [entrée, rang], `b` [rang, sortie] ; la table des
/// mots est lue par rangées, sa paire est croisée ([rang, mots] et [rang, largeur]). Un tenseur d'experts en a autant qu'eux.
fn aux_tailles(cible: &str, base: &[u64], a: &[u64], b: &[u64]) -> bool {
    let cote = |forme: &[u64], rang: usize| forme.get(rang).copied().unwrap_or(1);
    if cible.ends_with("token_embd.weight") {
        return cote(base, 0) == cote(b, 1) && cote(base, 1) == cote(a, 1) && cote(a, 0) == cote(b, 0);
    }
    cote(base, 0) == cote(a, 0)
        && cote(base, 1) == cote(b, 1)
        && cote(a, 1) == cote(b, 0)
        && cote(base, 2) == cote(a, 2)
        && cote(base, 2) == cote(b, 2)
}

fn mot(metadonnees: &serde_json::Map<String, Value>, cle: &str) -> String {
    metadonnees
        .get(cle)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// Les LoRA posés à côté de `modele` ou dans ces dossiers et leurs sous-dossiers (un lien n'est pas suivi), reconnus à leur
/// en-tête, par ordre de nom.
pub fn trouver(modele: &Path, dossiers: &[PathBuf]) -> Vec<PathBuf> {
    let mut trouves = Vec::new();
    if let Some(a_cote) = modele.parent() {
        chercher(a_cote, false, &mut trouves);
    }
    for dossier in dossiers {
        chercher(dossier, true, &mut trouves);
    }
    trouves.sort();
    trouves.dedup();
    trouves
}

fn chercher(dossier: &Path, dedans: bool, trouves: &mut Vec<PathBuf>) {
    for entree in std::fs::read_dir(dossier).into_iter().flatten().flatten() {
        let chemin = entree.path();
        let Ok(genre) = entree.file_type() else { continue };
        if genre.is_dir() {
            if dedans {
                chercher(&chemin, true, trouves);
            }
        } else if chemin.extension().is_some_and(|fin| fin.eq_ignore_ascii_case("gguf"))
            && entete(&chemin).is_some_and(|lu| est_un_lora(&lu))
        {
            trouves.push(chemin);
        }
    }
}

fn est_un_lora(lu: &Formes) -> bool {
    mot(&lu.metadonnees, "general.type") == "adapter" && mot(&lu.metadonnees, "adapter.type") == "lora"
}

/// L'en-tête d'un GGUF, relu seulement quand le fichier change : la page d'un LLM le redemande à chaque ouverture.
fn entete(chemin: &Path) -> Option<Arc<Formes>> {
    type Vu = (u64, Option<SystemTime>, Option<Arc<Formes>>);
    static LUS: LazyLock<Mutex<HashMap<PathBuf, Vu>>> = LazyLock::new(Mutex::default);
    let infos = std::fs::metadata(chemin).ok()?;
    let (taille, date) = (infos.len(), infos.modified().ok());
    let lus = || LUS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((sienne, sa_date, lu)) = lus().get(chemin)
        && (*sienne, *sa_date) == (taille, date)
    {
        return lu.clone();
    }
    let lu = gguf::formes(chemin).map(Arc::new);
    lus().insert(chemin.to_path_buf(), (taille, date, lu.clone()));
    lu
}

#[cfg(test)]
pub mod essais;
