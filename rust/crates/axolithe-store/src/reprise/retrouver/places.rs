//! Où va chaque projet de l'ancien dossier : un numéro n'y change jamais de sens (règle 3 de `retrouver`).

use std::path::Path;

use axolithe_core::{Probleme, ancien_nom};
use rusqlite::{Transaction, params};
use serde_json::json;
use sha2::{Digest, Sha256};

use super::lignes;
use crate::Sql;
use crate::projets::INBOX;

/// Les tables qui nomment un projet.
const PAR_PROJET: &[&str] = &[
    "conversations",
    "references_projet",
    "compteurs_prises",
    "compteurs_references",
    "prises_effacees",
];

/// Donne à chaque projet de l'ancien dossier sa place ici, et retire ceux dont rien ne vient.
pub(super) fn placer(transaction: &Transaction<'_>, ancien: &Path) -> Result<(), Probleme> {
    let projets: Vec<(String, Option<String>)> = lignes(
        transaction,
        "SELECT u.projet, p.nom FROM (SELECT projet FROM r.conversations UNION SELECT projet FROM r.references_projet) u LEFT JOIN r.projets p ON p.id = u.projet
         ORDER BY p.rang IS NULL, p.rang, u.projet",
        |ligne| Ok((ligne.get(0)?, ligne.get(1)?)),
    )?;
    let utiles = json!(projets.iter().map(|(projet, _)| projet).collect::<Vec<_>>()).to_string();
    for table in ["compteurs_prises", "compteurs_references", "prises_effacees"] {
        transaction
            .execute(
                &format!("DELETE FROM r.{table} WHERE projet NOT IN (SELECT value FROM json_each(?1))"),
                params![utiles],
            )
            .sql()?;
    }
    transaction.execute("DELETE FROM r.projets", []).sql()?;
    let dernier: i64 = transaction
        .query_row("SELECT COALESCE(MAX(rang), 0) FROM main.projets", [], |ligne| {
            ligne.get(0)
        })
        .sql()?;
    for (rang, (projet, nom)) in projets.iter().enumerate() {
        let place = place(transaction, ancien, projet)?;
        let d_avant = ancien_nom::avant("Ancien Axolithe");
        let nom = match nom {
            Some(nom) if projet != INBOX && place == *projet => nom.clone(),
            Some(nom) if projet != INBOX => {
                let court: String = nom.chars().take(60).collect();
                format!("{} ({})", court.trim_end(), ancien_nom::avant("ancien Axolithe"))
            }
            Some(_) | None => d_avant,
        };
        transaction
            .execute(
                "INSERT INTO r.projets (id, nom, rang) VALUES (?1, ?2, ?3)",
                params![place, nom, dernier + 1 + rang as i64],
            )
            .sql()?;
        if place == *projet {
            continue;
        }
        for table in PAR_PROJET {
            transaction
                .execute(
                    &format!("UPDATE r.{table} SET projet = ?2 WHERE projet = ?1"),
                    params![projet, place],
                )
                .sql()?;
        }
        transaction
            .execute(
                "UPDATE r.references_projet SET json = json_set(json, '$.project', projet) WHERE projet = ?1",
                params![place],
            )
            .sql()?;
    }
    Ok(())
}

/// Où va un projet de l'ancien dossier : chez lui, ou à part quand c'est « Conversations », ou quand ses numéros y ont déjà
/// été donnés. Le même dossier repris plus tard retrouve la même place.
fn place(transaction: &Transaction<'_>, ancien: &Path, projet: &str) -> Result<String, Probleme> {
    let a_part = (0u32..).map(|essai| {
        let graine = Sha256::digest(format!("{}\n{projet}\n{essai}", ancien.display()));
        let mut octets = [0u8; 16];
        octets.copy_from_slice(&graine[..16]);
        uuid::Builder::from_random_bytes(octets).into_uuid().to_string()
    });
    let chez_lui = (projet != INBOX).then(|| projet.to_string());
    for place in chez_lui.into_iter().chain(a_part) {
        let pris: bool = transaction
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM r.sorties s JOIN r.creations c ON c.id = s.creation
                        JOIN r.conversations v ON v.id = c.conversation
                        WHERE v.projet = ?1 AND s.prise <= (SELECT dernier FROM main.compteurs_prises WHERE projet = ?2))
                    OR EXISTS (SELECT 1 FROM r.references_projet
                        WHERE projet = ?1 AND numero < (SELECT prochain FROM main.compteurs_references WHERE projet = ?2))",
                params![projet, place],
                |ligne| ligne.get(0),
            )
            .sql()?;
        if !pris {
            return Ok(place);
        }
    }
    Err(Probleme::interne("aucune place pour un projet de l'ancien dossier"))
}
