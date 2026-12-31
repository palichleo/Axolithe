//! Un ancien dossier retrouvé après l'installation, dans une base qui a déjà sa vie : rien d'ici ne change, aucun numéro ne
//! change de sens, rien ne reste à moitié.

use std::collections::BTreeMap;

use axolithe_core::chemins::Dossiers;

use sha2::{Digest as _, Sha256};

use super::*;
use crate::conversations::{self as conversations_d_ici, Raison};
use crate::corbeille;
use crate::prises::STUDIO_ID;
use crate::reglages::{Cle, ecrire_dans};

const VIEILLE: &str = "11111111-0000-4000-8000-0000000000b1";
const DU_FILM: &str = "11111111-0000-4000-8000-0000000000b2";
const JETEE: &str = "11111111-0000-4000-8000-0000000000b3";
const D_ICI: &str = "11111111-0000-4000-8000-0000000000b4";
const PLUS_TARD: &str = "11111111-0000-4000-8000-0000000000b5";
const FILM: &str = "22222222-0000-4000-8000-0000000000b1";
/// Écrit partout où une ancienne conversation laisse quelque chose.
const MOT: &str = "zyxoquarvimbelstrode";
const REFERENCE: &str = "55555555-0000-4000-8000-0000000000b1";
const BOBINE: &str = "66666666-0000-4000-8000-0000000000b1";

fn creation(rang: u8) -> String {
    format!("33333333-0000-4000-8000-0000000000{rang:02x}")
}

fn jointe() -> String {
    format!("original-{}.png", hex::encode(Sha256::digest("jointe")))
}

fn ecrire(chemin: &Path, contenu: impl AsRef<[u8]>) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, contenu).unwrap();
}

fn conversation(dossier: &Path, id: &str, projet: &str, mot: &str) {
    let fiche = json!({
        "version": 1, "id": id, "title": mot, "projectId": projet, "createdAt": "2026-11-01T10:00:00.000Z",
        "updatedAt": "2026-11-02T10:00:00.000Z", "incomplete": false, "revision": 1,
        "messages": [{ "role": "user", "content": mot }, { "role": "assistant", "content": "Oui." }],
    });
    ecrire(&dossier.join(id).join("conversation.json"), fiche.to_string());
}

/// Une création numérotée `prise` ; `contenu` : son fichier, s'il existe encore.
fn prise(ancien: &Path, conversation: &Path, rang: u8, prise: u64, contenu: Option<&str>) {
    let (id, fichier) = (creation(rang), format!("prise-{rang}.glb"));
    let de = conversation.file_name().unwrap().to_str().unwrap();
    let fiche = json!({
        "version": 1, "mediaType": "object", "id": id, "conversationId": de, "workflowId": "krea-2",
        "workflowName": "Krea 2", "prompt": format!("un renard {MOT}"), "parameters": { "seed": 1 }, "provider": "native",
        "createdAt": format!("2026-11-01T10:{rang:02}:00.000Z"),
        "outputs": [{ "source": { "filename": fichier, "subfolder": "image", "type": "output" }, "take": prise }],
    });
    ecrire(
        &conversation.join("generated").join(&id).join("manifest.json"),
        fiche.to_string(),
    );
    if let Some(contenu) = contenu {
        ecrire(&ancien.join("output").join("image").join(fichier), contenu);
        ecrire(
            &ancien
                .join("data")
                .join("output-manifests")
                .join(format!("prise-{rang}.json")),
            json!({ "prompt": MOT }).to_string(),
        );
    }
}

