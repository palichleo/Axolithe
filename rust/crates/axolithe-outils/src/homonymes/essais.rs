use std::fs;
use std::sync::Arc;

use axolithe_core::Annulation;
use futures_util::future::BoxFuture;
use serde_json::json;

use super::*;
use crate::accord::{Accord, Contexte, Demande};
use crate::appel::Boite;
use crate::ecrire::Ecrire;
use crate::lire::Lire;
use crate::modifier::Modifier;

#[test]
fn un_mot_entier_du_nom_sans_tenir_compte_de_la_casse() {
    for nom in [
        "total.py",
        "total_test.py",
        "test-total.js",
        "TotalTest.java",
        "testTotal.java",
        "Total.css",
        "LE TOTAL.txt",
        "totaux.total",
    ] {
        assert!(porte(nom, "total"), "{nom}");
        assert!(porte(nom, "Total"), "{nom}");
    }
    for (nom, tige) in [
        ("domain.rs", "main"),
        ("mains.rs", "main"),
        ("total2.py", "total"),
        ("subtotal.py", "total"),
        ("SUBTOTAL.py", "total"),
        ("tot.py", "total"),
    ] {
        assert!(!porte(nom, tige), "{nom}");
    }
    // Un nom qui revient plus loin, en mot entier cette fois.
    assert!(porte("subtotal_total.py", "total"));
}

/// Tout accordé : ce qui se dit ne dépend que des fichiers.
struct Oui;

impl Accord for Oui {
    fn demander<'a>(&'a self, _: &'a Demande) -> BoxFuture<'a, bool> {
        Box::pin(async { true })
    }
}

fn poser(dossier: &Path, fichiers: &[&str]) {
    for fichier in fichiers {
        let chemin = dossier.join(fichier);
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        fs::write(chemin, "x\n").unwrap();
    }
}

fn boite(workspace: Workspace) -> Boite {
    let workspace = Arc::new(workspace);
    Boite::new(
        workspace.clone(),
        vec![
            Box::new(Lire::new(workspace.clone(), 50_000, None)),
            Box::new(Ecrire::new(workspace.clone())),
            Box::new(Modifier::new(workspace)),
        ],
    )
}

/// Un dossier choisi qui tient ces fichiers, et ses outils.
fn projet_de(fichiers: &[&str]) -> (tempfile::TempDir, Boite) {
    let temp = tempfile::tempdir().unwrap();
    poser(temp.path(), fichiers);
    let workspace = Workspace::dossier(temp.path()).unwrap();
    (temp, boite(workspace))
}

async fn appeler(boite: &Boite, outil: &str, arguments: serde_json::Value) -> String {
    let annulation = Annulation::new();
    let contexte = Contexte {
        accord: &Oui,
        annulation: &annulation,
        lanceur: None,
        messager: None,
        ecoute: None,
        temoin: None,
    };
    let sortie = boite.appeler(outil, &arguments.to_string(), &contexte).await.unwrap();
    sortie.rendu.en_texte()
}

async fn lire(boite: &Boite, chemin: &str) -> String {
    appeler(boite, "read", json!({"path": chemin})).await
}

fn nomme(texte: &str) -> Option<&str> {
    let (_, ligne) = texte.rsplit_once("\n(Same name in this project: ")?;
    ligne.strip_suffix(')')
}

#[tokio::test]
async fn lu_pour_la_premiere_fois_il_nomme_ceux_du_meme_nom_une_seule_fois() {
    let (_temp, boite) = projet_de(&["total.py", "total_test.py", "tests/test-total.js", "autre.py"]);
    let lu = lire(&boite, "total.py").await;
    assert!(
        lu.ends_with("\n(Same name in this project: total_test.py, tests/test-total.js)"),
        "{lu}"
    );
    // La conversation le connaît : ni relu, ni modifié, ni récrit ne le redit.
    assert_eq!(nomme(&lire(&boite, "total.py").await), None);
    let modifie = appeler(
        &boite,
        "edit",
        json!({"path": "total.py", "oldString": "x", "newString": "y"}),
    )
    .await;
    assert_eq!(nomme(&modifie), None);
}

#[tokio::test]
async fn ecrit_neuf_ou_modifie_sans_l_avoir_lu_il_les_nomme_aussi() {
    let (_temp, boite) = projet_de(&["total_test.py", "somme.py", "somme_test.py"]);
    let ecrit = appeler(&boite, "write", json!({"path": "total.py", "content": "1"})).await;
    assert_eq!(nomme(&ecrit), Some("total_test.py"), "{ecrit}");
    let modifie = appeler(
        &boite,
        "edit",
        json!({"path": "somme.py", "oldString": "x", "newString": "y"}),
    )
    .await;
    assert_eq!(nomme(&modifie), Some("somme_test.py"), "{modifie}");
}

