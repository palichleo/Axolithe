//! Les réseaux qui agrandissent une image, reconnus aux noms de leurs poids : `runner/networks.json`, que le moteur lit
//! de la même façon (`runner/models/enlargers.py`) avant d'ouvrir sa bibliothèque (spandrel). Elle seule vérifie ensuite
//! que chaque poids a sa place et sa taille.

use std::sync::LazyLock;

use serde_json::{Map, Value};

use crate::workflows::liste_de;

/// Ce qu'un fichier peut mettre devant tous ses noms.
const PREFIXES: [&str; 2] = ["module.", "netG."];

fn table() -> &'static Value {
    static TABLE: LazyLock<Value> =
        LazyLock::new(|| serde_json::from_str(include_str!("../../../../runner/networks.json")).unwrap_or_default());
    &TABLE
}

/// Une condition : un nom, `{ all: […] }` ou `{ any: […] }`.
fn remplie(condition: &Value, tient: &dyn Fn(&str) -> bool) -> bool {
    if let Some(nom) = condition.as_str() {
        return tient(nom);
    }
    if let Some(toutes) = condition.get("all") {
        return liste_de(Some(toutes)).iter().all(|une| remplie(une, tient));
    }
    liste_de(condition.get("any")).iter().any(|une| remplie(une, tient))
}

/// Ces tenseurs, sous leurs noms du fichier, sont-ils ceux d'un des réseaux de `sorte` (« upscalers ») ?
pub fn connu(sorte: &str, tenseurs: &Map<String, Value>) -> bool {
    let mut noms = tenseurs.keys().filter(|nom| nom.as_str() != "__metadata__");
    let prefixe = PREFIXES
        .into_iter()
        .find(|prefixe| noms.clone().all(|nom| nom.starts_with(prefixe)))
        .unwrap_or_default();
    let tient = |nom: &str| tenseurs.contains_key(&format!("{prefixe}{nom}"));
    noms.next().is_some()
        && table()
            .get(sorte)
            .and_then(Value::as_object)
            .is_some_and(|reseaux| reseaux.values().any(|condition| remplie(condition, &tient)))
}

#[cfg(test)]
mod essais {
    use serde_json::json;

    use super::*;

    fn tenseurs(noms: &[&str]) -> Map<String, Value> {
        noms.iter()
            .map(|nom| ((*nom).to_string(), json!({ "shape": [1] })))
            .collect()
    }

    #[test]
    fn un_reseau_se_reconnait_a_ses_noms_avec_ou_sans_prefixe() {
        let compact = ["body.0.weight", "body.1.weight", "body.2.weight"];
        assert!(connu("upscalers", &tenseurs(&compact)));
        let tous: Vec<String> = compact.iter().map(|nom| format!("module.{nom}")).collect();
        let tous: Vec<&str> = tous.iter().map(String::as_str).collect();
        assert!(connu("upscalers", &tenseurs(&tous)));
        // Un seul nom sans le préfixe : ce n'en est pas un.
        assert!(!connu("upscalers", &tenseurs(&[tous[0], compact[1]])));
        assert!(!connu("upscalers", &tenseurs(&["__metadata__"])));
        assert!(!connu("upscalers", &tenseurs(&["blocks.0.attn.wq.weight"])));
        assert!(!connu("autres", &tenseurs(&compact)));
        assert!(table()["upscalers"].as_object().unwrap().len() > 20);
    }
}