/// L'ancien dossier : deux conversations (« Conversations », prise 5 ; « Le film », prise 2), une troisième à la corbeille
/// (prise 4), deux créations du Studio d'avant (l'une sans fichier), une référence, une bobine, ses réglages et une clé.
fn ancien(racine: &Path) -> PathBuf {
    let ancien = racine.join("ancien");
    let (historique, data) = (ancien.join("history"), ancien.join("data"));
    conversation(&historique, VIEILLE, INBOX, "reprends la prise 5");
    ecrire(&historique.join(VIEILLE).join(jointe()), "jointe");
    prise(&ancien, &historique.join(VIEILLE), 1, 5, Some("un renard d'avant"));
    conversation(&historique, DU_FILM, FILM, "le plan");
    prise(&ancien, &historique.join(DU_FILM), 2, 2, Some("un plan"));
    // L'image d'un objet 3D porte son nom ; un autre fichier qui le porte n'est à personne.
    for rang in [1, 2, 3] {
        for (extension, contenu) in [("png", MOT), ("txt", "autre")] {
            ecrire(
                &ancien
                    .join("output")
                    .join("image")
                    .join(format!("prise-{rang}.{extension}")),
                contenu,
            );
        }
    }
    conversation(&historique.join(".corbeille"), JETEE, INBOX, "jetée");
    prise(&ancien, &historique.join(".corbeille").join(JETEE), 3, 4, Some("jetée"));
    prise(&ancien, &historique.join(STUDIO_ID), 4, 1, Some("du studio"));
    prise(&ancien, &historique.join(STUDIO_ID), 5, 2, None);
    let projets = json!([{ "id": INBOX, "name": "Conversations" }, { "id": FILM, "name": "Le film" }]);
    ecrire(&data.join("projects.json"), projets.to_string());
    let compteurs = json!({ "version": 1, "projects": { INBOX: 6, FILM: 2 }, "erased": { INBOX: [3] } });
    ecrire(&data.join("takes.json"), compteurs.to_string());
    let reference = json!({
        "version": 1, "id": REFERENCE, "mime": "image/png", "name": "renard.png", "size": 9, "enabled": true, "ready": true,
        "description": "", "frames": [], "createdAt": "2026-11-01T10:00:00.000Z",
    });
    let references = data.join("resources");
    ecrire(&references.join(REFERENCE).join("manifest.json"), reference.to_string());
    ecrire(&references.join(REFERENCE).join("source.png"), "reference");
    ecrire(
        &references.join("references.json"),
        json!({ "version": 2, "projects": { INBOX: { "next": 8, "ids": { REFERENCE: 7 } } } }).to_string(),
    );
    ecrire(
        &data.join("montages").join(FILM).join(format!("{BOBINE}.json")),
        json!({ "id": BOBINE }).to_string(),
    );
    ecrire(
        &data.join("thumbnails").join(format!("{VIEILLE}.{}.0.jpg", creation(1))),
        "petite",
    );
    ecrire(
        &data.join("thumbnails").join(format!("{JETEE}.{}.0.jpg", creation(3))),
        "petite",
    );
    ecrire(&data.join("config.json"), r#"{"contextSize":4096}"#);
    ecrire(&data.join("cloud-keys.json"), r#"{"runware":"cle-d-avant"}"#);
    ancien
}

/// La base d'aujourd'hui : une conversation, sa prise 5 (dont le fichier porte le nom d'un d'avant), un réglage.
fn aujourd_hui(racine: &Path) -> (Dossiers, Base) {
    let cible = Dossiers::depuis(racine.join("donnees"), None, PathBuf::new());
    fs::create_dir_all(&cible.donnees).unwrap();
    let base = Base::ouvrir(&cible.base()).unwrap();
    {
        let connexion = base.tenir();
        ecrire_dans(&connexion, Cle::Config, Some(&json!({ "contextSize": 8192 }))).unwrap();
        connexion
            .execute_batch(&format!(
                "INSERT INTO conversations (id, projet, titre, titre_montre, cree_le, modifie_le)
                    VALUES ('{D_ICI}', 'inbox', 'ici', 'ici', '2026-12-20T10:00:00.000Z', '2026-12-20T10:00:00.000Z');
                 INSERT INTO messages VALUES ('{D_ICI}', 0, '{{\"role\":\"user\",\"content\":\"reprends la prise 5\"}}');
                 INSERT INTO creations (id, conversation, media, fournisseur, workflow_id, workflow_nom, prompt, parametres, cree_le)
                    VALUES ('{0}', '{D_ICI}', 'image', 'native', 'krea-2', 'Krea 2', 'un lac', '{{}}', '2026-12-20T10:00:00.000Z');
                 INSERT INTO sorties (creation, rang, source_dossier, source_nom, prise) VALUES ('{0}', 0, 'image', 'prise-1.glb', 5);
                 INSERT INTO compteurs_prises VALUES ('inbox', 5);",
                creation(99)
            ))
            .unwrap();
    }
    ecrire(&cible.sorties.join("image").join("prise-1.glb"), "un lac d'aujourd'hui");
    ecrire(&cible.donnees.join("output-manifests").join("prise-1.json"), "sa fiche");
    (cible, base)
}

/// Chaque ligne de chaque table, en texte : de quoi voir ce qui change.
fn tout(base: &Base) -> BTreeMap<String, Vec<String>> {
    let connexion = base.tenir();
    let tables: Vec<String> = connexion
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'passages_mots%'")
        .unwrap()
        .query_map([], |ligne| ligne.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    tables
        .into_iter()
        .map(|table| {
            let mut requete = connexion.prepare(&format!("SELECT * FROM {table}")).unwrap();
            let colonnes = requete.column_count();
            let lignes = requete
                .query_map([], |ligne| {
                    (0..colonnes)
                        .map(|rang| {
                            ligne
                                .get::<_, rusqlite::types::Value>(rang)
                                .map(|valeur| format!("{valeur:?}"))
                        })
                        .collect::<rusqlite::Result<Vec<_>>>()
                })
                .unwrap()
                .map(|ligne| ligne.unwrap().join(" | "))
                .collect();
            (table, lignes)
        })
        .collect()
}

fn fichiers(dossier: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    super::super::fichiers_sous(dossier)
        .into_iter()
        .filter(|chemin| !chemin.to_string_lossy().contains("axolithe.sqlite"))
        .map(|chemin| {
            (
                chemin.strip_prefix(dossier).unwrap().to_path_buf(),
                fs::read(&chemin).unwrap(),
            )
        })
        .collect()
}

fn dit<T: rusqlite::types::FromSql>(base: &Base, sql: &str) -> T {
    base.tenir().query_row(sql, [], |ligne| ligne.get(0)).unwrap()
}

#[test]
fn les_conversations_d_avant_viennent_a_cote_de_celles_d_ici() {
    let racine = tempfile::tempdir().unwrap();
    let ancien = ancien(racine.path());
    let (cible, base) = aujourd_hui(racine.path());
    let (avant, disque, source) = (tout(&base), fichiers(&cible.donnees), fichiers(&ancien));
    let retrouve = retrouver(&ancien, &base, &cible).unwrap();
    assert_eq!(
        retrouve,
        Retrouve {
            conversations: 2,
            creations: 3,
            references: 1,
            bobines: 1,
            illisibles: 0
        }
    );
    // L'ancien dossier n'a pas bougé, et rien d'ici n'a changé : chaque ligne et chaque fichier d'avant y sont encore, le
    // compteur seul est monté.
    assert_eq!(fichiers(&ancien), source);
    let apres = tout(&base);
    for (table, lignes) in &avant {
        for ligne in lignes.iter().filter(|_| table != "compteurs_prises") {
            assert!(apres[table].contains(ligne), "{table} : {ligne}");
        }
    }
    let poses = fichiers(&cible.donnees);
    for (chemin, contenu) in &disque {
        assert_eq!(poses.get(chemin), Some(contenu), "{}", chemin.display());
    }
    assert_eq!(apres["reglages"], avant["reglages"]);
    // « La prise 5 » de l'ancienne conversation est la sienne, dans son projet ; celle d'ici reste celle d'ici.
    let projet: String = dit(
        &base,
        &format!("SELECT projet FROM conversations WHERE id = '{VIEILLE}'"),
    );
    assert_ne!(projet, INBOX);
    assert_eq!(
        dit::<String>(&base, &format!("SELECT nom FROM projets WHERE id = '{projet}'")),
        ancien_nom::avant("Ancien Axolithe")
    );
    let sienne: (i64, String) = base
        .tenir()
        .query_row(
            "SELECT prise, source_nom FROM sorties WHERE creation = ?1",
            params![creation(1)],
            |ligne| Ok((ligne.get(0)?, ligne.get(1)?)),
        )
        .unwrap();
    assert_eq!(sienne.0, 5);
    let fichier = Path::new("output").join("image").join(sienne.1);
    assert_eq!(poses[&fichier], b"un renard d'avant");
    assert_eq!(poses[&fichier.with_extension("png")], MOT.as_bytes());
    let fiche = Path::new("output-manifests").join(fichier.with_extension("json").file_name().unwrap());
    assert!(poses.contains_key(&fiche));
    assert!(poses.contains_key(&Path::new("output").join("image").join("prise-2.png")));
    assert!(
        poses
            .keys()
            .all(|chemin| chemin.extension().is_none_or(|fin| fin != "txt"))
    );
    assert_eq!(
        dit::<i64>(
            &base,
            &format!("SELECT dernier FROM compteurs_prises WHERE projet = '{projet}'")
        ),
        6
    );
    // Jetée ou effacée pour de bon là-bas : son numéro le dit encore.
    assert_eq!(
        dit::<String>(
            &base,
            &format!("SELECT group_concat(prise) FROM prises_effacees WHERE projet = '{projet}'")
        ),
        "3,4"
    );
    assert_eq!(
        dit::<String>(
            &base,
            "SELECT projet || ' ' || numero || ' ' || json_extract(json, '$.project') FROM references_projet"
        ),
        format!("{projet} 7 {projet}")
    );
    // Un autre projet garde sa place, son nom et ses numéros.
    assert_eq!(
        dit::<String>(&base, &format!("SELECT nom FROM projets WHERE id = '{FILM}'")),
        "Le film"
    );
    assert_eq!(
        dit::<i64>(
            &base,
            &format!("SELECT prise FROM sorties WHERE creation = '{}'", creation(2))
        ),
        2
    );
    // Le Studio d'avant : à la suite des prises d'ici, si son fichier existe encore.
    assert_eq!(
        dit::<i64>(
            &base,
            &format!("SELECT prise FROM sorties WHERE creation = '{}'", creation(4))
        ),
        6
    );
    assert_eq!(
        dit::<i64>(&base, "SELECT dernier FROM compteurs_prises WHERE projet = 'inbox'"),
        6
    );
    assert_eq!(dit::<i64>(&base, "SELECT count(*) FROM creations"), 4);
    // Ses fichiers sont là ; ceux de la corbeille sont restés, l'espace de travail est parti.
    assert!(poses.contains_key(&Path::new("history").join(VIEILLE).join(jointe())));
    assert!(poses.contains_key(&Path::new("resources").join(REFERENCE).join("source.png")));
    for jetee in ["prise-3.glb", "prise-3.png"] {
        assert!(!poses.contains_key(&Path::new("output").join("image").join(jetee)));
    }
    assert_eq!(
        poses.keys().filter(|chemin| chemin.starts_with("thumbnails")).count(),
        1
    );
    assert!(!cible.donnees.join("tmp").join(TRAVAIL).exists());
    // Retrouvées par la recherche, une fois l'index rempli ; aucun souvenir ne s'en fabrique.
    assert_eq!(dit::<i64>(&base, "SELECT count(*) FROM passages_a_faire"), 3);
    assert_eq!(dit::<i64>(&base, "SELECT count(*) FROM a_retenir"), 0);
}

/// Supprimée définitivement, une conversation retrouvée part comme une autre, sa création renommée et ce qui l'accompagne compris.
#[test]
fn retrouvee_puis_effacee_pour_de_bon_il_n_en_reste_pas_un_mot() {
    let racine = tempfile::tempdir().unwrap();
    let ancien = ancien(racine.path());
    let historique = ancien.join("history");
    for (id, projet) in [(VIEILLE, INBOX), (DU_FILM, FILM)] {
        conversation(&historique, id, projet, &format!("le plan {MOT}"));
        ecrire(&historique.join(id).join(jointe()), MOT);
    }
    let (cible, base) = aujourd_hui(racine.path());
    retrouver(&ancien, &base, &cible).unwrap();
    while crate::recherche::index::remplir(&mut base.tenir(), crate::recherche::index::MORCEAU).unwrap() {}
    let porteurs = || {
        base.tenir().execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").unwrap();
        super::super::fichiers_sous(&cible.donnees)
            .into_iter()
            .filter(|chemin| {
                let octets = fs::read(chemin).unwrap();
                octets.windows(MOT.len()).any(|bout| bout == MOT.as_bytes())
            })
            .collect::<Vec<_>>()
    };
    // La base, puis pour chacune sa pièce jointe, son image et sa fiche.
    assert_eq!(
        porteurs()
            .iter()
            .filter(|chemin| !chemin.starts_with(cible.base()))
            .count(),
        7
    );
    let dossiers = corbeille::Dossiers {
        historique: &cible.donnees.join("history"),
        sorties: &cible.sorties,
        donnees: &cible.donnees,
    };
    let pourquoi = corbeille::Pourquoi {
        raison: "user",
        evenement: "effacée",
        onglet: "",
    };
    // Le Studio d'avant garde sa création : elle n'est à aucune conversation.
    base.tenir()
        .execute("UPDATE creations SET prompt = '' WHERE id = ?1", params![creation(4)])
        .unwrap();
    fs::remove_file(cible.donnees.join("output-manifests").join("prise-4.json")).unwrap();
    let session = crate::prises::Session::default();
    for id in [VIEILLE, DU_FILM] {
        let mut connexion = base.tenir();
        conversations_d_ici::mettre_a_la_corbeille(&connexion, id, Raison::Utilisateur, "").unwrap();
        corbeille::effacer_conversation(&mut connexion, &session, &dossiers, id, &pourquoi, false).unwrap();
    }
    assert_eq!(porteurs(), Vec::<PathBuf>::new());
    // Ce qui est d'ici n'est pas parti avec.
    assert!(cible.sorties.join("image").join("prise-1.glb").is_file());
    assert!(cible.donnees.join("output-manifests").join("prise-1.json").is_file());
}

#[test]
fn une_seconde_fois_n_ajoute_que_ce_qui_est_neuf() {
    let racine = tempfile::tempdir().unwrap();
    let ancien = ancien(racine.path());
    let (cible, base) = aujourd_hui(racine.path());
    retrouver(&ancien, &base, &cible).unwrap();
    let (avant, disque) = (tout(&base), fichiers(&cible.donnees));
    // Le même, montré par un de ses dossiers.
    assert!(retrouver(&ancien.join("history"), &base, &cible).unwrap().rien());
    assert_eq!((tout(&base), fichiers(&cible.donnees)), (avant, disque));
    // L'ancienne version a encore servi : sa prise 7 rejoint la même place.
    let projet: String = dit(
        &base,
        &format!("SELECT projet FROM conversations WHERE id = '{VIEILLE}'"),
    );
    conversation(&ancien.join("history"), PLUS_TARD, INBOX, "plus tard");
    prise(&ancien, &ancien.join("history").join(PLUS_TARD), 6, 7, Some("un lynx"));
    let retrouve = retrouver(&ancien, &base, &cible).unwrap();
    assert_eq!((retrouve.conversations, retrouve.creations), (1, 1));
    let place = format!("SELECT projet FROM conversations WHERE id = '{PLUS_TARD}'");
    assert_eq!(dit::<String>(&base, &place), projet);
    assert_eq!(dit::<i64>(&base, "SELECT count(*) FROM projets"), 3);
}

#[test]
fn un_projet_qui_a_deja_donne_ces_numeros_ici_garde_les_siens() {
    let racine = tempfile::tempdir().unwrap();
    let ancien = ancien(racine.path());
    let (cible, base) = aujourd_hui(racine.path());
    base.tenir()
        .execute_batch(&format!(
            "INSERT INTO projets (id, nom, rang) VALUES ('{FILM}', 'Le film', 1);
             INSERT INTO compteurs_prises VALUES ('{FILM}', 2);"
        ))
        .unwrap();
    retrouver(&ancien, &base, &cible).unwrap();
    let nom = format!("SELECT nom FROM projets WHERE id = (SELECT projet FROM conversations WHERE id = '{DU_FILM}')");
    assert_eq!(
        dit::<String>(&base, &nom),
        format!("Le film ({})", ancien_nom::avant("ancien Axolithe"))
    );
}

#[test]
fn coupe_au_milieu_il_ne_reste_rien() {
    let racine = tempfile::tempdir().unwrap();
    let ancien = ancien(racine.path());
    let (cible, base) = aujourd_hui(racine.path());
    // La place d'une référence est prise par un fichier : elle est posée après les conversations et les créations.
    ecrire(&cible.donnees.join("resources").join(REFERENCE), "pas un dossier");
    let (avant, disque) = (tout(&base), fichiers(&cible.donnees));
    retrouver(&ancien, &base, &cible).unwrap_err();
    assert_eq!((tout(&base), fichiers(&cible.donnees)), (avant, disque));
    fs::remove_file(cible.donnees.join("resources").join(REFERENCE)).unwrap();
    assert_eq!(retrouver(&ancien, &base, &cible).unwrap().conversations, 2);
}

#[test]
fn un_dossier_d_aujourd_hui_ou_un_autre_est_refuse() {
    let racine = tempfile::tempdir().unwrap();
    let (cible, base) = aujourd_hui(racine.path());
    for dossier in [racine.path(), &cible.donnees, &cible.sorties] {
        let refus = retrouver(dossier, &base, &cible).unwrap_err();
        assert_eq!(refus.code, Code::RepriseSourceIntrouvable, "{}", dossier.display());
    }
}
