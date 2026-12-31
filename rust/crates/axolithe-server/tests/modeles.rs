//! Les routes des modèles (« Vos LLM », téléchargements, licences), sur un dossier de données vide et la page du
//! dépôt (son `runner/` à côté : les vraies familles, les vrais workflows et les vraies sources). tests/models.mjs
//! (les essais par HTTP), et tests/model-downloads.mjs pour ce que les routes disent.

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

fn gguf(dossier: &Path, nom: &str) -> String {
    std::fs::create_dir_all(dossier).unwrap();
    let chemin = dossier.join(nom);
    std::fs::write(&chemin, b"GGUF\x03\0\0\0").unwrap();
    chemin.to_string_lossy().into_owned()
}

#[tokio::test]
async fn choisir_un_llm_garde_les_reglages_du_moteur_et_survit_au_redemarrage() {
    let dossier = axolithe_essais::dossier().unwrap();
    let (donnees, modeles) = (dossier.path().join("data"), dossier.path().join("models"));
    let lance = lancer_sur(&donnees, &modeles).await;
    let modele = gguf(&modeles.join("Portable LLM"), "text.gguf");
    let (statut, ajoute) = demander(
        &lance,
        "POST /api/models/add",
        Some(json!({ "modelPath": modele, "projectorPath": "" })),
    )
    .await;
    assert_eq!(statut, 200, "{ajoute}");
    assert_eq!(ajoute["profile"]["name"], "Portable LLM");
    let (_, avant) = demander(&lance, "GET /api/bootstrap", None).await;
    let (statut, choisi) = demander(
        &lance,
        "POST /api/models/select",
        Some(json!({ "id": ajoute["profile"]["id"] })),
    )
    .await;
    assert_eq!(statut, 200, "{choisi}");
    assert_eq!(choisi["config"]["modelPath"], json!(modele));
    assert_eq!(choisi["config"]["enginePath"], avant["config"]["enginePath"]);
    assert_eq!(choisi["config"]["contextSize"], avant["config"]["contextSize"]);
    assert_eq!(choisi["status"]["state"], "stopped");
    assert_eq!(choisi["modelName"], "Portable LLM");
    let (statut, _) = demander(&lance, "POST /api/models/select", Some(json!({ "id": "../bad" }))).await;
    assert_eq!(statut, 400);
    let (_, vue) = demander(&lance, "GET /api/models", None).await;
    assert_eq!(vue["active"], ajoute["profile"]["id"]);
    assert_eq!(vue["models"].as_array().unwrap().len(), 1);
    // Trouvé dans son dossier, il est dit aussi parmi les trouvés, comme avant ; ses réglages une fois.
    assert_eq!(vue["detected"][0]["id"], ajoute["profile"]["id"]);
    assert_eq!(
        vue.as_object().unwrap().keys().collect::<Vec<_>>(),
        [
            "models", "detected", "errors", "settings", "active", "facts", "cards", "folders"
        ]
    );
    assert_eq!(
        vue["settings"][ajoute["profile"]["id"].as_str().unwrap()]["contextSize"],
        32768
    );
    // La page montre le modèle en usage dès son ouverture : les mêmes faits.
    let (_, ouverte) = demander(&lance, "GET /api/bootstrap", None).await;
    assert_eq!(ouverte["facts"], vue["facts"]);
    assert_eq!(ouverte["facts"].as_object().unwrap().len(), 1);
    assert_eq!(
        vue["folders"]["searched"][0],
        json!(modeles.join("LLMs").to_string_lossy())
    );
    arreter(lance).await;
    let lance = lancer_sur(&donnees, &modeles).await;
    let (_, apres) = demander(&lance, "GET /api/bootstrap", None).await;
    assert_eq!(apres["models"].as_array().unwrap().len(), 1);
    assert_eq!(apres["config"]["modelPath"], json!(modele));
    assert_eq!(apres["modelName"], "Portable LLM");
    arreter(lance).await;
}

