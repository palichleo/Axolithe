use super::marques;
use super::*;

/// La place du `<` de la balise `debut` (`<h2 class=titre`), dans la page.
fn balise(page: &str, debut: &str) -> usize {
    page.find(debut).unwrap_or_else(|| panic!("pas de {debut}"))
}

/// La place de l'accolade de la règle `selecteur`.
fn regle(css: &str, selecteur: &str) -> usize {
    let ici = css.find(selecteur).unwrap_or_else(|| panic!("pas de {selecteur}"));
    ici + css[ici..].find('{').unwrap()
}

fn texte(balise: Option<usize>, avant: &str, apres: &str) -> Retouche {
    Retouche::Texte {
        balise,
        rang: 0,
        avant: avant.into(),
        apres: apres.into(),
    }
}

fn couleur(cible: Cible, propriete: Propriete, apres: &str) -> Retouche {
    Retouche::Couleur {
        cible,
        propriete,
        avant: "#000000".into(),
        apres: apres.into(),
        alpha: 1.0,
        nom: ".card".into(),
    }
}

fn dans_la_regle(fichier: &str, contenu: &str, selecteur: &str) -> Cible {
    Cible::Regle {
        fichier: fichier.into(),
        regle: regle(contenu, selecteur),
    }
}

/// Les fichiers après les retouches de la page `a.html`, ou le refus.
fn faire(fichiers: &[(&str, &str)], retouches: &[Retouche]) -> Result<Fichiers, Refus> {
    let mut siens: Fichiers = fichiers
        .iter()
        .map(|(nom, contenu)| (nom.to_string(), contenu.to_string()))
        .collect();
    appliquer(&mut siens, "a.html", retouches).map(|()| siens)
}

/// La page après les retouches.
fn page(html: &str, retouches: &[Retouche]) -> String {
    faire(&[("a.html", html)], retouches).unwrap()["a.html"].clone()
}

/// Le seul morceau qui change est `de`, écrit `vers` : tout le reste est là à l'octet près.
fn change(html: &str, retouches: &[Retouche], de: &str, vers: &str) {
    assert_eq!(html.matches(de).count(), 1, "{de}");
    assert_eq!(page(html, retouches), html.replacen(de, vers, 1), "{html}");
}

#[test]
fn un_texte_change_a_sa_place_et_le_reste_ne_bouge_pas() {
    let html = "<!doctype html>\r\n<h1 class=t>\r\n  Bienvenue  \r\n</h1>\r\n<p>Du <b>pain</b> chaud</p>\r\n";
    change(
        html,
        &[texte(Some(balise(html, "<h1")), "Bienvenue", "Bonjour")],
        "Bienvenue",
        "Bonjour",
    );
    // À côté d'un <b> : le texte d'après lui, puis le sien.
    let p = balise(html, "<p>");
    change(html, &[texte(Some(p), "chaud", "frais")], "chaud", "frais");
    change(
        html,
        &[texte(Some(balise(html, "<b>")), "pain", "lait")],
        "<b>pain",
        "<b>lait",
    );
    // Des accents, des entités, une espace insécable ; ce qu'on tape reste du texte.
    let html = "<p>Caf&eacute; &amp; th&#233;&nbsp;: 3&euro;</p>";
    let avant = "Café & thé\u{a0}: 3€";
    let fait = page(html, &[texte(Some(0), avant, "<i>Crêpe</i> & \"cidre\"\u{a0}!")]);
    assert_eq!(fait, "<p>&lt;i&gt;Crêpe&lt;/i&gt; &amp; \"cidre\"&nbsp;!</p>");
    // Le même mot deux fois : le rang dit lequel.
    let html = "<ul><li>Pain</li><li>Pain</li></ul>";
    let second = Retouche::Texte {
        balise: Some(0),
        rang: 1,
        avant: "Pain".into(),
        apres: "Lait".into(),
    };
    assert_eq!(page(html, &[second]), "<ul><li>Pain</li><li>Lait</li></ul>");
    // Dans son élément seulement, un commentaire ou un script entre ne comptent pas.
    let html = "<div><!-- Titre --><script>a='Titre'</script><div>x</div>Titre</div><p>Titre</p>";
    assert_eq!(
        page(html, &[texte(Some(0), "Titre", "Nom")]),
        "<div><!-- Titre --><script>a='Titre'</script><div>x</div>Nom</div><p>Titre</p>"
    );
    // Un texte retouché deux fois, puis un autre plus loin : les places suivent.
    let html = "<h1>Un</h1><h2 style=\"color: red\">Deux</h2>";
    let h2 = balise(html, "<h2");
    let retouches = [
        texte(Some(0), "Un", "Premier titre"),
        texte(Some(0), "Premier titre", "Premier"),
        texte(Some(h2), "Deux", "Second"),
    ];
    assert_eq!(
        page(html, &retouches),
        "<h1>Premier</h1><h2 style=\"color: red\">Second</h2>"
    );
}

