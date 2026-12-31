//! L'accord donné à une licence à conditions : sa date, et l'empreinte du texte qui a été montré. Il vaut pour tout ce qui est sous
//! cette licence (une autre version ne la redemande pas) ; le texte changé, il est redemandé.

use serde_json::{Map, Value, json};

use crate::sources::Licence;
use crate::workflows::regles::sha256;

/// Ce que l'utilisateur a eu sous les yeux.
fn empreinte(licence: &Licence) -> String {
    sha256(&format!("{}\n{}\n{}", licence.name, licence.url, licence.limits))
}

/// Cette licence a été acceptée, telle qu'elle est écrite aujourd'hui.
pub fn donne(gardes: &Value, licence: &Licence) -> bool {
    gardes
        .get(&licence.name)
        .and_then(|garde| garde.get("text"))
        .and_then(Value::as_str)
        .is_some_and(|texte| texte == empreinte(licence))
}

/// Les accords à garder, `licences` acceptées à l'instant `date`.
pub fn avec(gardes: Option<&Value>, licences: &[Licence], date: &str) -> Value {
    let mut tous: Map<String, Value> = gardes.and_then(Value::as_object).cloned().unwrap_or_default();
    for licence in licences {
        tous.insert(
            licence.name.clone(),
            json!({ "at": date, "text": empreinte(licence), "url": licence.url }),
        );
    }
    Value::Object(tous)
}

#[cfg(test)]
mod essais {
    use super::*;

    fn licence(nom: &str, limites: &str) -> Licence {
        Licence {
            name: nom.into(),
            url: "https://exemple.fr/licence".into(),
            limits: limites.into(),
            restricted: true,
            accepted: false,
        }
    }

    #[test]
    fn un_accord_vaut_pour_sa_licence_et_se_redemande_quand_son_texte_change() {
        let (une, autre) = (licence("Une", "Dix au plus."), licence("Autre", "Dix au plus."));
        let gardes = avec(None, std::slice::from_ref(&une), "2026-12-31T04:00:00.000Z");
        assert!(donne(&gardes, &une) && !donne(&gardes, &autre));
        assert_eq!(gardes["Une"]["at"], "2026-12-31T04:00:00.000Z");
        // Le texte montré n'est plus celui qui a été lu.
        assert!(!donne(&gardes, &licence("Une", "Cinq au plus.")));
        // Une de plus ne retire pas la première.
        let gardes = avec(Some(&gardes), std::slice::from_ref(&autre), "2027-01-01T00:00:00.000Z");
        assert!(donne(&gardes, &une) && donne(&gardes, &autre));
    }
}
