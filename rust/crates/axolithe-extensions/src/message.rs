//! Les messages JSON-RPC 2.0 : ce qui s'écrit, ce qui se lit.

use serde_json::{Value, json};

use crate::Erreur;

/// La révision sans poignée de main qu'Axolithe parle.
pub(crate) const MODERNE: &str = "2026-07-28";
/// Celles qui en ont une, la plus récente d'abord : la première est proposée, les autres acceptées.
pub(crate) const ANCIENNES: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// « Unsupported protocol version » (2026-07-28).
pub(crate) const VERSION_INCONNUE: i64 = -32022;
/// Les erreurs que seule la spécification de 2026 définit : qui en répond une est de cette époque.
pub(crate) const MODERNES: std::ops::RangeInclusive<i64> = -32099..=-32020;

/// L'époque d'une extension : dite à chaque demande, ou une fois pour toutes par la poignée de main.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Epoque {
    Moderne,
    /// Avec la révision convenue.
    Ancienne(String),
}

/// Comment Axolithe se nomme.
pub(crate) fn nous() -> Value {
    json!({"name": "Axolithe", "version": env!("CARGO_PKG_VERSION")})
}

/// Les paramètres d'une demande moderne : sa version et les capacités du client (aucune) dans `_meta`.
pub(crate) fn a_la_moderne(mut parametres: Value) -> Value {
    let meta = &mut parametres["_meta"];
    meta["io.modelcontextprotocol/protocolVersion"] = json!(MODERNE);
    meta["io.modelcontextprotocol/clientInfo"] = nous();
    meta["io.modelcontextprotocol/clientCapabilities"] = json!({});
    parametres
}

pub(crate) fn demande(id: i64, methode: &str, parametres: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": methode, "params": parametres})
}

pub(crate) fn avis(methode: &str, parametres: Option<Value>) -> Value {
    let mut avis = json!({"jsonrpc": "2.0", "method": methode});
    if let Some(parametres) = parametres {
        avis["params"] = parametres;
    }
    avis
}

/// L'avis qui abandonne la demande `id`.
pub(crate) fn abandon(id: i64) -> Value {
    avis(
        "notifications/cancelled",
        Some(json!({"requestId": id, "reason": "The user or a time limit stopped it"})),
    )
}

/// Ce qu'on répond à une demande que l'extension nous fait (les anciennes seulement) : présent à `ping`, incapable du reste.
/// Axolithe n'annonce aucune capacité : une extension correcte ne demande rien d'autre.
pub(crate) fn reponse_a(id: &Value, methode: &str) -> Value {
    if methode == "ping" {
        return json!({"jsonrpc": "2.0", "id": id, "result": {}});
    }
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Not supported by this client"}})
}

/// L'erreur d'une réponse.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Refus {
    pub code: i64,
    pub message: String,
    pub donnees: Value,
}

impl From<Refus> for Erreur {
    fn from(refus: Refus) -> Self {
        Erreur::Protocole {
            code: refus.code,
            message: refus.message,
            partie: false,
        }
    }
}

/// Une demande qui finit par ce code n'a pas été faite : pas lue, inconnue, mal écrite (JSON-RPC), ou contre la règle du protocole. Tout
/// autre (« Internal error », un code à elle) a pu arriver en route.
pub(crate) fn refusee_d_avance(code: i64) -> bool {
    matches!(code, -32700 | -32602..=-32600) || MODERNES.contains(&code)
}

/// Un message reçu.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Recu {
    /// La réponse à la demande `id` ; rien : une erreur qui ne sait pas à quelle demande elle répond.
    Reponse {
        id: Option<i64>,
        resultat: Result<Value, Refus>,
    },
    /// Une demande que l'extension nous fait.
    Demande { id: Value, methode: String },
    /// Où en est la demande qui porte ce jeton (son `id`).
    Avancee(i64),
    /// Un avis dont on ne fait rien.
    Avis,
}

/// `message` lu ; rien si ce n'est pas du JSON-RPC.
pub(crate) fn lire(mut message: Value) -> Option<Recu> {
    if message["jsonrpc"] != "2.0" {
        return None;
    }
    if let Some(methode) = message["method"].as_str() {
        if let Some(id) = message.get("id") {
            return Some(Recu::Demande {
                id: id.clone(),
                methode: methode.to_owned(),
            });
        }
        if methode == "notifications/progress"
            && let Some(jeton) = message["params"]["progressToken"].as_i64()
        {
            return Some(Recu::Avancee(jeton));
        }
        return Some(Recu::Avis);
    }
    let id = message["id"].as_i64();
    if let Some(erreur) = message.get_mut("error") {
        let refus = Refus {
            code: erreur["code"].as_i64().unwrap_or(0),
            message: erreur["message"].as_str().unwrap_or("unknown error").to_owned(),
            donnees: erreur["data"].take(),
        };
        return Some(Recu::Reponse {
            id,
            resultat: Err(refus),
        });
    }
    let resultat = message.get_mut("result")?.take();
    Some(Recu::Reponse {
        id,
        resultat: Ok(resultat),
    })
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn chaque_sorte_de_message_se_reconnait() {
        let lu = |message: Value| lire(message);
        assert_eq!(
            lu(json!({"jsonrpc": "2.0", "id": 4, "result": {"a": 1}})),
            Some(Recu::Reponse {
                id: Some(4),
                resultat: Ok(json!({"a": 1}))
            })
        );
        assert_eq!(
            lu(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32000, "message": "non"}})),
            Some(Recu::Reponse {
                id: None,
                resultat: Err(Refus {
                    code: -32000,
                    message: "non".into(),
                    donnees: Value::Null
                })
            })
        );
        assert_eq!(
            lu(json!({"jsonrpc": "2.0", "id": "s", "method": "ping"})),
            Some(Recu::Demande {
                id: json!("s"),
                methode: "ping".into()
            })
        );
        assert_eq!(
            lu(json!({"jsonrpc": "2.0", "method": "notifications/progress", "params": {"progressToken": 7}})),
            Some(Recu::Avancee(7))
        );
        assert_eq!(
            lu(json!({"jsonrpc": "2.0", "method": "notifications/message"})),
            Some(Recu::Avis)
        );
        for rien in [
            json!([]),
            json!("texte"),
            json!({"id": 1, "result": {}}),
            json!({"jsonrpc": "2.0", "id": 1}),
        ] {
            assert_eq!(lu(rien.clone()), None, "{rien}");
        }
    }

    #[test]
    fn une_demande_moderne_garde_ce_que_ses_parametres_disaient_deja() {
        let dite = a_la_moderne(json!({"name": "echo", "_meta": {"progressToken": 3}}));
        assert_eq!(dite["name"], "echo");
        assert_eq!(dite["_meta"]["progressToken"], 3);
        assert_eq!(dite["_meta"]["io.modelcontextprotocol/protocolVersion"], MODERNE);
        assert_eq!(dite["_meta"]["io.modelcontextprotocol/clientCapabilities"], json!({}));
    }
}
