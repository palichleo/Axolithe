//! « Fais une image d'un renard, puis raconte-moi une histoire » : la création faite, reste-t-il à écrire ? Une petite question à
//! part, à réponse forcée. Laissé à lui-même, un petit modèle annonce ce qu'il vient de créer, quoi qu'on lui demande de taire
//! (9B : muet une à quatre fois sur dix). Il dit ce qui reste en quelques mots : à « oui ou non », Qwen 4 se trompait vingt fois
//! sur soixante-huit, deux fois ainsi.
//! Ses mots ont été mesurés : ils ne changent pas sans mesure avant et après.

use serde_json::{Value, json};

use super::memoire::cacher;
use super::memoire::demande::{corps, ligne, un_objet};
use super::memoire::lire::objet_avec;

const CONSIGNE: &str = r#"A person wrote a message to an assistant. It made the {quoi} they asked for, and they see it.
In a few words, what else does their message ask the assistant to answer or write: a story, an explanation, a question, a translation, a file? Say "nothing" when the message only describes images or videos, even if they tell a story or contain words, and for what is already written to them.

Answer with this JSON only: {"else": "a poem about the cat"} or {"else": "nothing"}"#;
/// (La forme se dit même quand elle est imposée au moteur : sans elle, un modèle répondait à côté.)
/// Ce qu'il répond quand rien ne reste.
const RIEN: &str = "nothing";

/// Ce que la question lit du message, une fois ses collages cachés ; rien quand il ne dit rien.
pub fn demande(message: &Value) -> Option<String> {
    let dit = cacher::dernier_message(message);
    (!cacher::sans_les_caches(&dit).trim().is_empty()).then_some(dit)
}

/// La question. `quoi` : ce qui vient d'être fait ; `ecrits` : les mots du modèle depuis ce message ; `schema` : la forme de la
/// réponse est imposée au moteur (un modèle de cet ordinateur).
pub fn question(demande: &str, quoi: &str, ecrits: &[Value], schema: bool) -> Value {
    let ecrits: Vec<String> = ecrits.iter().map(cacher::d_avant).collect();
    let ecrits = match ecrits.join("\n") {
        rien if rien.trim().is_empty() => "(nothing)".to_string(),
        mots => mots,
    };
    let contenu = format!("<message>\n{demande}\n</message>\n\n<already_written>\n{ecrits}\n</already_written>");
    let forme = un_objet("else", json!({"else": ligne()}));
    corps(
        (&CONSIGNE.replace("{quoi}", quoi), r#"{"else": "nothing"}"#),
        &contenu,
        (120, 0.0),
        schema.then_some(forme),
    )
}

/// Il reste à écrire. Une réponse qui ne se lit pas : non, rien ne se montre.
pub fn oui(reponse: &str) -> bool {
    let dit = objet_avec(reponse, "else");
    let dit = dit
        .as_ref()
        .and_then(Value::as_str)
        .map(|dit| dit.trim().trim_end_matches('.'));
    dit.is_some_and(|dit| !dit.is_empty() && !dit.eq_ignore_ascii_case(RIEN))
}

/// Ce que le modèle lit alors, une fois : sa demande, citée, lui garde sa langue, et ce qui y reste.
pub fn a_faire(demande: &str, quoi: &str) -> String {
    format!(
        "<axolithe_interface>\nAdded by the interface, not by the user.\nThe user already sees this {quoi}. Their request was: \"{demande}\"\nIt also asks for something more than this {quoi}: do that now, and nothing else, in the language of the request. This time your text is shown: start directly with what they asked for, without a word about this {quoi}.\n</axolithe_interface>"
    )
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn la_question_dit_le_message_ce_qui_est_fait_et_ce_qui_est_ecrit() {
        let demande = demande(&json!({"role": "user", "content": "Un phare, puis son histoire"})).unwrap();
        let ecrit = [json!({"role": "assistant", "content": "Il était une fois."})];
        let corps = question(&demande, "video", &ecrit, true);
        let dit = corps["messages"].to_string();
        assert!(
            dit.contains("It made the video they asked for") && !dit.contains("{quoi}"),
            "{dit}"
        );
        assert!(
            dit.contains("Un phare, puis son histoire") && dit.contains("Il était une fois."),
            "{dit}"
        );
        assert_eq!(
            corps["response_format"]["json_schema"]["schema"]["properties"]["else"]["type"],
            "string"
        );
        // Un service en ligne ne connaît pas toujours les formes : l'exemple est dit.
        let en_ligne = question(&demande, "image", &[], false);
        assert!(en_ligne.get("response_format").is_none());
        assert!(en_ligne["messages"].to_string().contains("(nothing)"));
        assert!(a_faire(&demande, "image").contains("\"Un phare, puis son histoire\""));
        // Des images seules : il n'y a rien à demander.
        assert_eq!(
            super::demande(&json!({"role": "user", "content": [{"type": "image_url"}]})),
            None
        );
    }

    #[test]
    fn seul_un_oui_lisible_montre_des_mots() {
        assert!(oui(r#"{"else": "une histoire"}"#) && oui("```json\n{\"else\": \"a story\"}\n```"));
        for non in [
            r#"{"else": "Nothing."}"#,
            r#"{"else": ""}"#,
            r#"{"else": true}"#,
            "a story",
            "",
        ] {
            assert!(!oui(non), "{non}");
        }
    }
}