#[tokio::test]
async fn retirer_un_llm_laisse_l_autre_choix_et_vide_celui_qui_tourne() {
    let dossier = axolithe_essais::dossier().unwrap();
    let (donnees, modeles) = (dossier.path().join("data"), dossier.path().join("models"));
    let lance = lancer_sur(&donnees, &modeles).await;
    let a = gguf(&modeles.join("A"), "main.gguf");
    let b = gguf(&modeles.join("B"), "main.gguf");
    let (_, un) = demander(&lance, "POST /api/models/add", Some(json!({ "modelPath": a }))).await;
    let (_, deux) = demander(&lance, "POST /api/models/add", Some(json!({ "modelPath": b }))).await;
    demander(
        &lance,
        "POST /api/models/select",
        Some(json!({ "id": un["profile"]["id"] })),
    )
    .await;
    let (_, inactif) = demander(
        &lance,
        "POST /api/models/remove",
        Some(json!({ "id": deux["profile"]["id"] })),
    )
    .await;
    assert_eq!(inactif["config"]["modelPath"], json!(a));
    let (_, actif) = demander(
        &lance,
        "POST /api/models/remove",
        Some(json!({ "id": un["profile"]["id"] })),
    )
    .await;
    assert_eq!(actif["config"]["modelPath"], "");
    assert_eq!(actif["config"]["projectorPath"], "");
    assert_eq!(actif["models"], json!([]));
    assert_eq!(actif["detected"], json!([]));
    let (statut, _) = demander(
        &lance,
        "POST /api/models/remove",
        Some(json!({ "id": un["profile"]["id"] })),
    )
    .await;
    assert_eq!(statut, 404);
    let (statut, _) = demander(&lance, "POST /api/models/remove", Some(json!({ "id": "../bad" }))).await;
    assert_eq!(statut, 400);
    assert_eq!(std::fs::read(&a).unwrap(), b"GGUF\x03\0\0\0");
    let (statut, localise) = demander(&lance, "POST /api/models/locate", Some(json!({ "path": b }))).await;
    assert_eq!(statut, 200, "{localise}");
    assert_eq!(
        (localise["known"].clone(), localise["profile"]["name"].clone()),
        (json!(false), json!("main"))
    );
    arreter(lance).await;
}

/// Les réglages facultatifs d'un LLM : gardés quand la page ne les redit pas, une valeur inconnue refusée,
/// « Automatique » dit. Un réglage qui n'existe plus (`kvCache`), quelle que soit sa valeur, ne gêne rien et ne se garde pas.
#[tokio::test]
async fn les_mots_devines_et_la_temperature_se_reglent_par_modele() {
    let dossier = axolithe_essais::dossier().unwrap();
    let lance = lancer_sur(dossier.path(), &dossier.path().join("modeles")).await;
    let modele = dossier.path().join("un.gguf").display().to_string();
    let id = axolithe_models::bibliotheque::identifiant(&modele, "");
    let config = json!({ "enginePath": "", "modelPath": modele, "projectorPath": "", "contextSize": 32768,
        "maxOutputTokens": 2048, "gpuLayers": 999 });
    let mut attendus = Vec::new();
    for (plus, statut_attendu, attendu) in [
        (json!({ "kvCache": "q8", "mtp": "always" }), 200, ("always", None)),
        (json!({ "temperature": 0 }), 200, ("always", Some(0.0))),
        (json!({}), 200, ("always", Some(0.0))),
        (json!({ "kvCache": "q3" }), 200, ("always", Some(0.0))),
        (json!({ "mtp": "oui" }), 400, ("always", Some(0.0))),
        (json!({ "temperature": 2.5 }), 400, ("always", Some(0.0))),
        (json!({ "temperature": 1.15 }), 200, ("always", Some(1.15))),
        (json!({ "mtp": "auto", "temperature": "auto" }), 200, ("auto", None)),
    ] {
        let mut valeurs = json!({ "contextSize": 65536, "maxOutputTokens": 4096, "gpuLayers": 999 });
        valeurs
            .as_object_mut()
            .unwrap()
            .extend(plus.as_object().unwrap().clone());
        let corps = json!({ "config": config, "llms": { id.clone(): valeurs } });
        let (statut, reponse) = demander(&lance, "POST /api/settings", Some(corps)).await;
        assert_eq!(statut, statut_attendu, "{plus} {reponse}");
        let (_, depart) = demander(&lance, "GET /api/bootstrap", None).await;
        let lu = |cle: &str| depart["config"][cle].as_str().unwrap_or("auto").to_string();
        let temperature = depart["config"]["temperature"].as_f64();
        assert!(depart["config"].get("kvCache").is_none(), "{plus}");
        attendus.push((lu("mtp"), temperature, attendu));
    }
    for (mtp, temperature, attendu) in attendus {
        assert_eq!((mtp.as_str(), temperature), attendu);
    }
    arreter(lance).await;
}

/// Un LLM de sa liste, avec sa vision ou non.
async fn ajouter(lance: &Lance, nom: &str, modele: &Path, vision: Option<&Path>) -> String {
    let vision = vision
        .map(|vision| vision.to_string_lossy().into_owned())
        .unwrap_or_default();
    let corps = json!({ "name": nom, "modelPath": modele.to_string_lossy(), "projectorPath": vision });
    let (statut, ajoute) = demander(lance, "POST /api/models/add", Some(corps)).await;
    assert_eq!(statut, 200, "{ajoute}");
    ajoute["profile"]["id"].as_str().unwrap().to_string()
}

