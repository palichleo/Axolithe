//! Ce que l'écran montre qu'une extension lance : sa commande, mot pour mot, une valeur qui vient du coffre dite cachée à sa place.

use axolithe_core::Code;
use axolithe_core::textes::texte;
use axolithe_extensions::configuration::remplacer;
use serde_json::Value;

/// Un texte de la commande tel qu'il se lit sans doute possible : entre guillemets s'il a un blanc, ou s'il est vide.
pub(super) fn cite(mot: &str) -> String {
    if mot.is_empty() || mot.contains(|c: char| c.is_whitespace() || c == '"') {
        return Value::from(mot).to_string();
    }
    mot.to_owned()
}

/// `mot`, ce qui y viendra du coffre dit caché : ce qui se lance ne passe pas pour ce qui se lit.
pub(super) fn sans_ses_valeurs(mot: &str, gardee: &Value) -> String {
    let cachee = |nom: &str| {
        let siennes = gardee["variables"].as_array();
        siennes.is_some_and(|siennes| siennes.iter().any(|sienne| sienne == nom))
    };
    let montre = remplacer(mot, |nom, defaut| {
        Ok(match (cachee(nom), defaut) {
            (true, _) => texte(Code::ExtensionValeurCachee, &[("nom", nom.to_owned())]),
            (false, Some(defaut)) => defaut.to_owned(),
            // Elle ne partira pas : il lui manque cette valeur.
            (false, None) => format!("${{{nom}}}"),
        })
    });
    montre.unwrap_or_else(|_| mot.to_owned())
}
