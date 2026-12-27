//! Un modèle de langage en safetensors, reconnu par sa forme et lu en entier, sans aucun nom : il a une table des tokens. Une
//! ligne par token de son vocabulaire, chacune de la largeur que ses couches lisent. La taille du vocabulaire est dite par le
//! `config.json` posé à côté ; sans lui, elle se voit : aucune couche n'a autant de lignes, et rien ne s'ajoute à ces lignes (les
//! grandes matrices d'un modèle d'image, qui règlent ses couches, ont chacune leur biais).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::reunis::{Modele, numerotee};

/// Le plus petit vocabulaire qui se reconnaît à sa seule taille.
const VOCABULAIRE: u64 = 16_384;

/// Le vocabulaire que dit le `config.json` posé à côté, à sa racine ou dans la partie qui parle d'un modèle à plusieurs sens.
/// `Err` : il y a un `config.json`, et il n'en dit rien.
fn vocabulaire(chemin: &Path) -> Option<Result<u64, ()>> {
    let texte = fs::read(chemin.with_file_name("config.json")).ok()?;
    let config: Value = serde_json::from_slice(&texte).ok()?;
    let dit = |ou: &Value| ou.get("vocab_size").and_then(Value::as_u64);
    let dedans = || config.as_object()?.values().find_map(dit);
    Some(dit(&config).or_else(dedans).ok_or(()))
}

/// Ce modèle parle-t-il ?
pub fn langage(modele: &Modele) -> bool {
    est_un_langage(modele).unwrap_or(false)
}

fn est_un_langage(modele: &Modele) -> Option<bool> {
    let matrices = || {
        let poids = modele.poids.iter();
        poids.filter_map(|un| Some((&un.nom, <[u64; 2]>::try_from(un.forme.as_slice()).ok()?)))
    };
    // Les matrices de ses couches : le même nom, au numéro près, dans trois couches au moins.
    let mut suites: BTreeMap<(&str, &str), Vec<[u64; 2]>> = BTreeMap::new();
    for (nom, forme) in matrices() {
        if let Some((blocs, _, partie)) = numerotee(nom) {
            suites.entry((blocs, partie)).or_default().push(forme);
        }
    }
    let couches: Vec<[u64; 2]> = suites
        .into_values()
        .filter(|formes| formes.len() >= 3)
        .flatten()
        .collect();
    // La largeur du modèle : le côté qui revient le plus.
    let mut cotes: HashMap<u64, usize> = HashMap::new();
    for cote in couches.iter().flatten() {
        *cotes.entry(*cote).or_default() += 1;
    }
    let largeur = cotes.into_iter().max_by_key(|(cote, fois)| (*fois, *cote))?.0;
    let dit = vocabulaire(modele.premier());
    let grand = couches.iter().flatten().copied().max()?;
    let table = |lignes: u64| match dit {
        Some(Ok(vocabulaire)) => lignes == vocabulaire,
        // Il dit ce qu'il est, sans vocabulaire : ce n'est pas un modèle de langage.
        Some(Err(())) => false,
        None => lignes >= VOCABULAIRE && lignes > grand,
    };
    let hors_des_couches = |nom: &str| numerotee(nom).is_none();
    let avant_le_point = |nom: &str| nom.rsplit_once('.').map(|(tige, _)| tige.to_string());
    let biais = modele.poids.iter().filter_map(|un| match un.forme[..] {
        [lignes] => Some((avant_le_point(&un.nom)?, lignes)),
        _ => None,
    });
    let biais: HashSet<(String, u64)> = biais.collect();
    let sans_biais = |nom: &str, lignes: u64| avant_le_point(nom).is_none_or(|tige| !biais.contains(&(tige, lignes)));
    Some(matrices().any(|(nom, [lignes, colonnes])| {
        hors_des_couches(nom) && colonnes == largeur && table(lignes) && sans_biais(nom, lignes)
    }))
}
