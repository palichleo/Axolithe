//! Un skill lu en entier : ce que le modèle suivra, les fichiers qui viennent avec, et l'empreinte du tout, qui est ce que
//! l'utilisateur accepte.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use axolithe_core::Annulation;
use axolithe_core::lisible::sans_invisible;
use sha2::{Digest, Sha256};

use super::{FICHIER, Illisible, entete};
use crate::octets;

/// Le texte d'un skill, au plus, en octets : la spécification en conseille vingt mille.
const FICHE_MAX: u64 = 64 * 1024;
/// Un dossier de skill, au plus : ses fichiers, leur poids.
const FICHIERS_MAX: usize = 2_000;
const POIDS_MAX: u64 = 64 * 1024 * 1024;
/// Des dossiers remplis par des outils : ni lus ni comptés. Ceux qui commencent par un point non plus.
const LAISSES: [&str; 4] = ["node_modules", "target", "vendor", "__pycache__"];

/// Ce dossier d'un skill n'est pas dans son empreinte : l'accepter ne l'accepte pas.
pub(crate) fn est_laisse(nom: &str) -> bool {
    nom.starts_with('.') || LAISSES.iter().any(|laisse| nom.eq_ignore_ascii_case(laisse))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contenu {
    /// Le texte de `SKILL.md`, sans son en-tête ni rien d'invisible.
    pub texte: String,
    /// Les autres fichiers, depuis le dossier du skill, avec des `/`, triés ; un dossier laissé de côté y est dit « vendor/… ».
    pub autres: Vec<String>,
    /// Celle de tout le dossier : noms et contenus.
    pub empreinte: [u8; 32],
}

/// Le texte d'un `SKILL.md`.
pub(super) fn lire_la_fiche(fichier: &Path) -> Result<String, Illisible> {
    let mut lus = Vec::new();
    File::open(fichier)
        .and_then(|fichier| fichier.take(FICHE_MAX + 1).read_to_end(&mut lus))
        .map_err(|_| Illisible::Disque)?;
    if lus.len() as u64 > FICHE_MAX {
        return Err(Illisible::TropGros);
    }
    if octets::est_binaire(&lus) {
        return Err(Illisible::PasDuTexte);
    }
    Ok(octets::texte(&lus).replace("\r\n", "\n"))
}

/// Un fichier : son nom depuis le dossier du skill, et son chemin.
type Nomme = (String, PathBuf);

/// Les fichiers de `dossier`, à toute profondeur, triés par leur nom, puis les dossiers laissés ; un lien vers un dossier n'est pas
/// suivi.
fn fichiers(dossier: &Path) -> Result<(Vec<Nomme>, Vec<String>), Illisible> {
    let (mut trouves, mut laisses) = (Vec::new(), Vec::new());
    let mut a_voir = vec![(String::new(), dossier.to_owned())];
    while let Some((prefixe, ici)) = a_voir.pop() {
        for entree in fs::read_dir(&ici).map_err(|_| Illisible::Disque)? {
            let entree = entree.map_err(|_| Illisible::Disque)?;
            let nom = entree.file_name().to_string_lossy().into_owned();
            let relatif = format!("{prefixe}{nom}");
            let genre = entree.file_type().map_err(|_| Illisible::Disque)?;
            if genre.is_dir() {
                if est_laisse(&nom) {
                    laisses.push(format!("{relatif}/…"));
                } else {
                    a_voir.push((format!("{relatif}/"), entree.path()));
                }
                continue;
            }
            trouves.push((relatif, entree.path()));
            if trouves.len() > FICHIERS_MAX {
                return Err(Illisible::TropGros);
            }
        }
    }
    trouves.sort();
    Ok((trouves, laisses))
}

impl Contenu {
    /// Appel bloquant : tout le dossier est lu.
    pub fn lire(dossier: &Path, annulation: &Annulation) -> Result<Contenu, Illisible> {
        let fiche = lire_la_fiche(&dossier.join(FICHIER))?;
        let (fichiers, laisses) = fichiers(dossier)?;
        let mut tout = Sha256::new();
        let mut poids = 0;
        for (nom, chemin) in &fichiers {
            if annulation.est_annulee() {
                return Err(Illisible::Disque);
            }
            let mut sien = Sha256::new();
            // Un lien qui ne mène à aucun fichier compte par son nom : il n'y a rien à y lire.
            if chemin.is_file() {
                let lu = File::open(chemin).and_then(|fichier| io::copy(&mut fichier.take(POIDS_MAX + 1), &mut sien));
                poids += lu.map_err(|_| Illisible::Disque)?;
            }
            if poids > POIDS_MAX {
                return Err(Illisible::TropGros);
            }
            // Chaque nom a sa longueur devant lui, chaque contenu sa taille fixe : deux dossiers différents ne se confondent pas.
            tout.update((nom.len() as u64).to_le_bytes());
            tout.update(nom.as_bytes());
            tout.update(sien.finalize());
        }
        let mut autres: Vec<String> = fichiers
            .into_iter()
            .map(|(nom, _)| nom)
            .chain(laisses)
            .map(|nom| sans_invisible(&nom))
            .filter(|nom| nom != FICHIER)
            .collect();
        autres.sort();
        Ok(Contenu {
            texte: sans_invisible(entete::partager(&fiche).1).trim().to_owned(),
            autres,
            empreinte: tout.finalize().into(),
        })
    }
}
