//! Le modèle d'une création du Chat est le choix de l'application (`axolithe_agent::regle`), sauf si l'utilisateur en nomme un.
//! Le modèle de chat en nomme un quand même : pour « une vidéo de 8 secondes d'un renard », il passait MiniMax H3 Omni (son essai
//! réel du 28/11), bien que son outil dise « quand l'utilisateur le nomme ». L'application regarde donc elle-même : un workflow que
//! les messages de l'utilisateur ne nomment pas est retiré de l'appel, qui est routé comme si aucun n'était passé.

use axolithe_agent::directeur::{nom_d_appel_cloud, noms_d_appel};
use axolithe_core::json::{self, ecrire};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

/// Lettres et chiffres seuls, sans accents ni casse : « Modèle V2 » et « modele-v2 » sont le même.
fn simple(texte: &str) -> String {
    texte
        .nfd()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .collect::<String>()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect()
}

/// Les mots d'un message de l'utilisateur, sans ses images.
fn mots_de(contenu: Option<&Value>) -> String {
    match contenu {
        Some(Value::String(texte)) => texte.clone(),
        Some(Value::Array(parties)) => parties
            .iter()
            .filter(|partie| partie.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|partie| partie.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        Some(_) | None => String::new(),
    }
}

fn mot_ascii(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit()
}

/// `(^|[^a-z0-9])mot([^a-z0-9]|$)` : `mot` seul, comme un mot à lui.
fn mot_seul(texte: &str, mot: &str) -> bool {
    texte.match_indices(mot).any(|(debut, _)| {
        let avant = texte[..debut].chars().next_back();
        let apres = texte[debut + mot.len()..].chars().next();
        !avant.is_some_and(mot_ascii) && !apres.is_some_and(mot_ascii)
    })
}

/// Ce que l'utilisateur a écrit dans cette conversation nomme-t-il le modèle (`namesModel`) : un de ses noms entier,
/// quelle que soit son écriture (espaces et tirets), ou son premier mot quand c'est un nom à lui (cinq lettres au
/// moins ; plus court, comme un mot seul).
pub fn nomme(messages: &Value, noms: &[&str]) -> bool {
    let dit = messages
        .as_array()
        .map(|liste| {
            liste
                .iter()
                .filter(|m| axolithe_store::messages::ecrit_par_l_utilisateur(m))
                .map(|m| mots_de(m.get("content")))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    let joint = simple(&dit);
    let bas = dit.to_lowercase();
    noms.iter().filter(|nom| !nom.is_empty()).any(|nom| {
        let entier = simple(nom);
        if entier.len() >= 3 && joint.contains(&entier) {
            return true;
        }
        let premier = simple(
            json::sans_espaces_autour(nom)
                .split(json::espace)
                .next()
                .unwrap_or_default(),
        );
        (premier.len() >= 5 && joint.contains(&premier)) || (premier.len() >= 3 && mot_seul(&bas, &premier))
    })
}

/// Les arguments d'un appel (leur texte) sans le workflow que l'utilisateur n'a pas nommé (`withoutUnnamedWorkflow`). `entrees` : la
/// table des modèles (`axolithe_agent::table`). Tout le reste revient tel quel, un nom inconnu compris : le routeur le refuse.
pub fn sans_workflow_non_nomme(texte: &str, messages: &Value, entrees: &[Value]) -> String {
    let Ok(Value::Object(mut arguments)) = json::lire(texte.as_bytes()).map(json::normaliser) else {
        return texte.to_string();
    };
    let Some(dit) = arguments.get("workflow").and_then(Value::as_str) else {
        return texte.to_string();
    };
    let passe = entrees.iter().find(|entree| {
        [entree.get("id"), entree.get("name")].contains(&Some(&Value::from(dit)))
            || nom_d_appel_cloud(entree, entrees) == dit
    });
    let Some(passe) = passe else {
        return texte.to_string();
    };
    let noms = noms_d_appel(passe);
    if nomme(messages, &noms.iter().map(String::as_str).collect::<Vec<_>>()) {
        return texte.to_string();
    }
    arguments.shift_remove("workflow");
    ecrire(&Value::Object(arguments))
}

#[cfg(test)]
mod essais {
    use serde_json::json;

    use super::*;

    fn modeles() -> Vec<Value> {
        [
            ("ltx-id", "LTX 2.5", "ltx25"),
            ("h3-id", "MiniMax H3 Omni", "minimax_h3"),
            ("pi-id", "pi H3", "pi_h3"),
            ("wan-id", "Wan 2.2", "wan22"),
            ("sfx-id", "Bruitages (MOSS-SoundEffect v2)", "moss_sfx"),
        ]
        .map(|(id, nom, famille)| json!({ "id": id, "name": nom, "family": famille, "where": "local" }))
        .into()
    }

    fn utilisateur(contenu: &str) -> Value {
        json!([{ "role": "user", "content": contenu }])
    }

    fn arguments(plus: Value) -> String {
        let mut base = json!({ "prompt": "A fox runs in the snow.", "duration": 8 });
        for (cle, valeur) in plus.as_object().unwrap() {
            base[cle] = valeur.clone();
        }
        ecrire(&base)
    }

    fn laisse(demande: &str, plus: Value) -> Value {
        serde_json::from_str(&sans_workflow_non_nomme(
            &arguments(plus),
            &utilisateur(demande),
            &modeles(),
        ))
        .unwrap()
    }

    #[test]
    fn un_workflow_que_l_utilisateur_n_a_pas_nomme_est_retire() {
        assert_eq!(
            laisse(
                "Fais-moi une vidéo de 8 secondes d’un renard qui court dans la neige.",
                json!({ "workflow": "h3-id" })
            ),
            json!({ "prompt": "A fox runs in the snow.", "duration": 8 })
        );
        assert!(
            laisse("Une vidéo d’un renard.", json!({ "workflow": "MiniMax H3 Omni" }))
                .get("workflow")
                .is_none()
        );
        assert!(
            laisse("Prolonge-la.", json!({ "workflow": "ltx-id", "source": { "take": 3 } }))
                .get("workflow")
                .is_none()
        );
    }

    #[test]
    fn un_workflow_que_l_utilisateur_nomme_est_garde() {
        for demande in [
            "Fais une vidéo d’un renard avec MiniMax H3.",
            "une vidéo d’un renard, avec minimax-h3 omni",
            "Utilise Minimax pour cette vidéo.",
            "avec MINIMAXH3 stp",
        ] {
            assert_eq!(
                laisse(demande, json!({ "workflow": "h3-id" }))["workflow"],
                "h3-id",
                "{demande}"
            );
        }
        assert_eq!(
            laisse("Fais-la avec Wan 2.2.", json!({ "workflow": "wan-id" }))["workflow"],
            "wan-id"
        );
        assert_eq!(
            laisse("fais la avec wan", json!({ "workflow": "wan-id" }))["workflow"],
            "wan-id"
        );
        assert_eq!(
            laisse("Essaie avec pi H3.", json!({ "workflow": "pi-id" }))["workflow"],
            "pi-id"
        );
        assert_eq!(
            laisse("avec LTX-2.5", json!({ "workflow": "ltx-id" }))["workflow"],
            "ltx-id"
        );
        let avant = json!([
            { "role": "user", "content": "Pour les vidéos, prends MiniMax H3." },
            { "role": "assistant", "content": "D’accord." },
            { "role": "user", "content": [{ "type": "text", "text": "Une vidéo d’un renard." }] }
        ]);
        let garde = sans_workflow_non_nomme(&arguments(json!({ "workflow": "h3-id" })), &avant, &modeles());
        assert_eq!(serde_json::from_str::<Value>(&garde).unwrap()["workflow"], "h3-id");
    }

    /// Un son comme une vidéo : « bruitages » n'est pas le nom de son modèle.
    #[test]
    fn un_son_garde_le_modele_nomme_seulement() {
        let sfx = json!({ "workflow": "Bruitages (MOSS-SoundEffect v2)" });
        assert!(laisse("Des bruitages de pluie.", sfx.clone()).get("workflow").is_none());
        assert_eq!(
            laisse("La pluie, avec MOSS-SoundEffect.", sfx.clone())["workflow"],
            sfx["workflow"]
        );
    }

    #[test]
    fn un_mot_qui_ressemble_a_un_nom_ne_nomme_rien() {
        assert!(!nomme(
            &utilisateur("A swan on a lake, wanted in pixel art."),
            &["Wan 2.2", "pi H3"]
        ));
        assert!(
            laisse("Fais une vidéo avec LTX 2.5.", json!({ "workflow": "h3-id" }))
                .get("workflow")
                .is_none()
        );
        let dit = json!([
            { "role": "user", "content": "Une vidéo d’un renard." },
            { "role": "assistant", "content": "Un clip pour MiniMax H3 Omni." },
            { "role": "user", "internal": true, "content": "Référence : MiniMax H3." }
        ]);
        let laisse = sans_workflow_non_nomme(&arguments(json!({ "workflow": "h3-id" })), &dit, &modeles());
        assert!(
            serde_json::from_str::<Value>(&laisse)
                .unwrap()
                .get("workflow")
                .is_none()
        );
    }

    #[test]
    fn tout_le_reste_revient_tel_quel() {
        let pareil = |texte: &str| {
            assert_eq!(
                sans_workflow_non_nomme(texte, &utilisateur("Un renard."), &modeles()),
                texte
            );
        };
        pareil(&arguments(json!({})));
        pareil(&arguments(json!({ "workflow": "inconnu" })));
        pareil("{pas du JSON");
        pareil(&arguments(json!({ "workflow": 12 })));
    }
}
