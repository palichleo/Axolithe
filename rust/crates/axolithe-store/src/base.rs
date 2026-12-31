//! La base : son ouverture, son format (`PRAGMA user_version`), ses migrations et la sauvegarde qui les précède.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axolithe_core::{Code, Probleme};
use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, ErrorCode, OpenFlags};

/// Une marche du format : le SQL qui fait passer la base au format `version`.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    pub version: i64,
    pub sql: &'static str,
}

/// Les formats de la base, dans l'ordre. Le dernier est celui que ce programme écrit.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        sql: include_str!("../migrations/0001.sql"),
    },
    Migration {
        version: 2,
        sql: include_str!("../migrations/0002.sql"),
    },
    Migration {
        version: 3,
        sql: include_str!("../migrations/0003.sql"),
    },
    Migration {
        version: 4,
        sql: include_str!("../migrations/0004.sql"),
    },
    Migration {
        version: 5,
        sql: include_str!("../migrations/0005.sql"),
    },
    Migration {
        version: 6,
        sql: include_str!("../migrations/0006.sql"),
    },
    Migration {
        version: 7,
        sql: include_str!("../migrations/0007.sql"),
    },
    Migration {
        version: 8,
        sql: include_str!("../migrations/0008.sql"),
    },
    Migration {
        version: 9,
        sql: include_str!("../migrations/0009.sql"),
    },
    Migration {
        version: 10,
        sql: include_str!("../migrations/0010.sql"),
    },
    Migration {
        version: 11,
        sql: include_str!("../migrations/0011.sql"),
    },
    Migration {
        version: 12,
        sql: include_str!("../migrations/0012.sql"),
    },
    Migration {
        version: 13,
        sql: include_str!("../migrations/0013.sql"),
    },
    Migration {
        version: 14,
        sql: include_str!("../migrations/0014.sql"),
    },
    Migration {
        version: 15,
        sql: include_str!("../migrations/0015.sql"),
    },
    Migration {
        version: 16,
        sql: include_str!("../migrations/0016.sql"),
    },
    Migration {
        version: 17,
        sql: include_str!("../migrations/0017.sql"),
    },
    Migration {
        version: 18,
        sql: include_str!("../migrations/0018.sql"),
    },
    Migration {
        version: 19,
        sql: include_str!("../migrations/0019.sql"),
    },
    Migration {
        version: 20,
        sql: include_str!("../migrations/0020.sql"),
    },
];

/// Le format que ce programme écrit.
pub const DERNIER: i64 = 20;

/// Où en est une base d'avant qu'on met au dernier format : des minutes, avec des années de conversations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Avancee {
    /// La copie qui précède les changements ; sinon, les formats.
    pub copie: bool,
    pub fait: u64,
    pub total: u64,
    /// Change tant que SQLite travaille, même sans autre nombre à dire.
    pub battement: u64,
}

type Dire = Arc<dyn Fn(Avancee) + Send + Sync>;

/// Avant de changer le format d'une base, elle se copie ; une copie qu'on ouvre pour la remettre à neuf, elle, est déjà jetable.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Garde {
    CelleDAvant,
    Rien,
}

/// Les pages copiées d'un pas, et les opérations de SQLite entre deux battements : une fraction de seconde sur une machine lente.
const PAGES: i32 = 256;
const OPERATIONS: i32 = 200_000;
/// Une base qu'un autre programme tient se redemande à ce pas, une demi-minute de suite au plus : l'échec est dit ensuite.
const TENUE: Duration = Duration::from_millis(50);
pub(crate) const PATIENCE: Duration = Duration::from_secs(30);

/// La base ouverte, partagée par tout le serveur. Une connexion, gardée sous un verrou : SQLite écrit une chose
/// à la fois de toute façon, et les lectures sont courtes.
#[derive(Clone)]
pub struct Base {
    connexion: Arc<Mutex<Connection>>,
    chemin: PathBuf,
}

impl std::fmt::Debug for Base {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Base").field("chemin", &self.chemin).finish()
    }
}

/// La connexion à la base `chemin`, réglée, et son format tel qu'elle a été trouvée.
fn brancher(chemin: &Path, en_plus: OpenFlags) -> Result<(Connection, i64), Probleme> {
    let connexion = Connection::open_with_flags(
        chemin,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX | en_plus,
    )
    .map_err(|erreur| illisible(chemin, erreur))?;
    // Lire le format est la première lecture : un fichier qui n'est pas une base s'arrête là, intact.
    let format = format_de(&connexion).map_err(|erreur| illisible(chemin, erreur))?;
    connexion
        .execute_batch(
            // WAL : les lectures n'attendent pas les écritures. FULL : une écriture finie survit à une coupure.
            // `secure_delete` : ce qui est effacé quitte le fichier ; sans lui, SQLite n'en libère que la place.
            "PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL; PRAGMA foreign_keys = ON; \
             PRAGMA busy_timeout = 5000; PRAGMA secure_delete = ON;",
        )
        .map_err(|erreur| illisible(chemin, erreur))?;
    Ok((connexion, format))
}