#[tokio::test]
async fn il_se_tait_pour_un_autre_mot_un_nom_court_un_echec_ou_un_dossier() {
    let (_temp, boite) = projet_de(&["main.rs", "domain.rs", "io.py", "io_test.py", "lib/a.txt", "lib.rs"]);
    for chemin in ["main.rs", "io.py", "lib", "absent.py"] {
        assert_eq!(nomme(&lire(&boite, chemin).await), None, "{chemin}");
    }
}

#[tokio::test]
async fn au_dela_de_cinq_le_nom_est_trop_commun() {
    let cinq = [
        "page.html",
        "page.css",
        "page.js",
        "page_test.js",
        "a/page.md",
        "b/page.md",
    ];
    let (temp, boite) = projet_de(&cinq);
    assert_eq!(
        nomme(&lire(&boite, "page.html").await).map(|dits| dits.split(", ").count()),
        Some(5)
    );
    poser(temp.path(), &["c/page.md"]);
    assert_eq!(nomme(&lire(&boite, "page.css").await), None);
}

#[tokio::test]
async fn les_fichiers_ignores_et_caches_ne_sont_pas_nommes() {
    let (temp, boite) = projet_de(&["total.py", "cible/total.py", ".garde/total.py", "node_modules/total.js"]);
    fs::write(temp.path().join(".gitignore"), "cible/\n").unwrap();
    assert_eq!(nomme(&lire(&boite, "total.py").await), None);
}

#[tokio::test]
async fn hors_du_dossier_choisi_rien_n_est_cherche() {
    let ailleurs = tempfile::tempdir().unwrap();
    poser(ailleurs.path(), &["total.py", "total_test.py"]);
    let (_temp, boite) = projet_de(&["total_test.py"]);
    let chemin = ailleurs.path().join("total.py");
    assert_eq!(nomme(&lire(&boite, chemin.to_str().unwrap()).await), None);
}

#[tokio::test]
async fn sans_dossier_choisi_seul_le_travail_en_cours_est_parcouru() {
    let temp = tempfile::tempdir().unwrap();
    poser(
        temp.path(),
        &[
            "factures/total_test.py",
            "courses/total.txt",
            "total.md",
            "factures/total.css",
        ],
    );
    let boite = boite(Workspace::par_travail(temp.path()).unwrap());
    let ecrit = appeler(&boite, "write", json!({"path": "factures/total.py", "content": "1"})).await;
    let dits = nomme(&ecrit).unwrap_or_else(|| panic!("{ecrit}"));
    let dits: Vec<&str> = dits.split(", ").collect();
    assert_eq!(dits.len(), 2, "{ecrit}");
    assert!(
        dits[0].ends_with("/factures/total.css") && dits[1].ends_with("/factures/total_test.py"),
        "{ecrit}"
    );
    // Posé à même les travaux, il n'est d'aucun travail.
    assert_eq!(nomme(&lire(&boite, "total.md").await), None);
}

#[tokio::test]
async fn sans_travaux_ni_dossier_rien_n_est_cherche() {
    let temp = tempfile::tempdir().unwrap();
    poser(temp.path(), &["total.py", "total_test.py"]);
    let boite = boite(Workspace::aucun(temp.path()).unwrap());
    assert_eq!(nomme(&lire(&boite, "total.py").await), None);
}

#[test]
fn un_projet_trop_grand_ne_dit_rien() {
    let temp = tempfile::tempdir().unwrap();
    poser(temp.path(), &["total.py", "total_test.py", "a/b.txt", "a/c.txt"]);
    let workspace = Workspace::dossier(temp.path()).unwrap();
    let cible = workspace.resoudre("total.py").unwrap().absolu;
    let racine = workspace.racine().unwrap().to_owned();
    let dit = |entrees| homonymes(&workspace, &racine, &cible, entrees, &Annulation::new());
    // Cinq entrées : trois à la racine, deux dans `a`.
    assert_eq!(dit(5).as_deref(), Some("(Same name in this project: total_test.py)"));
    assert_eq!(dit(4), None);
    assert_eq!(dit(2), None);
}

/// Un serveur du réseau n'est pas joint : ni son fichier regardé, ni son dossier parcouru.
#[cfg(windows)]
#[test]
fn sur_un_serveur_du_reseau_rien_n_est_cherche() {
    let temp = tempfile::tempdir().unwrap();
    let workspace = Workspace::dossier(temp.path()).unwrap();
    let saisis = json!({"path": r"\\serveur-absent\partage\total.py"});
    assert_eq!(inconnu(&workspace, "read", &saisis), None);
}
