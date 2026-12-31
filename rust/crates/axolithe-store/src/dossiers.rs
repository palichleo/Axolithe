//! Le dossier où l'agent travaille, choisi par l'utilisateur : dans un projet, le sien, commun à ses conversations
//! (`projets::workspace`) ; hors d'un projet, celui de chaque conversation (`dossiers`, format 19). Un sous-agent a celui de la
//! conversation qui l'a lancé.

use axolithe_core::Probleme;
use rusqlite::{Connection, OptionalExtension, params};

use crate::projets::{self, INBOX};
use crate::{Sql, accords, instants};

/// Celui de `conversation`, dans `projet` ; rien : aucun n'est choisi.
pub fn choisi(connexion: &Connection, projet: &str, conversation: &str) -> Result<Option<String>, Probleme> {
    if projet != INBOX {
        return projets::workspace(connexion, projet);
    }
    connexion
        .query_row(
            "SELECT chemin FROM dossiers
             WHERE conversation = coalesce((SELECT parent FROM conversations WHERE id = ?1), ?1)",
            params![conversation],
            |ligne| ligne.get(0),
        )
        .optional()
        .sql()
}

/// Choisit celui de `conversation` ou, dans un projet, de `projet` (rien : aucun). Le dossier est vérifié avant, par qui sait lire le
/// disque. Rend vrai s'il a changé ; les accords retenus qui valaient pour l'autre dossier sont alors oubliés.
pub fn choisir(
    connexion: &Connection,
    projet: &str,
    conversation: &str,
    dossier: Option<&str>,
) -> Result<bool, Probleme> {
    if projet != INBOX {
        return projets::choisir_workspace(connexion, projet, dossier);
    }
    let dossier = dossier.map(str::trim).filter(|dossier| !dossier.is_empty());
    if choisi(connexion, projet, conversation)?.as_deref() == dossier {
        return Ok(false);
    }
    match dossier {
        Some(dossier) => {
            connexion
                .execute(
                    "INSERT INTO dossiers (conversation, chemin, choisi_le) VALUES (?1, ?2, ?3)
                     ON CONFLICT (conversation) DO UPDATE SET chemin = excluded.chemin, choisi_le = excluded.choisi_le",
                    params![conversation, dossier, instants::maintenant()],
                )
                .sql()?;
        }
        None => oublier(connexion, conversation)?,
    }
    accords::oublier_du_dossier(connexion, INBOX)?;
    Ok(true)
}

/// La conversation s'en va, ou entre dans un projet.
pub fn oublier(connexion: &Connection, conversation: &str) -> Result<(), Probleme> {
    connexion
        .execute("DELETE FROM dossiers WHERE conversation = ?1", params![conversation])
        .sql()?;
    Ok(())
}

/// Les derniers choisis hors d'un projet, chacun une fois, le plus récent d'abord ; `combien` au plus.
pub fn derniers(connexion: &Connection, combien: usize) -> Result<Vec<String>, Probleme> {
    let mut requete = connexion
        .prepare_cached("SELECT chemin FROM dossiers GROUP BY chemin ORDER BY max(choisi_le) DESC, chemin LIMIT ?1")
        .sql()?;
    let lignes = requete
        .query_map(params![i64::try_from(combien).unwrap_or(i64::MAX)], |ligne| {
            ligne.get(0)
        })
        .sql()?;
    lignes.collect::<rusqlite::Result<Vec<_>>>().sql()
}

/// Au lancement : ceux d'une conversation neuve, jamais enregistrée, partent. Combien.
pub fn elaguer(connexion: &Connection) -> Result<usize, Probleme> {
    connexion
        .execute(
            "DELETE FROM dossiers WHERE conversation NOT IN (SELECT id FROM conversations)",
            [],
        )
        .sql()
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::accords::Retenu;

    const UNE: &str = "aaaaaaaa-0000-4000-8000-000000000001";
    const AUTRE: &str = "aaaaaaaa-0000-4000-8000-000000000002";

    fn base() -> (tempfile::TempDir, Connection) {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        drop(crate::Base::ouvrir(&chemin).unwrap());
        (dossier, Connection::open(chemin).unwrap())
    }

    #[test]
    fn hors_d_un_projet_chaque_conversation_a_le_sien_et_un_projet_garde_le_leur() {
        let (_dossier, connexion) = base();
        let projet = projets::enregistrer(&connexion, &crate::entree! { "name": "Film" }).unwrap();
        let projet = projet["id"].as_str().unwrap();
        assert!(choisir(&connexion, INBOX, UNE, Some(" F:\\recettes ")).unwrap());
        assert!(!choisir(&connexion, INBOX, UNE, Some("F:\\recettes")).unwrap());
        // (Dans la même milliseconde, aucun des deux ne serait le dernier.)
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert!(choisir(&connexion, INBOX, AUTRE, Some("F:\\site")).unwrap());
        assert!(choisir(&connexion, projet, UNE, Some("F:\\film")).unwrap());
        let lu = |projet: &str, conversation: &str| choisi(&connexion, projet, conversation).unwrap();
        assert_eq!(lu(INBOX, UNE).as_deref(), Some("F:\\recettes"));
        assert_eq!(lu(INBOX, AUTRE).as_deref(), Some("F:\\site"));
        // Dans le projet, la conversation n'y change rien.
        assert_eq!(
            [lu(projet, UNE), lu(projet, AUTRE)],
            [0; 2].map(|_| Some("F:\\film".to_string()))
        );
        assert_eq!(derniers(&connexion, 5).unwrap(), ["F:\\site", "F:\\recettes"]);
        assert_eq!(derniers(&connexion, 1).unwrap().len(), 1);
        assert!(choisir(&connexion, INBOX, UNE, None).unwrap());
        assert_eq!(lu(INBOX, UNE), None);
        // Aucune n'est enregistrée : au lancement, plus rien n'en reste.
        assert_eq!(elaguer(&connexion).unwrap(), 1);
        assert_eq!(derniers(&connexion, 5).unwrap(), [""; 0]);
    }

    /// Un accord donné pour un dossier ne vaut pas dans celui qu'une autre conversation vient de choisir. Celui qui n'a de sens que
    /// sans dossier, si : d'autres conversations n'en ont pas.
    #[test]
    fn choisir_un_dossier_n_etend_aucun_accord_donne_pour_un_autre() {
        let (_dossier, connexion) = base();
        choisir(&connexion, INBOX, UNE, Some("F:\\recettes")).unwrap();
        for retenu in [
            Retenu::EcritureDedans,
            Retenu::Commande("npm test".into()),
            Retenu::EcriturePartout,
            Retenu::Site("docs.rs".into()),
        ] {
            accords::retenir(&connexion, INBOX, &retenu).unwrap();
        }
        choisir(&connexion, INBOX, AUTRE, Some("F:\\site")).unwrap();
        assert_eq!(
            accords::liste(&connexion, INBOX).unwrap(),
            [Retenu::EcriturePartout, Retenu::Site("docs.rs".into())]
        );
    }
}
