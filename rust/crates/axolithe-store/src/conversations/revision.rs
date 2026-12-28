//! La révision qu'une page tient d'une conversation : une autre, et ce qu'elle enregistrerait par-dessus est refusé.

use axolithe_core::Probleme;
use rusqlite::{Connection, params};
use serde_json::Value;

use super::resume_de;
use crate::Sql;

/// La conversation n'a pas changé, mais les pages qui en tiennent une autre copie doivent la relire avant d'y écrire. Son
/// résumé ; rien quand elle n'y est plus.
pub fn nouvelle_revision(connexion: &Connection, id: &str) -> Result<Option<Value>, Probleme> {
    connexion
        .execute(
            "UPDATE conversations SET revision = revision + 1 WHERE id = ?1",
            params![id],
        )
        .sql()?;
    resume_de(connexion, id)
}
