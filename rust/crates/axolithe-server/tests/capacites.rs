//! La table des modèles et les choix de l'utilisateur par HTTP (lib/model-routes.mjs) : la table de la page, un
//! défaut posé puis rendu à Axolithe, un modèle pris à la main gardé, les refus dans les mots d'avant.

#![cfg(test)]

use std::path::{Path, PathBuf};

use axolithe_core::chemins::Dossiers;
use axolithe_essais::AU_PLUS;
use axolithe_server::{ChoixCoffre, Lance, Options, lancer};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

fn depot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

async fn demander(lance: &Lance, ligne: &str, corps: Option<Value>) -> (u16, Value) {
    let corps = corps.map(|corps| corps.to_string()).unwrap_or_default();
    let mut flux = TcpStream::connect(lance.adresse).await.unwrap();
    let texte = format!(
        "{ligne} HTTP/1.1\r\nConnection: close\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{corps}",
        lance.adresse.port(),
        lance.etat.jeton,
        corps.len()
    );
    flux.write_all(texte.as_bytes()).await.unwrap();
    let mut octets = Vec::new();
    tokio::time::timeout(AU_PLUS, flux.read_to_end(&mut octets))
        .await
        .unwrap()
        .unwrap();
    let texte = String::from_utf8(octets).unwrap();
    let (tete, corps) = texte.split_once("\r\n\r\n").unwrap();
    let statut = tete.split(' ').nth(1).unwrap().parse().unwrap();
    (statut, serde_json::from_str(corps).unwrap_or(Value::Null))
}

async fn lancer_sur(donnees: &Path, modeles: &Path) -> Lance {
    let dossiers = Dossiers::depuis(
        donnees.to_path_buf(),
        Some(modeles.to_path_buf()),
        depot().join("public"),
    );
    lancer(Options {
        port: 0,
        dossiers,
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

const KREA: &str = "fefb88eb-8311-4409-b636-6efbb42e952c";
const MOSS: &str = "3d6f1a8c-2b7e-4f59-9c41-8e0a5d2b7c36";

#[tokio::test]
async fn la_table_les_defauts_et_le_choix_a_la_main() {
    let dossier = axolithe_essais::dossier().unwrap();
    let (donnees, modeles) = (dossier.path().join("data"), dossier.path().join("models"));
    let lance = lancer_sur(&donnees, &modeles).await;
    let (statut, table) = demander(&lance, "GET /api/capabilities", None).await;
    assert_eq!(statut, 200, "{table}");
    assert_eq!(table["usages"].as_array().unwrap().len(), 12);
    assert_eq!(table["cloud"], json!({"on": false, "reading": false}));
    let image = &table["usages"][0];
    assert_eq!(
        (image["id"].clone(), image["verb"].clone(), image["hand"].clone()),
        (json!("image"), json!("create_image"), json!(false))
    );
    // Rien de choisi, rien sur l'ordinateur : le défaut est celui d'Axolithe, un modèle libre, jamais « choisi par vous ».
    assert_eq!(image["default"], json!({"id": MOSS, "explicit": false}));
    assert!(table["models"].as_array().unwrap().iter().any(|m| m["id"] == MOSS));

    let (statut, refus) = demander(
        &lance,
        "POST /api/capabilities/default",
        Some(json!({"usage": "image", "model": "inconnu"})),
    )
    .await;
    assert_eq!((statut, refus["error"].clone()), (404, json!("Modèle inconnu.")));
    let (statut, refus) = demander(
        &lance,
        "POST /api/capabilities/default",
        Some(json!({"usage": "video", "model": MOSS})),
    )
    .await;
    assert_eq!(
        (statut, refus["error"].clone()),
        (400, json!("MOSS Image ne fait pas cela."))
    );
    let (statut, refus) = demander(
        &lance,
        "POST /api/capabilities/default",
        Some(json!({"usage": "rien", "model": null})),
    )
    .await;
    assert_eq!((statut, refus["error"].clone()), (400, json!("Usage inconnu.")));

    let (statut, table) = demander(
        &lance,
        "POST /api/capabilities/default",
        Some(json!({"usage": "image", "model": KREA})),
    )
    .await;
    assert_eq!(statut, 200);
    assert_eq!(table["usages"][0]["default"], json!({"id": KREA, "explicit": true}));
    // Choisir celui qu'Axolithe prendrait est aussi un choix ; le lui rendre l'efface.
    for (choisi, explicite) in [(json!(MOSS), true), (Value::Null, false)] {
        let (_, table) = demander(
            &lance,
            "POST /api/capabilities/default",
            Some(json!({"usage": "image", "model": choisi})),
        )
        .await;
        assert_eq!(
            table["usages"][0]["default"],
            json!({"id": MOSS, "explicit": explicite})
        );
    }

    // Un modèle pris à la main dans le Chat, le Studio ou la Bobine : gardé pour cet usage, dit, et de quoi annuler.
    let pris = |roles: Value| json!({"verb": "create_image", "roles": roles, "model": KREA});
    let (_, retenu) = demander(&lance, "POST /api/capabilities/chosen", Some(pris(json!([])))).await;
    assert_eq!(
        retenu,
        json!({"usage": "image", "said": "Vos prochaines images : Krea 2.", "before": null})
    );
    let (_, encore) = demander(&lance, "POST /api/capabilities/chosen", Some(pris(json!([])))).await;
    assert_eq!(encore, json!({}));
    let (_, retouche) = demander(&lance, "POST /api/capabilities/chosen", Some(pris(json!(["source"])))).await;
    assert_eq!(retouche["said"], "Vos prochaines retouches : Krea 2.");
    arreter(lance).await;
}