/// Ce que la page n'envoie pas reste : une « Sortie maximale », des couches ou « Toujours » choisis avant se voient encore, et
/// chacun se rend à l'automatique sans toucher aux autres.
#[tokio::test]
async fn un_choix_que_la_page_n_envoie_pas_reste_et_se_retablit_un_par_un() {
    let dossier = axolithe_essais::dossier().unwrap();
    let lance = lancer_sur(dossier.path(), &dossier.path().join("modeles")).await;
    for (nom, en_usage) in [("un", true), ("deux", false)] {
        let chemin = PathBuf::from(gguf(&dossier.path().join("ici").join(nom), "main.gguf"));
        let id = ajouter(&lance, nom, &chemin, None).await;
        if en_usage {
            demander(&lance, "POST /api/models/select", Some(json!({ "id": id }))).await;
        }
        let regler = async |valeurs: Value| {
            let corps = json!({ "llms": { id.clone(): valeurs } });
            let (statut, reponse) = demander(&lance, "POST /api/settings", Some(corps)).await;
            assert_eq!(statut, 200, "{reponse}");
            let (_, vue) = demander(&lance, "GET /api/models", None).await;
            vue["settings"][&id].clone()
        };
        let choisis = json!({ "contextSize": 65536, "maxOutputTokens": 2048, "gpuLayers": 20, "mtp": "always" });
        assert_eq!(regler(choisis.clone()).await, choisis);
        let mut attendu = choisis;
        for (cle, envoye, garde) in [
            ("topP", json!(0.9), Some(json!(0.9))),
            ("maxOutputTokens", Value::Null, Some(Value::Null)),
            ("mtp", json!("auto"), None),
            ("gpuLayers", json!(999), Some(json!(999))),
            ("topP", json!("auto"), None),
        ] {
            match garde {
                Some(garde) => attendu[cle] = garde,
                None => {
                    attendu.as_object_mut().unwrap().shift_remove(cle);
                }
            }
            assert_eq!(regler(json!({ cle: envoye })).await, attendu, "{nom} {cle}");
        }
    }
    arreter(lance).await;
}

/// Une paire de texte, puis de nombre, d'un en-tête GGUF.
fn texte(cle: &str, valeur: &str) -> Vec<u8> {
    let mots = |mots: &str| [&(mots.len() as u64).to_le_bytes()[..], mots.as_bytes()].concat();
    [mots(cle), 8u32.to_le_bytes().to_vec(), mots(valeur)].concat()
}

fn nombre(cle: &str, valeur: u32) -> Vec<u8> {
    let cle = [&(cle.len() as u64).to_le_bytes()[..], cle.as_bytes()].concat();
    [&cle[..], &4u32.to_le_bytes(), &valeur.to_le_bytes()].concat()
}

/// Un modèle de quatre couches et de cette largeur, ou un fichier DFLASH qui en lit la deuxième.
fn piece(chemin: &Path, architecture: &str, largeur: u32) -> String {
    let mut paires = vec![
        texte("general.architecture", architecture),
        texte("tokenizer.ggml.model", "gpt2"),
        nombre(&format!("{architecture}.block_count"), 4),
        nombre(&format!("{architecture}.embedding_length"), largeur),
    ];
    if architecture == "dflash" {
        let cle = "dflash.target_layers";
        let liste = [9u32, 4].map(u32::to_le_bytes).concat();
        let couches = [&1u64.to_le_bytes()[..], &1u32.to_le_bytes()].concat();
        paires.push([&(cle.len() as u64).to_le_bytes()[..], cle.as_bytes(), &liste, &couches].concat());
    }
    let octets = [
        &b"GGUF\x03\0\0\0"[..],
        &0u64.to_le_bytes(),
        &(paires.len() as u64).to_le_bytes(),
        &paires.concat(),
    ];
    std::fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    std::fs::write(chemin, octets.concat()).unwrap();
    chemin.to_string_lossy().into_owned()
}

