//! Les routes du catalogue des workflows, du registre des fichiers et des réglages du Studio, par le vrai serveur
//! (tests/native-catalog.mjs, tests/studio.mjs pour « Enregistrer », ce qui passe par HTTP). La page est posée à côté
//! d'une copie de `runner/` (familles, workflows livrés), comme le programme installé l'a.

// Les aides ci-dessous sont des essais elles aussi : leurs `unwrap` font échouer l’essai qui les appelle.
#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};

use axolithe_core::chemins::Dossiers;
use axolithe_essais::AU_PLUS;
use axolithe_server::{ChoixCoffre, Lance, Options, lancer_avec_les_blocs as lancer};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const RESTAURATION: &str = "5e1b8c3a-9d2f-4a6e-b7c4-1f0d6e3a9b85";

struct Reponse {
    statut: u16,
    corps: Value,
}

async fn demander(lance: &Lance, ligne: &str, corps: &[u8]) -> Reponse {
    let mut flux = TcpStream::connect(lance.adresse).await.unwrap();
    let tete = format!(
        "{ligne} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\n\r\n",
        corps.len(),
        lance.adresse.port(),
        lance.etat.jeton
    );
    // D'un seul envoi : le serveur a pu répondre et fermer avant que le corps, parti à part, n'arrive.
    flux.write_all(&[tete.as_bytes(), corps].concat()).await.unwrap();
    let mut octets = Vec::new();
    tokio::time::timeout(AU_PLUS, flux.read_to_end(&mut octets))
        .await
        .unwrap()
        .unwrap();
    let fin = octets.windows(4).position(|m| m == b"\r\n\r\n").unwrap();
    let tete = String::from_utf8_lossy(&octets[..fin]).to_string();
    let statut = tete.lines().next().unwrap().split(' ').nth(1).unwrap().parse().unwrap();
    let mut corps = octets[fin + 4..].to_vec();
    if tete.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        let mut sortie = Vec::new();
        let mut rang = 0;
        loop {
            let fin = rang + corps[rang..].windows(2).position(|p| p == b"\r\n").unwrap();
            let taille = usize::from_str_radix(std::str::from_utf8(&corps[rang..fin]).unwrap().trim(), 16).unwrap();
            if taille == 0 {
                break;
            }
            sortie.extend_from_slice(&corps[fin + 2..fin + 2 + taille]);
            rang = fin + 2 + taille + 2;
        }
        corps = sortie;
    }
    Reponse {
        statut,
        corps: serde_json::from_slice(&corps).unwrap_or(Value::Null),
    }
}

fn copier(de: &Path, vers: &Path) {
    fs::create_dir_all(vers).unwrap();
    for entree in fs::read_dir(de).unwrap() {
        let entree = entree.unwrap();
        if entree.file_type().unwrap().is_file() {
            fs::copy(entree.path(), vers.join(entree.file_name())).unwrap();
        }
    }
}

struct Essai {
    racine: axolithe_essais::Dossier,
    lance: Lance,
}

impl Essai {
    /// Python manque, et cet ordinateur peut l'avoir : le Lab le demande avant de travailler.
    fn sans_python(&self) {
        let python = axolithe_server::blocs::pieces::Fausse::new(1, std::time::Duration::ZERO, None);
        let blocs = &self.lance.etat.blocs;
        blocs.poser_une_piece("python", std::sync::Arc::new(python));
    }

    async fn nouveau() -> Essai {
        let racine = axolithe_essais::dossier().unwrap();
        let depot = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        copier(&depot.join("runner/families"), &racine.path().join("runner/families"));
        copier(&depot.join("runner/workflows"), &racine.path().join("runner/workflows"));
        let public = racine.path().join("public");
        fs::create_dir_all(&public).unwrap();
        fs::write(public.join("index.html"), "<!doctype html><title>Axolithe</title>").unwrap();
        let dossiers = Dossiers::depuis(racine.path().join("donnees"), None, public);
        let lance = lancer(Options {
            port: 0,
            dossiers,
            coffre: ChoixCoffre::Memoire,
            controle: Default::default(),
        })
        .await
        .unwrap();
        Essai { racine, lance }
    }

    async fn post(&self, chemin: &str, corps: Value) -> Reponse {
        demander(&self.lance, &format!("POST {chemin}"), corps.to_string().as_bytes()).await
    }

    fn donnees(&self) -> PathBuf {
        self.racine.path().join("donnees")
    }
}

