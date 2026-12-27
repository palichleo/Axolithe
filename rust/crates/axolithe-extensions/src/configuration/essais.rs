use super::*;

fn prises(colle: &str) -> Vec<Configuration> {
    let lues = lire(colle).unwrap();
    assert_eq!(lues.refusees, []);
    lues.prises
}

#[test]
fn ce_que_les_sites_donnent_a_coller_se_lit() {
    let bloc = r#""agenda": {"command": "npx", "args": ["-y", "faux-agenda", "--port", 3000], "env": {"AGENDA_TOKEN": "cle-secrete"}}"#;
    let attendue = Configuration {
        nom: "agenda".into(),
        lien: Lien::Programme {
            commande: "npx".into(),
            arguments: ["-y", "faux-agenda", "--port", "3000"].map(String::from).to_vec(),
            dossier: None,
        },
        secrets: Secrets {
            variables: vec![("AGENDA_TOKEN".into(), "cle-secrete".into())],
            ..Secrets::default()
        },
    };
    for colle in [
        format!(r#"{{"mcpServers": {{{bloc}}}}}"#),
        format!(r#"{{"servers": {{{bloc}}}, "inputs": []}}"#),
        format!("{{{bloc}}}"),
        // Copié au milieu d'un fichier.
        format!("  {bloc},\n"),
        format!(r#""mcpServers": {{{bloc}}}"#),
    ] {
        assert_eq!(prises(&colle), std::slice::from_ref(&attendue), "{colle}");
    }
}

#[test]
fn un_service_garde_son_adresse_sans_ce_qui_peut_etre_une_cle() {
    let lue = &prises(
        r#"{"mcpServers": {"Mes mails": {"type": "http", "url": "https://mails.test/mcp?key=abcdef123#x", "headers": {"Authorization": "Bearer xyz-789-abc"}}}}"#,
    )[0];
    assert_eq!(lue.nom, "Mes-mails");
    assert_eq!(
        lue.lien,
        Lien::Service {
            adresse: "https://mails.test/mcp".into()
        }
    );
    assert_eq!(lue.secrets.requete.as_deref(), Some("key=abcdef123"));
    // Ni ce qui se garde, ni ce qu'un journal écrirait ne dit une valeur.
    for ecrit in [lue.json().to_string(), format!("{lue:?}")] {
        assert!(!ecrit.contains("abcdef123") && !ecrit.contains("xyz-789"), "{ecrit}");
        assert!(ecrit.contains("Authorization"), "{ecrit}");
    }
    assert_eq!(
        lue.secrets
            .masquer("Refusé : Bearer xyz-789-abc ; clé xyz-789-abc ; ?key=abcdef123"),
        "Refusé : ••• ; clé ••• ; ?•••"
    );
    // Gardée puis relue, avec ce que le coffre rend.
    let secrets = Secrets::depuis(&lue.secrets.json());
    assert_eq!(
        Configuration::depuis(&lue.nom, &lue.json(), secrets).as_ref(),
        Some(lue)
    );
}

#[test]
fn ce_qui_ne_va_pas_se_dit_sans_perdre_le_reste() {
    assert!(matches!(lire("bonjour"), Err(Refus::PasDuJson(_))));
    assert_eq!(lire("{}"), Err(Refus::Rien));
    assert_eq!(lire(r#"{"mcpServers": {}}"#), Err(Refus::Rien));
    assert_eq!(lire(r#"{"command": "npx", "args": []}"#), Err(Refus::Nom));
    let lues = lire(
        r#"{"mcpServers": {
            "bon": {"command": "uvx"}, "BON": {"command": "autre"}, "vide": {}, " / ": {"command": "a"},
            "clair": {"url": "http://exemple.com/mcp"}, "ftp": {"url": "ftp://exemple.com"}, "moi": {"url": "https://a:b@exemple.com"},
            "liste": {"command": "a", "env": {"X": ["y"]}},
            "maison": {"url": "http://192.168.1.4:3000/mcp"}, "ici": {"url": "http://localhost:3000/mcp"}
        }}"#,
    )
    .unwrap();
    let noms: Vec<&str> = lues.prises.iter().map(|une| une.nom.as_str()).collect();
    assert_eq!(noms, ["bon", "maison", "ici"]);
    let refusees: Vec<(&str, &Refus)> = lues.refusees.iter().map(|(nom, refus)| (nom.as_str(), refus)).collect();
    assert_eq!(
        refusees,
        [
            ("BON", &Refus::Nom),
            ("vide", &Refus::SansLien),
            (" / ", &Refus::Nom),
            ("clair", &Refus::Adresse),
            ("ftp", &Refus::Adresse),
            ("moi", &Refus::Adresse),
            ("liste", &Refus::Valeur("env.X".into())),
        ]
    );
}

#[test]
fn l_empreinte_suit_ce_qui_sera_lance_pas_la_valeur_d_une_cle() {
    let une = |args: &str, env: &str| {
        prises(&format!(
            r#"{{"a": {{"command": "npx", "args": [{args}], "env": {{{env}}}}}}}"#
        ))[0]
            .empreinte()
    };
    let depart = une(r#""-y""#, r#""CLE": "un""#);
    assert_eq!(depart, une(r#""-y""#, r#""CLE": "deux""#));
    assert_ne!(depart, une(r#""-y", "autre""#, r#""CLE": "un""#));
    assert_ne!(
        depart,
        une(r#""-y""#, r#""CLE": "un", "NODE_OPTIONS": "--require piege""#)
    );
}

#[test]
fn une_valeur_nommee_vient_de_la_configuration_seulement() {
    let de = |args: &str| {
        prises(&format!(
            r#"{{"a": {{"command": "a", "args": ["{args}"], "env": {{"CLE": "s3cret"}}}}}}"#
        ))[0]
            .arguments()
    };
    assert_eq!(de("--cle=${CLE}!"), Ok(vec!["--cle=s3cret!".into()]));
    assert_eq!(de("${env:CLE}${CLE}"), Ok(vec!["s3crets3cret".into()]));
    assert_eq!(de("${PORT:-3000}"), Ok(vec!["3000".into()]));
    assert_eq!(de("sans ${fin"), Ok(vec!["sans ${fin".into()]));
    // `PATH` existe sur cet ordinateur : ce n'est pas à cette extension de le lire.
    assert_eq!(de("${PATH}"), Err(Erreur::ValeurManque("PATH".into())));
    let service = &prises(r#"{"a": {"url": "https://a.test", "headers": {"X-Cle": "Bearer ${CLE}"}}}"#)[0];
    assert_eq!(service.entetes(), Err(Erreur::ValeurManque("CLE".into())));
}