/// Le fichier DFLASH d'un LLM : celui d'à côté, un autre vérifié, ou refusé avec sa raison ; disparu depuis, il est dit, et le
/// reste se règle encore.
#[tokio::test]
async fn un_fichier_dflash_se_choisit_verifie_et_se_rend() {
    let dossier = axolithe_essais::dossier().unwrap();
    let ici = dossier.path().join("ici");
    let lance = lancer_sur(dossier.path(), &dossier.path().join("modeles")).await;
    let modele = ici.join("m.gguf");
    piece(&modele, "muse", 2048);
    let a_cote = piece(&ici.join("dflash-m.gguf"), "dflash", 2048);
    let id = ajouter(&lance, "m", &modele, None).await;
    let regler = async |valeurs: Value| {
        let corps = json!({ "llms": { id.clone(): valeurs } });
        let (statut, reponse) = demander(&lance, "POST /api/settings", Some(corps)).await;
        (statut, reponse["code"].clone())
    };
    let vu = async || {
        let (_, vue) = demander(&lance, "GET /api/models", None).await;
        (
            vue["settings"][&id]["dflash"].clone(),
            vue["facts"][&id]["draft"].clone(),
        )
    };
    let draft = |chemin: &str, etat: &str| json!({ "kind": "dflash", "path": chemin, "found": a_cote, "state": etat, "auto": true, "with": null, "without": null });
    assert_eq!(vu().await, (Value::Null, draft(&a_cote, "untried")));
    let ailleurs = dossier.path().join("ailleurs");
    let bon = piece(&ailleurs.join("bon.gguf"), "dflash", 2048);
    for (chemin, code) in [
        (
            piece(&ailleurs.join("large.gguf"), "dflash", 4096),
            "dflash-autre-modele",
        ),
        (piece(&ailleurs.join("modele.gguf"), "muse", 2048), "dflash-attendu"),
        (
            ailleurs.join("absent.gguf").to_string_lossy().into_owned(),
            "gguf-invalide",
        ),
        ("dflash-m.gguf".to_string(), "llm-reglage-inconnu"),
    ] {
        assert_eq!(regler(json!({ "dflash": chemin })).await, (400, json!(code)));
    }
    assert_eq!(vu().await, (Value::Null, draft(&a_cote, "untried")));
    assert_eq!(regler(json!({ "dflash": bon })).await.0, 200);
    assert_eq!(vu().await, (json!(bon), draft(&bon, "untried")));
    assert_eq!(regler(json!({ "mtp": "never" })).await.0, 200);
    assert_eq!(vu().await, (json!(bon), draft(&bon, "off")));
    std::fs::remove_file(&bon).unwrap();
    assert_eq!(regler(json!({ "mtp": "auto", "topK": 40, "dflash": bon })).await.0, 200);
    assert_eq!(vu().await, (json!(bon), draft(&bon, "missing")));
    // Un autre LLM, jamais réglé, n'en hérite pas.
    let autre = ici.join("seul").join("autre.gguf");
    piece(&autre, "muse", 2048);
    let autre = ajouter(&lance, "autre", &autre, None).await;
    let (_, vue) = demander(&lance, "GET /api/models", None).await;
    assert_eq!(vue["settings"][&autre].get("dflash"), None);
    assert_eq!(vue["facts"][&autre]["draft"], Value::Null);
    assert_eq!(regler(json!({ "dflash": "auto" })).await.0, 200);
    assert_eq!(vu().await, (Value::Null, draft(&a_cote, "untried")));
    arreter(lance).await;
}

/// Un GGUF avec ces tenseurs en 32 bits, sans poids.
fn avec_tenseurs(chemin: &Path, textes: &[(&str, &str)], tenseurs: &[(&str, [u64; 2])]) -> String {
    let mots = |mots: &str| [&(mots.len() as u64).to_le_bytes()[..], mots.as_bytes()].concat();
    let mut octets = [&b"GGUF\x03\0\0\0"[..], &(tenseurs.len() as u64).to_le_bytes()].concat();
    octets.extend((textes.len() as u64).to_le_bytes());
    octets.extend(textes.iter().flat_map(|(cle, valeur)| texte(cle, valeur)));
    for (rang, (nom, [largeur, hauteur])) in tenseurs.iter().enumerate() {
        octets.extend(mots(nom));
        octets.extend(2u32.to_le_bytes());
        octets.extend([largeur.to_le_bytes(), hauteur.to_le_bytes()].concat());
        octets.extend(0u32.to_le_bytes());
        octets.extend((rang as u64 * 64).to_le_bytes());
    }
    octets.resize(octets.len() + 64 * (tenseurs.len() + 1), 0);
    std::fs::write(chemin, octets).unwrap();
    chemin.to_string_lossy().into_owned()
}

