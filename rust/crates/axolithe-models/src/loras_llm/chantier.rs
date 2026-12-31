//! L'écriture du GGUF qu'on prépare d'un LoRA (`livre`) : à un nom de passage, noté avant d'exister. Il ne prend le sien
//! qu'entier et vérifié contre le modèle choisi ; arrêté ou raté, il ne laisse rien, et le lancement suivant efface ce qu'une
//! coupure aurait laissé.

use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use axolithe_core::{Code, Probleme, fichiers};

use super::{Base, Livre};
use crate::conversion::{en_passage, place_voulue};
use crate::telechargements::{PlaceDe, octets_lisibles};

/// Où se rangent les LoRA préparés de dossiers qui ne s'écrivent pas, et ce qui est commencé.
#[derive(Debug, Clone)]
pub struct Atelier {
    pub secours: PathBuf,
}

/// Un GGUF qui s'écrit. Lâché avant sa fin, il est effacé.
#[derive(Debug)]
pub struct Chantier {
    livre: Livre,
    vers: PathBuf,
    /// Où l'écrire d'ici là.
    pub passage: PathBuf,
    note: PathBuf,
    /// Ce que porte son en-tête : l'empreinte de l'original, et où sont ses poids.
    pub preuve: String,
    pub source: String,
}

impl Atelier {
    pub fn new(donnees: &Path) -> Atelier {
        Atelier {
            secours: donnees.join("loras-llm"),
        }
    }

    fn note(&self) -> PathBuf {
        self.secours.join("en-cours.json")
    }

    /// Au lancement : ce qu'une coupure a laissé.
    pub fn nettoyer(&self) {
        en_passage::effacer_les_restes(&self.note());
    }

    /// Commence le GGUF de `livre`, de tant d'octets : à côté de lui si son dossier s'écrit, sinon chez Axolithe.
    pub fn commencer(&self, livre: &Livre, octets: u64, place: &PlaceDe) -> Result<Chantier, Probleme> {
        let preuve = livre.preuve().map_err(Probleme::interne)?;
        let mut refus = ErrorKind::PermissionDenied.into();
        for (rang, vers) in livre.places(&self.secours).into_iter().enumerate() {
            let dossier = vers.parent().unwrap_or(&vers).to_path_buf();
            if rang > 0 {
                fs::create_dir_all(&dossier).map_err(Probleme::interne)?;
            }
            let passage = en_passage::chemin(&vers);
            let source = if rang > 0 {
                Some(livre.poids.as_path())
            } else {
                livre.poids.file_name().map(Path::new)
            };
            let chantier = Chantier {
                livre: livre.clone(),
                vers,
                note: self.note(),
                preuve: preuve.clone(),
                source: source.unwrap_or(&livre.poids).to_string_lossy().into_owned(),
                passage,
            };
            en_passage::noter(&chantier.note, &chantier.vers).map_err(Probleme::interne)?;
            match OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(&chantier.passage)
            {
                Ok(_) => {}
                Err(erreur)
                    if matches!(
                        erreur.kind(),
                        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem
                    ) =>
                {
                    refus = erreur;
                    continue;
                }
                Err(erreur) => return Err(Probleme::interne(erreur)),
            }
            let libre = place(&dossier).map_err(Probleme::interne)?.libre;
            let voulu = place_voulue(octets, 0);
            if libre < voulu {
                return Err(Probleme::new(Code::ConversionPlace)
                    .avec("dossier", dossier.to_string_lossy())
                    .avec("voulu", octets_lisibles(voulu))
                    .avec("libre", octets_lisibles(libre)));
            }
            return Ok(chantier);
        }
        Err(Probleme::interne(refus))
    }
}

impl Chantier {
    /// Ce qui en est écrit.
    pub fn ecrit(&self) -> u64 {
        fs::metadata(&self.passage).map_or(0, |infos| infos.len())
    }

    /// Entier, et fait pour ce modèle : il est sur le disque et prend son nom, à la place de celui d'avant. Sinon, pourquoi.
    pub fn finir(self, base: &Base) -> Result<PathBuf, Probleme> {
        base.accepte_au_nom(&self.passage, &self.livre.nom)?;
        OpenOptions::new()
            .write(true)
            .open(&self.passage)
            .and_then(|fichier| fichier.sync_all())
            .and_then(|()| fichiers::renommer_avec_reessai(&self.passage, &self.vers, fichiers::ESSAIS_LONGS))
            .map_err(Probleme::interne)?;
        fichiers::nom_sur_le_disque(&self.vers);
        Ok(self.vers.clone())
    }
}

impl Drop for Chantier {
    fn drop(&mut self) {
        // (Encore tenu par un programme tout juste arrêté : sa note le garde pour le lancement suivant.)
        en_passage::effacer(&self.note, &self.vers);
    }
}
