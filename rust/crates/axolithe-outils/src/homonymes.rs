//! Les fichiers du même nom : un fichier que la conversation ne connaissait pas, lu ou écrit, la fin du résultat nomme les
//! autres fichiers du projet qui portent son nom. Un projet a souvent déjà ses essais, et le modèle va droit au fichier
//! qu'on lui nomme sans les voir. Le projet est le dossier choisi ; sans lui, le dossier du travail en cours, et rien d'autre.

use std::path::{Path, PathBuf};

use axolithe_core::Annulation;
use serde_json::Value;

use crate::chercher::parcourir;
use crate::outil::Rendu;
use crate::workspace::{Chemin, Workspace, meme_endroit, serveur};

/// Au-delà de tant d'entrées, le projet ne se parcourt pas vite : rien n'est dit, et la lecture n'attend pas.
const ENTREES_MAX: usize = 10_000;
/// Au-delà de tant de fichiers, le nom est trop commun pour aider : rien n'est dit.
const TROUVES_MAX: usize = 5;
/// Plus court, un nom se retrouve partout.
const TIGE_MIN: usize = 3;

/// Le dossier du projet où `chemin` se trouve ; rien : hors de lui, ou sur un serveur du réseau.
fn projet(workspace: &Workspace, chemin: &Chemin) -> Option<PathBuf> {
    if !chemin.proche {
        return None;
    }
    if let Some(racine) = workspace.racine() {
        let dedans = serveur(racine).is_none() && chemin.reel.starts_with(racine);
        return dedans.then(|| racine.to_owned());
    }
    let travaux = workspace.travaux()?;
    let mut dessous = chemin.reel.strip_prefix(travaux).ok()?.components();
    let travail = dessous.next()?;
    dessous.next().map(|_| travaux.join(travail))
}

/// Avant l'appel de `outil` : le chemin qu'il a écrit, quand c'est un fichier du projet que la conversation ne connaît pas.
pub(crate) fn inconnu(workspace: &Workspace, outil: &str, saisis: &Value) -> Option<String> {
    if !["read", "edit", "write"].contains(&outil) {
        return None;
    }
    let saisi = saisis.get("path")?.as_str()?;
    let chemin = workspace.resoudre(saisi).ok()?;
    projet(workspace, &chemin)?;
    (!workspace.empreintes.connait(&chemin.absolu)).then(|| saisi.to_owned())
}

/// `rendu`, l'appel réussi, suivi des fichiers du même nom quand la conversation connaît maintenant ce fichier : son texte
/// lui a été montré, ou elle l'a écrit.
pub(crate) async fn ajouter(workspace: &Workspace, saisi: &str, mut rendu: Rendu, annulation: &Annulation) -> Rendu {
    let (workspace, saisi, annulation) = (workspace.clone(), saisi.to_owned(), annulation.clone());
    let cherche = tokio::task::spawn_blocking(move || {
        // Résolu de nouveau : écrit sans dossier parmi les travaux, il en a reçu un.
        let chemin = workspace.resoudre(&saisi).ok()?;
        if !workspace.empreintes.connait(&chemin.absolu) {
            return None;
        }
        let projet = projet(&workspace, &chemin)?;
        homonymes(&workspace, &projet, &chemin.absolu, ENTREES_MAX, &annulation)
    });
    if let (Ok(Some(ligne)), Rendu::Texte(texte) | Rendu::Ecriture { texte, .. }) = (cherche.await, &mut rendu) {
        texte.push('\n');
        texte.push_str(&ligne);
    }
    rendu
}

/// La ligne qui nomme les fichiers de `projet` portant le nom de `cible` ; rien : aucun, trop, ou un projet trop grand.
fn homonymes(
    workspace: &Workspace,
    projet: &Path,
    cible: &Path,
    entrees: usize,
    annulation: &Annulation,
) -> Option<String> {
    let nom = cible.file_name()?.to_str()?;
    let tige = nom.split('.').next().unwrap_or_default();
    if tige.chars().count() < TIGE_MIN {
        return None;
    }
    let mut trouves = Vec::new();
    let entier = parcourir(workspace, projet, false, entrees, annulation, |trouve| {
        let autre = trouve.chemin.file_name().and_then(|nom| nom.to_str());
        if autre.is_some_and(|autre| porte(autre, tige))
            && !meme_endroit(trouve.chemin, cible)
            && !workspace.est_secret(trouve.chemin)
        {
            trouves.push(trouve.affiche.to_owned());
        }
        trouves.len() <= TROUVES_MAX
    });
    let dits = entier && !trouves.is_empty() && trouves.len() <= TROUVES_MAX;
    dits.then(|| format!("(Same name in this project: {})", trouves.join(", ")))
}

/// `nom` porte-t-il `tige` comme un mot entier ? Entouré de rien, d'un signe, ou d'un passage de minuscule à majuscule ;
/// sans tenir compte de la casse.
fn porte(nom: &str, tige: &str) -> bool {
    let bas = |c: char| c.to_lowercase().next().unwrap_or(c);
    let nom: Vec<char> = nom.chars().collect();
    let tige: Vec<char> = tige.chars().map(bas).collect();
    let coupe = |rang: usize| {
        let (Some(avant), Some(apres)) = (rang.checked_sub(1).and_then(|i| nom.get(i)), nom.get(rang)) else {
            return true;
        };
        !avant.is_alphanumeric() || !apres.is_alphanumeric() || (avant.is_lowercase() && apres.is_uppercase())
    };
    nom.windows(tige.len()).enumerate().any(|(rang, morceau)| {
        morceau.iter().map(|c| bas(*c)).eq(tige.iter().copied()) && coupe(rang) && coupe(rang + tige.len())
    })
}

#[cfg(test)]
mod essais;
