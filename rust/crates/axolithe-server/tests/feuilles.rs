//! Les feuilles de calcul (`/api/feuilles`) : ce que le modèle écrit par son outil, ce que l'utilisateur change sans lui, et leurs
//! versions sur un vrai serveur.

// Les aides ci-dessous sont des essais elles aussi : leurs `unwrap` font échouer l’essai qui les appelle.
#![cfg(test)]

use std::path::Path;
use std::sync::Arc;

use axolithe_core::Annulation;
use axolithe_core::chemins::Dossiers;
use axolithe_essais::AU_PLUS;
use axolithe_outils::accord::{Contexte, Refus};
use axolithe_outils::feuille::{NOM, Tableur};
use axolithe_outils::outil::Outil as _;
use axolithe_outils::{Boite, Rendu, Workspace};
use axolithe_server::{CarnetDuServeur, ChoixCoffre, Lance, Options, lancer};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const CONV: &str = "11111111-2222-4333-8444-555555555555";
struct Reponse {
    statut: u16,
    corps: String,
}

impl Reponse {
    fn json(&self) -> Value {
        serde_json::from_str(&self.corps).unwrap_or_else(|_| panic!("JSON attendu : {}", self.corps))
    }
}

async fn demander(lance: &Lance, ligne: &str, entetes: &[(&str, &str)], corps: &str) -> Reponse {
    let mut flux = TcpStream::connect(lance.adresse).await.unwrap();
    let mut texte = format!(
        "{ligne} HTTP/1.1\r\nConnection: close\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
        lance.adresse.port(),
        corps.len()
    );
    for (nom, valeur) in entetes {
        texte.push_str(&format!("{nom}: {valeur}\r\n"));
    }
    flux.write_all(format!("{texte}\r\n{corps}").as_bytes()).await.unwrap();
    let mut octets = Vec::new();
    tokio::time::timeout(AU_PLUS, flux.read_to_end(&mut octets))
        .await
        .unwrap()
        .unwrap();
    let texte = String::from_utf8_lossy(&octets).into_owned();
    let (entetes, corps) = texte.split_once("\r\n\r\n").unwrap();
    Reponse {
        statut: entetes.split(' ').nth(1).unwrap().parse().unwrap(),
        corps: corps.to_string(),
    }
}

/// Une demande de la page d'Axolithe, avec sa clé.
async fn api(lance: &Lance, ligne: &str, corps: Value) -> Reponse {
    let cle = format!("Bearer {}", lance.etat.jeton);
    demander(lance, ligne, &[("Authorization", &cle)], &corps.to_string()).await
}

async fn lancer_ici(dossier: &Path) -> Lance {
    let public = dossier.join("page");
    std::fs::create_dir_all(&public).unwrap();
    std::fs::write(public.join("index.html"), "<!doctype html>").unwrap();
    lancer(Options {
        port: 0,
        dossiers: Dossiers::depuis(dossier.join("donnees"), None, public),
        coffre: ChoixCoffre::Memoire,
        controle: Default::default(),
    })
    .await
    .unwrap()
}

async fn arreter(lance: Lance) {
    lance.etat.arret.annuler();
    tokio::time::timeout(AU_PLUS, lance.fini).await.unwrap().unwrap();
}

const POUTRE: &str = "title: Poutre\nq [kN/m] = 12 | Charge\nL [m] = 6 | Longueur\nI [cm4] = 8356 | Profil\nM [kN.m] = q*L^2/8 | Moment\nanswer: Le moment vaut {M}.";

/// Une réponse du modèle : ses appels de l'outil, l'un après l'autre. Rend ce qu'il lit du dernier.
async fn ecrire(lance: &Lance, appels: &[&str]) -> String {
    let outil = Tableur::new(CarnetDuServeur::new(&lance.etat, CONV));
    outil.entendre(&[json!({"role": "user", "content": "12 kN/m sur 6 m"})]);
    let workspace = Arc::new(Workspace::aucun(&std::env::temp_dir()).unwrap());
    let boite = Boite::new(workspace, vec![Box::new(outil)]);
    let annulation = Annulation::new();
    let contexte = Contexte {
        accord: &Refus,
        annulation: &annulation,
        lanceur: None,
        messager: None,
        ecoute: None,
        temoin: None,
    };
    let mut lu = String::new();
    for lignes in appels {
        let sortie = boite
            .appeler(NOM, &json!({ "lines": lignes }).to_string(), &contexte)
            .await
            .unwrap();
        assert!(matches!(sortie.rendu, Rendu::Feuille { .. }) || sortie.echoue);
        lu = sortie.rendu.texte().to_owned();
    }
    lu
}

