//! Un modèle de chat livré en dossier entier : le convertisseur de llama.cpp (`runner/to_gguf.py`) l'écrit d'abord en GGUF, dans les
//! 16 bits de l'original. Avant, il n'en écrit que l'en-tête, avec un trou à la place des poids : le moteur y lit tout ce qu'il
//! faut pour prévoir, et le disque n'en porte que quelques mégaoctets.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::tige;
use crate::{conversion, origine, reunis};

/// Ce que le convertisseur lit : le dossier, et ses morceaux par leur nom, le premier d'abord.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnDossier {
    pub dossier: PathBuf,
    pub morceaux: Vec<PathBuf>,
}

/// Les octets de ce qu'il écrira : le modèle en 16 bits, et ce qui lui fait voir les images (0 : rien).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seize {
    pub modele: u64,
    pub vision: u64,
}

/// Rien d'un GGUF, que le moteur lit tel quel.
pub fn en_dossier(chemin: &Path) -> Option<EnDossier> {
    let safetensors = chemin.extension()?.eq_ignore_ascii_case("safetensors");
    let dossier = chemin.parent()?.to_path_buf();
    safetensors.then(|| EnDossier {
        dossier,
        morceaux: reunis::de(chemin).fichiers,
    })
}

/// Ce que tout le monde appelle son vocabulaire : le début du nom de ses fichiers, puis la fin des autres.
const VOCABULAIRES: [&str; 5] = ["token", "vocab", "merges", "spiece", "tekken"];
const FINS: [&str; 2] = [".tiktoken", ".model"];

/// Ce dossier a-t-il ce qui décrit un modèle de chat, et son vocabulaire ? Des poids seuls ne disent pas comment s'en servir : ceux
/// d'un encodeur de texte ou d'une vision sont une partie d'un autre modèle.
pub fn decrit(dossier: &Path) -> bool {
    let noms = petits(dossier).map(|(nom, _)| nom);
    let vocabulaire = |nom: &String| {
        VOCABULAIRES.iter().any(|debut| nom.starts_with(debut)) || FINS.iter().any(|fin| nom.ends_with(fin))
    };
    dossier.join("config.json").is_file() && noms.into_iter().any(|nom| vocabulaire(&nom.to_lowercase()))
}

/// Les fichiers d'un dossier qui ne sont pas des poids, ni ce qu'une conversion y écrit : leur nom, leur taille et leur date.
fn petits(dossier: &Path) -> impl Iterator<Item = (String, String)> {
    let entrees = std::fs::read_dir(dossier).into_iter().flatten().flatten();
    entrees.filter_map(|entree| {
        let nom = entree.file_name().to_string_lossy().into_owned();
        let bas = nom.to_lowercase();
        let autre = [".safetensors", ".gguf", ".part"];
        let infos = std::fs::metadata(entree.path())
            .ok()
            .filter(std::fs::Metadata::is_file)?;
        let dit = format!("{} {:?}", infos.len(), infos.modified().ok());
        let autre = conversion::passager(&bas) || autre.iter().any(|fin| bas.ends_with(fin));
        (!autre).then_some((nom, dit))
    })
}

impl EnDossier {
    /// L'état de ses petits fichiers : un de plus, un de moins ou un corrigé, et ce que le convertisseur en disait ne vaut plus.
    pub fn etat(&self) -> String {
        let mut siens: Vec<(String, String)> = petits(&self.dossier).collect();
        siens.sort();
        let mut somme = Sha256::new();
        siens
            .iter()
            .for_each(|(nom, dit)| somme.update(format!("{nom}\0{dit}\0")));
        hex::encode(&somme.finalize()[..8])
    }
}

/// Celui d'un original qui n'est peut-être plus là : son nom ne se retrouve plus, sa marque si.
pub fn vision_faite(dossier: &Path, empreinte: &str) -> Option<PathBuf> {
    let entrees = std::fs::read_dir(dossier).into_iter().flatten().flatten();
    let mut visions = entrees.filter(|entree| {
        let nom = entree.file_name().to_string_lossy().to_lowercase();
        nom.starts_with("mmproj-") && nom.ends_with(".gguf")
    });
    let sienne = visions.find(|entree| origine::fait_de(&entree.path(), empreinte));
    sienne.map(|entree| entree.path())
}

/// Le fichier qui fait voir les images aux versions de cet original, à côté d'elles : son nom dit de quel modèle il est
/// (`bibliotheque::projecteurs`), et sa marque de quel original (`empreinte`).
pub fn vision(chemin: &Path, empreinte: &str) -> PathBuf {
    let voulue = chemin.with_file_name(format!("mmproj-{}-16bits.gguf", tige(chemin)));
    origine::place(voulue, |faite| origine::fait_de(faite, empreinte))
}
