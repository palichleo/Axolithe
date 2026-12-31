//! Les fichiers de ce qui est retrouvé : lesquels viennent, sous quel nom, et comment ils se posent (règle 5 de `retrouver`).

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use axolithe_core::Probleme;
use axolithe_core::chemins::Dossiers;
use axolithe_core::fichiers::renommer_avec_reessai;
use rusqlite::{Transaction, params};

use super::super::{
    Copie, Rapport, bobines, conversations, copier, deja_la, dossier_data, prises, references, vignettes,
};
use super::{Retrouve, lignes};
use crate::Sql;
use crate::medias::Source;

/// Ce que la base reprise garde, pour ne copier que ses fichiers.
pub(super) struct Garde {
    conversations: HashSet<String>,
    creations: HashSet<String>,
    references: HashSet<String>,
    /// Les fichiers des créations, sous `output/`.
    sorties: HashSet<PathBuf>,
    /// L'image à côté d'un objet 3D, que nulle fiche ne nomme. Rien d'autre ne vient : l'effacement ne le trouverait pas.
    images: HashSet<PathBuf>,
    /// Le nom seul, que porte la fiche du moteur (`output-manifests/`).
    noms: HashSet<OsString>,
    /// Les projets d'où viennent les bobines : leurs sons y sont rangés.
    sons: HashSet<String>,
}

impl Garde {
    pub(super) fn lire(transaction: &Transaction<'_>) -> Result<Garde, Probleme> {
        let ids = |sql: &str| lignes(transaction, sql, |ligne| ligne.get(0));
        let sources: Vec<Source> = lignes(
            transaction,
            "SELECT source_dossier, source_nom FROM r.sorties WHERE retiree = 0 AND source_nom IS NOT NULL",
            |ligne| {
                Ok(Source {
                    dossier: ligne.get::<_, Option<String>>(0)?.unwrap_or_default(),
                    nom: ligne.get(1)?,
                })
            },
        )?;
        let chemin = |source: &Source| Path::new(&source.dossier).join(&source.nom);
        let sorties: HashSet<PathBuf> = sources.iter().map(chemin).collect();
        Ok(Garde {
            conversations: ids("SELECT id FROM r.conversations")?,
            creations: ids("SELECT id FROM r.creations")?,
            references: ids("SELECT id FROM r.references_projet")?,
            images: sources
                .iter()
                .filter_map(Source::image_d_objet)
                .map(|image| chemin(&image))
                .collect(),
            noms: sorties
                .iter()
                .filter_map(|nom| nom.file_stem())
                .map(OsString::from)
                .collect(),
            sorties,
            sons: ids("SELECT projet FROM r.bobines_d_avant")?,
        })
    }

    pub(super) fn compter(
        &self,
        transaction: &Transaction<'_>,
        ancien: &Path,
        illisibles: u64,
    ) -> Result<Retrouve, Probleme> {
        let sorties = ancien.join("output");
        Ok(Retrouve {
            conversations: self.conversations.len() as u64,
            creations: self.sorties.iter().filter(|nom| sorties.join(nom).is_file()).count() as u64,
            references: self.references.len() as u64,
            bobines: transaction
                .query_row("SELECT count(*) FROM r.bobines", [], |ligne| ligne.get::<_, i64>(0))
                .sql()? as u64,
            illisibles,
        })
    }

    /// Si ce fichier va avec ce qui est gardé, à sa place `ici` sous les données.
    fn tient(&self, ici: &Path) -> bool {
        let mut parties = ici.iter().filter_map(|partie| partie.to_str());
        let (racine, premier) = (parties.next().unwrap_or_default(), parties.next().unwrap_or_default());
        match racine {
            "history" => self.conversations.contains(premier),
            "resources" => self.references.contains(premier),
            "montages" => self.sons.contains(premier),
            "output" => ici
                .strip_prefix(racine)
                .is_ok_and(|nom| self.sorties.contains(nom) || self.images.contains(nom)),
            "output-manifests" => ici.file_stem().is_some_and(|nom| self.noms.contains(nom)),
            "thumbnails" => premier
                .get(37..73)
                .is_some_and(|creation| self.creations.contains(creation)),
            _ => false,
        }
    }
}

