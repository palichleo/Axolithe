//! La base seule (`lancer_sans_creation`), sur ce qu'une vie avec le Studio a laissé : les anciennes prises s'ouvrent, se
//! citent dans une réponse, se jettent et s'effacent, une bobine se lit et s'exporte ; et la création qu'un arrêt a coupée
//! est rangée ou effacée, sans qu'un mot de son prompt reste après la suppression.

// Les aides ci-dessous sont des essais elles aussi : leurs `unwrap` font échouer l’essai qui les appelle.
#![cfg(test)]

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use axolithe_core::chemins::Dossiers;
use axolithe_essais::{AU_PLUS, attendre_que};
use axolithe_media::ffmpeg::{self, Ffmpeg};
use axolithe_server::{ChoixCoffre, Lance, Options, lancer_sans_creation};
use axolithe_store::en_cours::{self, EnCours};
use axolithe_store::{Base, prises};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const CONV: &str = "11111111-2222-4333-8444-555555555555";
const IMAGE: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const VIDEO: &str = "aaaaaaaa-0000-4000-8000-000000000002";
const SON: &str = "aaaaaaaa-0000-4000-8000-000000000003";
const COUPEE: &str = "aaaaaaaa-0000-4000-8000-000000000004";
const VIDE: &str = "aaaaaaaa-0000-4000-8000-000000000005";
const BOBINE: &str = "00000900-0000-4000-8000-000000000000";
/// Aucun autre mot ne lui ressemble : il n'est que dans le prompt des créations coupées.
const MOT: &str = "zyxoquarvimbelstrode";

struct Reponse {
    statut: u16,
    corps: Vec<u8>,
}

impl Reponse {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.corps)
            .unwrap_or_else(|_| panic!("JSON attendu : {}", String::from_utf8_lossy(&self.corps)))
    }
}

async fn demander(lance: &Lance, ligne: &str, corps: Option<Value>) -> Reponse {
    let corps = corps.map(|corps| corps.to_string()).unwrap_or_default();
    let mut flux = TcpStream::connect(lance.adresse).await.unwrap();
    let demande = format!(
        "{ligne} HTTP/1.1\r\nConnection: close\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\n\
         Content-Type: application/json\r\nX-Axolithe-Tab: onglet-1\r\nContent-Length: {}\r\n\r\n{corps}",
        lance.adresse.port(),
        lance.etat.jeton,
        corps.len()
    );
    flux.write_all(demande.as_bytes()).await.unwrap();
    let mut octets = Vec::new();
    tokio::time::timeout(AU_PLUS, flux.read_to_end(&mut octets))
        .await
        .unwrap()
        .unwrap();
    let fin = octets.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let tete = String::from_utf8_lossy(&octets[..fin]).into_owned();
    let statut = tete.split(' ').nth(1).unwrap().parse().unwrap();
    Reponse {
        statut,
        corps: octets[fin + 4..].to_vec(),
    }
}

/// Une demande qui doit réussir, sa réponse.
async fn poster(lance: &Lance, chemin: &str, corps: Value) -> Value {
    let reponse = demander(lance, &format!("POST {chemin}"), Some(corps)).await;
    let dit = String::from_utf8_lossy(&reponse.corps);
    assert!(
        (200..300).contains(&reponse.statut),
        "{chemin} : {} {dit}",
        reponse.statut
    );
    reponse.json()
}

async fn lire(lance: &Lance, chemin: &str) -> Reponse {
    demander(lance, &format!("GET {chemin}"), None).await
}

