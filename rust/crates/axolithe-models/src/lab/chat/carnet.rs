//! Ce qui se retient d'un original : ce que le moteur en a dit, pour ne le lui demander qu'une fois. Le fichier est reconnu à ce
//! qu'il contient, pas à son nom : renommé ou déplacé, il garde ses notes ; remplacé, il les perd.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use super::dossier::Seize;
use super::original::Original;
use super::prevision::Compte;
use crate::origine;

/// Un fichier tel qu'il est : son chemin, sa taille, sa date.
type Fichier = (PathBuf, u64, SystemTime);

/// Ce que le moteur dit d'un original.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Etude {
    /// Le moteur qui l'a dit : un autre ne compte peut-être pas pareil.
    pub moteur: String,
    pub original: Original,
    pub comptes: Vec<Compte>,
    /// Son plus long contexte.
    #[serde(default)]
    pub max: u32,
    /// D'un original livré en dossier : ce que son passage en GGUF écrira.
    #[serde(default)]
    pub seize: Option<Seize>,
}

/// Les notes de tous les originaux, un dossier chacun.
pub struct Carnet {
    dossier: PathBuf,
    empreintes: Mutex<HashMap<Vec<Fichier>, String>>,
}

fn etat(chemin: &Path) -> io::Result<Fichier> {
    let infos = fs::metadata(chemin)?;
    Ok((chemin.to_path_buf(), infos.len(), infos.modified()?))
}

impl Carnet {
    pub fn new(dossier: PathBuf) -> Self {
        Carnet {
            dossier,
            empreintes: Mutex::default(),
        }
    }

    /// L'empreinte d'un modèle, tous ses morceaux compris ; lue une fois par fichier (quelques Mo).
    pub fn empreinte(&self, chemin: &Path) -> io::Result<String> {
        let siens = super::fichiers(chemin);
        let cle = siens.iter().map(|un| etat(un)).collect::<io::Result<Vec<_>>>()?;
        let connues = || self.empreintes.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(connue) = connues().get(&cle) {
            return Ok(connue.clone());
        }
        let empreinte = origine::empreinte(&siens)?;
        connues().insert(cle, empreinte.clone());
        Ok(empreinte)
    }

    /// Le dossier des notes d'un modèle.
    pub fn dossier(&self, cle: &str) -> PathBuf {
        self.dossier.join(cle)
    }

    /// Au lancement : les en-têtes qu'une étude coupée avec Axolithe a laissés, effacés. Ils n'occupent presque rien, mais disent
    /// la taille du modèle entier, et la prennent sur un disque sans fichiers à trous.
    pub fn nettoyer(&self) {
        let dedans = |dossier: &Path| {
            fs::read_dir(dossier)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entree| entree.path())
        };
        for reste in dedans(&self.dossier).flat_map(|notes| dedans(&notes).collect::<Vec<_>>()) {
            let en_tete = reste.extension().is_some_and(|genre| genre == "gguf");
            if let Some(erreur) = en_tete.then(|| fs::remove_file(&reste).err()).flatten() {
                tracing::warn!("lab, {} : {erreur}", reste.display());
            }
        }
    }

    fn etude_dans(&self, cle: &str) -> PathBuf {
        self.dossier(cle).join("etude.json")
    }

    pub fn etude(&self, cle: &str, moteur: &str) -> Option<Etude> {
        let etude: Etude = serde_json::from_slice(&fs::read(self.etude_dans(cle)).ok()?).ok()?;
        // (Une note d'avant ne disait pas le contexte.)
        (etude.moteur == moteur && etude.max > 0).then_some(etude)
    }

    pub fn retenir(&self, cle: &str, etude: &Etude) -> io::Result<()> {
        fs::create_dir_all(self.dossier(cle))?;
        let texte = serde_json::to_vec(etude)?;
        axolithe_core::fichiers::ecrire_entier(&self.etude_dans(cle), &texte)
    }
}