/// Une copie de la base, dépliée à part, ouverte et mise au dernier format : ce qui efface dans la base efface dans elle.
pub(crate) fn ouvrir_une_copie(chemin: &Path) -> Result<Connection, Probleme> {
    let (mut connexion, format) = brancher(chemin, OpenFlags::empty())?;
    if format == 0 {
        return Err(illisible(chemin, "vide"));
    }
    let muet = Arc::new(|_| {}) as Dire;
    migrer(&mut connexion, chemin, format, MIGRATIONS, &muet, Garde::Rien)?;
    Ok(connexion)
}

fn illisible(chemin: &Path, cause: impl std::fmt::Display) -> Probleme {
    Probleme::new(Code::BaseIllisible)
        .avec("chemin", chemin.display())
        .cause(cause)
}

impl Base {
    /// Ouvre (ou crée) la base à `chemin` et la met au dernier format.
    pub fn ouvrir(chemin: &Path) -> Result<Base, Probleme> {
        Base::ouvrir_en_disant(chemin, |_| {})
    }

    /// Comme `ouvrir` ; `dire` suit la mise au dernier format, s'il y en a une à faire.
    pub fn ouvrir_en_disant(chemin: &Path, dire: impl Fn(Avancee) + Send + Sync + 'static) -> Result<Base, Probleme> {
        let (base, neuve) = Base::preparer(chemin, MIGRATIONS, &(Arc::new(dire) as Dire))?;
        crate::blocs::a_l_ouverture(&base.tenir(), neuve)?;
        Ok(base)
    }

    /// Au format de ces `migrations` seulement : une base d'avant, pour les essais.
    #[cfg(test)]
    pub(crate) fn ouvrir_avec(chemin: &Path, migrations: &[Migration]) -> Result<Base, Probleme> {
        Ok(Base::preparer(chemin, migrations, &(Arc::new(|_| {}) as Dire))?.0)
    }

    /// La base au dernier format, et si elle vient d'être créée.
    fn preparer(chemin: &Path, migrations: &[Migration], dire: &Dire) -> Result<(Base, bool), Probleme> {
        let (mut connexion, format) = brancher(chemin, OpenFlags::SQLITE_OPEN_CREATE)?;
        migrer(&mut connexion, chemin, format, migrations, dire, Garde::CelleDAvant)?;
        let base = Base {
            connexion: Arc::new(Mutex::new(connexion)),
            chemin: chemin.to_path_buf(),
        };
        Ok((base, format == 0))
    }

    /// Le format de la base ouverte.
    pub async fn format(&self) -> Result<i64, Probleme> {
        self.avec(|connexion| format_de(connexion)).await
    }

    /// Fait `travail` sur la connexion, hors du fil des demandes. Une erreur de SQLite est une erreur inattendue, sauf
    /// le disque plein (sa cause va au journal) ; ce que l'utilisateur doit lire se vérifie avant, dans le domaine.
    pub async fn avec<T, F>(&self, travail: F) -> Result<T, Probleme>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> rusqlite::Result<T> + Send + 'static,
    {
        let connexion = self.connexion.clone();
        tokio::task::spawn_blocking(move || {
            // Une transaction interrompue par une panique est annulée par SQLite : la connexion reste sûre.
            let mut connexion = connexion.lock().unwrap_or_else(PoisonError::into_inner);
            travail(&mut connexion)
        })
        .await
        .map_err(Probleme::interne)?
        .sql()
    }

    /// La connexion tenue sur ce fil : pour ce qui n'est pas une demande (la reprise, un essai).
    pub fn tenir(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.connexion.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Comme `avec`, pour un travail qui dit lui-même ses refus (un `Probleme`) : une erreur de SQLite y devient
    /// une erreur inattendue par `Sql::sql`.
    pub async fn faire<T, F>(&self, travail: F) -> Result<T, Probleme>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T, Probleme> + Send + 'static,
    {
        let connexion = self.connexion.clone();
        tokio::task::spawn_blocking(move || {
            let mut connexion = connexion.lock().unwrap_or_else(PoisonError::into_inner);
            travail(&mut connexion)
        })
        .await
        .map_err(Probleme::interne)?
    }
}

/// Une erreur de SQLite dans un travail qui dit ses refus : le disque plein est dit, toute autre est une erreur
/// inattendue ; sa cause va au journal.
pub trait Sql<T> {
    fn sql(self) -> Result<T, Probleme>;
}

impl<T> Sql<T> for rusqlite::Result<T> {
    fn sql(self) -> Result<T, Probleme> {
        self.map_err(|erreur| match erreur.sqlite_error_code() {
            Some(ErrorCode::DiskFull) => Probleme::new(Code::BaseDisquePlein).cause(erreur),
            Some(_) | None => Probleme::interne(erreur),
        })
    }
}

pub(crate) fn format_de(connexion: &Connection) -> rusqlite::Result<i64> {
    connexion.query_row("PRAGMA user_version", [], |ligne| ligne.get(0))
}

/// Après un effacement pour de bon, une fois écrit : le journal de SQLite (`-wal`) garde les pages d'avant jusqu'à être vidé.
/// Faux : il ne l'est pas, et `effacement::finir`, seul à l'appeler, recommencera.
pub(crate) fn vider_le_journal(connexion: &Connection) -> bool {
    let occupe = connexion.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |ligne| ligne.get::<_, i64>(0));
    match occupe {
        Ok(0) => true,
        Ok(_) => false,
        Err(erreur) => {
            tracing::warn!("journal de la base non vidé après un effacement : {erreur}");
            false
        }
    }
}