#[tokio::test]
async fn enregistrer_les_reglages_d_un_modele_dans_le_studio() {
    let essai = Essai::nouveau().await;
    let garde = essai
        .post(
            "/api/studio/preset",
            json!({ "workflow": "krea", "preset": { "seed": "42", "format": "16:9", "size": "1344x768", "x": 1 } }),
        )
        .await;
    assert_eq!(garde.statut, 200);
    assert_eq!(garde.corps["workflow"], "krea");
    assert_eq!(garde.corps["preset"]["seed"], "42");
    assert_eq!(garde.corps["preset"]["size"], "1344x768");
    assert!(garde.corps["preset"].get("x").is_none());
    assert!(garde.corps["preset"]["savedAt"].as_str().unwrap().ends_with('Z'));
    let refus = essai
        .post("/api/studio/preset", json!({ "workflow": "a b", "preset": {} }))
        .await;
    assert_eq!(
        (refus.statut, refus.corps["error"].clone()),
        (400, json!("Modèle invalide."))
    );
    let refus = essai
        .post(
            "/api/studio/preset",
            json!({ "workflow": "krea", "preset": { "length": 0 } }),
        )
        .await;
    assert_eq!(refus.corps["error"], "Durée invalide.");
}

#[tokio::test]
async fn un_fichier_choisi_est_enregistre_puis_nomme_par_le_workflow_garde() {
    let essai = Essai::nouveau().await;
    let modeles = essai.racine.path().join("modeles");
    fs::create_dir_all(&modeles).unwrap();
    let fichier = modeles.join("RealESRGAN_x4plus.pth");
    // Vide, ou plein d'autre chose, il était pris sans examen et refusé à la première création.
    fs::write(&fichier, vec![0_u8; 64]).unwrap();
    let demande = json!({ "path": fichier.to_string_lossy(), "kind": "upscaler", "pipeline": "realesrgan_image" });
    let refus = essai.post("/api/generation/assets", demande.clone()).await;
    assert_eq!(refus.statut, 400);
    assert!(
        refus.corps["error"]
            .as_str()
            .unwrap()
            .starts_with("Ce fichier .pth est abîmé")
    );
    let octets = axolithe_essais::pth::agrandisseur(false);
    fs::write(&fichier, &octets).unwrap();
    let enregistre = essai.post("/api/generation/assets", demande).await;
    assert_eq!(enregistre.statut, 200, "{}", enregistre.corps);
    assert_eq!(enregistre.corps["family"], "realesrgan_image");
    assert_eq!(
        enregistre.corps["inspection"],
        json!({ "format": "pth", "tensors": 7, "bytes": octets.len() })
    );
    let id = enregistre.corps["id"].as_str().unwrap().to_string();
    // Un fichier qui n'est pas de la bonne sorte : refusé, dit.
    let faux = modeles.join("faux.safetensors");
    fs::write(&faux, "pas des poids").unwrap();
    let refus = essai
        .post(
            "/api/generation/assets",
            json!({ "path": faux.to_string_lossy(), "kind": "upscaler", "family": "realesrgan_image" }),
        )
        .await;
    assert_eq!(refus.statut, 400);
    // Le workflow livré, avec ce fichier : gardé dans le dossier de l'utilisateur, le fichier nommé.
    let mut workflow: Value = serde_json::from_slice(
        &fs::read(
            essai
                .racine
                .path()
                .join("runner/workflows")
                .join(format!("{RESTAURATION}.json")),
        )
        .unwrap(),
    )
    .unwrap();
    workflow["components"]["upscaler"] = json!({ "policy": "fixed", "asset": id });
    let garde = essai.post("/api/generation/workflows", workflow.clone()).await;
    assert_eq!(garde.statut, 200, "{}", garde.corps);
    assert_eq!(garde.corps["components"]["upscaler"]["file"], "RealESRGAN_x4plus.pth");
    assert_eq!(garde.corps["digest"].as_str().unwrap().len(), 64);
    let ecrit = fs::read_to_string(essai.donnees().join("workflow").join(format!("{RESTAURATION}.json"))).unwrap();
    assert!(ecrit.contains("\"file\": \"RealESRGAN_x4plus.pth\""));
    assert!(!ecrit.contains("digest"));
    // Un fichier qui manque : refusé dans les mots de l'utilisateur, rien d'écrit.
    workflow["id"] = json!("autre");
    workflow["components"]["upscaler"] = json!({ "policy": "fixed", "asset": "absent" });
    let refus = essai.post("/api/generation/workflows", workflow).await;
    assert_eq!(refus.statut, 400);
    assert!(
        refus.corps["error"]
            .as_str()
            .unwrap()
            .starts_with("Fichier introuvable pour « Modèle d’agrandissement »"),
        "{}",
        refus.corps
    );
    assert!(!essai.donnees().join("workflow").join("autre.json").exists());
}

