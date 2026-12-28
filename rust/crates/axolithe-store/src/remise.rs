//! Sur la note d’une remise (`axolithe_boucle::changements::note`) : la réponse qu’elle a défaite ou rétablie, ses appels et l’état de
//! ses fichiers. La réponse partie, le serveur l’oublie ; la page dit encore d’après la note ce qui est comme avant. Le modèle ne
//! lit pas ce champ.

use serde_json::{Map, Value, json};

/// Le champ du message.
pub const CHAMP: &str = "remise";

/// Ce que la conversation en garde, seulement sur un message interne.
pub(crate) fn garde(message: &Map<String, Value>) -> Option<Value> {
    let sur_la_note = message.get("internal") == Some(&Value::Bool(true));
    forme(message.get(CHAMP).filter(|_| sur_la_note)?)
}

/// La forme du champ, tirée d'une réponse dite à la page (`{id, appels, fichiers}`) : le reste ne se garde pas.
pub fn forme(remise: &Value) -> Option<Value> {
    let id = remise["id"].as_str()?;
    let appels: Vec<&str> = remise["appels"].as_array()?.iter().filter_map(Value::as_str).collect();
    let fichiers = remise["fichiers"].as_array()?.iter();
    let fichiers = fichiers.filter_map(|fichier| {
        let (chemin, etat) = (fichier["chemin"].as_str()?, fichier["etat"].as_str()?);
        Some(json!({ "chemin": chemin, "etat": etat }))
    });
    Some(json!({ "id": id, "appels": appels, "fichiers": fichiers.collect::<Vec<_>>() }))
}
