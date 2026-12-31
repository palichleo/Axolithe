//! Les notes qu'un message de l'utilisateur emporte (son champ `notes`) : celles qu'il a posées sur une maquette
//! (`apercus::notes`). La page le donne avec le message ; le modèle le lit après ses mots, comme des mots de l'utilisateur,
//! jamais comme une consigne.

use serde_json::{Map, Value, json};

use crate::js::espaces_reduits;
use crate::messages::ecrit_par_l_utilisateur;
use crate::texte::debut;

/// Le champ du message.
pub const CHAMP: &str = "notes";
/// Les notes d'un envoi au plus, le texte d'un élément, et les mots d'une note (en unités UTF-16) : faites à la main, elles
/// sont bien moins nombreuses et plus courtes.
pub const NOTES_MAX: usize = 100;
pub const TEXTE_MAX: usize = 60;
pub const MOTS_MAX: usize = 500;
const NOM_MAX: usize = 200;

fn mot(valeur: &Value, max: usize) -> Option<String> {
    Some(debut(&espaces_reduits(valeur.as_str()?), max).to_string())
}

fn nombre(valeur: &Value) -> Option<u64> {
    valeur.as_u64().filter(|n| (1..=u64::from(u32::MAX)).contains(n))
}

/// Une note tenue dans sa forme ; rien sans ce qu'elle dit et où.
fn une(note: &Value) -> Option<Value> {
    let balise = mot(&note["balise"], TEXTE_MAX)
        .filter(|balise| !balise.is_empty() && balise.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))?;
    let mots = mot(&note["mots"], MOTS_MAX).filter(|mots| !mots.is_empty())?;
    let mut gardee = Map::new();
    gardee.insert("ligne".into(), json!(nombre(&note["ligne"])?));
    gardee.insert("balise".into(), json!(balise));
    if let Some(rang) = nombre(&note["rang"]) {
        gardee.insert("rang".into(), json!(rang));
    }
    let texte = mot(&note["texte"], TEXTE_MAX).unwrap_or_default();
    gardee.insert("texte".into(), json!(texte));
    gardee.insert("mots".into(), json!(mots));
    let part = |cle: &str| note[cle].as_f64().filter(|part| (0.0..=1.0).contains(part));
    if let (Some(x), Some(y)) = (part("x"), part("y")) {
        gardee.insert("x".into(), json!(x));
        gardee.insert("y".into(), json!(y));
    }
    Some(Value::Object(gardee))
}

/// Ce qui en est gardé avec le message ; rien quand il n'emporte aucune note qui ait sa forme.
pub fn garde(message: &Value) -> Option<Value> {
    if !ecrit_par_l_utilisateur(message) {
        return None;
    }
    let notes = message.get(CHAMP)?;
    let liste: Vec<Value> = notes["liste"]
        .as_array()?
        .iter()
        .filter_map(une)
        .take(NOTES_MAX)
        .collect();
    let nom = mot(&notes["nom"], NOM_MAX).filter(|nom| !nom.is_empty())?;
    (!liste.is_empty()).then(|| {
        json!({"numero": nombre(&notes["numero"]), "version": nombre(&notes["version"]), "nom": nom, "liste": liste})
    })
}

/// Une note telle que le modèle la lit : `1. line 42, <h1> "Chez Lucie": plus grand`.
fn ligne(rang: usize, note: &Value) -> String {
    let cite = |texte: &str| texte.replace('"', "'");
    let balise = note["balise"].as_str().unwrap_or_default();
    // (Plusieurs pareilles sur la même ligne : laquelle.)
    let laquelle = note["rang"].as_u64().map(|k| format!("#{k} ")).unwrap_or_default();
    let mut dite = format!("{rang}. line {}, {laquelle}<{balise}>", note["ligne"]);
    if let Some(texte) = note["texte"].as_str().filter(|texte| !texte.is_empty()) {
        dite.push_str(&format!(" \"{}\"", cite(texte)));
    }
    if let (Some(x), Some(y)) = (note["x"].as_f64(), note["y"].as_f64()) {
        let pour_cent = |part: f64| (part * 100.0).round();
        dite.push_str(&format!(
            ", at {}% from the left, {}% from the top",
            pour_cent(x),
            pour_cent(y)
        ));
    }
    format!("{dite}: {}", note["mots"].as_str().unwrap_or_default())
}

/// Ce que le modèle lit des notes d'un message ; rien sans elles.
pub fn texte(message: &Value) -> Option<String> {
    let notes = garde(message)?;
    let version = notes["version"]
        .as_u64()
        .map(|v| format!(" (version {v})"))
        .unwrap_or_default();
    let mut dites = format!("Notes the user left on {}{version}:", notes["nom"].as_str()?);
    for (rang, note) in notes["liste"].as_array()?.iter().enumerate() {
        dites.push('\n');
        dites.push_str(&ligne(rang + 1, note));
    }
    Some(dites)
}

#[cfg(test)]
mod essais {
    use super::*;

    fn message(notes: Value) -> Value {
        json!({"role": "user", "content": "Voilà.", "notes": notes})
    }

    #[test]
    fn les_notes_d_un_message_se_gardent_et_se_lisent_en_lignes_courtes() {
        let long = "Une carte très longue ".repeat(10);
        let notes = json!({"numero": 3, "version": 2, "nom": "boulangerie.html", "liste": [
            {"ligne": 42, "balise": "h1", "texte": "Chez \"Lucie\"", "mots": "plus\n grand"},
            {"ligne": 50, "balise": "div", "rang": 2, "texte": long, "mots": "en vert", "x": 0.3, "y": 0.601, "autre": 1},
        ]});
        let garde_ = garde(&message(notes.clone())).unwrap();
        assert_eq!(garde_["liste"][1]["texte"].as_str().unwrap().chars().count(), TEXTE_MAX);
        assert!(garde_["liste"][1].get("autre").is_none());
        assert_eq!(
            texte(&message(notes)).unwrap(),
            format!(
                "Notes the user left on boulangerie.html (version 2):\n1. line 42, <h1> \"Chez 'Lucie'\": plus grand\n\
                 2. line 50, #2 <div> \"{}\", at 30% from the left, 60% from the top: en vert",
                long.chars().take(TEXTE_MAX).collect::<String>()
            )
        );
        // Sans mots, sans place, ou dite par Axolithe : rien.
        for faux in [
            json!({"nom": "a.html", "liste": [{"ligne": 1, "balise": "p", "mots": " "}]}),
            json!({"nom": "a.html", "liste": [{"ligne": 0, "balise": "p", "mots": "x"}]}),
            json!({"nom": "a.html", "liste": [{"ligne": 1, "balise": "p><x", "mots": "x"}]}),
            json!({"nom": "", "liste": [{"ligne": 1, "balise": "p", "mots": "x"}]}),
            json!({"nom": "a.html", "liste": []}),
            json!("tout"),
        ] {
            assert_eq!(garde(&message(faux.clone())), None, "{faux}");
        }
        let interne = json!({"role": "user", "internal": true, "content": "avis", "notes": {"nom": "a.html", "liste": [{"ligne": 1, "balise": "p", "mots": "x"}]}});
        assert_eq!(texte(&interne), None);
    }
}
