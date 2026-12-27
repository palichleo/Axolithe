//! Quelle conversation a rempli quel dossier de travail (`axolithe_outils::dossiers`) : ses changements le disent, chemin par chemin.
//! Un dossier d'avant ce journal, ou rempli par une commande seule, n'est à personne : rien n'est deviné.

use std::path::{Component, Path};

use axolithe_core::Probleme;
use axolithe_outils::changements::{Acte, Issue, Nature};
use axolithe_store::changements::Carnet;

use super::{actes_de, issues_de};

/// Les dossiers de `racine` (son chemin réel) où cette conversation a écrit, le dernier d'abord.
pub fn remplis(historique: &Path, conversation: &str, racine: &Path) -> Result<Vec<String>, Probleme> {
    let mut noms: Vec<String> = Vec::new();
    for fiche in Carnet::de(historique, conversation)?.lire()?.fiches.iter().rev() {
        let issues = issues_de(fiche).unwrap_or_default();
        for (rang, acte) in actes_de(&fiche.annonce).iter().enumerate().rev() {
            let Ok(relatif) = acte.place().strip_prefix(racine) else {
                continue;
            };
            let mut parties = relatif.components();
            let Some(Component::Normal(nom)) = parties.next() else {
                continue;
            };
            // Un fichier posé à la racine n'est dans aucun dossier ; un dossier qui y arrive en est un.
            let dossier_deplace =
                matches!(acte, Acte::Deplace { etat: Some(etat), .. } if etat.nature == Nature::Dossier);
            let nom = nom.to_string_lossy().into_owned();
            if (parties.next().is_some() || dossier_deplace)
                && issues.get(rang) != Some(&Issue::PasFait)
                && !noms.contains(&nom)
            {
                noms.push(nom);
            }
        }
    }
    Ok(noms)
}
