//! « Supprimer aussi ses fichiers » : ce que ce choix efface, montré d'abord, puis effacé pour de bon, sans corbeille. Ne
//! partent que les fichiers montrés, tels qu'ils ont été montrés ; jamais un dossier, ni un fichier qui sert à un autre LLM.
//!
//! Un lien reste (un cache de Hugging Face en est fait, vers `blobs/`) : l'effacer ne rendrait pas la place annoncée, et
//! effacer ce qu'il désigne toucherait un fichier que l'utilisateur ne voit pas.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use axolithe_core::{Code, Probleme, fichiers as disque};
use serde::Serialize;

use super::{Llm, meme_fichier, nom_seul};
use crate::gguf::{dflash, morceaux};
use crate::reglages::Dflash;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Model,
    Vision,
    Dflash,
}

/// Pourquoi il reste.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Garde {
    /// Rien ne le retient : il part.
    #[serde(rename = "")]
    Aucune,
    /// Il sert à un autre LLM de la liste.
    Shared,
    /// C'est un lien, ou ses octets ont un autre nom ailleurs.
    Link,
    /// Il n'est plus là.
    Missing,
}

/// Un fichier d'un LLM, pour la page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fichier {
    pub path: String,
    pub name: String,
    pub role: Role,
    pub bytes: u64,
    /// Sa taille et sa date : un fichier changé depuis n'est plus celui qui a été montré.
    pub stamp: String,
    /// Les autres LLM qui s'en servent.
    pub used_by: Vec<String>,
    pub keep: Garde,
}

/// Les fichiers de ce LLM : chaque morceau du modèle, sa vision, ce qui devine ses mots (DFLASH ou tête MTP à part).
fn siens(llm: &Llm, choisi: &Dflash, devineurs: &[PathBuf]) -> Vec<(Role, PathBuf)> {
    let modele = Path::new(&llm.model_path);
    let vision = (!llm.projector_path.is_empty()).then(|| PathBuf::from(&llm.projector_path));
    morceaux(modele)
        .into_iter()
        .map(|morceau| (Role::Model, morceau))
        .chain(vision.map(|vision| (Role::Vision, vision)))
        .chain(dflash::sien(modele, choisi, devineurs).map(|dflash| (Role::Dflash, dflash)))
        .collect()
}

fn marque(infos: &fs::Metadata) -> String {
    let date = infos
        .modified()
        .ok()
        .and_then(|date| date.duration_since(UNIX_EPOCH).ok());
    format!("{}-{}", infos.len(), date.map_or(0, |date| date.as_nanos()))
}

/// Un fichier et ce qu'il devient si on l'efface, `used_by` : ce qui s'en sert d'autre.
fn decrire(role: Role, chemin: PathBuf, used_by: Vec<String>) -> Fichier {
    let infos = fs::symlink_metadata(&chemin).ok();
    // (Tenu par un autre programme, il ne se laisse pas compter : l'effacer dira pourquoi il reste.)
    let ordinaire = infos.as_ref().is_some_and(fs::Metadata::is_file)
        && disque::nombre_de_noms(&chemin).map_or(true, |noms| noms == 1);
    let keep = if infos.is_none() {
        Garde::Missing
    } else if !used_by.is_empty() {
        Garde::Shared
    } else if ordinaire {
        Garde::Aucune
    } else {
        Garde::Link
    };
    Fichier {
        name: nom_seul(&chemin),
        role,
        bytes: fs::metadata(&chemin).map_or(0, |infos| infos.len()),
        stamp: infos.as_ref().map(marque).unwrap_or_default(),
        used_by,
        keep,
        path: chemin.to_string_lossy().into_owned(),
    }
}

/// Le fichier d'un modèle de création, seul (l'original d'une conversion).
pub fn seul(chemin: &Path) -> Fichier {
    decrire(Role::Model, chemin.to_path_buf(), Vec::new())
}