#[tokio::test]
async fn un_tokenizer_n_est_cherche_que_pour_une_famille_qui_en_a_un() {
    let essai = Essai::nouveau().await;
    let refus = essai
        .post(
            "/api/generation/tokenizer",
            json!({ "encoder": "x", "family": "realesrgan_image" }),
        )
        .await;
    assert_eq!(
        (refus.statut, refus.corps["error"].clone()),
        (400, json!("Cette famille n’utilise pas de tokenizer séparé."))
    );
    let refus = essai
        .post(
            "/api/generation/tokenizer",
            json!({ "encoder": "inconnu", "family": "krea2" }),
        )
        .await;
    assert_eq!(
        (refus.statut, refus.corps["error"].clone()),
        (400, json!("Asset inconnu not found"))
    );
}

#[tokio::test]
async fn tout_l_etat_de_la_generation_et_ce_qui_le_change() {
    let essai = Essai::nouveau().await;
    let etat = demander(&essai.lance, "GET /api/generation", b"").await;
    assert_eq!(etat.statut, 200, "{}", etat.corps);
    let corps = &etat.corps;
    let workflows = corps["workflows"].as_array().unwrap();
    assert!(workflows.len() >= 18);
    // Aucun moteur prêt : chaque workflow est dit indisponible, avec sa raison.
    assert!(
        workflows
            .iter()
            .all(|w| w["ready"] == false && w["unavailableReason"].is_string())
    );
    assert!(workflows.iter().all(|w| w["builtin"] == true));
    assert_eq!(corps["hiddenWorkflows"], 0);
    // Un ancien « éteint » n'existe plus : la création est là avec son bloc.
    assert!(corps["config"].get("enabled").is_none());
    assert!(corps["folders"]["models"].is_string());
    assert!(corps["defaultFolders"]["vae"].as_str().unwrap().ends_with("vae"));
    assert!(
        corps["families"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f.get("template").is_none())
    );
    assert!(!corps["models"].as_array().unwrap().is_empty());
    assert_eq!(corps["downloads"]["hasToken"], false);
    for (chemin, corps_envoye, statut, phrase) in [
        (
            "/api/generation/reset",
            json!({ "id": RESTAURATION }),
            400,
            "Seul un modèle fourni et modifié peut être rétabli.",
        ),
        (
            "/api/generation/models/version",
            json!({ "workflowId": RESTAURATION }),
            400,
            "Version invalide.",
        ),
        (
            "/api/generation/models/version",
            json!({ "workflowId": "inconnu", "path": "/x" }),
            404,
            "Ce modèle n’est pas fourni avec Axolithe.",
        ),
    ] {
        let refus = essai.post(chemin, corps_envoye).await;
        assert_eq!(
            (refus.statut, refus.corps["error"].clone()),
            (statut, json!(phrase)),
            "{chemin}"
        );
    }
    let montres = essai.post("/api/generation/unhide", json!({})).await;
    assert_eq!(montres.statut, 200);
    assert_eq!(montres.corps["hiddenWorkflows"], 0);
}

#[tokio::test]
async fn convertir_un_fichier_se_refuse_en_disant_pourquoi() {
    let essai = Essai::nouveau().await;
    let lire = demander(&essai.lance, "GET /api/generation/conversion", b"").await;
    assert_eq!((lire.statut, &lire.corps["state"]), (200, &json!("idle")));
    // Rien à arrêter : l'arrêt le dit sans erreur.
    let arret = essai.post("/api/generation/conversion/cancel", json!({})).await;
    assert_eq!((arret.statut, &arret.corps["state"]), (200, &json!("idle")));
    let ici = essai.racine.path().join("ailleurs");
    let deja = ici.join("krea2_int8.safetensors");
    krea(&deja, "I8");
    fs::write(ici.join("inconnu.gguf"), b"GGUF").unwrap();
    let neuf = ici.join("jamais_vu.safetensors");
    poids(
        &neuf,
        "BF16",
        &[
            ("couche.0.up.weight", vec![512, 256]),
            ("couche.1.up.weight", vec![512, 256]),
            ("couche.2.up.weight", vec![512, 256]),
        ],
    );
    essai.sans_python();
    for (demande, code) in [
        (json!({}), "version-invalide"),
        (json!({ "path": ici.join("absent.gguf") }), "version-absente"),
        (json!({ "path": ici.join("inconnu.gguf") }), "lab-illisible"),
        (json!({ "path": deja }), "lab-deja"),
        // Un modèle qu'Axolithe ne connaît pas se convertit comme un autre : seul Python manque ici.
        (json!({ "path": neuf }), "lab-a-preparer"),
    ] {
        let refus = essai.post("/api/lab/convert", demande.clone()).await;
        assert_eq!(refus.corps["code"], code, "{demande} : {}", refus.corps);
    }
    // Un modèle déjà en 8 bits n'a rien à prévoir : la page en montre le titre et la suite.
    let prevu = essai.post("/api/lab/preview", json!({ "path": deja })).await;
    assert_eq!(prevu.corps["forecast"], Value::Null, "{}", prevu.corps);
    assert_eq!(prevu.corps["file"]["why"]["title"], "Krea 2 est déjà en 8\u{a0}bits");
    let prevu = essai.post("/api/lab/preview", json!({ "path": neuf })).await.corps;
    assert_eq!(
        (
            &prevu["file"]["runs"],
            &prevu["forecast"]["fits"],
            &prevu["layers"]["count"]
        ),
        (&json!(false), &Value::Null, &json!(3)),
        "{prevu}"
    );
    assert_eq!(fs::read_dir(&ici).unwrap().count(), 3, "rien d'écrit");
}

