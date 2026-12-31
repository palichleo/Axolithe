//! Les blocs d'Axolithe : ce qui s'ajoute à la base et s'en retire. Une fiche par bloc (`blocs/*.json`) dit son nom, ses mots, ce qu'il
//! apporte et ce qu'il demande ; qui propose, ajoute ou retire un bloc ne lit qu'elle. S'il est là : `axolithe_store::blocs`.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::{Code, Probleme};

/// Ce qu'apporte le bloc sans lequel rien ne se crée.
pub const CREATION: &str = "creation";
/// La pièce commune à la création et au Lab : Python et ses bibliothèques.
pub const PYTHON: &str = "python";

/// La création, telle que le modèle du chat la voit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Creation {
    /// Ses outils lui sont offerts.
    Offerte,
    /// L'utilisateur les a coupés (les Autorisations).
    Eteinte,
    /// Le bloc qui les apporte n'est pas là : il n'en lit rien, l'outil qui propose le bloc le dit.
    Absente,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fiche {
    pub id: String,
    pub nom: String,
    /// Dans une phrase : « Ajouter le Studio ».
    pub le_nom: String,
    /// Ce qu'il fait, en une ligne.
    pub phrase: String,
    /// Les gestes de sa petite scène (`public/vivant/scenes/`), l'un après l'autre.
    pub scenes: Vec<String>,
    /// Ce qui n'existe qu'avec lui.
    pub apporte: Vec<String>,
    /// Les pièces communes qu'il lui faut.
    #[serde(default)]
    pub demande: Vec<String>,
    /// Dite quand cet ordinateur ne peut pas avoir une de ces pièces : ce qu'il fait sans elle.
    #[serde(default)]
    pub sans_piece: String,
    /// Ce qui reste quand on le retire.
    pub reste: String,
    /// Les installations d'avant les blocs l'ont déjà.
    #[serde(default)]
    pub davant: bool,
    /// Ce qu'il sait faire, dans la langue des outils : le modèle du chat le lit pour le proposer.
    pub modele: String,
}

/// Les blocs que ce programme connaît, par nom de fiche.
pub fn fiches() -> &'static [Fiche] {
    static LUES: OnceLock<Vec<Fiche>> = OnceLock::new();
    LUES.get_or_init(|| {
        let livrees: &[&str] = include!(concat!(env!("OUT_DIR"), "/blocs.rs"));
        livrees
            .iter()
            .filter_map(|texte| match serde_json::from_str(texte) {
                Ok(fiche) => Some(fiche),
                Err(erreur) => {
                    tracing::error!("fiche de bloc illisible : {erreur}");
                    None
                }
            })
            .collect()
    })
}

/// Ceux qui apportent `quoi`.
pub fn qui_apportent(quoi: &str) -> impl Iterator<Item = &'static Fiche> {
    fiches()
        .iter()
        .filter(move |fiche| fiche.apporte.iter().any(|un| un == quoi))
}

/// Le refus de ce que personne n'apporte : il nomme le bloc à ajouter.
pub fn absent(quoi: &str) -> Probleme {
    let bloc = qui_apportent(quoi).next().map_or("", |fiche| fiche.le_nom.as_str());
    Probleme::new(Code::BlocAbsent).avec("bloc", bloc)
}

/// La fiche du bloc `id`.
pub fn fiche(id: &str) -> Option<&'static Fiche> {
    fiches().iter().find(|fiche| fiche.id == id)
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn chaque_fiche_livree_se_lit_et_porte_le_nom_de_son_fichier() {
        let dossier = std::fs::read_dir("blocs").unwrap();
        let mut noms: Vec<String> = dossier
            .map(|entree| {
                entree
                    .unwrap()
                    .path()
                    .file_stem()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        noms.sort();
        assert_eq!(fiches().iter().map(|fiche| fiche.id.clone()).collect::<Vec<_>>(), noms);
        assert_eq!(qui_apportent(CREATION).count(), 1);
        assert_eq!(
            absent(CREATION).texte(),
            "Il faut le Studio : le « + », en haut à droite, l’ajoute."
        );
    }
}
