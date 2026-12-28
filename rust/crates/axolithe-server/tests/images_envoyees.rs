//! Ce que « Créer » d'une création payante enverrait, lu par HTTP avant l'accord. Le serveur ne vise un faux service qu'en mise au
//! point, par une variable lue à son lancement : l'essai se relance avec elle.

// Les aides ci-dessous sont des essais elles aussi : leurs `unwrap` font échouer l’essai qui les appelle.
#![cfg(test)]
// Le faux service ne se vise qu’en mise au point.
#![cfg(debug_assertions)]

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

/// Une demande écrite à la main : son statut, son corps, ses en-têtes.
async fn demander(lance: &Lance, ligne: &str, corps: Option<Value>) -> (u16, Vec<u8>, String) {
    let corps = corps.map(|corps| corps.to_string()).unwrap_or_default();
    let mut flux = TcpStream::connect(lance.adresse).await.unwrap();
    let demande = format!(
        "{ligne} HTTP/1.1\r\nConnection: close\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{corps}",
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
    let tete = String::from_utf8_lossy(&octets[..fin]).to_lowercase();
    let statut = tete.split(' ').nth(1).unwrap().parse().unwrap();
    (statut, octets[fin + 4..].to_vec(), tete)
}

/// Le catalogue d'un faux OpenRouter : son modèle de vidéo prend une image de début et une de fin.
const FIXTURE: &str = "tests/fixtures/cloud-openrouter-catalog.json";

/// Un faux OpenRouter qui ne sait que dire son catalogue public ; rend son adresse.
fn faux_catalogue() -> String {
    use std::io::{Read, Write};
    let catalogue: Value = serde_json::from_slice(&std::fs::read(depot().join(FIXTURE)).unwrap()).unwrap();
    let ecoute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let adresse = format!("http://{}", ecoute.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut flux in ecoute.incoming().flatten() {
            let (mut lu, mut tampon) = (Vec::new(), [0u8; 4096]);
            while !lu.windows(4).any(|morceau| morceau == b"\r\n\r\n") {
                match flux.read(&mut tampon) {
                    Ok(n) if n > 0 => lu.extend_from_slice(&tampon[..n]),
                    Ok(_) | Err(_) => break,
                }
            }
            let demande = String::from_utf8_lossy(&lu);
            let chemin = demande
                .split(' ')
                .nth(1)
                .unwrap_or_default()
                .split('?')
                .next()
                .unwrap_or_default();
            let corps = match chemin.strip_prefix("/openrouter/api/v1") {
                Some("/videos/models") => catalogue["videos"].to_string(),
                Some("/images/models") => catalogue["images"].to_string(),
                Some("/models") => catalogue["models"].to_string(),
                Some(_) | None => "{}".to_owned(),
            };
            let tete = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                corps.len()
            );
            let _ = flux.write_all(&[tete.as_bytes(), corps.as_bytes()].concat());
        }
    });
    adresse
}

/// Ce que « Créer » d'une création payante enverrait se lit avant l'accord. Le serveur ne vise un faux service que par la variable
/// lue à son lancement : l'essai se relance avec elle, et ne touche à l'environnement de personne.
#[test]
fn les_images_d_une_creation_payante_se_lisent_avant_l_accord() {
    const ENFANT: &str = "ESSAI_DES_IMAGES_A_ENVOYER";
    const NOM: &str = "les_images_d_une_creation_payante_se_lisent_avant_l_accord";
    if std::env::var_os(ENFANT).is_some() {
        return tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(lire_les_images_a_envoyer());
    }
    let sortie = std::process::Command::new(std::env::current_exe().unwrap())
        .args([NOM, "--exact", "--nocapture"])
        .env(ENFANT, "1")
        .env("AXOLITHE_FOURNISSEURS", faux_catalogue())
        .output()
        .unwrap();
    let dit = String::from_utf8_lossy(&sortie.stdout);
    // (Sans « 1 passed », un nom mal écrit ne lancerait rien et passerait.)
    assert!(
        sortie.status.success() && dit.contains("1 passed"),
        "{dit}\n{}",
        String::from_utf8_lossy(&sortie.stderr)
    );
}