/// Ce que `/api/status` dit du dossier des modèles, attendu jusqu'à `voulu` (la page demande : il est revu).
async fn dossier_dit(essai: &Essai, voulu: &str) {
    let debut = std::time::Instant::now();
    loop {
        let statut = demander(&essai.lance, "GET /api/status", b"").await.corps;
        if statut["modelsFolderMissing"] == json!(voulu) {
            return;
        }
        assert!(debut.elapsed() < AU_PLUS, "attendu « {voulu} », dit {statut}");
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
}

#[tokio::test]
async fn l_etat_dit_le_dossier_des_modeles_qui_manque_puis_plus_rien_a_son_retour() {
    let essai = Essai::nouveau().await;
    // Installation neuve : le dossier par défaut n'est pas fait, rien n'est dit.
    dossier_dit(&essai, "").await;
    let choisi = essai.racine.path().join("cle").join("Modeles");
    fs::create_dir_all(&choisi).unwrap();
    let reglages = axolithe_create::reglages::ReglagesGeneration {
        models_dir: choisi.to_string_lossy().into_owned(),
        ..Default::default()
    };
    axolithe_store::reglages::ecrire(
        &essai.lance.etat.base,
        axolithe_store::reglages::Cle::Generation,
        &serde_json::to_value(reglages).unwrap(),
    )
    .await
    .unwrap();
    // Les réglages gardés par une route : vus aussitôt.
    let garde = essai.post("/api/auto-launch", json!({ "niveau": "demander" })).await;
    assert_eq!(garde.statut, 200, "{}", garde.corps);
    assert_eq!(garde.corps["generation"]["modelsDir"], json!(choisi.to_string_lossy()));
    // Le disque débranché.
    fs::remove_dir_all(essai.racine.path().join("cle")).unwrap();
    dossier_dit(&essai, &choisi.to_string_lossy()).await;
    // Revenu.
    fs::create_dir_all(&choisi).unwrap();
    dossier_dit(&essai, "").await;
}

/// Un original de Krea 2 en BF16, ou sa version en INT8.
fn krea(chemin: &Path, genre: &str) {
    let tenseurs = [
        ("first.weight", vec![6144u64, 64]),
        ("blocks.0.attn.wq.weight", vec![6144, 6144]),
        ("blocks.0.mlp.up.weight", vec![512, 256]),
        ("blocks.1.mlp.up.weight", vec![512, 256]),
        ("blocks.2.mlp.up.weight", vec![512, 256]),
    ];
    poids(chemin, genre, &tenseurs);
}

/// Un safetensors en-tête seul (le corps creux), de ces tenseurs.
fn poids(chemin: &Path, genre: &str, tenseurs: &[(&str, Vec<u64>)]) {
    let largeur = if genre == "I8" { 1 } else { 2 };
    let mut place = 0;
    let mut entete = serde_json::Map::new();
    for (cle, forme) in tenseurs {
        let taille = forme.iter().product::<u64>() * largeur;
        entete.insert(
            (*cle).into(),
            json!({ "dtype": genre, "shape": forme, "data_offsets": [place, place + taille] }),
        );
        place += taille;
    }
    let texte = Value::Object(entete).to_string().into_bytes();
    let octets = [&(texte.len() as u64).to_le_bytes()[..], &texte].concat();
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, &octets).unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(chemin)
        .unwrap()
        .set_len(octets.len() as u64 + place)
        .unwrap();
}

