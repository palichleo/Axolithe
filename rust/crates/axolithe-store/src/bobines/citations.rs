//! Les prises de conversations données que des bobines montrent : ce que dit la question d'une suppression, avant que ces
//! prises quittent leurs bobines. Rien n'y est changé.

use std::collections::{BTreeSet, HashMap};

use axolithe_core::Probleme;
use rusqlite::Connection;
use serde_json::{Value, json};

use super::{Lue, lignes, lire_texte, prises_de};
use crate::{Base, Sql};

/// Une prise citée ; `de` : la conversation demandée qui l'emporte (celle d'un sous-agent part avec sa principale).
pub struct PriseCitee {
    pub de: String,
    pub conversation: String,
    pub creation: String,
    pub sortie: i64,
}

pub struct BobineCitee {
    pub nom: String,
    pub prises: Vec<PriseCitee>,
}

pub struct Citations {
    /// Les bobines qui citent ces conversations, la dernière changée d'abord.
    pub bobines: Vec<BobineCitee>,
    /// Une bobine ne se lit pas, et ces conversations ont des créations : on ne sait pas si elle les montre.
    pub une_illisible: bool,
}

/// `conversations` : celles qui vont être supprimées ; rien : toutes celles qui ne sont pas à la corbeille. Une bobine à
/// la corbeille ne compte pas.
pub async fn citations(base: &Base, conversations: Option<Vec<String>>) -> Result<Citations, Probleme> {
    base.faire(move |connexion| {
        // Chaque conversation qui part, et celle demandée qui l'emporte.
        let parties = parties(connexion, conversations.as_deref())?;
        let (mut bonnes, mut illisible) = (Vec::new(), false);
        for ligne in lignes(connexion, false)? {
            match lire_texte(&ligne.texte) {
                Lue::Bonne(bobine) => bonnes.push(bobine),
                Lue::Illisible(_) => illisible = true,
            }
        }
        bonnes.sort_by_key(|bobine| {
            let changee = bobine.get("updatedAt").and_then(Value::as_str);
            std::cmp::Reverse(changee.unwrap_or_default().to_string())
        });
        let mut citees = Vec::new();
        for bobine in &bonnes {
            let mut vues = BTreeSet::new();
            let mut prises = Vec::new();
            for (conversation, creation, sortie) in prises_de(bobine) {
                // Sans demande : toutes, sauf celles de la corbeille, déjà sorties de leurs bobines.
                let de = match (parties.demandees, parties.racines.get(conversation)) {
                    (true, Some(racine)) => racine.clone(),
                    (false, None) => conversation.to_string(),
                    _ => continue,
                };
                if vues.insert((conversation.to_string(), creation.to_string(), sortie)) {
                    prises.push(PriseCitee {
                        de,
                        conversation: conversation.to_string(),
                        creation: creation.to_string(),
                        sortie,
                    });
                }
            }
            if !prises.is_empty() {
                let nom = bobine.get("name").and_then(Value::as_str).unwrap_or_default();
                citees.push(BobineCitee {
                    nom: nom.to_string(),
                    prises,
                });
            }
        }
        Ok(Citations {
            bobines: citees,
            une_illisible: illisible && ont_des_creations(connexion, &parties)?,
        })
    })
    .await
}

struct Parties {
    /// Demandées : chaque conversation qui part, vers celle qui l'emporte. Sinon : celles à laisser de côté.
    racines: HashMap<String, String>,
    demandees: bool,
}

fn parties(connexion: &Connection, demandees: Option<&[String]>) -> Result<Parties, Probleme> {
    let mut racines: HashMap<String, String> = HashMap::new();
    let (requete, voulues) = match demandees {
        Some(ids) => {
            racines.extend(ids.iter().map(|id| (id.clone(), id.clone())));
            (
                "SELECT id, parent FROM conversations WHERE parent IN (SELECT value FROM json_each(?1))",
                json!(ids).to_string(),
            )
        }
        // Celles de la corbeille, à laisser de côté.
        None => (
            "SELECT id, id FROM conversations WHERE corbeille_le IS NOT NULL AND ?1 IS NOT NULL",
            String::new(),
        ),
    };
    let mut lecture = connexion.prepare(requete).sql()?;
    let lues = lecture
        .query_map([voulues], |ligne| {
            Ok((ligne.get::<_, String>(0)?, ligne.get::<_, String>(1)?))
        })
        .sql()?;
    for lue in lues {
        let (id, racine) = lue.sql()?;
        racines.insert(id, racine);
    }
    Ok(Parties {
        racines,
        demandees: demandees.is_some(),
    })
}

fn ont_des_creations(connexion: &Connection, parties: &Parties) -> Result<bool, Probleme> {
    let ids = json!(parties.racines.keys().collect::<Vec<_>>()).to_string();
    let dedans = if parties.demandees { "IN" } else { "NOT IN" };
    let requete =
        format!("SELECT EXISTS(SELECT 1 FROM creations WHERE conversation {dedans} (SELECT value FROM json_each(?1)))");
    connexion.query_row(&requete, [ids], |ligne| ligne.get(0)).sql()
}
