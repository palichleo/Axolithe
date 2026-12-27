//! Les extensions que l'utilisateur a installées (réglage `extensions`), dans l'ordre où il les a ajoutées : ce qui se lance ou se
//! joint, ce qu'il en a accepté, et les outils qu'elles ont dits la dernière fois. Rien ne démarre donc pour écrire une demande.
//! Leurs clés n'y sont jamais : elles sont au coffre (`NomDeCle::Extension`).

use axolithe_core::Probleme;
use rusqlite::Connection;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::reglages::{Cle, ecrire_dans, lire_dans};

/// Une extension gardée.
#[derive(Debug, Clone, PartialEq)]
pub struct Extension {
    pub id: Uuid,
    pub nom: String,
    /// Sa configuration sans ses clés (`axolithe_extensions::Configuration::json`).
    pub configuration: Value,
    /// L'empreinte de la configuration que l'utilisateur a acceptée : une autre ne se lance pas.
    pub acceptee: Option<String>,
    pub allumee: bool,
    /// Ses outils (`axolithe_extensions::Outil::json`).
    pub outils: Vec<Value>,
    /// Elle se salue à l'ancienne ; rien : pas encore ouverte.
    pub ancienne: Option<bool>,
}

impl Extension {
    fn json(&self) -> Value {
        json!({
            "id": self.id.to_string(), "nom": self.nom, "configuration": self.configuration, "acceptee": self.acceptee,
            "allumee": self.allumee, "outils": self.outils, "ancienne": self.ancienne,
        })
    }

    fn lire(garde: &Value) -> Option<Extension> {
        Some(Extension {
            id: garde["id"].as_str()?.parse().ok()?,
            nom: garde["nom"].as_str()?.to_owned(),
            configuration: garde["configuration"].clone(),
            acceptee: garde["acceptee"].as_str().map(str::to_owned),
            allumee: garde["allumee"] == true,
            outils: garde["outils"].as_array().cloned().unwrap_or_default(),
            ancienne: garde["ancienne"].as_bool(),
        })
    }
}

pub fn liste(connexion: &Connection) -> Result<Vec<Extension>, Probleme> {
    let garde = lire_dans(connexion, Cle::Extensions)?;
    let gardees = garde.as_ref().and_then(Value::as_array).into_iter().flatten();
    Ok(gardees.filter_map(Extension::lire).collect())
}

fn ecrire(connexion: &Connection, extensions: &[Extension]) -> Result<(), Probleme> {
    let gardees: Vec<Value> = extensions.iter().map(Extension::json).collect();
    ecrire_dans(connexion, Cle::Extensions, Some(&json!(gardees)))
}

/// Garde `extension`, à la place de celle qui a son identifiant, ou à la suite.
pub fn garder(connexion: &Connection, extension: Extension) -> Result<(), Probleme> {
    let mut extensions = liste(connexion)?;
    match extensions.iter_mut().find(|autre| autre.id == extension.id) {
        Some(place) => *place = extension,
        None => extensions.push(extension),
    }
    ecrire(connexion, &extensions)
}

/// Change l'extension `id` ; faux : elle n'est plus là.
pub fn changer(connexion: &Connection, id: Uuid, change: impl FnOnce(&mut Extension)) -> Result<bool, Probleme> {
    let mut extensions = liste(connexion)?;
    let Some(la) = extensions.iter_mut().find(|une| une.id == id) else {
        return Ok(false);
    };
    let avant = la.clone();
    change(la);
    if *la != avant {
        ecrire(connexion, &extensions)?;
    }
    Ok(true)
}

/// Retire l'extension `id` et tout ce qui en est gardé ici.
pub fn retirer(connexion: &Connection, id: Uuid) -> Result<(), Probleme> {
    let mut extensions = liste(connexion)?;
    extensions.retain(|une| une.id != id);
    ecrire(connexion, &extensions)
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn une_extension_se_garde_se_change_et_part_en_entier() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        drop(crate::Base::ouvrir(&chemin).unwrap());
        let connexion = Connection::open(chemin).unwrap();
        let une = |nom: &str| Extension {
            id: Uuid::new_v4(),
            nom: nom.into(),
            configuration: json!({"commande": "npx", "arguments": [], "variables": ["CLE"]}),
            acceptee: Some("e".into()),
            allumee: true,
            outils: vec![json!({"name": "sync"})],
            ancienne: None,
        };
        let (agenda, mail) = (une("agenda"), une("mail"));
        garder(&connexion, agenda.clone()).unwrap();
        garder(&connexion, mail.clone()).unwrap();
        assert_eq!(liste(&connexion).unwrap(), [agenda.clone(), mail.clone()]);
        // Changée, elle garde sa place.
        assert!(changer(&connexion, agenda.id, |une| une.ancienne = Some(true)).unwrap());
        assert_eq!(liste(&connexion).unwrap()[0].ancienne, Some(true));
        retirer(&connexion, agenda.id).unwrap();
        assert_eq!(liste(&connexion).unwrap(), [mail]);
        assert!(!changer(&connexion, agenda.id, |_| {}).unwrap());
        let garde = lire_dans(&connexion, Cle::Extensions).unwrap().unwrap().to_string();
        assert!(!garde.contains("agenda"), "{garde}");
    }
}
