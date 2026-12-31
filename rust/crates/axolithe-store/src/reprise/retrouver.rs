//! Retrouver un ancien dossier après coup : celui qui n'a pas repris l'ancienne version à l'installation le peut plus tard,
//! dans la base vivante, à côté de ce qu'il a fait depuis (`POST /api/ancien`).
//!
//! 1. Rien de l'ancien dossier n'est modifié, rien d'ici n'est remplacé. Refait, seul ce qui est neuf s'ajoute.
//! 2. Viennent les conversations, leurs créations, leurs références, les bobines, et leurs fichiers ; rien d'autre. Un ancien réglage
//!    que personne n'a choisi ici (les consignes générales, l'historique éteint) entrerait sans un mot. Ce que l'utilisateur avait
//!    jeté reste jeté.
//! 3. Un numéro ne change jamais de sens. « Conversations » de l'ancien dossier devient un projet à part : « la prise 5 » y est
//!    la sienne, pas celle d'aujourd'hui. Un autre projet garde sa place, sauf si le même projet, ici, a déjà donné ces numéros.
//! 4. Une création sans conversation (le Studio d'avant) garde sa place et prend un numéro neuf, si son fichier existe encore.
//! 5. Les fichiers sont copiés à part, puis posés, puis les fiches ajoutées en une transaction. Raté, ce qui était posé repart ;
//!    coupé, le dossier à part s'efface au lancement (`TRAVAIL`).

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use axolithe_core::ancien_nom;
use axolithe_core::chemins::Dossiers;
use axolithe_core::{Code, Probleme};
use rusqlite::{OptionalExtension, Transaction, params};
use serde_json::{Value, json};

use super::ajout::{ajouter, attacher};
use super::{
    Rapport, bobines, conversations, dossier_data, ecrire_la_base, est_un_ancien_dossier, prises, references, reglages,
    vignettes,
};
use crate::prises::numeros_suivants;
use crate::projets::INBOX;
use crate::{Base, Sql, instants};

use fichiers::{Garde, a_copier, poser};
use places::placer;

/// Où les fichiers attendent d'être posés, sous `tmp/` des données : effacé au lancement.
pub const TRAVAIL: &str = "ancien";

/// Les tables qui restent celles d'ici.
const RESTENT: &[&str] = &["reglages", "journal", "depenses_cloud"];

/// Ce qui a été retrouvé, en nombres.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Retrouve {
    pub conversations: u64,
    /// Les créations dont le fichier existe encore.
    pub creations: u64,
    pub references: u64,
    pub bobines: u64,
    /// Les conversations qui ne se lisent plus : elles restent dans l'ancien dossier.
    pub illisibles: u64,
}

impl Retrouve {
    pub fn json(&self) -> Value {
        json!({
            "conversations": self.conversations, "creations": self.creations, "references": self.references,
            "bobines": self.bobines, "illisibles": self.illisibles,
        })
    }

    pub fn rien(&self) -> bool {
        self.conversations + self.creations + self.references + self.bobines == 0
    }
}

/// L'ancien dossier que l'utilisateur montre : lui, ou celui qui le tient quand il a choisi son `history/`, `output/` ou
/// `data/`. Rien si ce n'en est pas un ; celui d'une version d'aujourd'hui (il a une base) n'en est pas un.
pub fn ancien_dossier(choisi: &Path) -> Option<PathBuf> {
    let dedans = choisi
        .file_name()
        .is_some_and(|nom| ["history", "output", "data"].iter().any(|connu| nom == *connu));
    let dossier = choisi
        .parent()
        .filter(|parent| dedans && est_un_ancien_dossier(parent))
        .unwrap_or(choisi);
    (est_un_ancien_dossier(dossier) && !ancien_nom::tient_une_base(dossier)).then(|| dossier.to_path_buf())
}

/// Le dernier ancien dossier repris ou retrouvé ici, s'il est toujours là.
pub fn dernier(base: &Base) -> Result<Option<PathBuf>, Probleme> {
    let lu: Option<String> = base
        .tenir()
        .query_row(
            "SELECT ancien_dossier FROM reprises ORDER BY id DESC LIMIT 1",
            [],
            |ligne| ligne.get(0),
        )
        .optional()
        .sql()?;
    Ok(lu.and_then(|dossier| ancien_dossier(Path::new(&dossier))))
}