/// Un faux service « compatible OpenAI » : à qui lui demande de regarder les prises, il les lit par leur numéro, puis les
/// cite. Rend son adresse, et la demande qui lui rapporte ce qu'il a lu.
fn faux_service() -> (String, mpsc::Receiver<Value>) {
    let ecoute = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let base = format!("http://{}/v1", ecoute.local_addr().unwrap());
    let (dire, dit) = mpsc::channel();
    std::thread::spawn(move || {
        for client in ecoute.incoming() {
            let (mut client, mut lu, mut morceau) = (client.unwrap(), Vec::new(), [0; 16 * 1024]);
            let entiere = |lu: &[u8]| -> Option<Vec<u8>> {
                let fin = lu.windows(4).position(|suite| suite == b"\r\n\r\n")? + 4;
                let tete = String::from_utf8_lossy(&lu[..fin]).to_lowercase();
                let longueur = tete
                    .lines()
                    .find_map(|ligne| ligne.strip_prefix("content-length:")?.trim().parse().ok());
                Some(lu.get(fin..fin + longueur.unwrap_or(0))?.to_vec())
            };
            let corps = loop {
                if let Some(corps) = entiere(&lu) {
                    break corps;
                }
                match client.read(&mut morceau) {
                    Ok(n) if n > 0 => lu.extend_from_slice(&morceau[..n]),
                    _ => break Vec::new(),
                }
            };
            let demande: Value = serde_json::from_slice(&corps).unwrap_or_default();
            let messages = demande["messages"].as_array().cloned().unwrap_or_default();
            let du_tour = demande["tools"].is_array() && messages.iter().any(|m| m.to_string().contains("mes prises"));
            let lues = messages.iter().any(|m| m["role"] == "tool");
            let (morceau, fin) = if du_tour && !lues {
                let appel = json!({"index": 0, "id": "call_lire", "type": "function",
                    "function": {"name": "local_read_output", "arguments": "{\"takes\":[1,2,3]}"}});
                (json!({"role": "assistant", "tool_calls": [appel]}), "tool_calls")
            } else {
                if du_tour {
                    let _ = dire.send(demande.clone());
                }
                (
                    json!({"role": "assistant", "content": "La prise 1 montre la mire."}),
                    "stop",
                )
            };
            let (nature, reponse) = if demande["stream"] == true {
                let morceau = json!({"choices": [{"index": 0, "delta": morceau, "finish_reason": null}]});
                let fin = json!({"choices": [{"index": 0, "delta": {}, "finish_reason": fin}]});
                (
                    "text/event-stream",
                    format!("data: {morceau}\n\ndata: {fin}\n\ndata: [DONE]\n\n"),
                )
            } else {
                let choix = json!({"choices": [{"index": 0, "message": morceau, "finish_reason": fin}]});
                ("application/json", choix.to_string())
            };
            let _ = write!(
                client,
                "HTTP/1.1 200 OK\r\nContent-Type: {nature}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{reponse}",
                reponse.len()
            );
        }
    });
    (base, dit)
}

/// Une image, un clip ou un son fait par FFmpeg d'après une source de synthèse.
async fn fabriquer(ffmpeg: &Ffmpeg, source: &str, reglages: &[&str], vers: &Path) {
    std::fs::create_dir_all(vers.parent().unwrap()).unwrap();
    let mut arguments = ffmpeg::debut();
    arguments.extend(ffmpeg::args(["-f", "lavfi", "-i", source]));
    arguments.extend(ffmpeg::args(reglages.iter().copied()));
    arguments.push(ffmpeg::fichier(vers));
    ffmpeg::lancer(
        &ffmpeg.ffmpeg,
        &arguments,
        Default::default(),
        &axolithe_core::Annulation::new(),
        |_| {},
    )
    .await
    .unwrap();
}

fn prise(id: &str, media: &str, dossier: &str, nom: &str) -> Value {
    json!({
        "mediaType": media, "id": id, "conversationId": CONV, "workflowId": "ancien", "workflowName": "Modèle d’avant",
        "prompt": "un renard", "parameters": { "width": 320, "height": 180, "fps": 24, "frames": 48 },
        "provider": "native", "createdAt": "2026-12-01T10:00:00.000Z",
        "outputs": [{ "source": { "filename": nom, "subfolder": dossier, "type": "output" } }],
    })
}

/// Une création que le moteur faisait quand tout s'est arrêté, son prompt porte le mot.
fn coupee(id: &str, nom: &str) -> EnCours {
    let fiche = json!({
        "provider": "native", "id": id, "conversationId": CONV, "workflowId": "ancien", "workflowName": "Modèle d’avant",
        "prompt": format!("un {MOT} au soir"), "parameters": { "seed": 7 },
    });
    EnCours {
        id: id.into(),
        conversation: CONV.into(),
        appel: None,
        nom_de_sortie: nom.into(),
        media: "image".into(),
        ecrite: true,
        commencee_le: "2026-12-02T10:00:00.000Z".into(),
        fiche: fiche.as_object().unwrap().clone(),
    }
}

