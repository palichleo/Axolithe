//! La reprise « en ajout » : une base reprise d'un ancien dossier, ajoutée à la base vivante d'un serveur qui tourne. C'est
//! ainsi qu'un ancien dossier se retrouve après l'installation (`retrouver`), et que le contrôle d'interface pose ses fiches.
//!
//! La base reprise est écrite à part, puis ajoutée en une transaction. Une fiche qui est déjà là n'est jamais remplacée
//! (une conversation, une création, une bobine ou une Distribution déjà là gardent aussi leurs messages, leurs sorties,
//! leurs copies, leurs membres) ; un compteur n'est que remonté, pour qu'un numéro ne soit jamais redonné. Un média
//! déjà là, même différent, n'est pas recopié ; une clé déjà au coffre non plus (`cles::vers_le_coffre`).

use std::path::Path;

use axolithe_core::Probleme;
use rusqlite::{Connection, Transaction, params};

use crate::Sql;
#[cfg(debug_assertions)]
use {
    super::{
        Rapport, cles, copier, dossier_data, ecrire_la_base, est_un_ancien_dossier, medias, remplir, retirer_base,
    },
    crate::Base,
    axolithe_core::{Code, chemins::Dossiers, coffre::Coffre},
    std::fs,
};

/// Comment une table de la base reprise passe dans la base vivante.
#[derive(Debug, Clone, Copy)]
enum Passage {
    /// Ses lignes dont la clé n'y est pas encore.
    SiAbsente,
    /// Ses lignes de ce qui est nouveau (`nouvelles_<parent>`), par la colonne qui y mène.
    DuNouveau(&'static str, &'static str),
    /// Un compteur : ajouté, ou remonté à la valeur reprise si elle est plus haute.
    Compteur(&'static str, &'static str),
    /// Toutes ses lignes, à la suite (le rapport de la reprise).
    ALaSuite,
}

/// Chaque table de la base, dans l'ordre de passage (un parent avant ses lignes), et celles qui ne passent pas.
const TABLES: &[(&str, Option<Passage>)] = &[
    ("reglages", Some(Passage::SiAbsente)),
    ("projets", Some(Passage::SiAbsente)),
    ("conversations", Some(Passage::DuNouveau("conversations", "id"))),
    ("messages", Some(Passage::DuNouveau("conversations", "conversation"))),
    ("journal", Some(Passage::DuNouveau("conversations", "conversation"))),
    ("creations", Some(Passage::DuNouveau("creations", "id"))),
    ("sorties", Some(Passage::DuNouveau("creations", "creation"))),
    ("compteurs_prises", Some(Passage::Compteur("projet", "dernier"))),
    ("prises_effacees", Some(Passage::SiAbsente)),
    ("references_projet", Some(Passage::SiAbsente)),
    ("compteurs_references", Some(Passage::Compteur("projet", "prochain"))),
    ("bobines", Some(Passage::DuNouveau("bobines", "id"))),
    ("bobines_d_avant", Some(Passage::DuNouveau("bobines", "bobine"))),
    ("distribution", Some(Passage::DuNouveau("distribution", "projet"))),
    ("vignettes", Some(Passage::SiAbsente)),
    ("depenses_cloud", Some(Passage::SiAbsente)),
    ("reprises", Some(Passage::ALaSuite)),
    // Ni un tour ni une création en cours ne viennent d'un ancien dossier.
    ("tours", None),
    ("creations_en_cours", None),
    ("traces", None),
    ("file_creations", None),
    ("file_pause", None),
    // Un accord est une permission donnée sur cet ordinateur : il ne vient jamais d'un autre dossier.
    ("accords", None),
    // Un dossier choisi sur un autre ordinateur, ou dans une autre installation : à choisir de nouveau, comme celui d'un projet.
    ("dossiers", None),
    // Un message en attente appartient à une réponse en cours sur cet ordinateur : il ne vient pas d'un ancien dossier.
    ("arrivees", None),
    // Un programme tourne, ou a tourné, sur cet ordinateur.
    ("programmes", None),
    // Une lecture porte sur les fichiers de cet ordinateur, et la conversation reprise n'en a pas.
    ("lectures", None),
    ("fichiers_lus", None),
    // L'ancienne version ne retenait rien.
    ("souvenirs", None),
    ("rappels", None),
    ("a_retenir", None),
    // Les passages des conversations reprises s'écrivent à la fin, avec leurs numéros d'ici.
    ("passages", None),
    ("passages_a_faire", None),
    ("passages_mots", None),
    ("passages_mots_config", None),
    ("passages_mots_content", None),
    ("passages_mots_data", None),
    ("passages_mots_docsize", None),
    ("passages_mots_idx", None),
    ("indices", None),
];

