//! Où en est une création, lu de sa vue (`toolJob`, `/api/tools/job`) : les mots qu'elle écrit, et la part faite d'une
//! création qu'on arrête. Ici parce que la base la lit ; la création écrit ces mots.

use serde_json::Value;

/// Les états d'une création où elle ne crée plus (`state`).
pub const RENDU: &str = "releasing";
pub const RELANCE: &str = "restarting";
pub const FAITE: &str = "done";
pub const ECHOUEE: &str = "error";
pub const ARRETEE: &str = "cancelled";
/// La phase où rien n'est encore créé (`phase`).
pub const CHARGEMENT: &str = "chargement";

/// La part à retenir d'une création qu'on arrête, lue de `status` : celle qu'elle dit depuis son arrêt (`part`), sinon
/// celle de la création elle-même. Le chargement, la carte rendue, le modèle de chat relancé et la fin ne comptent pas.
pub fn part_faite(vue: &Value) -> Option<f64> {
    let apres = [RENDU, RELANCE, FAITE, ECHOUEE, ARRETEE]
        .iter()
        .any(|etat| vue["state"] == *etat);
    let en_creation = !apres && vue["phase"] != CHARGEMENT;
    vue["part"]
        .as_f64()
        .or_else(|| vue["fraction"].as_f64().filter(|_| en_creation))
}

#[cfg(test)]
mod essais {
    use super::*;
    use serde_json::json;

    #[test]
    fn la_part_retenue_est_celle_de_la_creation_pas_de_l_arret_ni_de_la_relance() {
        let vue = |state: &str, phase: &str| json!({ "state": state, "phase": phase, "fraction": 0.97 });
        assert_eq!(part_faite(&vue("generating", "creation")), Some(0.97));
        for (state, phase) in [
            ("unloading", "chargement"),
            ("generating", "chargement"),
            ("releasing", "fin"),
            ("restarting", "fin"),
        ] {
            assert_eq!(part_faite(&vue(state, phase)), None, "{state} {phase}");
        }
        // Finie, seule compte celle de l'instant où on l'a arrêtée.
        let mut finie = vue("cancelled", "fin");
        assert_eq!(part_faite(&finie), None);
        finie["part"] = json!(0.42);
        assert_eq!(part_faite(&finie), Some(0.42));
    }
}
