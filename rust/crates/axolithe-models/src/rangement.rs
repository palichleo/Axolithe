//! Les noms qu'un fichier donne à ses poids, ramenés à ceux que le moteur lit, et ce qu'une fiche attend d'eux.
//!
//! Les mêmes poids portent plusieurs noms : un préfixe devant chacun, une façon plus ancienne de compter les couches.
//! Ce qu'une famille en accepte est écrit dans sa fiche (`naming` d'un composant, `runner/families/*.json`), et le
//! moteur le lit de la même manière (`runner/models/naming.py`) : aucun des deux ne prend un fichier que l'autre refuse.
//! Aucune règle n'est écrite pour un fichier précis.
//!
//! - `inside` : les tables où un `.pth` peut ranger ses poids, ouvertes dans cet ordre ;
//! - `prefixes` : le premier par lequel commence un nom du fichier est ôté de tous ceux qui commencent par lui ;
//! - `renames` : des paires, comment un nom commence et comment il commence pour le moteur ; la première qui convient
//!   sert. `{}` y est un nombre, remis dans le même ordre.
//!
//! Un nom qu'aucune règle ne touche reste tel quel : la signature du composant dit alors si le fichier convient.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, PoisonError};

use axolithe_core::json;
use regex::{Captures, Regex};
use serde_json::{Map, Value};

use crate::workflows::liste_de;

/// Un motif, préparé une fois.
fn motif(cle: &str) -> Option<Regex> {
    static MOTIFS: LazyLock<Mutex<HashMap<String, Option<Regex>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    let mut motifs = MOTIFS.lock().unwrap_or_else(PoisonError::into_inner);
    motifs
        .entry(cle.to_string())
        .or_insert_with(|| Regex::new(cle).ok())
        .clone()
}

fn textes(regle: Option<&Value>, cle: &str) -> Vec<String> {
    liste_de(regle.and_then(|regle| regle.get(cle)))
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

/// Les tables où un `.pth` de ce composant peut ranger ses poids.
pub fn dedans(spec: &Map<String, Value>) -> Vec<String> {
    textes(spec.get("naming"), "inside")
}

/// Les paires d'une règle : le motif d'un début de nom, et ce qui le remplace.
fn remplacements(regle: Option<&Value>) -> Vec<(Regex, String)> {
    liste_de(regle.and_then(|regle| regle.get("renames")))
        .iter()
        .filter_map(|paire| match liste_de(Some(paire)) {
            [avant, apres] => {
                let debut = regex::escape(avant.as_str()?).replace(r"\{\}", "([0-9]+)");
                Some((motif(&format!("^{debut}"))?, apres.as_str()?.to_string()))
            }
            _ => None,
        })
        .collect()
}

/// `modele` avec chacun de ses `{}` remplacé par le nombre de même rang.
fn rempli(modele: &str, nombres: &Captures<'_>) -> String {
    let mut rang = 0;
    let mut morceaux = modele.split("{}");
    let mut sortie = morceaux.next().unwrap_or_default().to_string();
    for morceau in morceaux {
        rang += 1;
        sortie.push_str(nombres.get(rang).map_or("", |nombre| nombre.as_str()));
        sortie.push_str(morceau);
    }
    sortie
}

/// Les tenseurs d'un fichier (leur en-tête, ou leur forme) sous les noms du moteur, et ce qu'il dit de lui.
pub type Tenseurs<'a> = Vec<(Cow<'a, str>, &'a Value)>;

/// Ceux de `tenseurs` ; rien quand deux noms seraient ceux du même poids.
pub fn renommes<'a>(spec: &Map<String, Value>, tenseurs: &'a Map<String, Value>) -> Option<Tenseurs<'a>> {
    let regle = spec.get("naming");
    let prefixe = textes(regle, "prefixes")
        .into_iter()
        .find(|prefixe| tenseurs.keys().any(|nom| nom.starts_with(prefixe.as_str())))
        .unwrap_or_default();
    let remplacements = remplacements(regle);
    let sortie: Tenseurs = tenseurs
        .iter()
        .map(|(nom, tenseur)| {
            if nom == "__metadata__" {
                return (Cow::Borrowed(nom.as_str()), tenseur);
            }
            let court = nom.strip_prefix(&prefixe).unwrap_or(nom);
            let sien = remplacements.iter().find_map(|(avant, apres)| {
                let trouve = avant.captures(court)?;
                Some(rempli(apres, &trouve) + &court[trouve.get(0)?.end()..])
            });
            (sien.map_or(Cow::Borrowed(court), Cow::Owned), tenseur)
        })
        .collect();
    let mut vus = HashSet::with_capacity(sortie.len());
    (regle.is_none() || sortie.iter().all(|(nom, _)| vus.insert(nom))).then_some(sortie)
}