/// Ce qui est nouveau, calculé avant tout ajout : `nouvelles_<parent>` tient les clés absentes de la base vivante.
const NOUVEAUX: &[(&str, &str)] = &[
    (
        "conversations",
        "SELECT id FROM r.conversations WHERE id NOT IN (SELECT id FROM main.conversations)",
    ),
    (
        "creations",
        "SELECT id FROM r.creations WHERE id NOT IN (SELECT id FROM main.creations)",
    ),
    (
        "bobines",
        "SELECT DISTINCT id FROM r.bobines WHERE id NOT IN (SELECT id FROM main.bobines)",
    ),
    (
        "distribution",
        "SELECT DISTINCT projet AS id FROM r.distribution WHERE projet NOT IN (SELECT projet FROM main.distribution)",
    ),
];

/// Reprend `ancien` dans la base vivante `base` du dossier `cible`, ses clés dans `coffre`, sans rien remplacer. Seul le contrôle
/// d'interface s'en sert (`POST /api/essai/reprendre`, absente du programme livré) : ses étapes posent des prises, un registre
/// des dépenses, des clés, en écrivant les fichiers de l'ancien serveur, et les retrouvent à la place qu'elles ont dite.
#[cfg(debug_assertions)]
pub fn reprendre_en_ajout(
    ancien: &Path,
    base: &Base,
    cible: &Dossiers,
    coffre: &dyn Coffre,
) -> Result<Rapport, Probleme> {
    if !est_un_ancien_dossier(ancien) {
        return Err(Probleme::new(Code::RepriseSourceIntrouvable).avec("chemin", ancien.display()));
    }
    let mut rapport = Rapport::default();
    let mut copies = medias(ancien, cible, &mut rapport)?;
    let avant = copies.len();
    copies.retain(|copie| fs::symlink_metadata(&copie.vers).is_err());
    rapport.compter("medias", "deja-la", (avant - copies.len()) as u64);
    copier(&copies, &cible.donnees, &mut rapport)?;
    cles::vers_le_coffre(&dossier_data(ancien), coffre, &mut rapport)?;
    let dossier = cible.donnees.join("tmp");
    fs::create_dir_all(&dossier).map_err(Probleme::interne)?;
    let reprise = dossier.join(format!("reprise-{}.sqlite", uuid::Uuid::new_v4()));
    let fait = ecrire_la_base(&reprise, |base| remplir(base, ancien, cible, &mut rapport))
        .and_then(|()| ajouter(&mut base.tenir(), &reprise, &[], |_| Ok(())));
    retirer_base(&reprise);
    fait.map(|()| rapport)
}

