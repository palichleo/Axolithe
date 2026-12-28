//! Les clés que des données ont rangées au coffre du système (`axolithe_core::coffre`) sous un nom à elles : une connexion du chat,
//! une extension. Seule la base sait lesquelles ; effacée avant elles, personne ne les retrouverait plus.

use std::path::Path;

use axolithe_core::Probleme;
use axolithe_core::coffre::NomDeCle;
use rusqlite::{Connection, OpenFlags};

use crate::extensions;
use crate::reglages::{Cle, lire_dans};

/// Celles de cette base, lue sans rien y changer.
pub fn au_coffre(base: &Path) -> Result<Vec<NomDeCle>, Probleme> {
    let lecture = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connexion = Connection::open_with_flags(base, lecture).map_err(Probleme::interne)?;
    let distants = lire_dans(&connexion, Cle::Distants)?.unwrap_or_default();
    let connexions = distants["connections"].as_array().into_iter().flatten();
    let mut cles: Vec<NomDeCle> = connexions
        .filter_map(|gardee| {
            let preset = gardee["preset"].as_str().unwrap_or_default();
            NomDeCle::de_connexion(preset, gardee["id"].as_str()?.parse().ok()?)
        })
        .filter(|cle| !NomDeCle::COMMUNES.contains(cle))
        .collect();
    let installees = extensions::liste(&connexion)?;
    cles.extend(
        installees
            .into_iter()
            .map(|extension| NomDeCle::Extension(extension.id)),
    );
    Ok(cles)
}

#[cfg(test)]
mod essais {
    use serde_json::{Value, json};
    use uuid::Uuid;

    use super::*;
    use crate::reglages::ecrire_dans;

    #[test]
    fn les_cles_des_connexions_et_des_extensions_se_retrouvent() {
        let ici = tempfile::tempdir().unwrap();
        let base = ici.path().join("axolithe.sqlite");
        let (sienne, extension) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let ouverte = crate::Base::ouvrir(&base).unwrap();
        {
            let connexion = ouverte.tenir();
            let connexions: Value = json!({ "connections": [
                { "id": sienne.to_string(), "preset": "mistral" },
                { "id": Uuid::from_u128(3).to_string(), "preset": "claude" },
                { "id": Uuid::from_u128(4).to_string(), "preset": "chatgpt" },
                { "id": "illisible", "preset": "custom" },
            ] });
            ecrire_dans(&connexion, Cle::Distants, Some(&connexions)).unwrap();
            let extensions = json!([{ "id": extension.to_string(), "nom": "Agenda" }]);
            ecrire_dans(&connexion, Cle::Extensions, Some(&extensions)).unwrap();
        }
        drop(ouverte);
        assert_eq!(
            au_coffre(&base).unwrap(),
            [NomDeCle::Connexion(sienne), NomDeCle::Extension(extension)]
        );
        std::fs::write(&base, "autre chose").unwrap();
        assert!(au_coffre(&base).is_err());
    }
}