/// Ce que `runner/convert.py` écrit de ces originaux (leur corps est fait de zéros) ; `de` : celui dont il dit venir. Sans `preuve`, comme
/// la 0.7.370.
fn convertir(originaux: &[PathBuf], vers: &Path, de: &str, preuve: bool) {
    let mut entete = serde_json::Map::new();
    let mut dit = json!({ "converted_from": de });
    if preuve {
        dit["converted_print"] = json!(axolithe_models::origine::preuve(originaux).unwrap());
    }
    entete.insert("__metadata__".into(), dit);
    let mut place = 0;
    let mut poser = |nom: String, genre: &str, forme: Value, octets: u64| {
        let dit = json!({ "dtype": genre, "shape": forme, "data_offsets": [place, place + octets] });
        entete.insert(nom, dit);
        place += octets;
    };
    for un in axolithe_models::fichiers::convertis(originaux).unwrap() {
        let valeurs: u64 = un.forme.iter().product();
        if un.en_entiers {
            let couche = un.nom.trim_end_matches(".weight").to_string();
            poser(un.nom.clone(), "I8", json!(un.forme), valeurs);
            poser(
                format!("{couche}.weight_scale"),
                "F32",
                json!([un.forme[0], 1]),
                un.forme[0] * 4,
            );
            poser(format!("{couche}.comfy_quant"), "U8", json!([72]), 72);
        } else {
            poser(un.nom.clone(), "BF16", json!(un.forme), un.apres);
        }
    }
    let texte = Value::Object(entete).to_string().into_bytes();
    let octets = [&(texte.len() as u64).to_le_bytes()[..], &texte].concat();
    fs::write(vers, &octets).unwrap();
    let ecrit = fs::OpenOptions::new().write(true).open(vers).unwrap();
    ecrit.set_len(octets.len() as u64 + place).unwrap();
}

/// Un modèle que personne ne connaît, en deux morceaux.
fn en_deux(dossier: &Path, tige: &str) -> Vec<PathBuf> {
    let morceaux: Vec<PathBuf> = (1..=2)
        .map(|n| dossier.join(format!("{tige}-0000{n}-of-00002.safetensors")))
        .collect();
    let bloc = |n: usize| format!("bloc.{n}.up.weight");
    let noms = [bloc(0), bloc(1), bloc(2), "entree.weight".to_string()];
    let forme = |cote: u64| vec![512, cote];
    poids(&morceaux[0], "BF16", &[(&noms[0], forme(256)), (&noms[1], forme(256))]);
    poids(&morceaux[1], "BF16", &[(&noms[2], forme(256)), (&noms[3], forme(64))]);
    morceaux
}

#[tokio::test]
async fn deux_modeles_en_morceaux_dans_un_meme_dossier_ne_se_prennent_pas_l_un_pour_l_autre() {
    use axolithe_models::conversion::cible;
    let essai = Essai::nouveau().await;
    let ici = essai.racine.path().join("ailleurs");
    let a = en_deux(&ici, "modele-A");
    let nom_de = async |chemin: &Path| {
        let vue = essai.post("/api/lab/preview", json!({ "path": chemin })).await.corps;
        (vue["file"]["name"].clone(), vue["file"]["converted"].clone())
    };
    let (seul, _) = nom_de(&a[0]).await;
    let version = cible(&a[0]);
    let b = en_deux(&ici, "modele-B");
    // Un voisin arrive : rien ne change pour le premier, et ils ne partagent rien.
    assert_eq!((nom_de(&a[1]).await.0, cible(&a[1])), (seul.clone(), version.clone()));
    assert_ne!(nom_de(&b[0]).await.0, seul);
    assert_ne!(cible(&b[0]), version);
    convertir(&a, &version, "modele-A-00001-of-00002.safetensors", false);
    assert_eq!(nom_de(&a[0]).await.1, json!(version));
    assert_eq!(nom_de(&b[0]).await.1, Value::Null, "jamais converti");
    let garde = essai.post("/api/lab/original", json!({ "path": b[0] })).await;
    assert_eq!(garde.corps["code"], "conversion-original-garde", "{}", garde.corps);
    assert!(b.iter().all(|un| un.exists()));
    // Même en le forçant à porter le nom de sa version, celui d'un autre n'autorise rien.
    let prise = cible(&b[0]);
    convertir(&a, &prise, "modele-B-00001-of-00002.safetensors", true);
    let forme = fs::read(&b[1]).unwrap();
    fs::write(&b[1], [&forme[..forme.len() - 4], &[1, 2, 3, 4]].concat()).unwrap();
    let mut milieu = fs::read(&b[1]).unwrap();
    let long = milieu.len();
    milieu[long - 512 * 64..].fill(7);
    fs::write(&b[1], milieu).unwrap();
    let garde = essai.post("/api/lab/original", json!({ "path": b[0] })).await;
    assert_eq!(garde.corps["code"], "conversion-pas-sa-version", "{}", garde.corps);
    assert!(b.iter().all(|un| un.exists()));
    // La sienne, faite par une version d'avant : elle sert, mais ne prouve rien.
    let garde = essai.post("/api/lab/original", json!({ "path": a[0] })).await;
    assert_eq!(garde.corps["code"], "conversion-pas-sa-version", "{}", garde.corps);
    assert!(a.iter().all(|un| un.exists()));
    // Refaite, puis coupée : pas mieux. Entière : l'original part, tous ses morceaux, et lui seul.
    convertir(&a, &version, "modele-A-00001-of-00002.safetensors", true);
    let entiere = fs::metadata(&version).unwrap().len();
    let couper = |longueur: u64| {
        fs::OpenOptions::new()
            .write(true)
            .open(&version)
            .unwrap()
            .set_len(longueur)
            .unwrap()
    };
    couper(entiere - 10);
    let garde = essai.post("/api/lab/original", json!({ "path": a[0] })).await;
    assert_eq!(garde.corps["code"], "conversion-pas-sa-version", "{}", garde.corps);
    couper(entiere);
    let pese: u64 = a.iter().map(|un| fs::metadata(un).unwrap().len()).sum();
    let efface = essai.post("/api/lab/original", json!({ "path": a[1] })).await;
    assert_eq!(efface.corps["freed"], json!(pese), "{}", efface.corps);
    assert!(!a.iter().any(|un| un.exists()) && version.exists() && b.iter().all(|un| un.exists()));
}

