use std::fs;

use super::*;

const PAGE: &str = "<!doctype html><html><body><h1>Pain</h1></body></html>";

/// Écrit ces fichiers, dans l'ordre d'une réponse, à côté de ce qui était `la`, et dit la page qui se montrerait.
fn montree(la: &[(&str, &str)], ecrits: &[(&str, &str)]) -> Option<String> {
    let temp = tempfile::tempdir().unwrap();
    let racine = temp.path().join("projet");
    fs::create_dir_all(&racine).unwrap();
    for (nom, contenu) in la.iter().chain(ecrits) {
        let fichier = racine.join(nom);
        fs::create_dir_all(fichier.parent().unwrap()).unwrap();
        fs::write(fichier, contenu).unwrap();
    }
    let workspace = Workspace::dossier(&racine).unwrap();
    let changes: Vec<PathBuf> = ecrits
        .iter()
        .map(|(nom, _)| plus_proche_reel(&racine.join(nom)))
        .collect();
    a_montrer(&workspace, &changes).map(|page| workspace.afficher(page))
}

#[test]
fn une_page_qui_s_ouvre_telle_quelle_se_montre_et_c_est_la_derniere() {
    assert_eq!(montree(&[], &[("a.html", PAGE)]).as_deref(), Some("a.html"));
    // Avec ce qu'elle nomme à côté d'elle, une note, une image, une police du web.
    let page = r#"<html><link rel="stylesheet" href="css/a.css"><link rel="stylesheet" href="https://fonts.exemple.fr/a"><script src="./a.js"></script></html>"#;
    let avec = [
        ("site/css/a.css", "a{}"),
        ("site/a.js", "1"),
        ("site/AGENTS.md", "# Site"),
        ("site/pain.svg", "<svg/>"),
        ("site/index.html", page),
    ];
    assert_eq!(montree(&[], &avec).as_deref(), Some("site/index.html"));
    // Deux variantes : la dernière. Une image absente ne l'empêche pas de se voir, un lien vers une page à écrire non plus.
    let seconde = r#"<body><img src="pain.jpg"><a href="contact.html">Contact</a><a href="b.html">Ici</a></body>"#;
    assert_eq!(
        montree(&[], &[("a.html", PAGE), ("b.html", seconde)]).as_deref(),
        Some("b.html")
    );
    assert_eq!(montree(&[], &[("notes.txt", "x")]), None);
}

#[test]
fn un_morceau_de_site_ou_de_programme_ne_se_montre_pas() {
    let vers = |adresse: &str| format!("<html><a href=\"{adresse}\">Menu</a></html>");
    // Plusieurs pages liées, dans un sens ou dans l'autre.
    assert_eq!(
        montree(&[("menu.html", PAGE)], &[("index.html", &vers("menu.html"))]),
        None
    );
    assert_eq!(
        montree(&[], &[("index.html", &vers("./menu.html#haut")), ("menu.html", PAGE)]),
        None
    );
    // Un paquet à côté d'elle, ou au-dessus.
    assert_eq!(montree(&[("package.json", "{}")], &[("public/index.html", PAGE)]), None);
    assert_eq!(montree(&[("Cargo.toml", "")], &[("index.html", PAGE)]), None);
    // Ce qui la sert ou la fait, écrit avec elle ; un script qui part de la racine du site, d'un serveur d'ici, ou absent.
    assert_eq!(montree(&[], &[("serveur.py", "x"), ("index.html", PAGE)]), None);
    for script in [
        "/src/main.tsx",
        "http://localhost:3000/a.js",
        "http://127.0.0.1/a.js",
        "a.js",
        "../a.js",
    ] {
        let page = format!("<html><script src=\"{script}\"></script></html>");
        assert_eq!(montree(&[], &[("index.html", &page)]), None, "{script}");
    }
    // Un gabarit n'est pas une page ; une page vide ou effacée non plus.
    assert_eq!(montree(&[], &[("ligne.html", "<li>{{ nom }}</li>")]), None);
    assert_eq!(montree(&[], &[("a.html", "")]), None);
    // La dernière page n'en est pas une à montrer : une plus ancienne ne la remplace pas.
    assert_eq!(montree(&[], &[("a.html", PAGE), ("b.html", "<p>morceau</p>")]), None);
}
