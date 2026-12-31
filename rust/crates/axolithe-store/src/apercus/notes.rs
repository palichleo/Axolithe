//! Les notes posées sur une version (`N.notes`), jamais dans le fichier de la maquette : où (le rang de la balise dans le
//! fichier, qu'une retouche à la main ne change pas), quoi, et si elles sont déjà parties avec un message. Elles partent avec la
//! version, et avec la conversation.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::PoisonError;

use axolithe_core::Probleme;
use serde_json::{Map, Value, json};

use super::{FICHE_MAX, dossier, lire_ordinaire, une};
use crate::annotations::NOTES_MAX;
use crate::versions::GARDE;

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub id: u32,
    /// La page de la maquette où elle est, quand ce n'est pas sa première.
    pub page: Option<String>,
    /// Le rang, parmi les balises du fichier, de celle qui la porte.
    pub rang: usize,
    /// La balise notée ; celle qu'un script a faite dans la balise du rang.
    pub balise: String,
    pub texte: String,
    pub mots: String,
    /// Le point d'une image ou d'un dessin, en part de sa taille.
    pub point: Option<(f64, f64)>,
    pub envoyee: bool,
}

impl Note {
    pub fn json(&self) -> Value {
        let mut objet = Map::new();
        objet.insert("id".into(), json!(self.id));
        if let Some(page) = &self.page {
            objet.insert("page".into(), json!(page));
        }
        objet.insert("rang".into(), json!(self.rang));
        objet.insert("balise".into(), json!(self.balise));
        objet.insert("texte".into(), json!(self.texte));
        objet.insert("mots".into(), json!(self.mots));
        if let Some((x, y)) = self.point {
            objet.insert("x".into(), json!(x));
            objet.insert("y".into(), json!(y));
        }
        objet.insert("envoyee".into(), json!(self.envoyee));
        Value::Object(objet)
    }

    fn lire(valeur: &Value) -> Option<Note> {
        let texte = |cle: &str| valeur.get(cle).and_then(Value::as_str).map(str::to_string);
        let nombre = |cle: &str| valeur.get(cle).and_then(Value::as_u64);
        let part = |cle: &str| valeur.get(cle).and_then(Value::as_f64);
        Some(Note {
            id: u32::try_from(nombre("id")?).ok()?,
            page: texte("page"),
            rang: usize::try_from(nombre("rang")?).ok()?,
            balise: texte("balise")?,
            texte: texte("texte").unwrap_or_default(),
            mots: texte("mots")?,
            point: part("x").zip(part("y")),
            envoyee: valeur.get("envoyee") == Some(&Value::Bool(true)),
        })
    }
}

fn fichier(historique: &Path, conversation: &str, numero: u32) -> Result<PathBuf, Probleme> {
    une(historique, conversation, numero)?;
    Ok(dossier(historique, conversation)?.join(nom(numero)))
}

/// Le fichier des notes d'une version.
pub(super) fn nom(numero: u32) -> String {
    format!("{numero}.notes")
}

fn lues(chemin: &Path) -> Result<Vec<Note>, Probleme> {
    match lire_ordinaire(chemin, FICHE_MAX * NOTES_MAX) {
        Ok(octets) => {
            let lu = axolithe_core::json::lire(&octets).ok();
            Ok(lu
                .and_then(|lu| lu.as_array().map(|liste| liste.iter().filter_map(Note::lire).collect()))
                .unwrap_or_default())
        }
        Err(erreur) if erreur.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(erreur) => Err(Probleme::interne(erreur)),
    }
}

fn ecrites(chemin: &Path, notes: &[Note]) -> Result<(), Probleme> {
    if notes.is_empty() {
        return match std::fs::remove_file(chemin) {
            Err(erreur) if erreur.kind() != io::ErrorKind::NotFound => Err(Probleme::interne(erreur)),
            _ => Ok(()),
        };
    }
    let liste: Vec<Value> = notes.iter().map(Note::json).collect();
    let octets = Value::Array(liste).to_string();
    axolithe_core::fichiers::ecrire_entier(chemin, octets.as_bytes()).map_err(Probleme::interne)
}

/// Les notes d'une version, dans l'ordre où elles ont été posées.
pub fn lire(historique: &Path, conversation: &str, numero: u32) -> Result<Vec<Note>, Probleme> {
    lues(&fichier(historique, conversation, numero)?)
}

/// Les notes d'une version changées par `geste`, et rendues.
pub fn changer(
    historique: &Path,
    conversation: &str,
    numero: u32,
    geste: impl FnOnce(&mut Vec<Note>),
) -> Result<Vec<Note>, Probleme> {
    let chemin = fichier(historique, conversation, numero)?;
    let _seul = GARDE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut notes = lues(&chemin)?;
    geste(&mut notes);
    notes.truncate(NOTES_MAX);
    ecrites(&chemin, &notes)?;
    Ok(notes)
}

/// Celles qui ne sont pas parties vont de la version `de` à la version `vers`, à la suite des siennes : une retouche à la main
/// en a fait une de plus, où les balises gardent leur rang.
pub fn reporter(historique: &Path, conversation: &str, de: u32, vers: u32) -> Result<(), Probleme> {
    if de == vers {
        return Ok(());
    }
    let arrivee = fichier(historique, conversation, vers)?;
    let depart = fichier(historique, conversation, de)?;
    let _seul = GARDE.lock().unwrap_or_else(PoisonError::into_inner);
    let (parties, restent): (Vec<Note>, Vec<Note>) = lues(&depart)?.into_iter().partition(|note| !note.envoyee);
    if parties.is_empty() {
        return Ok(());
    }
    let mut notes = lues(&arrivee)?;
    for mut note in parties {
        note.id = notes.iter().map(|une| une.id).max().unwrap_or(0) + 1;
        notes.push(note);
    }
    notes.truncate(NOTES_MAX);
    ecrites(&arrivee, &notes)?;
    ecrites(&depart, &restent)
}

/// Combien de notes porte la version `numero`, et combien attendent d'être envoyées.
pub fn combien(historique: &Path, conversation: &str, numero: u32) -> (usize, usize) {
    let notes = dossier(historique, conversation)
        .and_then(|dossier| lues(&dossier.join(nom(numero))))
        .unwrap_or_default();
    (notes.len(), notes.iter().filter(|note| !note.envoyee).count())
}

#[cfg(test)]
mod essais;