/// Ajoute à la base vivante ce que l'ancien dossier `choisi` a de plus qu'elle.
pub fn retrouver(choisi: &Path, base: &Base, cible: &Dossiers) -> Result<Retrouve, Probleme> {
    /// Une à la fois : la seconde trouve tout déjà là.
    static UNE: Mutex<()> = Mutex::new(());
    let _une = UNE.lock().unwrap_or_else(PoisonError::into_inner);
    let ancien = ancien_dossier(choisi)
        .ok_or_else(|| Probleme::new(Code::RepriseSourceIntrouvable).avec("chemin", choisi.display()))?;
    let travail = cible.donnees.join("tmp").join(TRAVAIL);
    let _ = fs::remove_dir_all(&travail);
    fs::create_dir_all(&travail).map_err(Probleme::interne)?;
    let fait = depuis(&ancien, base, cible, &travail);
    let _ = fs::remove_dir_all(&travail);
    fait
}

fn depuis(ancien: &Path, base: &Base, cible: &Dossiers, travail: &Path) -> Result<Retrouve, Probleme> {
    let reprise = travail.join("reprise.sqlite");
    let mut rapport = Rapport::default();
    lire(ancien, cible, &reprise, &mut rapport)?;
    let (retrouve, copies) = attacher(&mut base.tenir(), &reprise, |transaction| {
        ecarter(transaction, ancien)?;
        placer(transaction, ancien)?;
        let garde = Garde::lire(transaction)?;
        let retrouve = garde.compter(transaction, ancien, rapport.ecartes("conversations"))?;
        if retrouve.rien() {
            return Ok((retrouve, Vec::new()));
        }
        transaction
            .execute(
                "INSERT INTO r.reprises (ancien_dossier, faite_le, rapport) VALUES (?1, ?2, ?3)",
                params![
                    ancien.display().to_string(),
                    instants::maintenant(),
                    json!({ "retrouve": retrouve.json(), "lu": rapport.json() }).to_string()
                ],
            )
            .sql()?;
        Ok((retrouve, a_copier(transaction, ancien, cible, &garde)?))
    })?;
    if retrouve.rien() {
        return Ok(retrouve);
    }
    let mut poses = Vec::new();
    poser(&copies, cible, travail, &mut poses)
        .and_then(|()| ajouter(&mut base.tenir(), &reprise, RESTENT, numeroter_sans_conversation))
        .inspect_err(|_| {
            for chemin in &poses {
                let _ = fs::remove_file(chemin);
            }
        })?;
    Ok(retrouve)
}

/// Les fiches de l'ancien dossier dans une base à part. Ni ses réglages, ni ses clés, ni ses comptes ne sont lus.
fn lire(ancien: &Path, cible: &Dossiers, reprise: &Path, rapport: &mut Rapport) -> Result<(), Probleme> {
    let data = dossier_data(ancien);
    ecrire_la_base(reprise, |base| {
        let mut connexion = base.tenir();
        let transaction = connexion.transaction().sql()?;
        reglages::projets_repris(&transaction, &data, rapport)?;
        conversations::reprendre(&transaction, ancien, cible, rapport)?;
        prises::reprendre(&transaction, ancien, cible, rapport)?;
        references::reprendre(&transaction, &data, cible, rapport)?;
        bobines::reprendre(&transaction, &data, cible, rapport)?;
        vignettes::reprendre(&transaction, &data, cible, rapport)?;
        transaction.commit().sql()
    })
}

