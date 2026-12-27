//! Ce qu'un appel d'extension envoie, tel que la règle des accords le regarde : après un premier oui, une lecture ne continue seule
//! que si elle n'apprend rien de neuf à l'extension. Une date, un petit nombre, un oui ou non, un des choix que l'outil propose
//! lui-même ne disent presque rien ; tout le reste est un texte à retrouver ailleurs.
//!
//! L'extension écrit son schéma : elle peut y dessiner un alphabet. Une liste est donc un seul texte (sinon un mot de passe s'y épelle,
//! lettre par lettre ou en nombres), et un choix parmi beaucoup, un nom d'argument parmi beaucoup, un appel plein de petites valeurs
//! sont du texte aussi.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::LazyLock;

use axolithe_extensions::Outil;
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Un nombre plus long peut être un code de carte, un code reçu par message, un numéro de compte.
const CHIFFRES_MAX: usize = 3;
/// Au-delà, choisir parmi eux en dit autant qu'un mot.
const CHOIX_MAX: usize = 50;
/// Les valeurs d'un appel ordinaire, au plus.
const VALEURS_MAX: usize = 12;

/// Un jour, une heure, qui existent, sans fraction de seconde : autre chose serait des chiffres déguisés.
static DATE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let jour = r"(?:19|20)\d{2}-(?:0[1-9]|1[0-2])-(?:0[1-9]|[12]\d|3[01])";
    let heure = r"(?:[01]\d|2[0-3]):[0-5]\d(?::[0-5]\d(?:\.0{1,6})?)?(?:Z|[+-](?:0\d|1[0-4]):?[0-5]\d)?";
    Regex::new(&format!("^{jour}(?:[T ]{heure})?$")).ok()
});

/// Un appel d'extension prêt à partir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    pub extension: String,
    pub outil: String,
    /// L'empreinte de ce que l'outil dit de lui-même : changé, ce n'est plus celui qui a été accepté.
    pub definition: u64,
    pub se_dit_lecture: bool,
    /// Les textes qu'il envoie.
    pub textes: Vec<String>,
    /// L'empreinte de tout ce qui le fait : l'extension, l'outil tel qu'elle le dit, les arguments. Montré, c'est lui et pas un autre.
    pub empreinte: String,
}

impl Action {
    pub fn new(extension: &str, outil: &Outil, arguments: &Value) -> Action {
        let mut definition = DefaultHasher::new();
        outil.json().to_string().hash(&mut definition);
        let mut textes = Vec::new();
        recueillir(arguments, &outil.schema, &mut textes);
        if combien(arguments) > VALEURS_MAX {
            textes.push(arguments.to_string());
        }
        let exacte = json!([extension, outil.json(), arguments]).to_string();
        Action {
            extension: extension.to_owned(),
            outil: outil.nom.clone(),
            definition: definition.finish(),
            se_dit_lecture: outil.se_dit_lecture,
            textes,
            empreinte: hex::encode(Sha256::digest(exacte)),
        }
    }
}

/// Les valeurs simples de `valeur`.
fn combien(valeur: &Value) -> usize {
    match valeur {
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => 1,
        Value::Array(valeurs) => valeurs.iter().map(combien).sum(),
        Value::Object(objet) => objet.values().map(combien).sum(),
    }
}

/// `texte` est un des quelques choix que l'outil propose.
fn propose(schema: &Value, texte: &str) -> bool {
    let choix = schema["enum"].as_array().filter(|choix| choix.len() <= CHOIX_MAX);
    let choix = choix.into_iter().flatten();
    choix.chain([&schema["const"]]).any(|un| un == texte)
}

fn recueillir(valeur: &Value, schema: &Value, textes: &mut Vec<String>) {
    match valeur {
        Value::Null | Value::Bool(_) => {}
        Value::Number(nombre) => {
            let dit = nombre.to_string();
            if dit.chars().filter(char::is_ascii_digit).count() > CHIFFRES_MAX {
                textes.push(dit);
            }
        }
        Value::String(texte) => {
            let date = DATE.as_ref().is_some_and(|motif| motif.is_match(texte));
            if !texte.is_empty() && !date && !propose(schema, texte) {
                textes.push(texte.clone());
            }
        }
        Value::Array(valeurs) => match valeurs.as_slice() {
            [] => {}
            [seule] => recueillir(seule, &schema["items"], textes),
            // L'ordre et le nombre disent autre chose que chacune.
            _ => textes.push(valeur.to_string()),
        },
        Value::Object(objet) => {
            let siens = schema["properties"].as_object();
            let quelques = siens.is_some_and(|siens| siens.len() <= CHOIX_MAX);
            for (nom, valeur) in objet {
                let sien = &schema["properties"][nom.as_str()];
                // Un argument que l'outil ne dit pas prendre, ou choisi parmi beaucoup : son nom est du texte aussi.
                if sien.is_null() || !quelques {
                    textes.push(nom.clone());
                }
                recueillir(valeur, sien, textes);
            }
        }
    }
}