/// La forme d'un tenseur, donnée seule ou dans son en-tête.
fn forme_de(tenseur: &Value) -> Option<&Vec<Value>> {
    tenseur.as_array().or_else(|| tenseur.get("shape")?.as_array())
}

/// Ce que `entree` demande est-il rempli par ces tenseurs, sous les noms du moteur ?
///
/// - `{ key, shape? }` : un tenseur a ce nom, et cette forme (`null` : n'importe quelle taille) ;
/// - `{ key, shape?, absent: true }` : aucun ne l'a ;
/// - `{ only }` : tous ont un de ces noms ;
/// - `{ metadata }` : le fichier dit cela de lui-même ;
/// - `{ any: [[…], […]] }` : tout ce qu'une de ces listes demande.
///
/// `part`, à côté d'une demande, nomme ce qui manque quand elle n'est pas remplie.
fn rempli_par(entree: &Value, tenseurs: &[(Cow<'_, str>, &Value)]) -> bool {
    let mut poids = tenseurs.iter().filter(|(nom, _)| nom != "__metadata__");
    if let Some(cle) = entree.get("metadata").and_then(Value::as_str) {
        return tenseurs
            .iter()
            .find(|(nom, _)| nom == "__metadata__")
            .and_then(|(_, dit)| dit.get(cle))
            .is_some_and(Value::is_string);
    }
    if let Some(listes) = entree.get("any") {
        return liste_de(Some(listes))
            .iter()
            .any(|liste| manque(tenseurs, Some(liste)).is_none());
    }
    if let Some(seuls) = entree.get("only").and_then(Value::as_str) {
        return motif(seuls).is_some_and(|motif| poids.all(|(nom, _)| motif.is_match(nom)));
    }
    let cle = entree.get("key").and_then(Value::as_str).unwrap_or("undefined");
    let voulue = entree
        .get("shape")
        .filter(|forme| json::vrai(Some(forme)))
        .and_then(Value::as_array);
    // Un motif illisible ne reconnaît rien.
    let trouve = motif(cle).is_some_and(|motif| {
        poids.any(|(nom, tenseur)| {
            motif.is_match(nom)
                && voulue.is_none_or(|voulue| {
                    forme_de(tenseur).is_some_and(|forme| {
                        forme.len() == voulue.len()
                            && voulue
                                .iter()
                                .zip(forme)
                                .all(|(taille, sienne)| taille.is_null() || taille.as_f64() == sienne.as_f64())
                    })
                })
        })
    });
    trouve != json::vrai(entree.get("absent"))
}

/// Ce que `entrees` demande et que ces tenseurs, sous les noms du moteur, ne remplissent pas : la première entrée.
pub fn manque<'a>(tenseurs: &[(Cow<'_, str>, &Value)], entrees: Option<&'a Value>) -> Option<&'a Value> {
    liste_de(entrees).iter().find(|entree| !rempli_par(entree, tenseurs))
}

#[cfg(test)]
mod essais;