/// Fait `travail` en une transaction, la base reprise (`chemin`) à côté de la base vivante sous le nom `r`.
pub(super) fn attacher<T>(
    connexion: &mut Connection,
    chemin: &Path,
    travail: impl FnOnce(&Transaction<'_>) -> Result<T, Probleme>,
) -> Result<T, Probleme> {
    connexion
        .execute("ATTACH DATABASE ?1 AS r", params![chemin.display().to_string()])
        .sql()?;
    let fait = (|| {
        let transaction = connexion.transaction().sql()?;
        let rendu = travail(&transaction)?;
        transaction.commit().sql()?;
        Ok(rendu)
    })();
    let detache = connexion.execute("DETACH DATABASE r", []).sql();
    let rendu = fait?;
    detache.map(|_| rendu)
}

/// Ajoute la base reprise (`chemin`) à la base vivante, sauf les tables `restent`, puis fait `ensuite`, en une transaction.
pub(super) fn ajouter(
    connexion: &mut Connection,
    chemin: &Path,
    restent: &[&str],
    ensuite: impl FnOnce(&Transaction<'_>) -> Result<(), Probleme>,
) -> Result<(), Probleme> {
    attacher(connexion, chemin, |transaction| {
        for (parent, requete) in NOUVEAUX {
            transaction
                .execute_batch(&format!(
                    "DROP TABLE IF EXISTS temp.nouvelles_{parent}; CREATE TEMP TABLE nouvelles_{parent} AS {requete};"
                ))
                .sql()?;
        }
        for (table, passage) in TABLES.iter().filter(|(table, _)| !restent.contains(table)) {
            let Some(passage) = passage else { continue };
            let colonnes = colonnes(transaction, table)?;
            let liste = colonnes.join(", ");
            let sql = match passage {
                Passage::SiAbsente => {
                    format!("INSERT OR IGNORE INTO main.{table} ({liste}) SELECT {liste} FROM r.{table}")
                }
                Passage::DuNouveau(parent, colonne) => format!(
                    "INSERT INTO main.{table} ({liste}) SELECT {liste} FROM r.{table} \
                     WHERE {colonne} IN (SELECT id FROM temp.nouvelles_{parent})"
                ),
                Passage::Compteur(cle, valeur) => format!(
                    "INSERT INTO main.{table} ({liste}) SELECT {liste} FROM r.{table} WHERE true \
                     ON CONFLICT ({cle}) DO UPDATE SET {valeur} = MAX({valeur}, excluded.{valeur})"
                ),
                Passage::ALaSuite => format!("INSERT INTO main.{table} ({liste}) SELECT {liste} FROM r.{table}"),
            };
            transaction.execute(&sql, []).sql()?;
        }
        for (parent, _) in NOUVEAUX {
            transaction
                .execute_batch(&format!("DROP TABLE temp.nouvelles_{parent};"))
                .sql()?;
        }
        crate::recherche::index::inscrire_ce_qui_manque(transaction)?;
        ensuite(transaction)
    })
}

/// Les colonnes d'une table de la base reprise, sans sa clé tirée par SQLite (`INTEGER PRIMARY KEY`) : la base vivante
/// en donne une neuve.
fn colonnes(connexion: &Connection, table: &str) -> Result<Vec<String>, Probleme> {
    let mut requete = connexion
        .prepare(&format!("SELECT name, type, pk FROM pragma_table_info('{table}', 'r')"))
        .sql()?;
    let lignes = requete
        .query_map([], |ligne| {
            Ok((
                ligne.get::<_, String>(0)?,
                ligne.get::<_, String>(1)?,
                ligne.get::<_, i64>(2)?,
            ))
        })
        .sql()?
        .collect::<rusqlite::Result<Vec<_>>>()
        .sql()?;
    let tiree = lignes.iter().filter(|(_, _, pk)| *pk > 0).count() == 1
        && lignes
            .iter()
            .any(|(_, genre, pk)| *pk == 1 && genre.eq_ignore_ascii_case("INTEGER"));
    Ok(lignes
        .into_iter()
        .filter(|(_, genre, pk)| !(tiree && *pk == 1 && genre.eq_ignore_ascii_case("INTEGER")))
        .map(|(nom, _, _)| nom)
        .collect())
}

#[cfg(test)]
mod essais;
