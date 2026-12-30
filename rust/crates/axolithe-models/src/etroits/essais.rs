use serde_json::{Value, json};

use super::*;

fn forme(entete: &Map<String, Value>, nom: &str) -> Value {
    entete[nom]["shape"].clone()
}

#[test]
fn un_poids_serre_a_la_forme_de_sa_couche() {
    let entete = json!({
        "a.weight": { "dtype": "I8", "shape": [8, 128] },
        "a.weight_s_rel": { "dtype": "F8_E4M3", "shape": [8, 16] },
        "b.weight": { "dtype": "I8", "shape": [8, 192] },
        "b.weight_s_rel": { "dtype": "F8_E4M3", "shape": [8, 16] },
        "c.weight": { "dtype": "I8", "shape": [8, 256] },
    });
    let Value::Object(mut entete) = entete else {
        unreachable!()
    };
    deplier(&mut entete);
    for couche in ["a.weight", "b.weight", "c.weight"] {
        assert_eq!(forme(&entete, couche), json!([8, 256]), "{couche}");
    }
}