/// Les LoRA d'un LLM : vérifiés quand on les ajoute, gardés à lui, et disparus ils n'empêchent pas de régler le reste.
#[tokio::test]
async fn un_lora_se_verifie_quand_on_l_ajoute_et_reste_a_son_llm() {
    let dossier = axolithe_essais::dossier().unwrap();
    let ici = dossier.path().join("ici");
    std::fs::create_dir_all(&ici).unwrap();
    let lance = lancer_sur(dossier.path(), &dossier.path().join("modeles")).await;
    let modele = ici.join("m.gguf");
    let du_modele = [("general.architecture", "muse"), ("tokenizer.ggml.model", "gpt2")];
    avec_tenseurs(&modele, &du_modele, &[("blk.0.attn_q.weight", [4, 4])]);
    let id = ajouter(&lance, "m", &modele, None).await;
    let lora = |nom: &str, cible: &str| {
        let entete = [
            ("general.architecture", "muse"),
            ("general.type", "adapter"),
            ("adapter.type", "lora"),
        ];
        let (a, b) = (format!("{cible}.lora_a"), format!("{cible}.lora_b"));
        avec_tenseurs(&ici.join(nom), &entete, &[(&a, [4, 1]), (&b, [1, 4])])
    };
    let regler = async |valeurs: Value| {
        let corps = json!({ "llms": { id.clone(): valeurs } });
        let (statut, reponse) = demander(&lance, "POST /api/settings", Some(corps)).await;
        (statut, reponse["code"].clone())
    };
    let vus = async |id: &str| demander(&lance, "GET /api/models", None).await.1["settings"][id]["loras"].clone();
    let bon = lora("bon.gguf", "blk.0.attn_q.weight");
    let ailleurs = lora("ailleurs.gguf", "blk.1.attn_q.weight");
    for (chemin, code) in [
        (ailleurs.clone(), "llm-lora-tenseur-absent"),
        ("bon.gguf".to_string(), "llm-reglage-inconnu"),
    ] {
        assert_eq!(
            regler(json!({ "loras": [{ "path": chemin }] })).await,
            (400, json!(code))
        );
    }
    assert_eq!(vus(&id).await, Value::Null);
    assert_eq!(regler(json!({ "loras": [{ "path": bon }] })).await.0, 200);
    assert_eq!(vus(&id).await, json!([{ "path": bon, "strength": 1.0, "on": true }]));
    // Proposés : le sien, puis ceux à côté du modèle, chacun avec ce qui l'en empêche.
    let (statut, proposes) = demander(&lance, &format!("GET /api/models/loras?id={id}"), None).await;
    let dits: Vec<(&str, bool)> = proposes["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|un| (un["path"].as_str().unwrap(), un["reason"] == ""))
        .collect();
    assert_eq!(
        (statut, dits),
        (200, vec![(bon.as_str(), true), (ailleurs.as_str(), false)])
    );
    std::fs::remove_file(&bon).unwrap();
    let coupe = json!([{ "path": bon, "strength": 0.5, "on": false }]);
    assert_eq!(regler(json!({ "loras": coupe })).await.0, 200);
    assert_eq!(vus(&id).await, coupe);
    // Un autre LLM, jamais réglé, n'en hérite pas.
    let autre = ici.join("autre.gguf");
    avec_tenseurs(&autre, &du_modele, &[("blk.0.attn_q.weight", [8, 8])]);
    let autre = ajouter(&lance, "autre", &autre, None).await;
    assert_eq!(vus(&autre).await, Value::Null);
    assert_eq!(regler(json!({ "loras": [] })).await.0, 200);
    assert_eq!(vus(&id).await, Value::Null);
    arreter(lance).await;
}

/// Le dossier `mtp_dflash` est fait à la première liste ; une tête MTP posée là se dit sur la page du LLM qu'elle sert, et
/// part avec lui.
#[tokio::test]
async fn une_tete_mtp_de_leur_dossier_se_voit_et_part_avec_son_llm() {
    let dossier = axolithe_essais::dossier().unwrap();
    let (donnees, modeles) = (dossier.path().join("data"), dossier.path().join("models"));
    let lance = lancer_sur(&donnees, &modeles).await;
    let modele = modeles.join("LLMs").join("Muse").join("m.gguf");
    piece(&modele, "muse", 2048);
    let id = ajouter(&lance, "m", &modele, None).await;
    let vu = async || demander(&lance, "GET /api/models", None).await.1;
    assert_eq!(vu().await["facts"][&id]["draft"], Value::Null);
    let range = modeles.join("mtp_dflash");
    assert!(range.is_dir());
    // Une couche qui devine sur cinq, et la largeur du modèle.
    let paires = [
        texte("general.architecture", "muse"),
        nombre("muse.block_count", 1),
        nombre("muse.embedding_length", 2048),
        nombre("muse.nextn_predict_layers", 1),
    ];
    let tete = range.join("mtp-m.gguf");
    let octets = [
        &b"GGUF\x03\0\0\0"[..],
        &0u64.to_le_bytes(),
        &(paires.len() as u64).to_le_bytes(),
        &paires.concat(),
    ];
    std::fs::write(&tete, octets.concat()).unwrap();
    let vue = vu().await;
    let ecrit = tete.to_string_lossy();
    assert_eq!(
        vue["facts"][&id]["draft"],
        json!({ "kind": "mtp", "path": ecrit, "found": ecrit, "state": "untried", "auto": true, "with": null, "without": null })
    );
    // Elle n'est pas un LLM à ouvrir.
    assert_eq!(vue["detected"].as_array().unwrap().len(), 1, "{vue}");
    let (_, montres) = demander(&lance, &format!("GET /api/models/files?id={id}"), None).await;
    assert_eq!(montres["files"][1]["name"], "mtp-m.gguf", "{montres}");
    assert_eq!(montres["files"][1]["keep"], "");
    arreter(lance).await;
}

/// « Supprimer aussi ses fichiers » : la page montre la liste, le serveur n'efface qu'elle. Le fichier d'un autre LLM reste, un
/// chemin de plus ou un fichier changé depuis est refusé, et le LLM ne revient pas par la recherche.
#[tokio::test]
async fn supprimer_un_llm_avec_ses_fichiers_n_efface_que_ce_qui_a_ete_montre() {
    let dossier = axolithe_essais::dossier().unwrap();
    let (donnees, modeles) = (dossier.path().join("data"), dossier.path().join("models"));
    let lance = lancer_sur(&donnees, &modeles).await;
    let ici = modeles.join("LLMs").join("Muse");
    let (q4, q8, vision) = (
        ici.join("Muse-Q4.gguf"),
        ici.join("Muse-Q8.gguf"),
        ici.join("mmproj-Muse.gguf"),
    );
    piece(&q4, "muse", 2048);
    // (D'une autre largeur : le DFLASH n'est qu'au premier.)
    piece(&q8, "muse", 4096);
    std::fs::write(&vision, b"GGUF\x03\0\0\0").unwrap();
    let devine = PathBuf::from(piece(&ici.join("dflash-Muse-Q4.gguf"), "dflash", 2048));
    let voisin = PathBuf::from(gguf(&modeles.join("Voisin"), "main.gguf"));
    let un = ajouter(&lance, "Q4", &q4, Some(&vision)).await;
    ajouter(&lance, "Q8", &q8, Some(&vision)).await;
    demander(&lance, "POST /api/models/select", Some(json!({ "id": un }))).await;
    let lister = async || {
        demander(&lance, &format!("GET /api/models/files?id={un}"), None)
            .await
            .1
    };
    let supprimer = async |fichiers: Value| {
        let corps = json!({ "id": un, "files": fichiers });
        demander(&lance, "POST /api/models/remove", Some(corps)).await
    };
    let montres = lister().await;
    let octets = |chemin: &Path| std::fs::metadata(chemin).unwrap().len();
    assert_eq!(montres["bytes"], octets(&q4) + octets(&devine));
    let dits: Vec<Value> = montres["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|fichier| json!([fichier["name"], fichier["role"], fichier["keep"], fichier["usedBy"]]))
        .collect();
    assert_eq!(
        json!(dits),
        json!([
            ["Muse-Q4.gguf", "model", "", []],
            ["mmproj-Muse.gguf", "vision", "shared", ["Q8"]],
            ["dflash-Muse-Q4.gguf", "dflash", "", []],
        ])
    );
    // Un chemin de plus, la vision dite libre, une liste incomplète, rien : refusés, tout est encore là.
    let mut de_plus = montres["files"].clone();
    let mut faux = de_plus[0].clone();
    faux["path"] = json!(voisin.to_string_lossy());
    de_plus.as_array_mut().unwrap().push(faux);
    let mut libre = montres["files"].clone();
    libre[1]["keep"] = json!("");
    for refusee in [de_plus, libre, json!([montres["files"][0]]), json!([]), Value::Null] {
        let (statut, refus) = supprimer(refusee).await;
        assert_eq!((statut, &refus["code"]), (409, &json!("modele-fichiers-changes")));
    }
    // Changé depuis.
    std::fs::write(&devine, [std::fs::read(&devine).unwrap(), vec![0; 4]].concat()).unwrap();
    assert_eq!(supprimer(montres["files"].clone()).await.0, 409);
    assert!(
        [&q4, &q8, &vision, &devine, &voisin]
            .iter()
            .all(|chemin| chemin.exists())
    );
    let (_, avant) = demander(&lance, "GET /api/models", None).await;
    assert_eq!(avant["models"].as_array().unwrap().len(), 2);
    let montres = lister().await;
    let (statut, fait) = supprimer(montres["files"].clone()).await;
    assert_eq!(statut, 200, "{fait}");
    assert_eq!((&fait["freed"], &fait["left"]), (&montres["bytes"], &json!([])));
    assert_eq!(fait["removed"][1]["name"], "dflash-Muse-Q4.gguf");
    assert_eq!(fait["config"]["modelPath"], "");
    assert!(!q4.exists() && !devine.exists());
    assert!(q8.exists() && vision.exists() && voisin.exists() && ici.is_dir());
    assert_eq!(fait["models"].as_array().unwrap().len(), 1);
    // Téléchargé de nouveau au même endroit, il se retrouve : il n'est pas de ceux qui ont été enlevés de la liste.
    piece(&q4, "muse", 2048);
    let (_, vue) = demander(&lance, "GET /api/models", None).await;
    let noms = |liste: &Value| -> Vec<String> {
        let nom = |llm: &Value| llm["name"].as_str().unwrap().to_string();
        liste.as_array().unwrap().iter().map(nom).collect()
    };
    assert!(noms(&vue["detected"]).contains(&"Muse-Q4".to_string()), "{vue}");
    // Trouvé, jamais enregistré : il se supprime aussi. Introuvable : dit.
    let trouve = vue["detected"]
        .as_array()
        .unwrap()
        .iter()
        .find(|llm| llm["name"] == "main" || llm["name"] == "Voisin");
    let trouve = trouve.unwrap()["id"].as_str().unwrap();
    let (_, siens) = demander(&lance, &format!("GET /api/models/files?id={trouve}"), None).await;
    let corps = json!({ "id": trouve, "files": siens["files"] });
    let (statut, fait) = demander(&lance, "POST /api/models/remove", Some(corps.clone())).await;
    assert_eq!((statut, voisin.exists()), (200, false), "{fait}");
    assert_eq!(demander(&lance, "POST /api/models/remove", Some(corps)).await.0, 404);
    assert_eq!(demander(&lance, "GET /api/models/files?id=rien", None).await.0, 404);
    arreter(lance).await;
}

/// Les copies de modèles des versions d'avant : dites, et effacées seulement quand la page les nomme.
#[tokio::test]
async fn les_anciennes_copies_ne_partent_que_demandees() {
    let dossier = axolithe_essais::dossier().unwrap();
    let cache = dossier.path().join("model-cache");
    std::fs::create_dir_all(&cache).unwrap();
    let nom = format!("qwen35-compatible-{}.gguf", "a".repeat(20));
    std::fs::write(cache.join(&nom), [0; 300]).unwrap();
    std::fs::write(cache.join("autre.txt"), b"x").unwrap();
    let lance = lancer_sur(dossier.path(), &dossier.path().join("modeles")).await;
    let (statut, vue) = demander(&lance, "GET /api/models/copies", None).await;
    assert_eq!(
        (statut, vue),
        (
            200,
            json!({ "bytes": 300, "copies": [{ "name": nom, "bytes": 300, "source": "", "sourcePresent": false }] })
        )
    );
    let effacer = "POST /api/models/copies/effacer";
    let (statut, _) = demander(&lance, effacer, Some(json!({ "names": ["autre.txt"] }))).await;
    assert_eq!(statut, 404);
    assert!(cache.join(&nom).exists());
    let (statut, vue) = demander(&lance, effacer, Some(json!({ "names": [nom] }))).await;
    assert_eq!((statut, vue), (200, json!({ "bytes": 0, "copies": [], "freed": 300 })));
    assert!(cache.join("autre.txt").exists() && !cache.join(&nom).exists());
    arreter(lance).await;
}

#[tokio::test]
async fn les_telechargements_et_le_jeton_sans_jamais_rendre_le_jeton() {
    let dossier = axolithe_essais::dossier().unwrap();
    let lance = lancer_sur(&dossier.path().join("data"), &dossier.path().join("models")).await;
    let (statut, vu) = demander(&lance, "GET /api/downloads", None).await;
    assert_eq!(statut, 200);
    assert_eq!(
        vu,
        json!({ "job": { "state": "idle", "received": 0, "total": 0, "current": "", "error": "" }, "hasToken": false })
    );
    let (statut, refus) = demander(&lance, "POST /api/downloads/token", Some(json!({ "token": "a b" }))).await;
    assert_eq!(
        (statut, refus["error"].clone()),
        (400, json!("Jeton Hugging Face invalide."))
    );
    let (_, garde) = demander(
        &lance,
        "POST /api/downloads/token",
        Some(json!({ "token": "hf_abcdefghijklmnop" })),
    )
    .await;
    assert_eq!(garde, json!({ "hasToken": true }));
    let (_, vu) = demander(&lance, "GET /api/downloads", None).await;
    assert_eq!(vu["hasToken"], true);
    assert!(!vu.to_string().contains("hf_abcdefghijklmnop"));
    let (_, retire) = demander(&lance, "POST /api/downloads/token", Some(json!({ "token": "" }))).await;
    assert_eq!(retire, json!({ "hasToken": false }));
    let (statut, inconnu) = demander(&lance, "POST /api/downloads/start", Some(json!({ "id": "inconnu" }))).await;
    assert_eq!((statut, inconnu["error"].clone()), (404, json!("Modèle introuvable.")));
    let (statut, arrete) = demander(&lance, "POST /api/downloads/cancel", Some(json!({}))).await;
    assert_eq!((statut, arrete["state"].clone()), (200, json!("idle")));
    // Un modèle livré dont une licence est à conditions : rien ne part sans la confirmation.
    let (_, licences) = demander(&lance, "GET /api/model-licenses", None).await;
    let restreint = licences
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, liste)| liste[0]["restricted"] == true)
        .map(|(id, _)| id.clone())
        .unwrap();
    let (statut, refus) = demander(&lance, "POST /api/downloads/start", Some(json!({ "id": restreint }))).await;
    assert_eq!(statut, 409, "{refus}");
    assert!(refus["error"].as_str().unwrap().contains("à conditions"), "{refus}");
    // Celle d'un éditeur qui demande un compte : acceptée, elle ne se redemande plus, même relancé ; le compte, si.
    let (_, vu) = demander(&lance, "GET /api/generation", None).await;
    let reserve = vu["downloads"]["offers"]
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, offre)| offre["gated"] == true && offre["restricted"] == true)
        .map(|(id, _)| id.clone())
        .unwrap();
    let demande = |accepte: Value| json!({ "id": reserve, "accepted": accepte });
    let (statut, _) = demander(&lance, "POST /api/downloads/start", Some(demande(json!(true)))).await;
    assert_eq!(statut, 403);
    arreter(lance).await;
    let lance = lancer_sur(&dossier.path().join("data"), &dossier.path().join("models")).await;
    let (statut, _) = demander(&lance, "POST /api/downloads/start", Some(demande(Value::Null))).await;
    assert_eq!(statut, 403);
    let (_, vu) = demander(&lance, "GET /api/generation", None).await;
    let fichiers = vu["downloads"]["offers"][&reserve]["files"].as_array().unwrap();
    assert!(
        fichiers
            .iter()
            .map(|fichier| &fichier["license"])
            .filter(|licence| licence["restricted"] == true)
            .all(|licence| licence["accepted"] == true)
    );
    arreter(lance).await;
}

