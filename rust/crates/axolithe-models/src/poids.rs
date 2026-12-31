//! Ce que pèse chaque version d'un modèle de création, et ce que l'effacer rend.
//!
//! Ne partent que des fichiers qu'Axolithe sait retélécharger, rangés dans son dossier des modèles, et dont aucune autre version
//! présente ne se sert. Le reste n'est jamais touché : un fichier d'un autre dossier (ComfyUI…), un lien, un fichier que
//! l'utilisateur a mis lui-même. Une version à qui un de ces fichiers-là appartient ne s'efface pas du tout : à moitié
//! effacée, elle ne marcherait plus sans rendre sa place.

use std::fs;
use std::path::{Path, PathBuf};

use axolithe_core::{Code, Probleme, fichiers as disque};
use indexmap::IndexMap;
use serde::Serialize;

use crate::bibliotheque::fichiers::{self, Bilan, Fichier};
use crate::dossiers::meme_chemin;

/// Un fichier d'une version, ou un dossier entier (un tokenizer, un modèle diffusers).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// Où il est (rien : il manque), écrit sans aucun lien.
    pub chemin: Option<PathBuf>,
    /// Ce qu'il pèse quand il manque : la taille de sa source.
    pub attendu: u64,
    /// Sans elle, la version ne crée pas.
    pub requise: bool,
    /// Axolithe sait d'où le reprendre.
    pub reprenable: bool,
}

/// Une version d'un modèle : ce qui la désigne pour la page, son nom, ses fichiers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub cle: String,
    pub nom: String,
    pub pieces: Vec<Piece>,
}

/// Ce que la page montre d'une version.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Poids {
    /// Tous ses fichiers, là ou non.
    pub bytes: u64,
    /// Ceux qui sont là.
    pub here: u64,
    /// Ce que l'effacer rend.
    pub free: u64,
    /// Pourquoi elle ne s'efface pas ; vide, elle s'efface.
    pub keep: String,
}

/// Ce que chaque version pèse, et ce que toutes prennent sur cet ordinateur, un fichier partagé compté une fois.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Pesee {
    pub versions: IndexMap<String, Poids>,
    pub total: u64,
}

/// Les fichiers d'une pièce : elle-même, ou ce que tient son dossier. Rien quand un lien s'y trouve.
fn fichiers_de(chemin: &Path) -> Option<Vec<PathBuf>> {
    let infos = fs::symlink_metadata(chemin).ok()?;
    if infos.file_type().is_symlink() {
        return None;
    }
    if !infos.is_dir() {
        return Some(vec![chemin.to_path_buf()]);
    }
    let mut tous = Vec::new();
    for entree in fs::read_dir(chemin).ok()? {
        tous.extend(fichiers_de(&entree.ok()?.path())?);
    }
    Some(tous)
}

/// Ce que pèse un fichier, ou un dossier entier, là où il est.
fn pese(chemin: &Path) -> u64 {
    let infos = fs::metadata(chemin);
    if infos.as_ref().is_ok_and(fs::Metadata::is_dir) {
        let dedans = fs::read_dir(chemin).into_iter().flatten().filter_map(Result::ok);
        return dedans
            .filter(|entree| entree.file_type().is_ok_and(|genre| !genre.is_symlink()))
            .map(|entree| pese(&entree.path()))
            .sum();
    }
    infos.map_or(0, |infos| infos.len())
}

impl Version {
    /// Tout ce qu'il lui faut est là.
    fn presente(&self) -> bool {
        self.pieces.iter().all(|piece| piece.chemin.is_some() || !piece.requise)
    }

    /// Ses fichiers qui sont là, chacun une fois.
    fn la(&self) -> Vec<(&Path, &Piece)> {
        let mut vus: Vec<(&Path, &Piece)> = Vec::new();
        for piece in &self.pieces {
            if let Some(chemin) = piece.chemin.as_deref()
                && !vus.iter().any(|(autre, _)| meme_chemin(autre, chemin))
            {
                vus.push((chemin, piece));
            }
        }
        vus
    }