/// La fiche que `GET /api/lab` donne du fichier `nom`.
async fn du_lab(essai: &Essai, nom: &str) -> Value {
    let lab = demander(&essai.lance, "GET /api/lab", b"").await;
    assert_eq!(lab.statut, 200, "{}", lab.corps);
    let files = lab.corps["files"].as_array().unwrap();
    files
        .iter()
        .find(|file| file["file"] == nom)
        .unwrap_or_else(|| panic!("{nom} : {}", lab.corps))
        .clone()
}

/// Des cartes de ces tailles, en Go, au lieu de celles de l'ordinateur qui essaie.
fn cartes(essai: &Essai, tailles: &[u64]) {
    let lues = tailles
        .iter()
        .enumerate()
        .map(|(rang, go)| axolithe_machine::cartes::CarteLue {
            id: format!("GPU-{rang}"),
            name: format!("Carte d'essai {rang}"),
            memory: (go * GO) as f64,
            compute_cap: Some(8.6),
        });
    essai.lance.etat.moteurs.cartes.poser_un_releve(lues.collect());
}

const GO: u64 = 1 << 30;

#[tokio::test]
async fn le_lab_dit_les_fichiers_et_ce_que_donnerait_leur_conversion() {
    let essai = Essai::nouveau().await;
    cartes(&essai, &[8]);
    let modeles = essai.donnees().join("models");
    let original = modeles.join("diffusion_models").join("krea2_turbo_bf16.safetensors");
    krea(&original, "BF16");
    fs::write(modeles.join("casse.gguf"), b"GGUF").unwrap();
    let fiche = du_lab(&essai, "krea2_turbo_bf16.safetensors").await;
    assert_eq!(
        (
            &fiche["kind"],
            &fiche["precision"],
            &fiche["method"],
            &fiche["used"],
            &fiche["converted"]
        ),
        (
            &json!("image"),
            &json!("16\u{a0}bits"),
            &json!("int8"),
            &json!(true),
            &Value::Null
        ),
        "{fiche}"
    );
    let octets = fs::metadata(&original).unwrap().len();
    assert_eq!(fiche["bytes"], json!(octets), "{fiche}");
    // Pour la carte : il y tient, l'original aussi ; ses couches et leurs précisions sont dites.
    let prevoir = |demande: Value| {
        let mut corps = json!({ "path": original });
        corps
            .as_object_mut()
            .unwrap()
            .extend(demande.as_object().unwrap().clone());
        essai.post("/api/lab/preview", corps)
    };
    let carte = prevoir(json!({})).await;
    assert_eq!(carte.statut, 200, "{}", carte.corps);
    let prevue = &carte.corps["forecast"];
    assert_eq!(prevue["card"], json!(8 * GO), "{prevue}");
    assert_eq!(
        (&prevue["fits"], &prevue["ram"], &prevue["already"], &prevue["quality"]),
        (&json!(true), &json!(0), &json!(true), &json!(3)),
        "{prevue}"
    );
    assert_eq!(prevue["disk"]["enough"], json!(true), "{prevue}");
    assert!(prevue["bytes"].as_u64().unwrap() < octets && prevue["seconds"].is_null());
    assert_eq!(carte.corps["layers"]["count"], json!(3), "{}", carte.corps);
    assert_eq!(carte.corps["layers"]["bits"], json!([8.0, 8.0, 8.0]), "{}", carte.corps);
    // La glissière est dite d'un coup.
    let tailles = prevue["sizes"].as_array().unwrap();
    assert_eq!((&tailles[0]["go"], tailles.len()), (&json!(6), 43), "{prevue}");
    // Une taille où le moteur refuserait dit celle qu'il faut.
    let petit = prevoir(json!({ "go": 3 })).await;
    let prevue = &petit.corps["forecast"];
    assert_eq!(
        (&prevue["fits"], &prevue["quality"], &prevue["advised"]),
        (&json!(false), &json!(0), &json!(4)),
        "{prevue}"
    );
    // Lancer sans Python : dit, et rien d'écrit.
    essai.sans_python();
    let lance = essai.post("/api/lab/convert", json!({ "path": original })).await;
    assert_eq!(lance.corps["code"], "lab-a-preparer", "{}", lance.corps);
    assert_eq!(fs::read_dir(original.parent().unwrap()).unwrap().count(), 1);
}

