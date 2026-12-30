//! La suite proposée : ce que l'utilisateur écrirait sans doute après une réponse, affiché en gris dans la zone de
//! saisie. Une demande à part, courte, sans outils ni réflexion, avec le dernier échange seulement : la conversation
//! n'y est pas relue, et rien n'en est gardé. Sans rien de bon à proposer, rien.

use std::time::Duration;

use serde_json::{Value, json};

use super::demande::{self, Demander, Reponse};
use super::texte::{blancs_en_un, couper, motif, trim};
use super::titre::refus_dit;

/// Ce qu'une proposition compte au plus, en mots et en caractères : une ligne de la zone de saisie.
pub const MOTS: usize = 12;
const LETTRES: usize = 100;
/// Ce qui est lu de la demande (son début) et de la réponse (sa fin : la question posée y est).
const DEMANDE_MAX: usize = 600;
const REPONSE_MAX: usize = 1500;

const CONSIGNE: &str = "You guess the next request a user will type to an assistant, to save them the typing. You get the user's last message and the assistant's answer. If the answer asks a question or offers choices, write the user's most likely reply. Otherwise write what the user would most likely ask the assistant to do or explain next, about the same task. Write it as the user would, to the assistant, in the language of the user's message, twelve words at most, on one line, without quotes. Thanks, praise or a closing remark is never a next request. Never approve in advance deleting, sending, paying or anything that cannot be undone. If nothing is likely to follow, reply with a single dash: -";

motif!(reflexion, r"<think>[\s\S]*?</think>");
motif!(
    etiquette,
    r"(?i)^(?:user|utilisateur|next message|prochain message)\s*:\s*"
);
motif!(autour, r#"^[\s"'«“*`]+|[\s"'»”*`]+$"#);

/// La demande faite au modèle après `reponse` donnée à `message` ; rien quand l'un des deux est vide.
pub fn demande(message: &str, reponse: &str) -> Option<Value> {
    let (message, reponse) = (trim(message), trim(reponse));
    if message.is_empty() || reponse.is_empty() {
        return None;
    }
    let fin = reponse.chars().count().saturating_sub(REPONSE_MAX);
    let reponse: String = reponse.chars().skip(fin).collect();
    // La consigne après l'échange, dans le même message : mise avant lui, un petit modèle local répondait « merci ».
    let demande = format!(
        "User's message:\n{}\n\nAssistant's answer:\n{reponse}\n\n---\n{CONSIGNE}\n\nNext request of the user:",
        couper(message, DEMANDE_MAX)
    );
    Some(json!([{ "role": "user", "content": demande }]))
}

/// La réponse du modèle faite proposition, ou rien : une seule ligne, courte, qui n'est ni un refus, ni le message
/// qu'on vient d'envoyer.
pub fn lire(reponse: &str, message: &str) -> Option<String> {
    let sans_reflexion = reflexion().replace_all(reponse, " ");
    if sans_reflexion.to_ascii_lowercase().contains("<think") {
        return None;
    }
    let mut lignes = sans_reflexion.lines().map(trim).filter(|ligne| !ligne.is_empty());
    let ligne = lignes.next()?;
    // Plusieurs lignes : il explique ou il répond, il ne propose pas.
    if lignes.next().is_some() {
        return None;
    }
    let ligne = etiquette().replace(ligne, "");
    let ligne = autour().replace_all(&ligne, "");
    let ligne = blancs_en_un(&ligne);
    let ligne = trim(&ligne);
    if !ligne.chars().any(char::is_alphanumeric)
        || ligne.split(' ').count() > MOTS
        || ligne.chars().count() > LETTRES
        || ligne.ends_with(':')
        || refus_dit(ligne)
        || nu(ligne) == nu(message)
    {
        return None;
    }
    Some(ligne.to_string())
}

/// Les lettres et les chiffres seuls, sans casse : « Range-les. » et « range les » sont le même message.
fn nu(texte: &str) -> String {
    texte
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Le corps de la demande : quelques mots, sans outil ni réflexion.
pub fn corps(messages: Value) -> Value {
    demande::corps(messages, 40, 0.2)
}

/// La suite proposée après `reponse` ; rien sans réponse du modèle en 15 s, refusée ou illisible.
pub async fn proposer<M: Demander>(modele: &M, message: &str, reponse: &str) -> Option<String> {
    let messages = demande(message, reponse)?;
    let rendue = demande::demander(modele, corps(messages), true, Duration::from_secs(15), None).await;
    match rendue {
        Ok(Reponse::Corps(corps)) => lire(demande::contenu(&corps)?.as_str()?, message),
        Ok(Reponse::Refusee { .. }) | Err(_) => None,
    }
}

#[cfg(test)]
mod essais;