    /// Les fichiers à elle seule, à effacer ; ou pourquoi elle ne s'efface pas. `racine` : le dossier des modèles, sans aucun lien.
    fn partants(&self, toutes: &[Version], racine: &Path) -> Result<Vec<PathBuf>, Probleme> {
        let mut partants = Vec::new();
        let mut partagent: Vec<&str> = Vec::new();
        for (chemin, piece) in self.la() {
            let autres = toutes.iter().filter(|autre| {
                autre.cle != self.cle
                    && autre.presente()
                    && autre.la().iter().any(|(sien, _)| meme_chemin(sien, chemin))
            });
            let noms: Vec<&str> = autres.map(|autre| autre.nom.as_str()).collect();
            if !noms.is_empty() {
                partagent.extend(
                    noms.into_iter()
                        .filter(|nom| !partagent.contains(nom))
                        .collect::<Vec<_>>(),
                );
                continue;
            }
            let nom = chemin.file_name().unwrap_or_default().to_string_lossy();
            let refus = |code| Err(Probleme::new(code).avec("nom", &nom));
            if !chemin.starts_with(racine) {
                return refus(Code::ModeleRangeAilleurs);
            }
            let Some(fichiers) = fichiers_de(chemin) else {
                return refus(Code::ModeleParUnLien);
            };
            if fichiers
                .iter()
                .any(|un| disque::nombre_de_noms(un).is_ok_and(|noms| noms > 1))
            {
                return refus(Code::ModeleParUnLien);
            }
            if !piece.reprenable {
                return refus(Code::ModeleAVous);
            }
            partants.push(chemin.to_path_buf());
        }
        if partants.is_empty() {
            return Err(match partagent.is_empty() {
                true => Probleme::new(Code::ModeleRienAEffacer),
                false => Probleme::new(Code::ModeleToutPartage).avec("noms", partagent.join(", ")),
            });
        }
        Ok(partants)
    }
}

/// `dossier` : celui des modèles, tel qu'il est réglé.
fn racine_de(dossier: &Path) -> PathBuf {
    crate::workflows::travail::chemin_reel(dossier).unwrap_or_else(|_| dossier.to_path_buf())
}

pub fn peser(versions: &[Version], dossier: &Path) -> Pesee {
    let racine = racine_de(dossier);
    let mut pesee = Pesee::default();
    let mut comptes: Vec<&Path> = Vec::new();
    for version in versions {
        let la = version.la();
        let here: u64 = la.iter().map(|(chemin, _)| pese(chemin)).sum();
        let manque: u64 = version
            .pieces
            .iter()
            .filter(|piece| piece.chemin.is_none())
            .map(|piece| piece.attendu)
            .sum();
        let (free, keep) = match version.partants(versions, &racine) {
            Ok(partants) => (partants.iter().map(|chemin| pese(chemin)).sum(), String::new()),
            Err(raison) => (0, raison.texte()),
        };
        for (chemin, _) in la {
            if !comptes.iter().any(|autre| meme_chemin(autre, chemin)) {
                pesee.total += pese(chemin);
                comptes.push(chemin);
            }
        }
        pesee.versions.insert(
            version.cle.clone(),
            Poids {
                bytes: here + manque,
                here,
                free,
                keep,
            },
        );
    }
    pesee
}

/// Efface la version `cle`. Un de ses fichiers tenu par un autre programme : rien n'est effacé, et c'est dit.
pub fn effacer(versions: &[Version], cle: &str, dossier: &Path) -> Result<Bilan, Probleme> {
    let version = versions
        .iter()
        .find(|version| version.cle == cle)
        .ok_or_else(|| Probleme::new(Code::ModeleRienAEffacer))?;
    let partants = version.partants(versions, &racine_de(dossier))?;
    let fichiers: Vec<Fichier> = partants
        .iter()
        .flat_map(|chemin| fichiers_de(chemin).unwrap_or_default())
        .map(|chemin| fichiers::seul(&chemin))
        .collect();
    for fichier in &fichiers {
        fichiers::se_laisse_effacer(fichier)?;
    }
    let bilan = fichiers::effacer(&fichiers)?;
    for dossier in partants.iter().filter(|chemin| chemin.is_dir()) {
        enlever_vides(dossier);
    }
    Ok(bilan)
}

/// Les dossiers vidés de leurs fichiers, du plus profond au plus haut ; un dossier où il reste quelque chose reste.
fn enlever_vides(dossier: &Path) {
    for entree in fs::read_dir(dossier).into_iter().flatten().filter_map(Result::ok) {
        if entree.file_type().is_ok_and(|genre| genre.is_dir()) {
            enlever_vides(&entree.path());
        }
    }
    let _ = fs::remove_dir(dossier);
}

#[cfg(test)]
mod essais;
