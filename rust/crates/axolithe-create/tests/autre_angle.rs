//! « Refilme la vidéo 3 vue de côté » : un autre angle demandé avec des mots par le modèle de chat, de sa proposition à la prise.

#![cfg(test)]

mod commun;

use axolithe_core::{Code, Probleme};
use axolithe_create::demande::Contexte;
use axolithe_create::execution::Acceptation;
use commun::{Banc, banc_dans, workflow_de};
use serde_json::{Value, json};

const CONVERSATION: &str = "33333333-3333-4333-8333-333333333333";

async fn demander(banc: &Banc, nom: &str, arguments: &Value, a_la_main: bool) -> Result<Value, Probleme> {
    banc.createur
        .proposer(
            &[json!({
                "id": "call_essai000000000000000004",
                "type": "function",
                "function": { "name": nom, "arguments": arguments.to_string() },
            })],
            Contexte {
                conversation: CONVERSATION.into(),
                tour: uuid::Uuid::new_v4().to_string(),
                a_la_main,
                ..Contexte::default()
            },
        )
        .await
}

async fn angle(banc: &Banc, arguments: Value) -> Value {
    demander(banc, "change_angle", &arguments, false)
        .await
        .unwrap_or_else(|refus| panic!("{arguments} : {}", refus.texte()))
}

async fn creer(banc: &Banc, vue: &Value) -> Value {
    banc.createur
        .accepter(Acceptation {
            id: vue["requestId"].as_str().unwrap().into(),
            permission: Some("once".into()),
            jeton: vue["approvalToken"].as_str().map(str::to_string),
            studio: false,
            onglet: String::new(),
            bobine: None,
        })
        .await
        .unwrap();
    banc.fini().await
}

async fn reviser(banc: &Banc, vue: &Value, edits: Value) -> Value {
    banc.createur
        .reviser(&json!({ "requestId": vue["requestId"], "approvalToken": vue["approvalToken"], "edits": edits }))
        .await
        .unwrap_or_else(|refus| panic!("{edits} : {}", refus.texte()))
}

/// Une prise de ce verbe, comme source.
async fn prise(banc: &Banc, verbe: &str, famille: &str) -> Value {
    let arguments = json!({ "prompt": "Une rue", "workflow": workflow_de(famille), "format": "16:9" });
    let vue = demander(banc, verbe, &arguments, true).await.unwrap();
    json!({ "output": creer(banc, &vue).await["record"]["id"] })
}

#[tokio::test]
async fn une_video_se_refilme_avec_des_mots() {
    let dossier = axolithe_essais::dossier().unwrap();
    let banc = banc_dans(dossier.path());
    let video = prise(&banc, "create_video", "ltx25").await;
    let vue = angle(&banc, json!({ "source": video, "side": "left", "height": "elevated" })).await;
    // L'appel reste celui du modèle de chat ; la page lit le verbe, et la caméra en degrés pour la dessiner.
    assert_eq!(
        (
            vue["tool"].as_str(),
            vue["call"]["function"]["name"].as_str(),
            vue["mediaType"].as_str()
        ),
        (Some("refilm_video"), Some("change_angle"), Some("video"))
    );
    let camera = &vue["refilm"]["camera"];
    let (azimut, elevation) = (
        camera["azimuth"].as_f64().unwrap(),
        camera["elevation"].as_f64().unwrap(),
    );
    assert!(
        azimut < -67.5 && (15.0..45.0).contains(&elevation),
        "profil gauche, plongée : {camera}"
    );
    assert!(
        vue["refilm"].get("camera_start").is_none() && vue.get("notes").is_none(),
        "{vue}"
    );

    // Ajustée au Studio : la caméra et la taille de la main partent.
    let revue = reviser(
        &banc,
        &vue,
        json!({ "camera": { "azimuth": 45, "elevation": 0 }, "camera_start": null, "size": { "width": 512, "height": 288 } }),
    )
    .await;
    assert_eq!(
        (
            revue["refilm"]["camera"]["azimuth"].as_f64(),
            revue["resolution"]["width"].as_i64()
        ),
        (Some(45.0), Some(512))
    );
    let faite = creer(&banc, &revue).await;
    assert_eq!(faite["state"], "done", "{faite}");
    let recus = banc.moteur.recus();
    let parametres = &recus.last().unwrap()["parameters"];
    assert_eq!(
        (parametres["azimuth"].as_f64(), parametres["width"].as_i64()),
        (Some(45.0), Some(512))
    );

    // De face à profil : la caméra bouge.
    let vue = angle(
        &banc,
        json!({ "source": video, "side": "right", "from": { "side": "front" } }),
    )
    .await;
    assert_eq!(
        (
            vue["refilm"]["camera_start"]["azimuth"].as_f64(),
            vue["refilm"]["camera"]["azimuth"].as_f64()
        ),
        (Some(0.0), Some(90.0))
    );
    // Un angle qu'il ne sait pas faire : dit, avec le plus proche.
    let vue = angle(&banc, json!({ "source": video, "side": "back" })).await;
    assert_eq!(
        vue["notes"],
        json!(["Cet angle (dos) ne se fait pas : voici le plus proche."])
    );
    // La file la repropose telle que le modèle l'a demandée.
    let encore = demander(&banc, "change_angle", &json!({ "source": video, "side": "left" }), true)
        .await
        .unwrap();
    assert_eq!(encore["tool"], "refilm_video");
}

#[tokio::test]
async fn une_image_se_remontre_avec_les_memes_mots() {
    let dossier = axolithe_essais::dossier().unwrap();
    let banc = banc_dans(dossier.path());
    let image = prise(&banc, "create_image", "krea2").await;
    let vue = angle(&banc, json!({ "source": image, "side": "left" })).await;
    assert_eq!(
        (
            vue["tool"].as_str(),
            vue["camera"]["move"].as_str(),
            vue["workflowId"].as_str().map(str::to_string)
        ),
        (
            Some("create_image"),
            Some("turn:left:level:medium"),
            Some(workflow_de("qwen_image_edit"))
        )
    );
    // Un autre modèle ne saurait pas la tourner : il ne se change pas ici.
    assert_eq!(vue["choix"][0]["liste"], json!([]));
    let revue = reviser(&banc, &vue, json!({ "camera": "turn:right:high:medium" })).await;
    let faite = creer(&banc, &revue).await;
    assert_eq!(faite["record"]["prompt"], "Profil droit, plongée forte");
    assert_eq!(
        banc.moteur.recus().last().unwrap()["parameters"]["prompt"],
        "将镜头向右旋转90度 Rotate the camera 90 degrees to the right. High-angle shot."
    );
}

#[tokio::test]
async fn ce_qui_n_est_pas_un_autre_angle_est_refuse() {
    let dossier = axolithe_essais::dossier().unwrap();
    let banc = banc_dans(dossier.path());
    let video = prise(&banc, "create_video", "ltx25").await;
    let refus = |arguments: Value| {
        let banc = &banc;
        async move { demander(banc, "change_angle", &arguments, false).await.unwrap_err() }
    };
    assert_eq!(refus(json!({ "source": video })).await.code, Code::AngleInchange);
    assert_eq!(refus(json!({ "side": "left" })).await.code, Code::SourceUneSeule);
    // « De plus près » : ce modèle garde sa distance, et c'est ce que le chat dira.
    let dit = refus(json!({ "source": video, "distance": "close" })).await;
    assert!(dit.texte().starts_with("La distance"), "{}", dit.texte());
}