async fn lire_les_images_a_envoyer() {
    use axolithe_core::coffre::NomDeCle;
    use axolithe_create::distant::creation::Proposer;
    use axolithe_create::distant::{Distant, table};
    use base64::Engine;

    let dossier = axolithe_essais::dossier().unwrap();
    let dossiers = Dossiers::depuis(dossier.path().to_path_buf(), None, depot().join("public"));
    let options = Options {
        port: 0,
        dossiers,
        coffre: ChoixCoffre::Memoire,
        controle: Default::default(),
    };
    let lance = lancer(options).await.unwrap();
    lance.etat.coffre.ecrire(NomDeCle::OpenRouter, "sk-or-test").unwrap();
    let allumer =
        json!({ "account": "openrouter", "on": true, "accord": { "adult": true, "understood": true, "cap": 10 } });
    let (statut, allume, _) = demander(&lance, "POST /api/cloud/creations", Some(allumer)).await;
    assert_eq!(statut, 200, "{}", String::from_utf8_lossy(&allume));
    let ajoutes = vec!["cloud:seedance-2-0-mini".to_owned()];
    let modeles = lance.etat.distant.modeles(&ajoutes, true).await.unwrap();
    let mut entrees = table::entrees(&modeles, Some(&ajoutes), &serde_json::Map::new());
    Distant::prix_de_tout(&mut entrees);
    let entree = entrees.iter().find(|entree| entree.nom == "Seedance 2.0 Mini").unwrap();
    let image = |octets: &[u8]| {
        let donnees = base64::engine::general_purpose::STANDARD.encode(octets);
        json!({ "type": "image_url", "image_url": { "url": format!("data:image/png;base64,{donnees}") } })
    };
    let arguments =
        json!({ "prompt": "A red fox.", "duration": 5, "start_image": { "image": 0 }, "end_image": { "image": 1 } });
    let demande = Proposer {
        appel: json!({ "id": "call_1", "function": { "name": "create_video", "arguments": "{}" } }),
        arguments: arguments.as_object().unwrap().clone(),
        conversation: "11111111-2222-4333-8444-555555555555".into(),
        messages: json!([{ "role": "user", "content": [image(b"la premiere"), image(b"la seconde")] }]),
        ..Proposer::default()
    };
    let proposition = lance.etat.distant.proposer(entree, demande).await.unwrap();
    assert_eq!(proposition["referenceCount"], json!(2), "{proposition}");
    let requete = proposition["requestId"].as_str().unwrap();

    let voir = async |requete: &str, rang: usize| {
        demander(&lance, &format!("GET /api/tools/sent/{requete}/{rang}"), None).await
    };
    for (rang, octets) in [(0, "la premiere"), (1, "la seconde")] {
        let (statut, lus, tete) = voir(requete, rang).await;
        assert_eq!((statut, lus.as_slice()), (200, octets.as_bytes()));
        assert!(tete.contains("content-type: image/png"), "{tete}");
    }
    let (statut, refus, _) = voir(requete, 2).await;
    let refus: Value = serde_json::from_slice(&refus).unwrap();
    assert_eq!((statut, &refus["code"]), (400, &json!("cloud-image-introuvable")));
    // Refusée, elle n'a plus d'images à montrer.
    let (statut, ..) = demander(&lance, "POST /api/tools/cancel", Some(json!({ "requestId": requete }))).await;
    assert_eq!(statut, 200);
    assert_eq!(voir(requete, 0).await.0, 409);
    lance.etat.arret.annuler();
    tokio::time::timeout(AU_PLUS, lance.fini).await.unwrap().unwrap();
}
