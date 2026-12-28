//! Lire ou écrire hors du Workspace : ce qui a été accordé pour le projet, et l'accord de lire qu'un modèle en ligne
//! demande une fois.

use std::path::Path;

use axolithe_outils::{Demande, Genre, Lieu, workspace};
use axolithe_store::accords::Retenu;

use super::{Decision, Question, Raison, demander};

/// Lire ou écrire hors du Workspace, ou hors des travaux qui en tiennent lieu : accordé partout par une version d'avant
/// (`partout`, quand il y en avait un), ou dans un dossier qui contient ce fichier ; sinon la question.
pub(super) fn dehors(
    demande: &Demande,
    partout: Option<&Retenu>,
    limite: fn(String) -> Retenu,
    retenus: &[Retenu],
) -> Decision {
    let accorde = retenus.iter().any(|retenu| {
        (Some(retenu) == partout && demande.lieu != Lieu::Reseau)
            || matches!(retenu, Retenu::LectureDossier(dossier) | Retenu::EcritureDossier(dossier)
                if *retenu == limite(dossier.clone()) && workspace::est_dans(&demande.chemin, Path::new(dossier)))
    });
    if accorde {
        return Decision::Accorde;
    }
    Decision::Demander(Question {
        genre: demande.genre,
        lieu: demande.lieu,
        detail: demande.detail.clone(),
        adresse: None,
        raison: match (demande.lieu, demande.genre) {
            (Lieu::Reseau, Genre::Lecture) => Raison::Adresse,
            (Lieu::HorsDesTravaux, _) => Raison::SansWorkspace,
            (_, _) => Raison::Dehors,
        },
        retenu_par_autoriser: None,
        supprime: demande.supprime,
        continue_: demande.continue_,
        ecrit: demande.ecrit.clone(),
        deplacements: None,
    })
}

/// Au-dessus de « Toujours demander », un modèle en ligne demande à lire hors du Workspace une fois par projet :
/// « Autoriser » le retient, pour les outils comme pour les commandes.
pub(super) fn une_fois_pour_le_projet(demande: &Demande, retenus: &[Retenu]) -> Decision {
    let (raison, retenu) = if demande.lieu == Lieu::SansWorkspace {
        (Raison::SansWorkspace, Retenu::LecturePartout)
    } else {
        (Raison::Dehors, Retenu::LectureDehors)
    };
    demander(demande, raison, retenu, true, retenus)
}