/// Les fichiers de `llm`, et ce que chacun devient si on les efface. `autres` : les autres LLM de la liste ; `devineurs` :
/// les dossiers des devineurs.
pub fn lister(llm: &Llm, choisi: &Dflash, autres: &[(Llm, Dflash)], devineurs: &[PathBuf]) -> Vec<Fichier> {
    let des_autres: Vec<(&str, Vec<(Role, PathBuf)>)> = autres
        .iter()
        .map(|(autre, choisi)| (autre.name.as_str(), siens(autre, choisi, devineurs)))
        .collect();
    let lu = |(role, chemin): (Role, PathBuf)| {
        let path = chemin.to_string_lossy().into_owned();
        let le_meme = |(_, autre): &(Role, PathBuf)| {
            meme_fichier(&autre.to_string_lossy(), &path) || disque::meme_fichier(autre, &chemin)
        };
        let used_by: Vec<String> = des_autres
            .iter()
            .filter(|(_, fichiers)| fichiers.iter().any(le_meme))
            .map(|(nom, _)| (*nom).to_string())
            .collect();
        decrire(role, chemin, used_by)
    };
    siens(llm, choisi, devineurs).into_iter().map(lu).collect()
}

/// Ceux qui partent.
fn partants(fichiers: &[Fichier]) -> impl Iterator<Item = &Fichier> {
    fichiers.iter().filter(|fichier| fichier.keep == Garde::Aucune)
}

/// La place que les effacer rend, en octets.
pub fn place(fichiers: &[Fichier]) -> u64 {
    partants(fichiers).map(|fichier| fichier.bytes).sum()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Parti {
    pub name: String,
    pub bytes: u64,
}

/// Un fichier qui a résisté, et pourquoi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Resiste {
    pub path: String,
    pub name: String,
    pub error: String,
}

/// Ce qui a été fait, et ce qui reste.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Bilan {
    pub removed: Vec<Parti>,
    pub freed: u64,
    pub left: Vec<Resiste>,
}

/// Efface ceux qui partent, le modèle d'abord. Le premier résiste : rien n'est effacé, et c'est dit.
pub fn effacer(fichiers: &[Fichier]) -> Result<Bilan, Probleme> {
    let mut bilan = Bilan::default();
    for fichier in partants(fichiers) {
        match effacer_un(fichier) {
            Ok(()) => {
                bilan.freed += fichier.bytes;
                bilan.removed.push(Parti {
                    name: fichier.name.clone(),
                    bytes: fichier.bytes,
                });
            }
            Err(refus) if bilan.removed.is_empty() => return Err(refus),
            Err(refus) => bilan.left.push(Resiste {
                path: fichier.path.clone(),
                name: fichier.name.clone(),
                error: refus.texte(),
            }),
        }
    }
    Ok(bilan)
}

/// Pourquoi celui-ci ne s'efface pas.
fn resiste(fichier: &Fichier, erreur: &std::io::Error) -> Probleme {
    let refus = |code| Probleme::new(code).avec("nom", &fichier.name);
    match erreur.raw_os_error() {
        // Un autre programme le tient ouvert, ou le lit sans l'avoir copié.
        Some(32 | 33 | 1224) if cfg!(windows) => refus(Code::ModeleFichierOuvert),
        _ if erreur.kind() == std::io::ErrorKind::PermissionDenied => refus(Code::ModeleFichierProtege),
        _ => refus(Code::ModeleFichierReste).avec("cause", erreur),
    }
}

/// Il est encore tel qu'il a été montré, et rien ne le protège.
fn tel_quel(fichier: &Fichier) -> Result<(), Probleme> {
    let infos = fs::symlink_metadata(&fichier.path).map_err(|erreur| resiste(fichier, &erreur))?;
    if !infos.is_file() || marque(&infos) != fichier.stamp {
        return Err(Probleme::new(Code::ModeleFichiersChanges));
    }
    // Sous Windows, « lecture seule » est une protection, que Rust passerait outre.
    if cfg!(windows) && infos.permissions().readonly() {
        return Err(Probleme::new(Code::ModeleFichierProtege).avec("nom", &fichier.name));
    }
    Ok(())
}

/// Celui-ci s'effacerait : personne ne le tient. (Ailleurs que sous Windows, un fichier ouvert s'efface.)
pub fn se_laisse_effacer(fichier: &Fichier) -> Result<(), Probleme> {
    tel_quel(fichier)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Le droit de l'effacer (`DELETE`), sans le partager : refusé dès qu'un autre l'a ouvert.
        let mut ouvrir = fs::File::options();
        ouvrir.access_mode(0x0001_0000).share_mode(0);
        ouvrir.open(&fichier.path).map_err(|erreur| resiste(fichier, &erreur))?;
    }
    Ok(())
}

fn effacer_un(fichier: &Fichier) -> Result<(), Probleme> {
    tel_quel(fichier)?;
    fs::remove_file(&fichier.path).map_err(|erreur| resiste(fichier, &erreur))
}

#[cfg(test)]
mod essais;