#[test]
fn un_texte_de_script_change_entre_ses_guillemets_quand_il_n_y_est_qu_une_fois() {
    // Des guillemets, des apostrophes, un accent grave ; ce qu'on tape n'en sort pas.
    for (ecrit, tape, attendu) in [
        (
            r#"const t = ["Ajouter", 'Retirer'];"#,
            r#"Mettre "ici""#,
            r#"const t = ["Mettre \"ici\"", 'Retirer'];"#,
        ),
        (r#"const t = ['Ajouter'];"#, "L'ajout", r"const t = ['L\'ajout'];"),
        (
            "const t = `${n} : Ajouter`;",
            "`x` ${y} \\",
            r"const t = `${n} : \`x\` \${y} \\`;",
        ),
        (
            "// Il dit \"\nconst a = /'/g, t = 'Ajouter';",
            "Oui",
            "// Il dit \"\nconst a = /'/g, t = 'Oui';",
        ),
    ] {
        let html = format!("<ul></ul><script>{ecrit}</script>");
        let fait = page(&html, &[texte(None, "Ajouter", tape)]);
        assert_eq!(fait, format!("<ul></ul><script>{attendu}</script>"), "{ecrit}");
    }
    // Du HTML écrit par le script : ce qu'on tape y reste du texte, et ne ferme rien.
    let html = "<div></div><script>d.innerHTML = '<b>Total</b>';</script>";
    let fait = page(html, &[texte(None, "Total", "</script> & co")]);
    assert_eq!(
        fait,
        "<div></div><script>d.innerHTML = '<b>&lt;/script&gt; &amp; co</b>';</script>"
    );
    // Dans un script voisin.
    let voisins = [("a.html", "<ul></ul>"), ("app.js", "const t = [\"Pain\"];\r\n")];
    let fait = faire(&voisins, &[texte(None, "Pain", "Lait")]).unwrap();
    assert_eq!(fait["app.js"], "const t = [\"Lait\"];\r\n");
    // Deux fois, hors des guillemets, ou nulle part : on ne sait pas lequel, rien ne change.
    for html in [
        "<p>Pain</p><script>t = 'Pain';</script>",
        "<script>t = ['Pain', 'Pain'];</script>",
        "<script>Pain = 1;</script>",
        "<script>// 'Pain'\n</script>",
        "<p></p>",
    ] {
        assert_eq!(
            faire(&[("a.html", html)], &[texte(None, "Pain", "Lait")]),
            Err(Refus::Script),
            "{html}"
        );
    }
    // Changé par un script : le texte de la balise n'est plus celui du fichier, le script l'a.
    let html = "<h1>…</h1><script>h.textContent = 'Carte du jour';</script>";
    let fait = page(html, &[texte(Some(0), "Carte du jour", "Menu")]);
    assert_eq!(fait, "<h1>…</h1><script>h.textContent = 'Menu';</script>");
}

#[test]
fn une_couleur_va_a_sa_declaration_et_le_reste_ne_bouge_pas() {
    let css = "/* .card { */\r\n:root { --accent: #c00; }\r\n.card {\r\n  color: var(--accent); /* ; } */\r\n  padding: 4px\r\n}\r\n@media (max-width: 600px) {\r\n  .card { background: white url('{.png') no-repeat; }\r\n}\r\n.lien::after { content: \"{\"; background: #222 !important }\r\n";
    let html = format!("<style>{css}</style><div class=card>x</div>");
    let regle_ = |selecteur: &str| dans_la_regle("a.html", &html, selecteur);
    // Une variable : la règle qui s'en sert reçoit la couleur, la variable et ses autres usages restent.
    change(
        &html,
        &[couleur(regle_(".card {\r"), Propriete::Texte, "#00ff00")],
        "var(--accent)",
        "#00ff00",
    );
    // Un fond avec une image : la couleur s'ajoute après lui, l'image reste.
    let dans_le_media = regle_(".card { background");
    let ajout = "no-repeat; background-color: #00ff00;";
    change(
        &html,
        &[couleur(dans_le_media, Propriete::Fond, "#00ff00")],
        "no-repeat;",
        ajout,
    );
    // Une règle sans la propriété : ajoutée, à la façon de la règle.
    let fait = page(&html, &[couleur(regle_(".card {\r"), Propriete::Fond, "#00ff00")]);
    assert_eq!(
        fait,
        html.replacen(
            "padding: 4px\r\n",
            "padding: 4px;\r\n  background-color: #00ff00;\r\n",
            1
        )
    );
    // Un fond d'un seul mot, marqué `!important`, qui le reste.
    change(
        &html,
        &[couleur(regle_(".lien::after"), Propriete::Fond, "#00ff00")],
        "#222 !important",
        "#00ff00 !important",
    );
    // Ni l'accolade d'un `@media`, ni un commentaire, ni un texte ne sont des règles.
    assert_eq!(super::css::regles(css).len(), 4);
    assert_eq!(
        super::css::regles("@keyframes a { from { x: 1 } to { x: 2 } } @font-face { } a{}").len(),
        1
    );

    // Une feuille voisine, changée deux fois : la première couleur est remplacée.
    let feuille = ".card{color:red}.card b{font-weight:700}";
    let fichiers = [("a.html", "<p>x</p>"), ("css/s.css", feuille)];
    let cible = || dans_la_regle("css/s.css", feuille, ".card{");
    let retouches = [
        couleur(cible(), Propriete::Texte, "#0000ff"),
        couleur(
            dans_la_regle("css/s.css", feuille, ".card b"),
            Propriete::Texte,
            "#111111",
        ),
        couleur(cible(), Propriete::Texte, "#00ff00"),
    ];
    let fait = faire(&fichiers, &retouches).unwrap();
    assert_eq!(
        fait["css/s.css"],
        ".card{color:#00ff00}.card b{font-weight:700; color: #111111;}"
    );
    assert_eq!(fait["a.html"], "<p>x</p>");

    // L'attribut `style` : sa déclaration changée, ou ajoutée ; sans attribut, il est posé. Une transparence reste.
    let html = "<div style='color: red; margin: 0'>a</div><p style=\"font-family: &quot;A B&quot;\">b</p><em>c</em>";
    let sur = |debut: &str| Cible::Balise {
        balise: balise(html, debut),
    };
    let mut translucide = couleur(sur("<em"), Propriete::Fond, "#102030");
    if let Retouche::Couleur { alpha, .. } = &mut translucide {
        *alpha = 0.5;
    }
    let retouches = [
        couleur(sur("<div"), Propriete::Texte, "#00ff00"),
        couleur(sur("<p "), Propriete::Texte, "#00ff00"),
        translucide,
    ];
    assert_eq!(
        page(html, &retouches),
        "<div style=\"color: #00ff00; margin: 0\">a</div><p style=\"font-family: &quot;A B&quot;; color: #00ff00;\">b</p><em style=\"background-color: rgba(16, 32, 48, 0.5)\">c</em>"
    );
}

#[test]
fn rien_de_ce_que_dit_la_page_n_est_cru() {
    let html = "<style>a{color:red}</style><p>x</p>";
    let refuse = |retouche: Retouche| {
        let fichiers = [("a.html", html), ("s.css", "@media screen {a{}}")];
        assert_eq!(
            faire(&fichiers, std::slice::from_ref(&retouche)),
            Err(Refus::Impossible),
            "{retouche:?}"
        );
    };
    // Une place que la copie ne marquait pas, un fichier qui n'est pas de la version.
    refuse(texte(Some(3), "x", "y"));
    refuse(couleur(Cible::Balise { balise: 9999 }, Propriete::Fond, "#000000"));
    for (fichier, place) in [("a.html", 0), ("../x.css", 0), ("s.css", 14)] {
        let cible = Cible::Regle {
            fichier: fichier.into(),
            regle: place,
        };
        refuse(couleur(cible, Propriete::Fond, "#000000"));
    }
    // Une couleur qui n'en est pas une.
    let cible = || dans_la_regle("a.html", html, "a{");
    for fausse in ["red", "#000", "#000000;}body{x", "#gggggg", "url(x)"] {
        refuse(couleur(cible(), Propriete::Texte, fausse));
    }
    let mut hors = couleur(cible(), Propriete::Texte, "#000000");
    if let Retouche::Couleur { alpha, .. } = &mut hors {
        *alpha = f64::NAN;
    }
    refuse(hors);
    refuse(texte(Some(balise(html, "<p")), "  ", "y"));
    // Trop de retouches, ou une page qui n'est pas de la version.
    let trop = vec![texte(None, "x", "y"); RETOUCHES_MAX + 1];
    assert_eq!(faire(&[("a.html", html)], &trop), Err(Refus::Impossible));
    assert_eq!(faire(&[("b.html", html)], &[]), Err(Refus::Impossible));
}

#[test]
fn la_copie_a_retoucher_marque_chaque_balise_et_chaque_regle_sans_une_ligne_de_plus() {
    let html = "<!doctype html>\n<style>\n@media screen { a { b: c } }\n</style>\n<p>x</p>";
    let marquee = marques::page(html, "a \"b\".html");
    let accolade = balise(html, "a { b") + 2;
    let regle_ = format!("a {{--axolithe-regle:\"a%20%22b%22.html@{accolade}\"; b: c }}");
    let p = balise(html, "<p>");
    assert!(marquee.contains(&regle_), "{marquee}");
    assert!(
        marquee.contains(&format!("<p data-axolithe-place=\"{p}\">x</p>")),
        "{marquee}"
    );
    assert!(marquee.contains("@media screen {"), "{marquee}");
    assert_eq!(marquee.lines().count(), html.lines().count());
    // Les places qu'elle dit sont celles qu'on accepte.
    let retouche = couleur(
        Cible::Regle {
            fichier: "a.html".into(),
            regle: accolade,
        },
        Propriete::Texte,
        "#000000",
    );
    assert!(faire(&[("a.html", html)], &[retouche]).is_ok());
    assert_eq!(marques::feuille("a{}", "s.css"), "a{--axolithe-regle:\"s.css@1\";}");
}

#[test]
fn l_agent_lit_les_retouches_en_peu_de_mots() {
    let long = "Une très longue phrase ".repeat(10);
    let mut retouches = vec![
        texte(None, "Bienvenue \"chez\"\n nous", &long),
        couleur(Cible::Balise { balise: 0 }, Propriete::Fond, "#ff0000"),
    ];
    let dit = resume(&retouches);
    assert!(
        dit.starts_with("text \"Bienvenue 'chez' nous\" → \"Une très longue phrase "),
        "{dit}"
    );
    assert!(dit.ends_with("…\"; background of .card: #000000 → #ff0000"), "{dit}");
    assert!(dit.chars().count() < 200, "{dit}");
    retouches.extend(vec![texte(None, "a", "b"); 5]);
    assert!(resume(&retouches).ends_with("; and 2 more"), "{}", resume(&retouches));
}