/// Ce qu'une vie avec le Studio a laissé : trois prises et leurs fichiers, deux créations coupées.
async fn laisser(ffmpeg: &Ffmpeg, donnees: &Path) -> [PathBuf; 3] {
    let sorties = donnees.join("output");
    let fichiers = [
        sorties.join("image").join("mire.png"),
        sorties.join("video").join("clip.mp4"),
        sorties.join("son").join("note.wav"),
    ];
    fabriquer(ffmpeg, "testsrc2=size=320x180", &["-frames:v", "1"], &fichiers[0]).await;
    let h264 = ["-c:v", "libx264", "-pix_fmt", "yuv420p"];
    fabriquer(ffmpeg, "testsrc2=size=320x180:rate=24:duration=2", &h264, &fichiers[1]).await;
    fabriquer(ffmpeg, "sine=frequency=440:duration=1", &[], &fichiers[2]).await;
    let base = Base::ouvrir(&donnees.join("axolithe.sqlite")).unwrap();
    let mut connexion = base.tenir();
    let session = prises::Session::default();
    for fiche in [
        prise(IMAGE, "image", "image", "mire.png"),
        prise(VIDEO, "video", "video", "clip.mp4"),
        prise(SON, "audio", "son", "note.wav"),
    ] {
        prises::mettre(&mut connexion, &session, &fiche, true).unwrap();
    }
    // L'une avait fini d'écrire son fichier et sa fiche, l'autre non.
    en_cours::garder(&connexion, &coupee(COUPEE, "coupee-finie")).unwrap();
    std::fs::copy(&fichiers[0], sorties.join("image").join("coupee-finie.png")).unwrap();
    let rendue = json!({ "filename": "coupee-finie.png", "subfolder": "image", "type": "output" });
    let ecrit = json!({ "jobId": COUPEE, "prompt": MOT, "outputs": [rendue] });
    std::fs::create_dir_all(donnees.join("output-manifests")).unwrap();
    std::fs::write(
        donnees.join("output-manifests").join("coupee-finie.json"),
        ecrit.to_string(),
    )
    .unwrap();
    en_cours::garder(&connexion, &coupee(VIDE, "coupee-vide")).unwrap();
    std::fs::write(sorties.join("coupee-vide.png.tmp"), MOT).unwrap();
    fichiers
}

/// Chaque fichier sous `dossier` qui porte le mot.
fn portent_le_mot(dossier: &Path) -> Vec<PathBuf> {
    let mut trouves = Vec::new();
    for entree in std::fs::read_dir(dossier).unwrap().flatten() {
        let chemin = entree.path();
        if chemin.is_dir() {
            trouves.extend(portent_le_mot(&chemin));
        } else if std::fs::read(&chemin)
            .unwrap_or_default()
            .windows(MOT.len())
            .any(|bout| bout == MOT.as_bytes())
        {
            trouves.push(chemin);
        }
    }
    trouves
}