/// Un modèle de langage de `couches` couches, en-tête seul, en deux morceaux.
fn langage(dossier: &Path, couches: usize) {
    let noms: Vec<String> = (0..couches).map(|n| format!("model.layers.{n}.up.weight")).collect();
    let (debut, fin) = noms.split_at(couches / 2);
    let en_couches = |noms: &'_ [String]| noms.iter().map(|nom| (nom.clone(), vec![256, 256])).collect::<Vec<_>>();
    let table = vec![("model.embed.weight".to_string(), vec![40_000, 256])];
    for (rang, siens) in [[table, en_couches(debut)].concat(), en_couches(fin)]
        .iter()
        .enumerate()
    {
        let siens: Vec<(&str, Vec<u64>)> = siens.iter().map(|(nom, forme)| (nom.as_str(), forme.clone())).collect();
        poids(
            &dossier.join(format!("model-0000{}-of-00002.safetensors", rang + 1)),
            "BF16",
            &siens,
        );
    }
    let morceau = |rang: usize| json!(format!("model-0000{}-of-00002.safetensors", rang + 1));
    let mut annonces: serde_json::Map<String, Value> = noms
        .iter()
        .enumerate()
        .map(|(n, nom)| (nom.clone(), morceau(usize::from(n >= couches / 2))))
        .collect();
    annonces.insert("model.embed.weight".into(), morceau(0));
    let index = json!({ "weight_map": annonces }).to_string();
    fs::write(dossier.join("model.safetensors.index.json"), index).unwrap();
    fs::write(dossier.join("config.json"), "{\"vocab_size\": 40000}").unwrap();
    fs::write(dossier.join("tokenizer.json"), "{}").unwrap();
}

#[tokio::test]
async fn le_lab_lit_un_modele_livre_en_dossier_entier() {
    let essai = Essai::nouveau().await;
    cartes(&essai, &[8]);
    let dossier = essai.donnees().join("models").join("LLMs").join("Grand-4B");
    langage(&dossier, 4);
    // Une ligne : le nom de son dossier, le poids de tous ses morceaux.
    let fiche = du_lab(&essai, "model-00001-of-00002.safetensors").await;
    let tout: u64 = fs::read_dir(&dossier)
        .unwrap()
        .map(|un| un.unwrap())
        .filter(|un| un.file_name().to_string_lossy().ends_with(".safetensors"))
        .map(|un| un.metadata().unwrap().len())
        .sum();
    assert_eq!(
        (&fiche["name"], &fiche["kind"]),
        (&json!("Grand-4B"), &json!("llm")),
        "{fiche}"
    );
    assert_eq!(
        (&fiche["bytes"], &fiche["pieces"]),
        (&json!(tout), &json!(2)),
        "{fiche}"
    );
    // Le dossier de deux modèles les donne à choisir ; celui d'un seul est ce modèle.
    let depot = essai.racine.path().join("depot");
    for (partie, nom) in [
        ("un", "krea2_bf16.safetensors"),
        ("deux", "krea2_turbo_bf16.safetensors"),
    ] {
        krea(&depot.join(partie).join(nom), "BF16");
    }
    let deux = essai.post("/api/lab/preview", json!({ "path": depot })).await.corps;
    assert_eq!(deux["choices"].as_array().map(Vec::len), Some(2), "{deux}");
    let un = essai
        .post("/api/lab/preview", json!({ "path": depot.join("un") }))
        .await
        .corps;
    assert_eq!(un["file"]["path"], deux["choices"][1]["path"], "{un}");
    assert!(un["forecast"]["bytes"].is_u64(), "{un}");
    fs::create_dir_all(depot.join("vide")).unwrap();
    let vide = essai
        .post("/api/lab/preview", json!({ "path": depot.join("vide") }))
        .await
        .corps;
    assert_eq!(vide["code"], "lab-dossier-vide", "{vide}");
}

