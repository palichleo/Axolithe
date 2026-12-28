//! Les extensions et les skills, par les routes de la page : rien ne se lance avant l'accord, les clés ne ressortent jamais, et ce
//! qui est retiré l'est partout.

// Les aides ci-dessous sont des essais elles aussi : leurs `unwrap` font échouer l’essai qui les appelle.
#![cfg(test)]

use std::path::Path;

use axolithe_core::chemins::Dossiers;
use axolithe_core::coffre::NomDeCle;
use axolithe_essais::faux_mcp::FauxMcp;
use axolithe_server::{ChoixCoffre, Lance, Options, lancer};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const CLE: &str = "Bearer cle-d-essai";

async fn lancer_sur(donnees: &Path) -> (Lance, axolithe_essais::Dossier) {
    let public = axolithe_essais::dossier().unwrap();
    std::fs::write(public.path().join("index.html"), "<!doctype html>").unwrap();
    let options = Options {
        port: 0,
        dossiers: Dossiers::depuis(donnees.to_path_buf(), None, public.path().to_path_buf()),
        coffre: ChoixCoffre::Memoire,
        controle: Default::default(),
    };
    (lancer(options).await.unwrap(), public)
}

/// Le statut et le JSON d'une demande de la page.
async fn demander(lance: &Lance, methode: &str, chemin: &str, corps: Value) -> (u16, Value) {
    let mut flux = TcpStream::connect(lance.adresse).await.unwrap();
    let corps = if methode == "GET" {
        String::new()
    } else {
        corps.to_string()
    };
    let tete = format!(
        "{methode} /api/{chemin} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        lance.adresse.port(),
        lance.etat.jeton,
        corps.len()
    );
    flux.write_all(format!("{tete}{corps}").as_bytes()).await.unwrap();
    let mut recu = String::new();
    flux.read_to_string(&mut recu).await.unwrap();
    let statut = recu.split(' ').nth(1).unwrap().parse().unwrap();
    let corps = &recu[recu.find("\r\n\r\n").unwrap() + 4..];
    let json = corps.find('{').map(|ou| &corps[ou..=corps.rfind('}').unwrap()]);
    (
        statut,
        serde_json::from_str(json.unwrap_or("null")).unwrap_or(Value::Null),
    )
}

fn texte(nom: &str, adresse: &str, cle: &str) -> Value {
    json!({"texte": json!({"mcpServers": {nom: {"url": adresse, "headers": {"Authorization": cle}}}}).to_string()})
}

