//! Quelle conversation a rempli quel dossier de travail (`axolithe_outils::dossiers`) : ses changements le disent, chemin par chemin.
//! Un dossier d'avant ce journal, ou rempli par une commande seule, n'est à personne : rien n'est deviné.

use std::path::{Component, Path};

use axolithe_core::Probleme;
use axolithe_outils::changements::{Acte, Issue, Nature};
use axolithe_store::changements::Carnet;

use super::{actes_de, issues_de};

/// Les dossiers de `racine` (son chemin réel) où cette conversation a écrit, le dernier d'abord. Ceux où Axolithe n'a posé que leur fiche,
/// à la fin d'une réponse, viennent après : elle les pose dans n'importe quel ordre.
pub fn remplis(historique: &Path, conversation: &str, racine: &Path) -> Result<Vec<String>, Probleme> {
    let (mut noms, mut de_leur_fiche) = (Vec::new(), Vec::new());
    for fiche in Carnet::de(historique, conversation)?.lire()?.fiches.iter().rev() {
        let issues = issues_de(fiche).unwrap_or_default();
        let siens = match fiche.annonce["appel"].as_str() {
            Some("") | None => &mut de_leur_fiche,
            Some(_) => &mut noms,
        };
        for (rang, acte) in actes_de(&fiche.annonce).iter().enumerate().rev() {
            if issues.get(rang) != Some(&Issue::PasFait) {
                siens.extend(dossier_de(acte, racine));
            }
        }
    }
    noms.append(&mut de_leur_fiche);
    let mut vus = std::collections::HashSet::new();
    noms.retain(|nom: &String| vus.insert(nom.clone()));
    Ok(noms)
}

/// Le dossier de `racine` où cet acte a laissé quelque chose. Un fichier posé à la racine n'est dans aucun ; un dossier qui y arrive en
/// est un.
fn dossier_de(acte: &Acte, racine: &Path) -> Option<String> {
    let mut parties = acte.place().strip_prefix(racine).ok()?.components();
    let Some(Component::Normal(nom)) = parties.next() else {
        return None;
    };
    let arrive = matches!(acte, Acte::Deplace { etat: Some(etat), .. } if etat.nature == Nature::Dossier);
    (parties.next().is_some() || arrive).then(|| nom.to_string_lossy().into_owned())
}