#[tokio::test]
async fn le_lab_prend_la_premiere_carte_et_n_ouvre_que_le_dossier_d_un_modele() {
    let essai = Essai::nouveau().await;
    cartes(&essai, &[12, 24]);
    let ici = essai.donnees().join("models").join("diffusion_models");
    let original = ici.join("krea2_turbo_bf16.safetensors");
    krea(&original, "BF16");
    let lab = demander(&essai.lance, "GET /api/lab", b"").await.corps;
    assert_eq!(lab["card"], json!(12 * GO), "{lab}");
    // « Automatique » : la première, même si l'autre est plus grande ; les deux ensemble sont une taille.
    for (demande, go) in [(json!({}), 12), (json!({ "go": 36 }), 36)] {
        let mut corps = json!({ "path": original });
        corps
            .as_object_mut()
            .unwrap()
            .extend(demande.as_object().unwrap().clone());
        let dit = essai.post("/api/lab/preview", corps).await;
        assert_eq!(dit.corps["forecast"]["card"], json!(go * GO), "{}", dit.corps);
    }
    // Le dossier d'un fichier qui n'est pas un modèle, ou qui n'est plus là, ne s'ouvre pas.
    fs::write(ici.join("notes.txt"), b"a").unwrap();
    for (nom, code) in [("notes.txt", "lab-format"), ("partie.safetensors", "version-absente")] {
        let dit = essai.post("/api/lab/folder", json!({ "path": ici.join(nom) })).await;
        assert_eq!(dit.corps["code"], code, "{nom} : {}", dit.corps);
    }
}

#[tokio::test]
async fn le_lab_nomme_un_morceau_d_un_modele_garde_en_dossier() {
    let essai = Essai::nouveau().await;
    let bloc = |rang: usize| (format!("blocks.{rang}.mlp.up.weight"), vec![512u64, 256]);
    let tenseurs: Vec<(String, Vec<u64>)> = (0..3).map(bloc).collect();
    let tenseurs: Vec<(&str, Vec<u64>)> = tenseurs
        .iter()
        .map(|(nom, forme)| (nom.as_str(), forme.clone()))
        .collect();
    let range = essai.donnees().join("models").join("3d").join("TRELLIS.2-4B");
    let (dedans, ailleurs) = (
        range.join("ckpts").join("forme.safetensors"),
        essai.racine.path().join("forme.safetensors"),
    );
    poids(&dedans, "BF16", &tenseurs);
    poids(&ailleurs, "BF16", &tenseurs);
    fs::write(range.join("pipeline.json"), b"{}").unwrap();
    let dit = |chemin: PathBuf| essai.post("/api/lab/preview", json!({ "path": chemin }));
    let file = dit(dedans).await.corps["file"].clone();
    assert_eq!(
        (&file["name"], &file["kind"], &file["version"], &file["runs"]),
        (&json!("TRELLIS.2"), &json!("object"), &json!("forme"), &json!(false)),
        "{file}"
    );
    // Le même fichier hors de son dossier est nouveau pour Axolithe.
    let file = dit(ailleurs).await.corps["file"].clone();
    assert_eq!(
        (&file["name"], &file["kind"]),
        (&json!("forme"), &Value::Null),
        "{file}"
    );
}

#[tokio::test]
async fn le_lab_fait_prendre_la_version_convertie_puis_supprime_l_original() {
    let essai = Essai::nouveau().await;
    let ici = essai.donnees().join("models").join("diffusion_models");
    // Un fichier des dossiers, et un autre choisi ailleurs.
    let range = ici.join("krea2_turbo_bf16.safetensors");
    let ailleurs = essai
        .racine
        .path()
        .join("telechargements")
        .join("krea2_mien_bf16.safetensors");
    krea(&range, "BF16");
    krea(&ailleurs, "BF16");
    for original in [&range, &ailleurs] {
        let chemin = json!({ "path": original });
        let pas = essai.post("/api/lab/use", chemin.clone()).await;
        assert_eq!(pas.corps["code"], "version-absente", "{}", pas.corps);
        let garde = essai.post("/api/lab/original", chemin.clone()).await;
        assert_eq!(garde.corps["code"], "conversion-original-garde", "{}", garde.corps);
        let convertie = axolithe_models::conversion::cible(original);
        convertir(
            std::slice::from_ref(original),
            &convertie,
            &original.file_name().unwrap().to_string_lossy(),
            true,
        );
        let prise = essai.post("/api/lab/use", chemin.clone()).await;
        assert_eq!(prise.statut, 200, "{}", prise.corps);
        let nom = convertie.file_name().unwrap().to_string_lossy().into_owned();
        let fiche = du_lab(&essai, &nom).await;
        assert_eq!(
            (&fiche["used"], &fiche["method"]),
            (&json!(true), &Value::Null),
            "{fiche}"
        );
        let octets = fs::metadata(original).unwrap().len();
        let efface = essai.post("/api/lab/original", chemin).await;
        assert_eq!(
            (efface.statut, &efface.corps["freed"]),
            (200, &json!(octets)),
            "{}",
            efface.corps
        );
        assert!(!original.exists() && convertie.exists());
        // L'original parti, la version convertie se prend encore par elle-même.
        let encore = essai.post("/api/lab/use", json!({ "path": convertie })).await;
        assert_eq!(encore.statut, 200, "{}", encore.corps);
    }
}