/// Les fichiers à copier. Un fichier d'ici n'est jamais remplacé : une création d'avant qui porte son nom en prend un autre, avec
/// ce qui l'accompagne, la fiche du moteur comprise : l'effacement la cherche au nom de la création.
pub(super) fn a_copier(
    transaction: &Transaction<'_>,
    ancien: &Path,
    cible: &Dossiers,
    garde: &Garde,
) -> Result<Vec<Copie>, Probleme> {
    let data = dossier_data(ancien);
    // Ce que ces lectures comptent est déjà au rapport.
    let mut compte = Rapport::default();
    let mut toutes = conversations::medias(ancien, cible, &mut compte)?;
    toutes.extend(prises::medias(ancien, cible, &mut compte)?);
    toutes.extend(references::medias(&data, cible, &mut compte)?);
    toutes.extend(bobines::medias(&data, cible, &mut compte)?);
    toutes.extend(vignettes::medias(&data, cible, &mut compte)?);
    toutes.retain(|copie| {
        copie
            .vers
            .strip_prefix(&cible.donnees)
            .is_ok_and(|ici| garde.tient(ici))
    });
    let mut renommes: HashMap<PathBuf, String> = HashMap::new();
    for copie in toutes.iter().filter(|copie| copie.vers.starts_with(&cible.sorties)) {
        if fs::symlink_metadata(&copie.vers).is_ok() {
            let taille = fs::metadata(&copie.de).map_err(Probleme::interne)?.len();
            if !deja_la(&copie.de, &copie.vers, taille).map_err(Probleme::interne)? {
                renommes.insert(copie.vers.with_extension(""), uuid::Uuid::new_v4().to_string());
            }
        }
    }
    let fiches: HashMap<OsString, String> = renommes
        .iter()
        .filter_map(|(avant, neuf)| Some((avant.file_name()?.to_owned(), neuf.clone())))
        .collect();
    let des_fiches = cible.donnees.join("output-manifests");
    let mut copies = Vec::new();
    for mut copie in toutes {
        if copie.vers.starts_with(&des_fiches)
            && let Some(neuf) = copie.vers.file_stem().and_then(|nom| fiches.get(nom))
        {
            copie.vers = des_fiches.join(format!("{neuf}.json"));
        }
        if let Some(neuf) = renommes.get(&copie.vers.with_extension("")) {
            let avant = copie.vers.clone();
            copie.vers.set_file_name(neuf);
            if let Some(extension) = avant.extension() {
                copie.vers.set_extension(extension);
            }
            let nom = |chemin: &Path| chemin.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let dossier = avant
                .parent()
                .and_then(|dossier| dossier.strip_prefix(&cible.sorties).ok());
            transaction
                .execute(
                    "UPDATE r.sorties SET source_nom = ?3 WHERE source_nom = ?2 AND replace(source_dossier, '\', '/') = ?1",
                    params![
                        dossier.unwrap_or(Path::new("")).to_string_lossy().replace('\\', "/"),
                        nom(&avant),
                        nom(&copie.vers)
                    ],
                )
                .sql()?;
        } else if fs::symlink_metadata(&copie.vers).is_ok() {
            continue;
        }
        copies.push(copie);
    }
    Ok(copies)
}

/// Copie tout à part, puis pose chaque fichier à sa place ; `poses` dit ceux qui le sont.
pub(super) fn poser(
    copies: &[Copie],
    cible: &Dossiers,
    travail: &Path,
    poses: &mut Vec<PathBuf>,
) -> Result<(), Probleme> {
    let a_part: Vec<Copie> = copies
        .iter()
        .enumerate()
        .map(|(rang, copie)| Copie {
            de: copie.de.clone(),
            vers: travail.join(rang.to_string()),
        })
        .collect();
    copier(&a_part, &cible.donnees, &mut Rapport::default())?;
    for (copie, prete) in copies.iter().zip(&a_part) {
        // Un fichier qui n'est pas ordinaire (un lien) n'a pas été copié.
        if !prete.vers.is_file() {
            continue;
        }
        if let Some(dossier) = copie.vers.parent() {
            fs::create_dir_all(dossier).map_err(Probleme::interne)?;
        }
        poses.push(copie.vers.clone());
        match renommer_avec_reessai(&prete.vers, &copie.vers, 12) {
            // Le dossier des créations peut être un lien vers un autre disque.
            Err(erreur) if erreur.kind() == io::ErrorKind::CrossesDevices => {
                fs::copy(&prete.vers, &copie.vers).map(|_| ())
            }
            fait => fait,
        }
        .map_err(Probleme::interne)?;
    }
    Ok(())
}