/// Ce que la corbeille des prises tient, effacé pour de bon.
async fn vider_la_corbeille_des_prises(lance: &Lance) {
    let corbeille = lire(lance, "/api/history/trash").await.json();
    for lot in corbeille["takes"].as_array().unwrap() {
        let demande = json!({ "conversationId": CONV, "id": lot["id"], "confirm": true });
        assert_eq!(poster(lance, "/api/takes/erase", demande).await["erased"], true);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn sans_la_creation_tout_ce_qui_existe_se_lit_se_cite_et_s_efface() {
    let dossier = axolithe_essais::dossier().unwrap();
    let donnees = dossier.path();
    let Some(ffmpeg) = Ffmpeg::trouver(&donnees.join("nulle-part")).await else {
        eprintln!("pas de FFmpeg sur cette machine : la base seule n'est pas essayée");
        return;
    };
    let fichiers = laisser(&ffmpeg, donnees).await;
    assert!(!portent_le_mot(donnees).is_empty());
    let public = axolithe_essais::dossier().unwrap();
    std::fs::write(public.path().join("index.html"), "<!doctype html>").unwrap();
    let lance = lancer_sans_creation(Options {
        port: 0,
        dossiers: Dossiers::depuis(donnees.to_path_buf(), None, public.path().to_path_buf()),
        coffre: ChoixCoffre::Memoire,
        controle: Default::default(),
    })
    .await
    .unwrap();

    // Au lancement : la création finie est rangée, avec sa fiche dans son fichier ; l'autre est effacée.
    assert!(en_cours::toutes(&lance.etat.base.tenir()).unwrap().is_empty());
    assert!(!donnees.join("output").join("coupee-vide.png.tmp").exists());
    let rangee = lire(&lance, &format!("/api/gallery/{CONV}/{COUPEE}")).await;
    assert!(String::from_utf8_lossy(&rangee.corps).contains(MOT));
    let fiche = std::fs::read(donnees.join("output").join("image").join("coupee-finie.png")).unwrap();
    assert!(fiche.windows(MOT.len()).any(|bout| bout == MOT.as_bytes()));

    // Les anciennes prises s'ouvrent.
    for (id, fichier) in [IMAGE, VIDEO, SON].into_iter().zip(&fichiers) {
        let ouvert = lire(&lance, &format!("/api/gallery/{CONV}/{id}/0")).await;
        assert_eq!(
            (ouvert.statut, ouvert.corps),
            (200, std::fs::read(fichier).unwrap()),
            "{id}"
        );
    }

    // Elles se citent : le modèle les lit par leur numéro, et la base lui en fait une planche.
    let messages = json!([{ "role": "user", "content": "Bonjour." }, { "role": "assistant", "content": "Bonjour." }]);
    poster(&lance, "/api/history/save", json!({ "id": CONV, "messages": messages })).await;
    let (service, rapports) = faux_service();
    let connexion = json!({ "preset": "custom", "name": "Essai", "baseUrl": service, "model": "essai", "key": "essai", "vision": true });
    let id = poster(&lance, "/api/remote/save", connexion).await["saved"]["id"].clone();
    poster(&lance, "/api/remote/select", json!({ "id": id })).await;
    let message = json!({ "role": "user", "content": "Regarde mes prises." });
    let demande = json!({ "conversationId": CONV, "project": "inbox", "message": message });
    poster(&lance, "/api/tours", demande).await;
    let rapport = tokio::task::spawn_blocking(move || rapports.recv_timeout(AU_PLUS))
        .await
        .unwrap()
        .unwrap();
    let rapport = rapport["messages"].as_array().unwrap();
    let lu = rapport.iter().find(|m| m["role"] == "tool").unwrap();
    assert!(lu["content"].as_str().unwrap().contains("\"loaded\""), "{lu}");
    let planche = rapport.iter().any(|m| {
        let parties = m["content"].as_array().into_iter().flatten();
        parties.into_iter().any(|partie| {
            let url = partie["image_url"]["url"].as_str().unwrap_or_default();
            url.starts_with("data:image/")
        })
    });
    assert!(planche, "{rapport:?}");
    attendre_que("la réponse gardée", async || {
        let gardee = lire(&lance, &format!("/api/history/{CONV}")).await.json().to_string();
        if gardee.contains("La prise 1 montre la mire.") {
            Ok(())
        } else {
            Err(gardee)
        }
    })
    .await;

    // Une bobine d'avant se lit et s'exporte.
    let plan = json!({ "id": "00000001-0000-4000-8000-000000000000", "source": { "conversationId": CONV, "runId": VIDEO }, "kind": "video", "from": 0, "to": 1 });
    let bobine = json!({
        "schemaVersion": 1, "id": BOBINE, "name": "La mire", "format": "16:9", "width": 1344, "height": 768, "fps": 24,
        "plans": [plan], "sounds": [],
    });
    poster(&lance, "/api/montages/save", json!({ "montage": bobine })).await;
    assert_eq!(lire(&lance, &format!("/api/montages/{BOBINE}")).await.statut, 200);
    let export = json!({ "project": "inbox", "id": BOBINE, "conversation": CONV });
    let film = poster(&lance, "/api/montages/export", export).await;
    let film = film["outputs"][0]["source"]["filename"].as_str().unwrap().to_string();
    let film = donnees.join("output").join("video").join(film);
    assert!(film.is_file());

    // À la corbeille, puis effacées pour de bon avec leur fichier.
    for id in [IMAGE, VIDEO, SON] {
        let jetee = poster(
            &lance,
            "/api/studio/delete",
            json!({ "conversationId": CONV, "id": id }),
        )
        .await;
        assert_eq!(jetee["binned"], true, "{id}");
    }
    vider_la_corbeille_des_prises(&lance).await;
    assert!(fichiers.iter().all(|fichier| !fichier.exists()));

    // La conversation effacée emporte la création coupée qu'elle avait, et le film.
    let efface = json!({ "id": CONV, "confirm": true });
    poster(&lance, "/api/history/delete", efface.clone()).await;
    assert_eq!(poster(&lance, "/api/history/erase", efface).await["erased"], true);
    assert!(!film.exists());
    lance.etat.arret.annuler();
    tokio::time::timeout(AU_PLUS, lance.fini).await.unwrap().unwrap();
    assert_eq!(portent_le_mot(donnees), Vec::<PathBuf>::new());
}
