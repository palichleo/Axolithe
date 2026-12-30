//! La retouche à la main : le fichier repart de la version ouverte, avec ce que l'utilisateur y a changé, et devient une
//! version, une seule par séance, remplacée à chaque retouche.

use std::collections::BTreeMap;
use std::path::Path;

use axolithe_core::{Code, Probleme};

use super::{Origine, SurLeDisque, Version, contenu, empreinte, fichier, garder, introuvable, liste, retrait, voisin};

/// Les fichiers d'une version : sa page, sous son nom, et ses voisins.
pub type Fichiers = BTreeMap<String, Vec<u8>>;

/// Le fichier de `version` et ses voisins sont sur le disque comme elle les a gardés.
fn est_sur_le_disque(version: &Version) -> bool {
    fichier(&version.chemin).is_some_and(|ici| empreinte(&ici) == version.empreinte)
        && SurLeDisque::autour_de(&version.chemin).a_les_voisins_de(version)
}

fn fichiers_de(historique: &Path, conversation: &str, version: &Version) -> Result<Fichiers, Probleme> {
    let mut fichiers = Fichiers::new();
    for nom in version.voisins.keys() {
        let contenu = voisin(historique, conversation, version, nom).ok_or_else(introuvable)?;
        fichiers.insert(nom.clone(), contenu);
    }
    fichiers.insert(version.nom.clone(), contenu(historique, conversation, version.numero)?);
    Ok(fichiers)
}

/// Écrit les fichiers de la version `base` tels que `changer` les rend, et les garde comme la version de la séance, à la place
/// de `seance`. Rien : ils sont revenus à `base`, la séance n'a plus de version. Refusé, sans rien écrire, quand le disque n'est
/// ni comme `base` ni comme `seance`.
pub fn retoucher(
    historique: &Path,
    conversation: &str,
    base: u32,
    seance: Option<u32>,
    changer: impl FnOnce(&mut Fichiers) -> Result<(), Probleme>,
) -> Result<Option<Version>, Probleme> {
    let versions = liste(historique, conversation)?;
    let trouver = |numero: u32| versions.iter().find(|version| version.numero == numero);
    let base = trouver(base).ok_or_else(introuvable)?;
    // (Seule une version de retouche du même fichier se remplace.)
    let seance = seance
        .and_then(trouver)
        .filter(|version| version.origine == Origine::Retouchee && version.est_de(&base.chemin));
    let ici = [Some(base), seance]
        .into_iter()
        .flatten()
        .find(|version| est_sur_le_disque(version));
    let Some(ici) = ici else {
        return Err(Probleme::new(Code::ApercuChangeEntreTemps));
    };
    let anciens = fichiers_de(historique, conversation, base)?;
    let mut nouveaux = anciens.clone();
    changer(&mut nouveaux)?;
    let sur_le_disque = fichiers_de(historique, conversation, ici)?;
    let revenue = nouveaux == anciens;
    if !revenue
        && let Some(seance) = seance
        && fichiers_de(historique, conversation, seance)? == nouveaux
    {
        return Ok(Some(seance.clone()));
    }
    if let Some(seance) = seance {
        let restent: Vec<Version> = versions.iter().filter(|v| v.numero != seance.numero).cloned().collect();
        retrait::retirer(historique, conversation, std::slice::from_ref(seance), &restent)?;
    }
    let chemin = Path::new(&base.chemin);
    let version = if revenue {
        None
    } else {
        let page = nouveaux.get(&base.nom).ok_or_else(introuvable)?;
        let voisins: Vec<(String, Vec<u8>)> = nouveaux
            .iter()
            .filter(|(nom, _)| **nom != base.nom)
            .map(|(nom, contenu)| (nom.clone(), contenu.clone()))
            .collect();
        let origine = Origine::Retouchee;
        Some(garder(
            historique,
            conversation,
            chemin,
            page,
            &voisins,
            base.ecran,
            origine,
        )?)
    };
    let place_de = SurLeDisque::autour_de(&base.chemin);
    let rate = |erreur: std::io::Error| {
        Probleme::new(Code::ApercuNonReecrit)
            .avec("fichier", &base.nom)
            .avec("raison", erreur)
    };
    for (nom, contenu) in &nouveaux {
        if sur_le_disque.get(nom) == Some(contenu) {
            continue;
        }
        let place = if *nom == base.nom {
            chemin.to_owned()
        } else {
            place_de.place(nom).map_err(rate)?
        };
        axolithe_core::fichiers::ecrire_entier(&place, contenu).map_err(rate)?;
    }
    Ok(version)
}

#[cfg(test)]
mod essais;