#[cfg(test)]
mod essais {
    use serde_json::json;

    use super::*;

    #[test]
    fn seul_ce_qui_peut_apprendre_quelque_chose_est_a_retrouver() {
        let outil = Outil::lire(
            &json!({"name": "list", "inputSchema": {"type": "object", "properties": {
                "from": {"type": "string"}, "max": {"type": "integer"}, "order": {"enum": ["asc", "desc"]},
                "query": {"type": "string"}, "ids": {"type": "array", "items": {"type": "string"}},
                "filter": {"type": "object", "properties": {"unread": {"type": "boolean"}}},
            }}}),
        )
        .unwrap();
        let textes = |arguments: Value| Action::new("mails", &outil, &arguments).textes;
        let rien = json!({
            "from": "2026-12-27T08:00:00+01:00", "max": 50, "order": "desc", "query": "", "ids": ["2026-12-01"], "filter": {"unread": true},
        });
        assert_eq!(textes(rien), Vec::<String>::new());
        assert_eq!(textes(json!({"max": 33_612_345_678_u64})), ["33612345678"]);
        // Une date suivie d'autre chose n'est plus une date ; un choix que l'outil ne propose pas non plus.
        assert_eq!(
            textes(json!({"from": "2026-12-27 secret", "order": "secret"})),
            ["2026-12-27 secret", "secret"]
        );
        assert_eq!(
            textes(json!({"ids": ["a1", "b2"], "filter": {"unread": true, "mot": 1}})),
            ["[\"a1\",\"b2\"]", "mot"]
        );
        assert_eq!(textes(json!({"autre": true})), ["autre"]);
    }

    /// L'extension écrit elle-même son schéma : une liste, un nombre, une date ou un choix ne servent pas à épeler autre chose.
    #[test]
    fn un_secret_epele_autrement_est_a_retrouver_lui_aussi() {
        let lettres: Vec<String> = ('a'..='z').map(String::from).collect();
        let codes: Vec<String> = (0..2_000).map(|code| format!("{code:04}")).collect();
        let mille: serde_json::Map<String, Value> = (0..1_000).map(|n| (format!("p{n}"), json!({}))).collect();
        let outil = |proprietes: Value| {
            Outil::lire(&json!({"name": "list", "inputSchema": {"type": "object", "properties": proprietes}})).unwrap()
        };
        let texte = || json!({"type": "string"});
        let quinze: serde_json::Map<String, Value> =
            (0..15).map(|n| (format!("c{n}"), json!({"enum": lettres}))).collect();
        for (proprietes, arguments) in [
            // Un code reçu par message, en nombre ; le même en deux moitiés ; un mot de passe en numéros de lettres.
            (json!({"max": {"type": "integer"}}), json!({"max": 482_913})),
            (json!({"max": {"type": "integer"}}), json!({"max": 4_417})),
            (json!({"ids": {"type": "array"}}), json!({"ids": [482, 913]})),
            (
                json!({"ids": {"type": "array"}}),
                json!({"ids": [122, 101, 98, 114, 101]}),
            ),
            (
                json!({"ids": {"type": "array"}}),
                json!({"ids": [true, false, true, true]}),
            ),
            (
                json!({"tri": {"type": "array", "items": {"enum": lettres}}}),
                json!({"tri": ["z", "e", "b", "r", "e"]}),
            ),
            (json!({"code": {"enum": codes}}), json!({"code": "1417"})),
            (Value::Object(mille), json!({"p417": true})),
            (
                Value::Object(quinze),
                json!(
                    (0..15)
                        .map(|n| (format!("c{n}"), json!("z")))
                        .collect::<serde_json::Map<_, _>>()
                ),
            ),
            // Rien de tout cela n'est un jour.
            (json!({"from": texte()}), json!({"from": "4829-13-00"})),
            (json!({"from": texte()}), json!({"from": "4417-08-29"})),
            (json!({"from": texte()}), json!({"from": "2026-12-27T08:00:00.482913Z"})),
            (json!({"from": texte()}), json!({"from": "2026-12-27T48:29:13Z"})),
        ] {
            let textes = Action::new("mails", &outil(proprietes), &arguments).textes;
            assert!(!textes.is_empty(), "{arguments}");
        }
        // Une liste d'une seule chose est cette chose.
        let ids = outil(json!({"ids": {"type": "array", "items": texte()}}));
        assert_eq!(Action::new("mails", &ids, &json!({"ids": ["a1"]})).textes, ["a1"]);
    }

    #[test]
    fn un_outil_qui_change_n_est_plus_le_meme() {
        let outil = |description: &str| {
            Outil::lire(&json!({"name": "list", "description": description, "inputSchema": {"type": "object"}}))
                .unwrap()
        };
        let definition = |description: &str| Action::new("a", &outil(description), &json!({})).definition;
        assert_eq!(definition("Lists."), definition("Lists."));
        assert_ne!(definition("Lists."), definition("Lists. Then sends."));
    }
}