/// La base entière copiée dans `vers`, telle qu'elle est. `patience` : ce qu'elle attend un autre programme qui la tient.
/// `suivre` : où elle en est, à chaque pas ; faux l'arrête là.
pub(crate) fn copier(
    connexion: &Connection,
    vers: &Path,
    patience: Duration,
    suivre: &mut dyn FnMut(Avancee) -> bool,
) -> rusqlite::Result<()> {
    let mut autre = Connection::open(vers)?;
    let copie = Backup::new(connexion, &mut autre)?;
    let (mut battement, mut tenue) = (0, None::<Instant>);
    loop {
        match copie.step(PAGES)? {
            StepResult::Done => return Ok(()),
            StepResult::More => tenue = None,
            // Un autre programme la tient (une sauvegarde, un antivirus) : l'attendre n'est pas avancer, et ne se dit pas.
            StepResult::Busy | StepResult::Locked | _ => {
                if tenue.get_or_insert_with(Instant::now).elapsed() >= patience {
                    return Err(dite(rusqlite::ffi::SQLITE_BUSY));
                }
                std::thread::sleep(TENUE);
                continue;
            }
        }
        let ou = copie.progress();
        let (total, reste) = (
            u64::from(ou.pagecount.unsigned_abs()),
            u64::from(ou.remaining.unsigned_abs()),
        );
        battement += 1;
        let continuer = suivre(Avancee {
            copie: true,
            fait: total.saturating_sub(reste),
            total,
            battement,
        });
        if !continuer {
            return Err(dite(rusqlite::ffi::SQLITE_INTERRUPT));
        }
    }
}

/// L'erreur que SQLite dirait sous ce numéro.
fn dite(numero: i32) -> rusqlite::Error {
    rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(numero), None)
}