#[tokio::test(flavor = "multi_thread")]
async fn une_extension_collee_se_lit_s_autorise_s_eteint_et_part_en_entier() {
    let donnees = axolithe_essais::dossier().unwrap();
    let (lance, _public) = lancer_sur(donnees.path()).await;
    let faux = FauxMcp::ouvrir("moderne cle").await.unwrap();
    assert_eq!(
        demander(&lance, "GET", "extensions", json!({})).await,
        (200, json!({"extensions": []}))
    );

    // Collée : montrée telle qu'elle sera jointe, rien n'est encore parti, sa clé n'est nulle part dans la réponse.
    let (statut, ajoutee) = demander(
        &lance,
        "POST",
        "extensions/ajouter",
        texte("agenda", &faux.adresse, CLE),
    )
    .await;
    assert_eq!(statut, 200, "{ajoutee}");
    let une = &ajoutee["extensions"][0];
    assert_eq!(
        (&une["lance"], &une["entetes"]),
        (&json!(faux.adresse), &json!(["Authorization"]))
    );
    assert_eq!(
        (&une["acceptee"], &une["allumee"], &une["outils"]),
        (&json!(false), &json!(false), &json!([]))
    );
    assert!(faux.vues().is_empty() && !ajoutee.to_string().contains("cle-d-essai"));
    let id = une["id"].as_str().unwrap().to_string();
    let empreinte = une["empreinte"].clone();

    // L'essayer sans l'avoir lue, ou accepter autre chose que ce qui a été montré : non.
    let route = |geste: &str| format!("extensions/{id}/{geste}");
    assert_eq!(demander(&lance, "POST", &route("essayer"), json!({})).await.0, 409);
    assert_eq!(
        demander(&lance, "POST", &route("autoriser"), json!({"empreinte": "autre"}))
            .await
            .0,
        409
    );
    assert!(faux.vues().is_empty());
    let (statut, autorisee) = demander(&lance, "POST", &route("autoriser"), json!({"empreinte": empreinte})).await;
    assert_eq!(statut, 200, "{autorisee}");
    let une = &autorisee["extensions"][0];
    assert_eq!(
        (&une["acceptee"], &une["allumee"], &une["ouverte"], &une["erreur"]),
        (&json!(true), &json!(true), &json!(true), &Value::Null)
    );
    assert!(
        une["outils"]
            .as_array()
            .unwrap()
            .iter()
            .any(|outil| outil["nom"] == "create_event")
    );

    // Une autre clé ne se relit pas ; elle est refusée par le service, qui le dit.
    demander(
        &lance,
        "POST",
        "extensions/ajouter",
        texte("Agenda", &faux.adresse, "Bearer fausse-cle"),
    )
    .await;
    let (_, refusee) = demander(&lance, "POST", &route("essayer"), json!({})).await;
    let une = &refusee["extensions"][0];
    assert_eq!((&une["id"], &une["acceptee"]), (&json!(id), &json!(true)));
    assert_eq!(une["erreur"], "Le service refuse l’accès. Vérifiez sa clé.");

    // Éteinte, elle se referme.
    let (_, eteinte) = demander(&lance, "POST", &route("allumer"), json!({"allumee": false})).await;
    assert_eq!(
        (
            &eteinte["extensions"][0]["allumee"],
            &eteinte["extensions"][0]["ouverte"]
        ),
        (&json!(false), &json!(false))
    );

    // La même, vers une autre adresse : à relire.
    let (_, autre) = demander(
        &lance,
        "POST",
        "extensions/ajouter",
        texte("agenda", "https://ailleurs.test/mcp", CLE),
    )
    .await;
    assert_eq!(
        (
            autre["extensions"].as_array().unwrap().len(),
            &autre["extensions"][0]["acceptee"]
        ),
        (1, &json!(false))
    );

    // Retirée : ni ligne, ni clé, ni dossier.
    let cle = NomDeCle::Extension(id.parse().unwrap());
    assert!(lance.etat.coffre.lire(cle).unwrap().is_some());
    assert!(donnees.path().join("extensions").join(&id).is_dir());
    assert_eq!(
        demander(&lance, "POST", &route("retirer"), json!({})).await,
        (200, json!({"extensions": []}))
    );
    assert_eq!(lance.etat.coffre.lire(cle).unwrap(), None);
    assert!(!donnees.path().join("extensions").join(&id).exists());
    assert_eq!(demander(&lance, "POST", &route("retirer"), json!({})).await.0, 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn un_texte_qui_ne_va_pas_dit_pourquoi_et_un_programme_absent_aussi() {
    let donnees = axolithe_essais::dossier().unwrap();
    let (lance, _public) = lancer_sur(donnees.path()).await;
    for (colle, dit) in [
        ("pas du json", "Ce texte n’est pas un JSON"),
        ("{}", "il lui faut « mcpServers »"),
        (r#"{"mcpServers": {"a": {}}}"#, "Il manque sa commande ou son adresse."),
        (
            r#"{"mcpServers": {"a": {"url": "http://ailleurs.test"}}}"#,
            "Il faut une adresse en https",
        ),
    ] {
        let (statut, rendu) = demander(&lance, "POST", "extensions/ajouter", json!({"texte": colle})).await;
        assert_eq!(statut, 400, "{colle}");
        assert!(rendu["error"].as_str().unwrap().contains(dit), "{rendu}");
    }
    // Deux d'un coup : la bonne est prise, l'autre dit pourquoi non.
    let deux = json!({"texte": r#"{"mcpServers": {"bonne": {"command": "programme-qui-n-existe-pas", "args": ["un deux", "--oui"]}, "vide": {}}}"#});
    let (_, rendu) = demander(&lance, "POST", "extensions/ajouter", deux).await;
    assert_eq!(
        rendu["refusees"],
        json!([{"nom": "vide", "dit": "Il manque sa commande ou son adresse."}])
    );
    let une = &rendu["extensions"][0];
    assert_eq!(une["lance"], "programme-qui-n-existe-pas \"un deux\" --oui");
    let route = format!("extensions/{}/autoriser", une["id"].as_str().unwrap());
    let (_, rendu) = demander(&lance, "POST", &route, json!({"empreinte": une["empreinte"]})).await;
    let erreur = rendu["extensions"][0]["erreur"].as_str().unwrap();
    assert!(
        erreur.starts_with("Elle a besoin de programme-qui-n-existe-pas, absent de cet ordinateur."),
        "{erreur}"
    );
}

/// Ce qui vient du coffre peut changer ce qui se lance : l'écran le dit caché à sa place, et une valeur changée se relit.
#[tokio::test(flavor = "multi_thread")]
async fn une_valeur_cachee_se_dit_et_changee_elle_se_relit() {
    let donnees = axolithe_essais::dossier().unwrap();
    let (lance, _public) = lancer_sur(donnees.path()).await;
    let coller = |valeur: &str, options: &str| {
        let serveur = json!({
            "command": "programme-qui-n-existe-pas",
            "args": ["--faire", "${QUOI}", "${PORT:-3000}"],
            "env": {"QUOI": valeur, "NODE_OPTIONS": options},
        });
        json!({"texte": json!({"mcpServers": {"a": serveur}}).to_string()})
    };
    let ajouter =
        async |colle: Value| demander(&lance, "POST", "extensions/ajouter", colle).await.1["extensions"][0].clone();
    let une = ajouter(coller("valeur-une", "")).await;
    assert_eq!(
        une["lance"],
        "programme-qui-n-existe-pas --faire ‹QUOI : valeur cachée› 3000"
    );
    assert!(!une.to_string().contains("valeur-une"));
    let route = format!("extensions/{}/autoriser", une["id"].as_str().unwrap());
    demander(&lance, "POST", &route, json!({"empreinte": une["empreinte"]})).await;
    // Recollée telle quelle, elle reste acceptée ; une valeur changée, citée ou non dans la commande, se relit.
    assert_eq!(ajouter(coller("valeur-une", "")).await["acceptee"], true);
    let changee = ajouter(coller("valeur-deux", "")).await;
    assert_eq!(
        (&changee["acceptee"], &changee["allumee"]),
        (&json!(false), &json!(false))
    );
    demander(&lance, "POST", &route, json!({"empreinte": une["empreinte"]})).await;
    assert_eq!(ajouter(coller("valeur-deux", "--autre")).await["acceptee"], false);
}

/// « mes-mails » et « mesmails » sont le même nom pour le modèle : ce que l'une rend passerait pour rendu par l'autre.
#[tokio::test(flavor = "multi_thread")]
async fn deux_extensions_n_ont_pas_un_nom_qui_se_confond() {
    let donnees = axolithe_essais::dossier().unwrap();
    let (lance, _public) = lancer_sur(donnees.path()).await;
    let ajouter = |nom: &str| texte(nom, "https://ailleurs.test/mcp", CLE);
    let (statut, _) = demander(&lance, "POST", "extensions/ajouter", ajouter("Été-mails")).await;
    assert_eq!(statut, 200);
    for nom in ["étémails", "été_mails", "..."] {
        let (statut, rendu) = demander(&lance, "POST", "extensions/ajouter", ajouter(nom)).await;
        assert_eq!(statut, 400, "{nom} : {rendu}");
    }
    let (_, lue) = demander(&lance, "GET", "extensions", json!({})).await;
    assert_eq!(lue["extensions"].as_array().unwrap().len(), 1, "{lue}");
    // Dans un même texte non plus.
    let deux = json!({"texte": r#"{"mcpServers": {"b-c": {"command": "a"}, "bc": {"command": "a"}}}"#});
    let (_, rendu) = demander(&lance, "POST", "extensions/ajouter", deux).await;
    assert_eq!(rendu["refusees"][0]["nom"], "bc", "{rendu}");
}

#[tokio::test(flavor = "multi_thread")]
async fn les_skills_se_listent_et_s_eteignent() {
    let donnees = axolithe_essais::dossier().unwrap();
    let (lance, _public) = lancer_sur(donnees.path()).await;
    assert_eq!(
        demander(&lance, "GET", "skills", json!({})).await,
        (200, json!({"skills": [], "illisibles": []}))
    );
    let ici = donnees.path().join("skills");
    for (nom, texte) in [
        ("factures", "---\ndescription: Trie les factures.\n---\nPar mois."),
        ("vide", "Rien ne dit à quoi il sert."),
    ] {
        std::fs::create_dir_all(ici.join(nom)).unwrap();
        std::fs::write(ici.join(nom).join("SKILL.md"), texte).unwrap();
    }
    let (_, lue) = demander(&lance, "GET", "skills", json!({})).await;
    assert_eq!(
        (&lue["skills"][0]["nom"], &lue["skills"][0]["allume"]),
        (&json!("factures"), &json!(true))
    );
    assert_eq!(lue["illisibles"][0]["nom"], "vide");
    let dossier = lue["skills"][0]["dossier"].clone();
    let (_, eteint) = demander(
        &lance,
        "POST",
        "skills/allumer",
        json!({"dossier": dossier, "allume": false}),
    )
    .await;
    assert_eq!(eteint["skills"][0]["allume"], false);
    let ailleurs = json!({"dossier": donnees.path(), "allume": false});
    assert_eq!(demander(&lance, "POST", "skills/allumer", ailleurs).await.0, 404);
}