/// Retire de la base reprise ce qui est déjà ici, ce qui était à la corbeille, et les créations sans conversation dont il ne
/// reste aucun fichier.
fn ecarter(transaction: &Transaction<'_>, ancien: &Path) -> Result<(), Probleme> {
    transaction
        .execute_batch(
            // Le numéro d'une prise jetée se dit « supprimée », jamais « n'existe pas ».
            "INSERT OR IGNORE INTO r.prises_effacees (projet, prise)
                SELECT v.projet, s.prise FROM r.sorties s JOIN r.creations c ON c.id = s.creation
                JOIN r.conversations v ON v.id = c.conversation
                WHERE s.prise IS NOT NULL AND (s.corbeille_le IS NOT NULL OR v.corbeille_le IS NOT NULL);
             DELETE FROM r.creations WHERE id IN (SELECT id FROM main.creations)
                OR conversation IN (SELECT id FROM main.conversations)
                OR conversation IN (SELECT id FROM r.conversations WHERE corbeille_le IS NOT NULL);
             UPDATE r.sorties SET retiree = 1, source_dossier = NULL, source_nom = NULL, prise = NULL, favori = 0,
                avis = NULL, corbeille_le = NULL, corbeille_lot = NULL, corbeille_projet = NULL
                WHERE corbeille_le IS NOT NULL;
             DELETE FROM r.creations WHERE id NOT IN (SELECT creation FROM r.sorties WHERE retiree = 0);
             DELETE FROM r.conversations WHERE corbeille_le IS NOT NULL OR id IN (SELECT id FROM main.conversations);
             DELETE FROM r.bobines WHERE corbeille_le IS NOT NULL OR id IN (SELECT id FROM main.bobines);
             DELETE FROM r.bobines_d_avant WHERE bobine NOT IN (SELECT id FROM r.bobines);
             DELETE FROM r.references_projet WHERE id IN (SELECT id FROM main.references_projet);",
        )
        .sql()?;
    let seules: Vec<(String, PathBuf)> = lignes(
        transaction,
        "SELECT c.id, s.source_dossier, s.source_nom FROM r.creations c JOIN r.sorties s ON s.creation = c.id
         WHERE s.retiree = 0 AND c.conversation NOT IN (SELECT id FROM r.conversations)",
        |ligne| Ok((ligne.get(0)?, fichier(ligne, 1)?)),
    )?;
    let restent: HashSet<&String> = seules
        .iter()
        .filter(|(_, nom)| ancien.join("output").join(nom).is_file())
        .map(|(creation, _)| creation)
        .collect();
    for (creation, _) in seules.iter().filter(|(creation, _)| !restent.contains(creation)) {
        transaction
            .execute("DELETE FROM r.creations WHERE id = ?1", params![creation])
            .sql()?;
    }
    transaction
        .execute_batch("DELETE FROM r.vignettes WHERE substr(cle, 38, 36) NOT IN (SELECT id FROM r.creations);")
        .sql()
}

/// Les créations sans conversation sont numérotées avec celles d'aujourd'hui, à la suite, dans leur ordre.
fn numeroter_sans_conversation(transaction: &Transaction<'_>) -> Result<(), Probleme> {
    let seules: Vec<(String, i64)> = lignes(
        transaction,
        "SELECT s.creation, s.rang FROM r.creations c JOIN r.sorties s ON s.creation = c.id
         WHERE s.retiree = 0 AND c.conversation NOT IN (SELECT id FROM r.conversations)
         ORDER BY c.cree_le, c.id, s.rang",
        |ligne| Ok((ligne.get(0)?, ligne.get(1)?)),
    )?;
    let numeros = numeros_suivants(transaction, INBOX, seules.len())?;
    for ((creation, rang), numero) in seules.iter().zip(numeros) {
        transaction
            .execute(
                "UPDATE main.sorties SET prise = ?3 WHERE creation = ?1 AND rang = ?2",
                params![creation, rang, numero],
            )
            .sql()?;
    }
    Ok(())
}

/// Le fichier d'une sortie sous `output/` : son dossier puis son nom, à partir de la colonne `premiere`.
fn fichier(ligne: &rusqlite::Row<'_>, premiere: usize) -> rusqlite::Result<PathBuf> {
    let dossier: Option<String> = ligne.get(premiere)?;
    let nom: Option<String> = ligne.get(premiere + 1)?;
    Ok(Path::new(&dossier.unwrap_or_default()).join(nom.unwrap_or_default()))
}

fn lignes<T, C: FromIterator<T>>(
    transaction: &Transaction<'_>,
    sql: &str,
    lire: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
) -> Result<C, Probleme> {
    let mut requete = transaction.prepare(sql).sql()?;
    requete
        .query_map([], lire)
        .sql()?
        .collect::<rusqlite::Result<C>>()
        .sql()
}

mod fichiers;
mod places;

#[cfg(test)]
mod essais;