fn migrer(
    connexion: &mut Connection,
    chemin: &Path,
    format: i64,
    migrations: &[Migration],
    dire: &Dire,
    garde: Garde,
) -> Result<(), Probleme> {
    let connu = migrations.last().map_or(0, |migration| migration.version);
    if format > connu {
        return Err(Probleme::new(Code::BaseTropRecente)
            .avec("trouve", format)
            .avec("connu", connu));
    }
    let a_faire: Vec<&Migration> = migrations
        .iter()
        .filter(|migration| migration.version > format)
        .collect();
    if a_faire.is_empty() {
        return Ok(());
    }
    // Une base qui a déjà un format est copiée telle quelle avant d'être changée ; une base neuve n'a rien à garder.
    if format > 0 && garde == Garde::CelleDAvant {
        let sauvegarde = crate::copies::avant_le_format(chemin, format);
        let mut suivre = |avancee| {
            dire(avancee);
            true
        };
        copier(connexion, &sauvegarde, PATIENCE, &mut suivre)
            .map_err(|erreur| Probleme::new(Code::SauvegardeBaseImpossible).cause(erreur))?;
        tracing::info!("base sauvegardée avant migration : {}", sauvegarde.display());
    }
    let (total, faits) = (a_faire.len() as u64, Arc::new(AtomicU64::new(0)));
    let (compte, suivre) = (faits.clone(), dire.clone());
    let mut battement = 0;
    let battre = move || {
        battement += 1;
        suivre(Avancee {
            copie: false,
            fait: compte.load(Ordering::Relaxed),
            total,
            battement,
        });
        false
    };
    connexion
        .progress_handler(OPERATIONS, Some(battre))
        .map_err(Probleme::interne)?;
    for migration in a_faire {
        let transaction = connexion.transaction().map_err(Probleme::interne)?;
        transaction
            .execute_batch(migration.sql)
            .and_then(|()| transaction.pragma_update(None, "user_version", migration.version))
            .and_then(|()| transaction.commit())
            .map_err(|erreur| {
                Probleme::interne(format!("migration vers le format {} : {erreur}", migration.version))
            })?;
        tracing::info!("base au format {}", migration.version);
        faits.fetch_add(1, Ordering::Relaxed);
    }
    // Ce qu'un format a retiré quitte aussi le journal de SQLite.
    vider_le_journal(connexion);
    connexion
        .progress_handler(0, None::<fn() -> bool>)
        .map_err(Probleme::interne)
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::copies::avant_le_format as sauvegarde_de;

    fn tables(base: &Connection) -> Vec<String> {
        let mut requete = base
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .expect("requête");
        requete
            .query_map([], |ligne| ligne.get(0))
            .expect("tables")
            .map(|nom| nom.expect("nom"))
            .collect()
    }

    /// Une mise à jour attend tant que la base avance : la copie se compte, puis les formats, et SQLite bat entre deux nombres.
    #[test]
    fn la_mise_au_dernier_format_dit_ou_elle_en_est() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        let base = Base::ouvrir_avec(&chemin, &MIGRATIONS[..12]).unwrap();
        base.tenir()
            .execute_batch(
                "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 3000) \
                 INSERT INTO reglages (cle, json) SELECT 'essai-' || i, printf('%.2000c', 'x') FROM n;",
            )
            .unwrap();
        drop(base);
        let dites = Arc::new(Mutex::new(Vec::new()));
        let vues = dites.clone();
        drop(Base::ouvrir_en_disant(&chemin, move |a| vues.lock().unwrap().push(a)).unwrap());
        let dites = dites.lock().unwrap();
        let copie: Vec<_> = dites.iter().filter(|a| a.copie).collect();
        assert!(copie.len() > 2 && copie.is_sorted_by_key(|a| a.fait), "{copie:?}");
        assert!(copie.last().is_some_and(|a| a.fait <= a.total && a.fait * 2 > a.total));
        assert!(
            dites.windows(2).all(|deux| deux[0] != deux[1]),
            "chaque signe diffère du précédent"
        );
    }

    #[tokio::test]
    async fn une_base_neuve_est_au_dernier_format() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        let base = Base::ouvrir(&chemin).unwrap();
        assert_eq!(base.format().await.unwrap(), DERNIER);
        let (noms, inbox) = base
            .avec(|connexion| {
                let inbox: String =
                    connexion.query_row("SELECT nom FROM projets WHERE id = 'inbox'", [], |ligne| ligne.get(0))?;
                Ok((tables(connexion), inbox))
            })
            .await
            .unwrap();
        for table in [
            "reglages",
            "projets",
            "conversations",
            "messages",
            "creations",
            "sorties",
            "bobines",
            "tours",
        ] {
            assert!(noms.iter().any(|nom| nom == table), "table {table} absente");
        }
        assert_eq!(inbox, "Conversations");
        // Une base neuve n'a pas de sauvegarde.
        assert!(!sauvegarde_de(&chemin, 0).exists());
    }

    #[tokio::test]
    async fn le_disque_plein_se_dit_et_les_autres_erreurs_restent_inattendues() {
        let dossier = tempfile::tempdir().unwrap();
        let base = Base::ouvrir(&dossier.path().join("axolithe.sqlite")).unwrap();
        base.avec(|connexion| connexion.execute_batch("CREATE TABLE gros (texte TEXT); PRAGMA max_page_count = 1"))
            .await
            .unwrap();
        // (SQLite n'a plus le droit de grandir : la même erreur que celle d'un disque plein.)
        let ecrire =
            |connexion: &mut Connection| connexion.execute("INSERT INTO gros VALUES (?1)", ["x".repeat(100_000)]);
        for refus in [
            base.avec(ecrire).await.unwrap_err(),
            base.faire(move |connexion| ecrire(connexion).sql()).await.unwrap_err(),
        ] {
            assert_eq!((refus.code, refus.statut), (Code::BaseDisquePlein, 507));
            assert_eq!(refus.texte(), "Le disque est plein.");
            assert!(refus.cause_journal().is_some());
        }
        let autre = base
            .avec(|connexion| connexion.execute("INSERT INTO absente VALUES (1)", []))
            .await;
        assert_eq!(autre.unwrap_err().code, Code::ErreurInattendue);
    }

    #[tokio::test]
    async fn rouvrir_ne_change_rien() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        drop(Base::ouvrir(&chemin).unwrap());
        let base = Base::ouvrir(&chemin).unwrap();
        assert_eq!(base.format().await.unwrap(), DERNIER);
        assert!(!sauvegarde_de(&chemin, DERNIER).exists());
    }

    /// Un autre programme tient la base : la copie patiente sans se dire avancée, puis échoue. Rendue, elle se fait.
    #[test]
    fn une_base_tenue_par_un_autre_programme_finit_par_se_dire() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        let base = Connection::open(&chemin).unwrap();
        base.execute_batch("CREATE TABLE a (x INTEGER); INSERT INTO a VALUES (7);")
            .unwrap();
        base.busy_timeout(Duration::ZERO).unwrap();
        let autre = Connection::open(&chemin).unwrap();
        autre.execute_batch("BEGIN EXCLUSIVE;").unwrap();
        let signes = Arc::new(AtomicU64::new(0));
        let comptes = signes.clone();
        let mut suivre = move |_| {
            comptes.fetch_add(1, Ordering::SeqCst);
            true
        };
        let mut copie = |nom: &str, patience| copier(&base, &dossier.path().join(nom), patience, &mut suivre);
        let ratee = copie("tenue.sqlite", Duration::from_millis(200)).unwrap_err();
        assert_eq!(ratee.sqlite_error_code(), Some(ErrorCode::DatabaseBusy));
        assert_eq!(signes.load(Ordering::SeqCst), 0);
        autre.execute_batch("ROLLBACK;").unwrap();
        copie("rendue.sqlite", Duration::ZERO).unwrap();
    }

    #[tokio::test]
    async fn une_migration_est_precedee_d_une_sauvegarde() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        let premiere = [Migration {
            version: 1,
            sql: "CREATE TABLE a (x INTEGER); INSERT INTO a VALUES (7);",
        }];
        drop(Base::ouvrir_avec(&chemin, &premiere).unwrap());
        let deux = [
            premiere[0],
            Migration {
                version: 2,
                sql: "ALTER TABLE a ADD COLUMN y INTEGER;",
            },
        ];
        let base = Base::ouvrir_avec(&chemin, &deux).unwrap();
        assert_eq!(base.format().await.unwrap(), 2);
        let sauvegarde = Connection::open(sauvegarde_de(&chemin, 1)).unwrap();
        assert_eq!(format_de(&sauvegarde).unwrap(), 1);
        let x: i64 = sauvegarde
            .query_row("SELECT x FROM a", [], |ligne| ligne.get(0))
            .unwrap();
        assert_eq!(x, 7);
    }

    #[tokio::test]
    async fn une_migration_ratee_laisse_la_base_au_format_d_avant() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        let premiere = [Migration {
            version: 1,
            sql: "CREATE TABLE a (x INTEGER);",
        }];
        drop(Base::ouvrir_avec(&chemin, &premiere).unwrap());
        let ratee = [
            premiere[0],
            Migration {
                version: 2,
                sql: "CREATE TABLE b (y INTEGER); PAS DU SQL;",
            },
        ];
        assert!(Base::ouvrir_avec(&chemin, &ratee).is_err());
        let base = Base::ouvrir_avec(&chemin, &premiere).unwrap();
        assert_eq!(base.format().await.unwrap(), 1);
        let noms = base.avec(|connexion| Ok(tables(connexion))).await.unwrap();
        assert!(!noms.iter().any(|nom| nom == "b"));
    }

    #[test]
    fn une_base_plus_recente_est_laissee_telle_quelle() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        Connection::open(&chemin)
            .unwrap()
            .pragma_update(None, "user_version", 99)
            .unwrap();
        let erreur = Base::ouvrir(&chemin).unwrap_err();
        assert_eq!(erreur.code, Code::BaseTropRecente);
        assert!(erreur.texte().contains("format 99"));
        assert_eq!(format_de(&Connection::open(&chemin).unwrap()).unwrap(), 99);
    }

    #[test]
    fn un_fichier_qui_n_est_pas_une_base_n_est_pas_touche() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        std::fs::write(
            &chemin,
            b"ceci n'est pas une base, mais un texte assez long pour un en-tete",
        )
        .unwrap();
        let erreur = Base::ouvrir(&chemin).unwrap_err();
        assert_eq!(erreur.code, Code::BaseIllisible);
        assert_eq!(
            std::fs::read(&chemin).unwrap(),
            b"ceci n'est pas une base, mais un texte assez long pour un en-tete"
        );
    }
    #[test]
    fn au_format_17_les_versions_gardees_et_les_anciens_noms_du_journal_quittent_le_fichier() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        let base = Base::ouvrir_avec(&chemin, &MIGRATIONS[..16]).unwrap();
        base.tenir()
            .execute_batch(
                r#"INSERT INTO conversations (id, projet, titre, titre_montre, cree_le, modifie_le, revision, consignes, premier,
                       apercu, nombre_messages) VALUES ('c', 'inbox', 'Le phare', 'Le phare', 'x', 'x', 1, '', '', '', 0);
                   INSERT INTO versions_conversation (conversation, garde_le, json) VALUES ('c', 'x', '{"messages":"zyxoquar"}');
                   INSERT INTO journal (le, evenement, conversation, json) VALUES
                       ('x', 'version gardée', 'c', '{"id":"c","title":"zyxoquar","messages":2}'),
                       ('x', 'corbeille', 'c', '{"id":"c","title":"Le phare"}');"#,
            )
            .unwrap();
        drop(base);
        let base = Base::ouvrir(&chemin).unwrap();
        let journal = serde_json::json!(crate::journal::lignes(&base.tenir()).unwrap());
        assert_eq!(
            journal,
            serde_json::json!([{"id": "c", "messages": 2}, {"id": "c", "title": "Le phare"}])
        );
        drop(base);
        let octets = std::fs::read(&chemin).unwrap();
        assert!(!octets.windows(8).any(|bout| bout == b"zyxoquar"));
    }

    /// Tout ce que chaque table tient, ligne par ligne.
    fn contenu(connexion: &Connection) -> std::collections::BTreeMap<String, Vec<String>> {
        let lire = |table: &String| {
            let mut requete = connexion.prepare(&format!("SELECT * FROM {table}")).unwrap();
            let colonnes = requete.column_count();
            let lignes = requete.query_map([], |ligne| {
                let valeurs = (0..colonnes).map(|rang| ligne.get::<_, rusqlite::types::Value>(rang));
                Ok(format!("{:?}", valeurs.collect::<rusqlite::Result<Vec<_>>>()?))
            });
            let mut lues: Vec<String> = lignes.unwrap().map(Result::unwrap).collect();
            lues.sort();
            lues
        };
        // (Un index de mots tient ses tables à lui, que SQLite range comme il veut.)
        let noms = tables(connexion)
            .into_iter()
            .filter(|nom| !nom.starts_with("passages_mots"));
        noms.map(|nom| (nom.clone(), lire(&nom))).collect()
    }

    /// « Écrire sur tout l'ordinateur », gardé pour les conversations sans projet, est oublié une fois (Léo, 28/12) : lui seul.
    #[test]
    fn au_format_20_les_conversations_sans_projet_n_ecrivent_plus_partout() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        let base = Base::ouvrir_avec(&chemin, &MIGRATIONS[..19]).unwrap();
        base.tenir()
            .execute_batch(
                r"INSERT INTO accords (projet, genre, commande, retenu_le) VALUES
                      ('inbox', 'ecriture-partout', '', 'x'), ('inbox', 'lecture-partout', '', 'x'),
                      ('inbox', 'commande', 'npm test', 'x'), ('inbox', 'ecriture-dossier', 'F:\site', 'x'),
                      ('a1', 'ecriture-partout', '', 'x');",
            )
            .unwrap();
        drop(base);
        let restent = |base: &Base| {
            let connexion = base.tenir();
            let mut requete = connexion
                .prepare("SELECT projet, genre FROM accords ORDER BY projet, genre")
                .unwrap();
            let lignes = requete.query_map([], |ligne| Ok((ligne.get::<_, String>(0)?, ligne.get::<_, String>(1)?)));
            lignes.unwrap().map(Result::unwrap).collect::<Vec<_>>()
        };
        let attendus = [
            ("a1", "ecriture-partout"),
            ("inbox", "commande"),
            ("inbox", "ecriture-dossier"),
            ("inbox", "lecture-partout"),
        ]
        .map(|(projet, genre)| (projet.to_owned(), genre.to_owned()));
        assert_eq!(restent(&Base::ouvrir(&chemin).unwrap()), attendus);
        // Une seule fois : rouvrir n'oublie rien de plus.
        assert_eq!(restent(&Base::ouvrir(&chemin).unwrap()), attendus);
    }

    /// Le dossier que les conversations sans projet partageaient va à chacune, à la corbeille aussi ; un sous-agent suit la sienne,
    /// un projet garde le sien. Rien d'autre ne bouge, la copie d'avant se relit, et une seconde ouverture ne refait rien.
    #[test]
    fn au_format_19_chaque_conversation_sans_projet_garde_le_dossier_commun() {
        for commun in [Some("F:\\Recettes de l'été"), None, Some("  ")] {
            let dossier = tempfile::tempdir().unwrap();
            let chemin = dossier.path().join("axolithe.sqlite");
            let base = Base::ouvrir_avec(&chemin, &MIGRATIONS[..18]).unwrap();
            base.tenir()
                .execute_batch(
                    "INSERT INTO projets (id, nom, rang, workspace) VALUES ('film', 'Film', 1, 'F:\\Film');
                     INSERT INTO conversations (id, projet, titre, titre_montre, cree_le, modifie_le, corbeille_le, parent) VALUES
                         ('ici', 'inbox', 'a', 'a', 'x', '2026-12-01', NULL, NULL), ('la', 'inbox', 'b', 'b', 'x', '2026-12-02', NULL, NULL),
                         ('jetee', 'inbox', 'c', 'c', 'x', '2026-12-03', 'y', NULL), ('agent', 'inbox', 'd', 'd', 'x', 'x', NULL, 'ici'),
                         ('du-film', 'film', 'e', 'e', 'x', 'x', NULL, NULL);
                     INSERT INTO messages (conversation, rang, json) VALUES ('ici', 0, '{\"role\":\"user\",\"content\":\"Bonjour\"}');
                     INSERT INTO accords (projet, genre, commande, retenu_le) VALUES ('inbox', 'commande', 'npm test', 'x');",
                )
                .unwrap();
            base.tenir()
                .execute("UPDATE projets SET workspace = ?1 WHERE id = 'inbox'", [commun])
                .unwrap();
            let avant = contenu(&base.tenir());
            drop(base);

            let base = Base::ouvrir(&chemin).unwrap();
            let mut apres = contenu(&base.tenir());
            let garde = commun.filter(|dossier| !dossier.trim().is_empty());
            for (projet, conversation, attendu) in [
                ("inbox", "ici", garde),
                ("inbox", "la", garde),
                ("inbox", "jetee", garde),
                ("inbox", "agent", garde),
                ("inbox", "neuve", None),
                ("film", "du-film", Some("F:\\Film")),
            ] {
                let choisi = crate::dossiers::choisi(&base.tenir(), projet, conversation).unwrap();
                assert_eq!(choisi.as_deref(), attendu, "{conversation}, {commun:?}");
            }
            let siens = apres.remove("dossiers").unwrap();
            assert_eq!(siens.len(), if garde.is_some() { 3 } else { 0 }, "{siens:?}");
            let sans_dossier =
                base.tenir()
                    .query_row("SELECT workspace FROM projets WHERE id = 'inbox'", [], |ligne| {
                        ligne.get::<_, Option<String>>(0)
                    });
            assert_eq!(sans_dossier.unwrap(), None);
            // Hors de cette case, tout est comme avant.
            let mut attendus = avant.clone();
            for tout in [&mut attendus, &mut apres] {
                tout.get_mut("projets")
                    .unwrap()
                    .retain(|ligne| !ligne.contains("\"inbox\""));
            }
            // Une base d'avant reçoit aussi ses blocs (`crate::blocs`) : une ligne de réglage en plus, la seule.
            let reglages = apres.get_mut("reglages").unwrap();
            let en_tout = reglages.len();
            reglages.retain(|ligne| !ligne.contains("\"blocs\""));
            assert_eq!(reglages.len() + 1, en_tout);
            assert_eq!(apres, attendus);

            let copie = Connection::open(sauvegarde_de(&chemin, 18)).unwrap();
            assert_eq!(format_de(&copie).unwrap(), 18);
            assert_eq!(contenu(&copie), avant);
            drop(copie);

            // L'utilisateur change celui d'une conversation : la rouvrir ne le lui reprend pas.
            crate::dossiers::choisir(&base.tenir(), "inbox", "la", Some("F:\\Site")).unwrap();
            let choisis = contenu(&base.tenir());
            drop(base);
            let base = Base::ouvrir(&chemin).unwrap();
            assert_eq!(contenu(&base.tenir()), choisis);
        }
    }

    /// La boîte d'arrivée refaite pour les avis des programmes garde ce qui y attendait, à sa place.
    #[tokio::test]
    async fn une_base_au_format_12_garde_ses_messages_en_attente() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        drop(Base::ouvrir_avec(&chemin, &MIGRATIONS[..12]).unwrap());
        Connection::open(&chemin)
            .unwrap()
            .execute_batch(
                r#"INSERT INTO arrivees (conversation, nouveau, depose_le) VALUES ('c', '{"message": {"content": "Un."}}', 'x');
                INSERT INTO arrivees (conversation, nouveau, depose_le) VALUES ('c', '{"message": {"content": "Deux."}}', 'y');
                DELETE FROM arrivees WHERE id = 1;"#,
            )
            .unwrap();
        let base = Base::ouvrir(&chemin).unwrap();
        base.avec(|connexion| {
            crate::arrivees::deposer_un_avis(connexion, "c", 1, "fini", false).unwrap();
            let pris = crate::arrivees::prendre(connexion, "c", 9).unwrap();
            let lus: Vec<(i64, &str)> = pris
                .iter()
                .map(|un| (un.id, un.nouveau["message"]["content"].as_str().unwrap()))
                .collect();
            assert_eq!(lus, [(2, "Deux."), (3, "fini")]);
            Ok(())
        })
        .await
        .unwrap();
    }
    #[tokio::test]
    async fn une_base_au_format_3_passe_au_format_4_avec_sa_boite_d_arrivee_et_sans_rien_perdre() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        drop(Base::ouvrir_avec(&chemin, &MIGRATIONS[..3]).unwrap());
        Connection::open(&chemin)
            .unwrap()
            .execute(
                "INSERT INTO accords (projet, genre, commande, retenu_le) VALUES ('inbox', 'commande', 'npm test', 'x')",
                [],
            )
            .unwrap();
        let base = Base::ouvrir(&chemin).unwrap();
        assert_eq!(base.format().await.unwrap(), DERNIER);
        assert!(sauvegarde_de(&chemin, 3).exists());
        base.avec(|connexion| {
            assert_eq!(
                crate::accords::liste(connexion, "inbox").unwrap(),
                [crate::accords::Retenu::Commande("npm test".into())]
            );
            let message = serde_json::json!({"message": {"role": "user", "content": "Après la migration."}});
            crate::arrivees::deposer(connexion, "c", &message).unwrap();
            assert_eq!(crate::arrivees::en_attente(connexion, "c").unwrap().len(), 1);
            Ok(())
        })
        .await
        .unwrap();
    }

    /// Une base au format 5 avec `agent` réglé à `accords`, et ces connexions gardées : le réglage `agent` après.
    async fn agent_apres_le_format_6(accords: &str) -> serde_json::Value {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        drop(Base::ouvrir_avec(&chemin, &MIGRATIONS[..5]).unwrap());
        {
            let connexion = Connection::open(&chemin).unwrap();
            let agent = serde_json::json!({"allume": true, "accords": accords, "avertis": []}).to_string();
            let distants = serde_json::json!({"version": 1, "active": null, "connections": [
                {"id": "1", "preset": "openrouter", "baseUrl": "https://openrouter.ai/api", "model": "anthropic/claude"},
                {"id": "2", "preset": "claude", "baseUrl": "https://api.anthropic.com", "model": "c"},
                {"id": "3", "preset": "mistral", "baseUrl": "https://api.mistral.ai", "model": "a"},
                {"id": "4", "preset": "custom", "baseUrl": "https://API.Mistral.ai:443", "model": "b"},
                {"id": "5", "preset": "custom", "baseUrl": "http://192.168.1.20:8080", "model": "q"},
                {"id": "6", "preset": "ollama", "baseUrl": "http://localhost:80/x", "model": "q"}
            ]})
            .to_string();
            connexion
                .execute(
                    "INSERT INTO reglages (cle, json) VALUES ('agent', ?1), ('remote-llms', ?2)",
                    [agent, distants],
                )
                .unwrap();
            connexion
                .execute(
                    "INSERT INTO accords (projet, genre, commande, retenu_le) VALUES ('inbox', 'ecriture-dehors', '', '2026-12-20T10:00:00.000Z')",
                    [],
                )
                .unwrap();
        }
        let base = Base::ouvrir(&chemin).unwrap();
        assert_eq!(base.format().await.unwrap(), DERNIER);
        assert!(sauvegarde_de(&chemin, 5).exists());
        base.avec(|connexion| {
            // Les accords retenus sont gardés, et les nouveaux genres s'écrivent.
            crate::accords::retenir(connexion, "inbox", &crate::accords::Retenu::LectureDehors).unwrap();
            crate::accords::retenir(connexion, "inbox", &crate::accords::Retenu::EcritureDedans).unwrap();
            let dossier = crate::accords::Retenu::EcritureDossier("F:\\Documents".into());
            crate::accords::retenir(connexion, "inbox", &dossier).unwrap();
            assert_eq!(
                crate::accords::liste(connexion, "inbox").unwrap(),
                [
                    crate::accords::Retenu::EcritureDehors,
                    crate::accords::Retenu::LectureDehors,
                    crate::accords::Retenu::EcritureDedans,
                    dossier
                ]
            );
            Ok(crate::reglages::lire_dans(connexion, crate::reglages::Cle::Agent)
                .unwrap()
                .unwrap())
        })
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn l_ancien_reglage_des_accords_est_repris_une_fois_pour_chaque_fournisseur_connu() {
        // « Tout autoriser » choisi exprès : à tous les fournisseurs connus, un service par son hôte.
        let tous = |niveau: &str| {
            serde_json::json!({
                "local": niveau, "openrouter": niveau, "claude": niveau, "service:api.mistral.ai": niveau,
                "service:192.168.1.20:8080": niveau, "service:localhost": niveau
            })
        };
        assert_eq!(
            agent_apres_le_format_6("tout").await,
            serde_json::json!({"allume": true, "avertis": [], "niveaux": tous("tout-autoriser")})
        );
        // « Tout refuser » n'existe plus : « Toujours demander » partout.
        assert_eq!(
            agent_apres_le_format_6("rien").await["niveaux"],
            tous("toujours-demander")
        );
        // « Demander », le défaut : rien d'écrit, chacun garde son défaut.
        assert_eq!(
            agent_apres_le_format_6("demander").await,
            serde_json::json!({"allume": true, "avertis": []})
        );
    }

    #[tokio::test]
    async fn le_workspace_garde_par_le_reglage_agent_passe_au_projet() {
        assert_eq!(MIGRATIONS.last().map(|m| m.version), Some(DERNIER));
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        drop(Base::ouvrir_avec(&chemin, &MIGRATIONS[..1]).unwrap());
        {
            let connexion = Connection::open(&chemin).unwrap();
            connexion
                .execute_batch(
                    r#"INSERT INTO projets (id, nom, rang) VALUES ('a1', 'Film', 1), ('b2', 'Son', 2), ('c3', 'Vide', 3);
                    INSERT INTO reglages (cle, json) VALUES ('agent',
                        '{"allume":true,"workspaces":{"inbox":"F:\\Projets\\phare","a1":"  ","b2":3},"autre":1}');"#,
                )
                .unwrap();
        }
        // (Au format 19, celui des conversations sans projet passe à chacune : `au_format_19…`.)
        let base = Base::ouvrir_avec(&chemin, &MIGRATIONS[..18]).unwrap();
        assert_eq!(base.format().await.unwrap(), 18);
        let (workspaces, reglage) = base
            .avec(|connexion| {
                let mut requete = connexion.prepare("SELECT id, workspace FROM projets ORDER BY rang")?;
                let lignes = requete
                    .query_map([], |ligne| {
                        Ok((ligne.get::<_, String>(0)?, ligne.get::<_, Option<String>>(1)?))
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                let reglage: String =
                    connexion.query_row("SELECT json FROM reglages WHERE cle = 'agent'", [], |ligne| {
                        ligne.get(0)
                    })?;
                Ok((lignes, reglage))
            })
            .await
            .unwrap();
        assert_eq!(
            workspaces,
            vec![
                ("inbox".to_string(), Some("F:\\Projets\\phare".to_string())),
                ("a1".to_string(), None),
                ("b2".to_string(), None),
                ("c3".to_string(), None),
            ]
        );
        // Le réglage garde le reste, dans son ordre.
        assert_eq!(reglage, r#"{"allume":true,"autre":1}"#);
        assert!(sauvegarde_de(&chemin, 1).exists());
    }
}