/// `(numéro, rang, auteur, la dernière)` de chaque version.
async fn versions(lance: &Lance) -> Vec<(u64, u64, String, bool)> {
    let reponse = api(lance, &format!("GET /api/feuilles/{CONV}"), json!({})).await;
    assert_eq!(reponse.statut, 200, "{}", reponse.corps);
    let toutes = reponse.json()["versions"].as_array().unwrap().clone();
    toutes
        .iter()
        .map(|une| {
            assert!(
                une.get("source").is_none() && une["vue"].get("blocs").is_none(),
                "{une}"
            );
            let auteur = une["auteur"].as_str().unwrap().to_string();
            (
                une["numero"].as_u64().unwrap(),
                une["version"].as_u64().unwrap(),
                auteur,
                une["derniere"] == true,
            )
        })
        .collect()
}
async fn changer(lance: &Lance, numero: u32, geste: Value) -> Reponse {
    api(lance, &format!("POST /api/feuilles/{CONV}/{numero}/changer"), geste).await
}
fn reponse_de(rendu: &Reponse) -> String {
    let dite = rendu.json()["version"]["vue"]["reponse"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    dite.replace(['\u{a0}', '\u{202f}'], " ")
}

#[tokio::test]
async fn un_nombre_se_change_sans_le_modele_et_l_ancienne_version_reste() {
    let dossier = axolithe_essais::dossier().unwrap();
    let lance = lancer_ici(dossier.path()).await;
    // Deux appels dans la même réponse : une seule version.
    ecrire(&lance, &[POUTRE, "N = 6 | Nombre"]).await;
    assert_eq!(versions(&lance).await, [(1, 1, "axolithe".into(), true)]);

    let tapee = changer(&lance, 1, json!({"nom": "q", "texte": "15"})).await;
    assert_eq!(
        (tapee.statut, reponse_de(&tapee).as_str()),
        (200, "Le moment vaut 67,5 kN·m.")
    );
    let tiree = changer(&lance, 2, json!({"nom": "q", "crans": 3})).await;
    assert_eq!(reponse_de(&tiree), "Le moment vaut 81 kN·m.");
    let votre = tiree.json()["version"].clone();
    assert_eq!(
        (&votre["numero"], &votre["auteur"], &votre["ouverte"]),
        (&json!(2), &json!("vous"), &json!(true))
    );
    assert_eq!(votre["vue"]["doutes"], json!([{"nom": "I", "libelle": "Profil"}]));

    // Impossible : sa raison, et rien n'est gardé.
    let faux = changer(&lance, 2, json!({"nom": "L", "texte": "-6"})).await;
    assert_eq!(
        faux.json(),
        json!({"raison": {"genre": "hors-bornes", "min": "0", "max": null}})
    );
    assert_eq!(changer(&lance, 1, json!({"nom": "q", "texte": "3"})).await.statut, 409);
    assert_eq!(changer(&lance, 9, json!({"nom": "q", "texte": "3"})).await.statut, 404);
    assert_eq!(changer(&lance, 2, json!({"texte": "3"})).await.statut, 404);

    let premiere = api(&lance, &format!("GET /api/feuilles/{CONV}/1"), json!({}))
        .await
        .json();
    assert_eq!(premiere["version"]["vue"]["blocs"][0]["valeur"]["texte"], "12");
    assert_eq!(
        versions(&lance).await,
        [(1, 1, "axolithe".into(), false), (2, 2, "vous".into(), true)]
    );
    // Le nombre d'avant redonné : plus rien n'est changé.
    let rendue = changer(&lance, 2, json!({"nom": "q", "texte": "12"})).await;
    assert_eq!(rendue.json()["version"]["numero"], 1);
    assert_eq!(versions(&lance).await.len(), 1);
    arreter(lance).await;
}

#[tokio::test]
async fn ce_que_vous_changez_pendant_que_le_modele_ecrit_gagne_et_vous_revenez_ou_vous_voulez() {
    let dossier = axolithe_essais::dossier().unwrap();
    let lance = lancer_ici(dossier.path()).await;
    ecrire(&lance, &[POUTRE]).await;
    changer(&lance, 1, json!({"nom": "q", "texte": "15"})).await;
    let lu = ecrire(&lance, &["q [kN/m] = 12 | Charge répartie", "limit M <= 80 | Limite"]).await;
    assert!(
        lu.contains("The user had just changed q from 12 to 15 kN/m: it is kept.") && lu.contains("M = 67.5 kN.m"),
        "{lu}"
    );
    assert_eq!(versions(&lance).await.len(), 3);

    let revenue = api(&lance, &format!("POST /api/feuilles/{CONV}/1/revenir"), json!({})).await;
    assert_eq!(reponse_de(&revenue), "Le moment vaut 54 kN·m.");
    assert_eq!(revenue.json()["version"]["version"], 4);
    assert_eq!(
        api(
            &lance,
            &format!("POST /api/feuilles/{CONV}/1/changer"),
            json!({"nom": "q", "texte": "3"})
        )
        .await
        .statut,
        409
    );
    // Une autre conversation n'en voit rien, et un identifiant inventé n'ouvre aucun dossier.
    let ailleurs = "bbbbbbbb-0000-4000-8000-000000000002";
    assert_eq!(
        api(&lance, &format!("GET /api/feuilles/{ailleurs}"), json!({}))
            .await
            .json(),
        json!({"versions": []})
    );
    assert_eq!(api(&lance, "GET /api/feuilles/x", json!({})).await.statut, 400);
    let sans_cle = demander(&lance, &format!("GET /api/feuilles/{CONV}"), &[], "").await;
    assert!(matches!(sans_cle.statut, 401 | 403), "{}", sans_cle.statut);
    arreter(lance).await;
}