/// « Effacer » un modèle de création : seulement dans le dossier des modèles ; un fichier rangé ailleurs reste, avec sa raison.
#[tokio::test]
async fn effacer_un_modele_rend_sa_place_et_ne_touche_pas_a_ce_qui_est_ailleurs() {
    const MODELE: &str = "5e1b8c3a-9d2f-4a6e-b7c4-1f0d6e3a9b85";
    let dossier = axolithe_essais::dossier().unwrap();
    let (modeles, ailleurs) = (dossier.path().join("models"), dossier.path().join("comfy"));
    let octets = axolithe_essais::pth::agrandisseur(false);
    let poser = |ou: &Path| {
        std::fs::create_dir_all(ou).unwrap();
        std::fs::write(ou.join("RealESRGAN_x4plus.pth"), &octets).unwrap();
        ou.join("RealESRGAN_x4plus.pth")
    };
    let fichier = poser(&modeles.join("upscale_models"));
    let lance = lancer_sur(&dossier.path().join("data"), &modeles).await;
    let peser = async || {
        let (statut, pesee) = demander(&lance, "GET /api/generation/storage", None).await;
        assert_eq!(statut, 200, "{pesee}");
        pesee
    };
    let effacer = async || {
        let corps = json!({ "key": MODELE });
        demander(&lance, "POST /api/generation/storage/delete", Some(corps)).await
    };
    let pesee = peser().await;
    let taille = json!(octets.len());
    assert_eq!(
        pesee["versions"][MODELE],
        json!({ "bytes": taille, "here": taille, "free": taille, "keep": "" })
    );
    assert_eq!(pesee["total"], taille);
    let (statut, bilan) = effacer().await;
    assert_eq!((statut, &bilan["freed"]), (200, &taille), "{bilan}");
    assert!(!fichier.exists());
    assert_eq!(peser().await["versions"][MODELE]["here"], 0);
    assert_eq!(effacer().await.0, 404);
    // Dans un dossier à part (ComfyUI…), il sert, et il reste.
    let fichier = poser(&ailleurs);
    let reglages = json!({ "generation": { "enabled": true, "upscaleRoot": ailleurs.to_string_lossy() } });
    let (statut, garde) = demander(&lance, "POST /api/settings", Some(reglages)).await;
    assert_eq!(statut, 200, "{garde}");
    let version = &peser().await["versions"][MODELE];
    assert_eq!((&version["here"], &version["free"]), (&taille, &json!(0)));
    assert!(version["keep"].as_str().unwrap().contains("ailleurs"), "{version}");
    assert_eq!(effacer().await.0, 409);
    assert!(fichier.exists());
    arreter(lance).await;
}

/// Les licences des workflows livrés, comparées à la dernière réponse de l'ancien serveur
/// (lib/model-license-list.mjs sur runner/workflows et runner/downloads.json, sans workflow de l'utilisateur).
#[tokio::test]
async fn les_licences_sont_celles_de_l_ancien_code() {
    let dossier = axolithe_essais::dossier().unwrap();
    let lance = lancer_sur(&dossier.path().join("data"), &dossier.path().join("models")).await;
    let (statut, licences) = demander(&lance, "GET /api/model-licenses", None).await;
    assert_eq!(statut, 200);
    // Réponse de référence des 18 workflows livrés avant le retrait de l'ancien serveur.
    let attendu: Value = serde_json::from_str(include_str!("licences.json")).unwrap();
    assert_eq!(licences, attendu);
    assert!(!licences.as_object().unwrap().is_empty());
    arreter(lance).await;
}
