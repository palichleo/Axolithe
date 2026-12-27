//! Le Lab pour un modèle de chat, par le vrai serveur : `llama-quantize` et `llama-fit-params` sont joués par ce programme
//! d'essais, copié sous leur nom (`axolithe_essais::faux_atelier`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "un programme d'essais (sans le harnais de Rust, cfg(test) n'y est pas posé)"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use axolithe_core::chemins::Dossiers;
use axolithe_essais::faux_atelier::{self, petit_modele, petite_vision, types_de};
use axolithe_essais::{AU_PLUS, Dossier, jouer_les_essais};
use axolithe_server::{ChoixCoffre, Lance, Options, lancer};
use futures_util::FutureExt;
use futures_util::future::BoxFuture;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const GO: u64 = 1 << 30;
/// Ce qu'Axolithe laisse libre sur une petite carte, en Mio.
const MARGE: u64 = 512;

type Futur = fn() -> BoxFuture<'static, ()>;

fn main() -> ExitCode {
    if faux_atelier::est_un_outil() {
        return faux_atelier::jouer().into();
    }
    let essais: Vec<(&'static str, Futur)> = vec![
        ("toutes_les_tailles_d_un_coup", || {
            toutes_les_tailles_d_un_coup().boxed()
        }),
        ("ce_qui_est_montre_est_ce_qui_est_ecrit", || {
            ce_qui_est_montre_est_ce_qui_est_ecrit().boxed()
        }),
        ("rien_ne_reste_d_une_conversion_ratee_ou_arretee", || {
            rien_ne_reste_d_une_conversion_ratee_ou_arretee().boxed()
        }),
        ("l_utiliser_marche_apres_avoir_supprime_l_original", || {
            l_utiliser_marche_apres_avoir_supprime_l_original().boxed()
        }),
        ("un_modele_livre_en_dossier_devient_un_gguf", || {
            un_modele_livre_en_dossier_devient_un_gguf().boxed()
        }),
        ("un_modele_en_un_seul_safetensors_garde_son_nom", || {
            un_modele_en_un_seul_safetensors_garde_son_nom().boxed()
        }),
        ("deux_originaux_du_meme_nom_ont_chacun_leurs_versions", || {
            deux_originaux_du_meme_nom_ont_chacun_leurs_versions().boxed()
        }),
        ("une_etude_incomplete_se_refait", || {
            une_etude_incomplete_se_refait().boxed()
        }),
        ("une_partie_d_un_autre_modele_n_est_pas_un_modele_de_chat", || {
            une_partie_d_un_autre_modele_n_est_pas_un_modele_de_chat().boxed()
        }),
        ("d_un_dossier_rien_ne_reste_quand_ca_rate", || {
            d_un_dossier_rien_ne_reste_quand_ca_rate().boxed()
        }),
        ("ce_qui_ne_se_peut_pas_dit_pourquoi", || {
            ce_qui_ne_se_peut_pas_dit_pourquoi().boxed()
        }),
    ];
    let essais = essais.into_iter().map(|(nom, essai)| {
        axolithe_essais::Essai::new(nom, move || {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(essai());
            Ok(())
        })
    });
    jouer_les_essais(essais.collect())
}

struct Reponse {
    statut: u16,
    corps: Value,
}

struct Essai {
    racine: Dossier,
    lance: Lance,
}

impl Essai {
    /// Un serveur dont la première carte a 8 Go, et un llama.cpp d'Axolithe avec ses outils, réglé par `regle`.
    async fn nouveau(regle: &Value) -> Essai {
        let racine = axolithe_essais::dossier().unwrap();
        let public = racine.path().join("public");
        fs::create_dir_all(&public).unwrap();
        let lance = Essai::lancer(&racine, public).await;
        let essai = Essai { racine, lance };
        let moteur = essai.moteur();
        fs::create_dir_all(&moteur).unwrap();
        for outil in ["llama-server", "llama-quantize", "llama-fit-params", "python"] {
            let nom = format!("{outil}{}", std::env::consts::EXE_SUFFIX);
            fs::copy(std::env::current_exe().unwrap(), moteur.join(nom)).unwrap();
        }
        essai.regler(regle);
        essai.avec_python().await;
        essai
    }

    /// Axolithe fermé puis rouvert, sur les mêmes données.
    async fn rouvrir(self) -> Essai {
        let Essai { racine, lance } = self;
        lance.etat.arret.annuler();
        lance.fini.await.unwrap();
        drop(lance.verrou);
        let lance = Essai::lancer(&racine, racine.path().join("public")).await;
        let essai = Essai { racine, lance };
        essai.avec_python().await;
        essai
    }

    async fn avec_python(&self) {
        let python = self.moteur().join(format!("python{}", std::env::consts::EXE_SUFFIX));
        let mut reglages = self.lance.etat.moteur_python.reglages_actuels();
        reglages.python = Some(python);
        self.lance.etat.moteur_python.regler(reglages).await;
    }

    async fn lancer(racine: &Dossier, public: PathBuf) -> Lance {
        fs::write(public.join("index.html"), "<!doctype html><title>Axolithe</title>").unwrap();
        for dossier in ["families", "workflows"] {
            fs::create_dir_all(racine.path().join("runner").join(dossier)).unwrap();
        }
        let lance = lancer(Options {
            port: 0,
            dossiers: Dossiers::depuis(racine.path().join("donnees"), None, public),
            coffre: ChoixCoffre::Memoire,
            controle: Default::default(),
        })
        .await
        .unwrap();
        let carte = axolithe_machine::cartes::CarteLue {
            id: "GPU-essai".into(),
            name: "Carte d'essai".into(),
            memory: (8 * GO) as f64,
            compute_cap: Some(8.6),
        };
        lance.etat.moteurs.cartes.poser_un_releve(vec![carte]);
        lance
    }

    fn moteur(&self) -> PathBuf {
        let builds = self.racine.path().join("donnees").join("engines").join("llama.cpp");
        builds.join("b13712-cpu")
    }

    fn regler(&self, regle: &Value) {
        fs::write(self.moteur().join("faux.json"), regle.to_string()).unwrap();
    }

    /// Les appels à cet outil.
    fn appels(&self, outil: &str) -> Vec<Value> {
        let lus = fs::read_to_string(self.moteur().join("appels.jsonl")).unwrap_or_default();
        let lus = lus.lines().map(|ligne| serde_json::from_str::<Value>(ligne).unwrap());
        // (Le serveur lance aussi son moteur de création avec ce Python.)
        let sien = |appel: &Value| outil != "python" || appel["args"][2] == "runner.to_gguf";
        lus.filter(|appel| appel["outil"] == outil && sien(appel)).collect()
    }

    /// Un original dans un dossier choisi par l'utilisateur, avec un accent.
    fn original(&self, nom: &str) -> PathBuf {
        let dossier = self.racine.path().join("Modèles à moi");
        fs::create_dir_all(&dossier).unwrap();
        fs::write(dossier.join(nom), petit_modele()).unwrap();
        dossier.join(nom)
    }

    /// Un modèle de chat tel que son auteur le publie : deux morceaux et leur description, dans un dossier à son nom.
    fn en_dossier(&self) -> PathBuf {
        let dossier = self.racine.path().join("Modèles à moi").join("Grand-4B-BF16");
        fs::create_dir_all(&dossier).unwrap();
        fs::write(dossier.join("config.json"), "{\"vocab_size\": 900}").unwrap();
        fs::write(dossier.join("tokenizer.json"), "{}").unwrap();
        let mut annonces = serde_json::Map::new();
        let couche = |rang: usize| (format!("model.layers.{rang}.q.weight"), [128, 128]);
        let table = ("model.embed.weight".to_string(), [900, 128]);
        for (rang, siens) in [vec![table, couche(0)], vec![couche(1), couche(2)]].iter().enumerate() {
            let (mut entete, mut place) = (serde_json::Map::new(), 0);
            for (nom, forme) in siens {
                let fin = place + forme[0] * forme[1] * 2;
                let dit = json!({ "dtype": "BF16", "shape": forme, "data_offsets": [place, fin] });
                entete.insert(nom.clone(), dit);
                annonces.insert(
                    nom.clone(),
                    json!(format!("model-0000{}-of-00002.safetensors", rang + 1)),
                );
                place = fin;
            }
            let texte = Value::Object(entete).to_string();
            let mut octets = [&(texte.len() as u64).to_le_bytes()[..], texte.as_bytes()].concat();
            octets.resize(octets.len() + place, 1);
            fs::write(
                dossier.join(format!("model-0000{}-of-00002.safetensors", rang + 1)),
                octets,
            )
            .unwrap();
        }
        let index = json!({ "weight_map": annonces }).to_string();
        fs::write(dossier.join("model.safetensors.index.json"), index).unwrap();
        dossier
    }

    async fn demander(&self, ligne: &str, corps: &str) -> Reponse {
        let mut flux = TcpStream::connect(self.lance.adresse).await.unwrap();
        let demande = format!(
            "{ligne} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\n\r\n{corps}",
            corps.len(),
            self.lance.adresse.port(),
            self.lance.etat.jeton
        );
        flux.write_all(demande.as_bytes()).await.unwrap();
        let mut octets = Vec::new();
        let lu = tokio::time::timeout(AU_PLUS, flux.read_to_end(&mut octets)).await;
        lu.unwrap().unwrap();
        let fin = octets.windows(4).position(|m| m == b"\r\n\r\n").unwrap();
        let tete = String::from_utf8_lossy(&octets[..fin]).to_string();
        assert!(
            !tete.to_ascii_lowercase().contains("transfer-encoding: chunked"),
            "{tete}"
        );
        Reponse {
            statut: tete.split(' ').nth(1).unwrap().parse().unwrap(),
            corps: serde_json::from_slice(&octets[fin + 4..]).unwrap_or(Value::Null),
        }
    }

    async fn poster(&self, chemin: &str, corps: Value) -> Reponse {
        self.demander(&format!("POST {chemin}"), &corps.to_string()).await
    }

    async fn lire(&self, chemin: &str) -> Value {
        self.demander(&format!("GET {chemin}"), "").await.corps
    }

    /// L'état de la conversion, une fois que `vu` le reconnaît.
    async fn conversion(&self, vu: impl Fn(&Value) -> bool) -> Value {
        let debut = Instant::now();
        loop {
            let etat = self.lire("/api/generation/conversion").await;
            if vu(&etat) {
                return etat;
            }
            assert!(debut.elapsed() < AU_PLUS, "{etat}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    async fn finie(&self) -> Value {
        self.conversion(|etat| etat["state"] != "running").await
    }
}

fn noms(dossier: &Path) -> Vec<String> {
    let mut noms: Vec<String> = fs::read_dir(dossier)
        .unwrap()
        .map(|entree| entree.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    noms.sort();
    noms
}

/// Sur la carte de 8 Go : l'original tient à 32 K, il lui reste 1 Mio à 128 K, et rien à 256 K. 64 K ne se compte pas.
fn regle() -> Value {
    let plein = 8 * 1024 - MARGE;
    json!({ "comptes": {
        "32768": [100, 50],
        "131072": [plein - 101, 100],
        "262144": [plein, 100],
    } })
}

async fn toutes_les_tailles_d_un_coup() {
    let essai = Essai::nouveau(&regle()).await;
    let original = essai.original("Petit-BF16.gguf");
    let vue = essai.poster("/api/lab/preview", json!({ "path": original })).await;
    assert_eq!(vue.statut, 200, "{}", vue.corps);
    let (file, choisi) = (&vue.corps["file"], &vue.corps["forecast"]);
    for (cle, attendu) in [
        ("kind", json!("llm")),
        ("method", json!("gguf")),
        ("contextMax", json!(faux_atelier::CONTEXTE)),
        ("analysis", Value::Null),
        ("used", json!(false)),
    ] {
        assert_eq!(file[cle], attendu, "{cle} : {file}");
    }
    let dessin = &vue.corps["layers"];
    assert_eq!(dessin["count"], 4);
    let parties = json!([{ "name": "attn_q" }, { "name": "ffn_down" }, { "name": "ffn_up" }]);
    assert_eq!(dessin["parts"], parties);
    let contextes = vue.corps["contexts"].as_array().unwrap();
    let permis: Vec<&Value> = contextes.iter().map(|un| &un["available"]).collect();
    assert_eq!(json!(permis), json!([true, false, true, true, false, false]));
    // Sa carte, à 128 K : la même précision partout, dite « estimation », sans nombre de tokens.
    for (cle, attendu) in [
        ("go", json!(8)),
        ("context", json!(131_072)),
        ("fits", json!(true)),
        ("already", json!(false)),
        ("basis", json!("estimate")),
        ("same", Value::Null),
        ("seconds", Value::Null),
        ("made", Value::Null),
        ("method", json!("gguf")),
        ("cells", json!(vec![[4, 4, 4]; 4])),
    ] {
        assert_eq!(choisi[cle], attendu, "{cle} : {choisi}");
    }
    assert!(choisi["bytes"].as_u64().unwrap() <= 1 << 20, "{choisi}");
    assert_eq!(choisi["disk"]["enough"], json!(true), "{choisi}");
    let blocs = vue.corps["grid"].as_array().unwrap();
    let siens: Vec<&Value> = blocs.iter().map(|bloc| &bloc["context"]).collect();
    assert_eq!(json!(siens), json!([32_768, 131_072, 262_144]));
    assert_eq!(blocs[0]["sizes"][2]["already"], json!(true));
    assert_eq!(blocs[1]["sizes"][2]["bytes"], choisi["bytes"]);
    assert_eq!(blocs[2]["sizes"][2]["fits"], json!(false));
    // Trop de contexte pour sa carte : un plus court ; à une taille choisie, une plus grande.
    let trop = async |go: Option<u64>| {
        let demande = json!({ "path": original, "go": go, "context": 262_144 });
        let vue = essai.poster("/api/lab/preview", demande).await;
        vue.corps["forecast"]["advised"].clone()
    };
    assert_eq!(trop(None).await, json!({ "context": 131_072 }));
    assert_eq!(trop(Some(8)).await, json!({ "go": 9 }));
    // Le moteur n'a été interrogé qu'une fois, la carte cachée.
    assert_eq!(essai.appels("llama-quantize").len(), 1);
    let comptes = essai.appels("llama-fit-params");
    assert!(comptes.iter().all(|appel| appel["cartes"] == "-1"), "{comptes:?}");
    let demandes: Vec<&Value> = comptes.iter().map(|appel| &appel["args"][3]).collect();
    let attendus = json!(["32768", "65536", "65536", "131072", "262144"]);
    assert_eq!(json!(demandes), attendus, "64 K, refusé en 8 bits, est redemandé en 16");
}

async fn ce_qui_est_montre_est_ce_qui_est_ecrit() {
    let essai = Essai::nouveau(&regle()).await;
    let original = essai.original("Petit-BF16.gguf");
    let demande = json!({ "path": original, "go": 8, "context": 131_072 });
    let vue = essai.poster("/api/lab/preview", demande.clone()).await;
    let prevu = vue.corps["forecast"].clone();
    // Pas de version : pas de quoi effacer l'original.
    let garde = essai.poster("/api/lab/original", json!({ "path": original })).await;
    assert_eq!(garde.corps["code"], "conversion-original-garde", "{}", garde.corps);
    let lance = essai.poster("/api/lab/convert", demande.clone()).await;
    assert_eq!(lance.statut, 202, "{}", lance.corps);
    let version = original.with_file_name("Petit-8Go-128K-estimation.gguf");
    assert_eq!(lance.corps["target"], json!(version));
    assert!(lance.corps.get("workflowId").is_none());
    let fini = essai.finie().await;
    assert_eq!(fini["state"], "done", "{fini}");
    // Chaque tenseur au type montré, et le poids dit.
    let ecrits = types_de(&version);
    assert_eq!(ecrits.len(), 14);
    for (nom, genre) in &ecrits {
        let attendu = if nom == "output_norm.weight" { "f32" } else { "q4_K" };
        assert_eq!(genre, attendu, "{nom}");
    }
    let valeurs = 256 * (1024 + 4 * 1280);
    // Son en-tête, et sa marque : de quel original il vient, et pour quoi il est fait.
    let entete = petit_modele().len() as u64 - 2 * valeurs - 1024;
    let marque = fs::metadata(&version).unwrap().len() - prevu["bytes"].as_u64().unwrap() - entete;
    assert!((100..300).contains(&marque), "{marque}");
    assert_eq!(fs::read(&original).unwrap(), petit_modele());
    let apres = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    assert_eq!(apres["forecast"]["made"], json!(version), "{}", apres["forecast"]);
    assert!(apres["forecast"]["seconds"].is_u64());
    let encore = essai.poster("/api/lab/convert", demande).await;
    assert_eq!(encore.corps["code"], "conversion-deja-faite", "{}", encore.corps);

    // « L'utiliser » : le modèle de chat, à ce contexte. Puis l'original peut partir.
    let autre = json!({ "path": original, "target": original });
    let refusee = essai.poster("/api/lab/use", autre).await;
    assert_eq!(refusee.corps["code"], "version-absente", "{}", refusee.corps);
    let demande = json!({ "path": original, "target": version });
    let prise = essai.poster("/api/lab/use", demande).await;
    assert_eq!(prise.statut, 200, "{}", prise.corps);
    assert_eq!(prise.corps["context"], json!(131_072));
    let modeles = essai.lire("/api/models").await;
    assert_eq!(modeles["active"], prise.corps["modelId"], "{modeles}");
    let siens = &modeles["settings"][prise.corps["modelId"].as_str().unwrap()];
    assert_eq!(siens["contextSize"], json!(131_072), "{modeles}");
    let lab = essai.lire("/api/lab").await;
    let ligne = lab["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|file| file["path"] == json!(version));
    assert_eq!(ligne.unwrap()["used"], json!(true), "{lab}");
    let efface = essai.poster("/api/lab/original", json!({ "path": original })).await;
    assert_eq!(efface.corps["freed"], json!(petit_modele().len()), "{}", efface.corps);
    assert_eq!(noms(original.parent().unwrap()), ["Petit-8Go-128K-estimation.gguf"]);
}

async fn rien_ne_reste_d_une_conversion_ratee_ou_arretee() {
    let mut reglage = regle();
    reglage["rate"] = json!(true);
    let essai = Essai::nouveau(&reglage).await;
    let original = essai.original("Petit-BF16.gguf");
    let demande = json!({ "path": original, "go": 8, "context": 131_072 });
    essai.poster("/api/lab/convert", demande.clone()).await;
    let ratee = essai.finie().await;
    assert_eq!(ratee["state"], "error", "{ratee}");
    assert_eq!(ratee["error"], "Petit-BF16.gguf n’a pas pu être converti.");
    assert_eq!(noms(original.parent().unwrap()), ["Petit-BF16.gguf"]);

    reglage["rate"] = json!(false);
    reglage["lenteur"] = json!(300);
    essai.regler(&reglage);
    essai.poster("/api/lab/convert", demande).await;
    // L'avancée se lit dans ce qui est écrit.
    let avance = essai.conversion(|etat| etat["written"].as_u64() > Some(0)).await;
    assert!(avance["remaining"].is_u64(), "{avance}");
    assert!(avance["written"].as_u64() < avance["total"].as_u64(), "{avance}");
    essai.poster("/api/generation/conversion/cancel", json!({})).await;
    assert_eq!(essai.finie().await["state"], "cancelled");
    assert_eq!(noms(original.parent().unwrap()), ["Petit-BF16.gguf"]);
}

/// Ce que le Lab a écrit dans ses notes : jamais un GGUF, une fois le modèle étudié.
fn gguf_dans_les_notes(essai: &Essai) -> usize {
    let notes = essai.racine.path().join("donnees").join("lab");
    let siennes = fs::read_dir(notes).into_iter().flatten().flatten();
    siennes
        .flat_map(|note| noms(&note.path()))
        .filter(|nom| nom.ends_with(".gguf"))
        .count()
}

async fn un_modele_livre_en_dossier_devient_un_gguf() {
    let essai = Essai::nouveau(&regle()).await;
    let dossier = essai.en_dossier();
    let (un, deux) = ("model-00001-of-00002.safetensors", "model-00002-of-00002.safetensors");
    // Le dossier, ou n'importe quel morceau, donne le modèle entier.
    for chemin in [dossier.clone(), dossier.join(deux)] {
        let vue = essai.poster("/api/lab/preview", json!({ "path": chemin })).await;
        assert_eq!(vue.statut, 200, "{}", vue.corps);
        let (file, choisi) = (&vue.corps["file"], &vue.corps["forecast"]);
        for (cle, attendu) in [
            ("kind", json!("llm")),
            ("method", json!("gguf")),
            ("name", json!("Grand-4B-BF16")),
            ("pieces", json!(2)),
            ("path", json!(dossier.join(un))),
            ("contextMax", json!(faux_atelier::CONTEXTE)),
            ("vision", json!(true)),
        ] {
            assert_eq!(file[cle], attendu, "{cle} : {file}");
        }
        // La place des deux fichiers, et de ce qui le fait voir, dite avant.
        let ecrits = petit_modele().len() + petite_vision().len();
        let voulu = choisi["bytes"].as_u64().unwrap() + ecrits as u64 + 2 * GO;
        let marques = choisi["disk"]["needed"].as_u64().unwrap() - voulu;
        assert!(marques < 400, "ce que chacun dit de son original : {marques}, {choisi}");
        // Ses couches s'écrivent après le fichier en 16 bits.
        assert!(
            choisi["written"][0].as_u64().unwrap() > petit_modele().len() as u64,
            "{choisi}"
        );
        // Il ne sert pas tel quel, même là où il tiendrait.
        let tailles = vue.corps["grid"][0]["sizes"].as_array().unwrap();
        assert!(tailles.iter().all(|une| une["already"] == false), "{tailles:?}");
    }
    let passages = essai.appels("python");
    assert_eq!(passages.len(), 1, "étudié une fois : {passages:?}");
    let dits = passages[0]["args"].as_array().unwrap();
    assert_eq!(dits[3], json!(dossier));
    assert_eq!(json!(dits[6..9]), json!([un, deux, "--outline"]));
    assert_eq!(gguf_dans_les_notes(&essai), 0);

    let demande = json!({ "path": dossier.join(un), "go": 8, "context": 131_072 });
    let lance = essai.poster("/api/lab/convert", demande.clone()).await;
    assert_eq!(lance.statut, 202, "{}", lance.corps);
    let fini = essai.finie().await;
    assert_eq!(fini["state"], "done", "{fini}");
    let version = dossier.join("Grand-4B-8Go-128K-estimation.gguf");
    let vision = "mmproj-Grand-4B-16bits.gguf";
    let index = "model.safetensors.index.json";
    let version_ = "Grand-4B-8Go-128K-estimation.gguf";
    let attendus = [version_, "config.json", vision, un, deux, index, "tokenizer.json"];
    assert_eq!(noms(&dossier), attendus);
    assert_eq!(types_de(&version).len(), 14);
    // À une autre taille, la vision est déjà là : elle ne se réécrit pas.
    let autre = json!({ "path": dossier.join(un), "go": 8, "context": 32_768 });
    essai.poster("/api/lab/convert", autre).await;
    assert_eq!(essai.finie().await["state"], "done");
    let passages = essai.appels("python");
    let parts: Vec<[bool; 2]> = passages
        .iter()
        .map(|appel| [4, 5].map(|rang| appel["args"][rang] != "-"))
        .collect();
    assert_eq!(parts, [[true, true], [true, false], [false, true], [true, false]]);

    let prise = json!({ "path": dossier.join(un), "target": version });
    let prise = essai.poster("/api/lab/use", prise).await;
    assert_eq!(
        (prise.statut, &prise.corps["context"]),
        (200, &json!(131_072)),
        "{}",
        prise.corps
    );
    let modeles = essai.lire("/api/models").await;
    let sien = &modeles["models"][0];
    assert_eq!(sien["projectorPath"], json!(dossier.join(vision)), "{modeles}");
    // L'original parti : ses poids, et rien d'autre.
    let pese: u64 = [un, deux]
        .map(|nom| fs::metadata(dossier.join(nom)).unwrap().len())
        .iter()
        .sum();
    let efface = essai
        .poster("/api/lab/original", json!({ "path": dossier.join(deux) }))
        .await;
    assert_eq!(efface.corps["freed"], json!(pese), "{}", efface.corps);
    assert!(dossier.join("config.json").exists() && !dossier.join(un).exists());
}

/// Un modèle de chat d'un seul tenant, avec ce qui le décrit : la forme de tous les petits.
fn d_un_seul_tenant(dossier: &Path, nom: &str) -> PathBuf {
    fs::create_dir_all(dossier).unwrap();
    let formes = [
        ("model.embed.weight", [40_000, 128]),
        ("model.layers.0.q.weight", [128, 128]),
    ];
    let suite = [
        ("model.layers.1.q.weight", [128, 128]),
        ("model.layers.2.q.weight", [128, 128]),
    ];
    let (mut entete, mut place) = (serde_json::Map::new(), 0);
    for (nom, forme) in formes.into_iter().chain(suite) {
        let fin = place + forme[0] * forme[1] * 2;
        entete.insert(
            nom.into(),
            json!({ "dtype": "BF16", "shape": forme, "data_offsets": [place, fin] }),
        );
        place = fin;
    }
    let texte = Value::Object(entete).to_string();
    let mut octets = [&(texte.len() as u64).to_le_bytes()[..], texte.as_bytes()].concat();
    octets.resize(octets.len() + place, nom.len() as u8);
    fs::write(dossier.join(nom), octets).unwrap();
    dossier.join(nom)
}

fn decrire(dossier: &Path) {
    fs::write(dossier.join("config.json"), "{\"vocab_size\": 40000}").unwrap();
    fs::write(dossier.join("tokenizer.json"), "{}").unwrap();
}

async fn un_modele_en_un_seul_safetensors_garde_son_nom() {
    let essai = Essai::nouveau(&regle()).await;
    let dossier = essai.racine.path().join("Modèles à moi").join("Petit-1B");
    let original = d_un_seul_tenant(&dossier, "model.safetensors");
    decrire(&dossier);
    let demande = |contexte: u32| json!({ "path": original, "go": 8, "context": contexte });
    let vue = essai.poster("/api/lab/preview", demande(131_072)).await.corps;
    assert_eq!(vue["file"]["name"], "Petit-1B", "{vue}");
    let version = dossier.join("Petit-1B-8Go-128K-estimation.gguf");
    let lance = essai.poster("/api/lab/convert", demande(131_072)).await;
    assert_eq!(lance.corps["target"], json!(version), "{}", lance.corps);
    assert_eq!(essai.finie().await["state"], "done");
    // Sa version est là, et il la reconnaît : son nom n'a pas bougé.
    let vue = essai.poster("/api/lab/preview", demande(131_072)).await.corps;
    assert_eq!(vue["file"]["name"], "Petit-1B", "{vue}");
    assert_eq!(vue["forecast"]["made"], json!(version), "{vue}");
    essai.poster("/api/lab/convert", demande(32_768)).await;
    assert_eq!(essai.finie().await["state"], "done");
    let gguf: Vec<String> = noms(&dossier)
        .into_iter()
        .filter(|nom| nom.ends_with(".gguf"))
        .collect();
    let attendus = [
        "Petit-1B-8Go-128K-estimation.gguf",
        "Petit-1B-8Go-32K-estimation.gguf",
        "mmproj-Petit-1B-16bits.gguf",
    ];
    assert_eq!(gguf, attendus);
    let prise = essai
        .poster("/api/lab/use", json!({ "path": original, "target": version }))
        .await;
    assert_eq!(
        (prise.statut, &prise.corps["context"]),
        (200, &json!(131_072)),
        "{}",
        prise.corps
    );
    let efface = essai.poster("/api/lab/original", json!({ "path": original })).await;
    assert!(efface.corps["freed"].is_u64() && !original.exists(), "{}", efface.corps);
}

async fn deux_originaux_du_meme_nom_ont_chacun_leurs_versions() {
    let essai = Essai::nouveau(&regle()).await;
    let un = essai.original("Petit-BF16.gguf");
    let autre = essai.original("Petit-F32.gguf");
    let mut octets = petit_modele();
    *octets.last_mut().unwrap() = 1;
    fs::write(&autre, octets).unwrap();
    let demande = |chemin: &Path| json!({ "path": chemin, "go": 8, "context": 131_072 });
    essai.poster("/api/lab/convert", demande(&un)).await;
    assert_eq!(essai.finie().await["state"], "done");
    // La version du premier n'est pas celle du second : il n'est pas converti, et ne s'efface pas.
    let vue = essai.poster("/api/lab/preview", demande(&autre)).await.corps;
    assert_eq!(vue["forecast"]["made"], Value::Null, "{}", vue["forecast"]);
    let garde = essai.poster("/api/lab/original", json!({ "path": autre })).await;
    assert_eq!(garde.corps["code"], "conversion-pas-sa-version", "{}", garde.corps);
    let volee = json!({ "path": autre, "target": un.with_file_name("Petit-8Go-128K-estimation.gguf") });
    let prise = essai.poster("/api/lab/use", volee).await;
    assert_eq!(prise.corps["code"], "version-absente", "{}", prise.corps);
    // Converti à son tour, il a la sienne, sous un autre nom ; chacun retrouve toujours la sienne.
    essai.poster("/api/lab/convert", demande(&autre)).await;
    assert_eq!(essai.finie().await["state"], "done");
    for (original, version) in [
        (&un, "Petit-8Go-128K-estimation.gguf"),
        (&autre, "Petit-8Go-128K-estimation-2.gguf"),
    ] {
        let vue = essai.poster("/api/lab/preview", demande(original)).await.corps;
        assert_eq!(
            vue["forecast"]["made"],
            json!(un.with_file_name(version)),
            "{}",
            vue["forecast"]
        );
    }
    // Coupée, elle ne prouve plus rien.
    let version = un.with_file_name("Petit-8Go-128K-estimation.gguf");
    let entiere = fs::read(&version).unwrap();
    fs::write(&version, &entiere[..entiere.len() - 5_000]).unwrap();
    let garde = essai.poster("/api/lab/original", json!({ "path": un })).await;
    assert_eq!(garde.corps["code"], "conversion-pas-sa-version", "{}", garde.corps);
    fs::write(&version, entiere).unwrap();
    // Entière, mais son original a été remplacé depuis par un autre que l'empreinte ne distingue pas : il reste.
    let dater = |date: std::time::SystemTime| {
        let ouvert = fs::File::options().write(true).open(&un).unwrap();
        ouvert.set_modified(date).unwrap();
    };
    let sienne = fs::metadata(&un).unwrap().modified().unwrap();
    dater(sienne + Duration::from_secs(60));
    let garde = essai.poster("/api/lab/original", json!({ "path": un })).await;
    assert_eq!(garde.corps["code"], "conversion-pas-sa-version", "{}", garde.corps);
    dater(sienne);
    let efface = essai.poster("/api/lab/original", json!({ "path": un })).await;
    assert_eq!(efface.corps["freed"], json!(petit_modele().len()), "{}", efface.corps);
    assert!(autre.exists() && !un.exists());
}

/// Les deux boutons sont côte à côte : l'original parti, sa version sert encore, à son contexte et avec sa vision.
async fn l_utiliser_marche_apres_avoir_supprime_l_original() {
    let essai = Essai::nouveau(&regle()).await;
    let seul = essai.original("Petit-BF16.gguf");
    let dossier = essai.en_dossier();
    for (original, vision) in [
        (seul, String::new()),
        (
            dossier.join("model-00001-of-00002.safetensors"),
            dossier
                .join("mmproj-Grand-4B-16bits.gguf")
                .to_string_lossy()
                .into_owned(),
        ),
    ] {
        let demande = json!({ "path": original, "go": 8, "context": 131_072 });
        let version = essai.poster("/api/lab/convert", demande).await.corps["target"].clone();
        assert_eq!(essai.finie().await["state"], "done");
        let efface = essai.poster("/api/lab/original", json!({ "path": original })).await;
        assert_eq!((efface.statut, original.exists()), (200, false), "{}", efface.corps);
        let demande = json!({ "path": original, "target": version });
        let prise = essai.poster("/api/lab/use", demande).await;
        assert_eq!(
            (prise.statut, &prise.corps["context"]),
            (200, &json!(131_072)),
            "{}",
            prise.corps
        );
        let modeles = essai.lire("/api/models").await;
        let siens = modeles["models"].as_array().unwrap();
        let sien = siens.iter().find(|un| un["id"] == prise.corps["modelId"]).unwrap();
        assert_eq!(
            (&sien["modelPath"], &sien["projectorPath"]),
            (&version, &json!(vision)),
            "{modeles}"
        );
        // Un fichier qui n'a pas été fait ici ne passe pas pour une version.
        let autre = original.with_file_name("Un-autre-Q4.gguf");
        fs::write(&autre, petit_modele()).unwrap();
        let demande = json!({ "path": original, "target": autre });
        let refus = essai.poster("/api/lab/use", demande).await;
        assert_eq!(refus.corps["code"], "version-absente", "{}", refus.corps);
    }
}

async fn une_etude_incomplete_se_refait() {
    let mut reglage = regle();
    reglage["aveugle"] = json!(true);
    let essai = Essai::nouveau(&reglage).await;
    let dossier = essai.en_dossier();
    let voir = async |essai: &Essai| {
        let vue = essai.poster("/api/lab/preview", json!({ "path": dossier })).await.corps;
        (vue["file"]["vision"].clone(), vue["contexts"][1]["available"].clone())
    };
    assert_eq!(voir(&essai).await, (json!(false), json!(false)));
    // Le petit fichier qui manquait à sa vision arrive : elle se relit.
    reglage["aveugle"] = json!(false);
    essai.regler(&reglage);
    assert_eq!(
        voir(&essai).await,
        (json!(false), json!(false)),
        "rien n'a changé dans le dossier"
    );
    fs::write(dossier.join("preprocessor_config.json"), "{}").unwrap();
    assert_eq!(voir(&essai).await, (json!(true), json!(false)));
    // 64 K n'a pas pu se compter : au prochain lancement, lui seul se redemande.
    reglage["comptes"]["65536"] = json!([200, 50]);
    essai.regler(&reglage);
    assert_eq!(
        voir(&essai).await,
        (json!(true), json!(false)),
        "le moteur a déjà répondu"
    );
    let avant = essai.appels("llama-fit-params").len();
    let reste = essai
        .racine
        .path()
        .join("donnees")
        .join("lab")
        .join("coupee")
        .join("Grand.gguf");
    fs::create_dir_all(reste.parent().unwrap()).unwrap();
    fs::write(&reste, b"GGUF").unwrap();
    let essai = essai.rouvrir().await;
    assert!(!reste.exists(), "ce qu'une étude coupée a laissé");
    assert_eq!(voir(&essai).await, (json!(true), json!(true)));
    assert_eq!(essai.appels("llama-fit-params").len(), avant + 1);
}

async fn une_partie_d_un_autre_modele_n_est_pas_un_modele_de_chat() {
    let essai = Essai::nouveau(&regle()).await;
    let ici = essai.racine.path().join("Modèles à moi");
    // La vision d'un modèle, l'encodeur de texte d'un modèle d'image.
    let encodeur = d_un_seul_tenant(&ici, "qwen_encodeur_bf16.safetensors");
    let vision = ici.join("mmproj-Petit-16bits.gguf");
    fs::write(&vision, petite_vision()).unwrap();
    for chemin in [&encodeur, &vision] {
        let vue = essai.poster("/api/lab/preview", json!({ "path": chemin })).await.corps;
        assert_eq!(vue["file"]["method"], Value::Null, "{vue}");
        let pourquoi = &vue["file"]["why"];
        assert!(pourquoi["title"].is_string() && pourquoi["said"].is_string(), "{vue}");
    }
    // Un dossier qui tient un modèle et sa vision ne donne que le modèle.
    fs::remove_file(&encodeur).unwrap();
    let modele = essai.original("Petit-BF16.gguf");
    let vue = essai.poster("/api/lab/preview", json!({ "path": ici })).await.corps;
    assert_eq!(vue["file"]["path"], json!(modele), "{vue}");
}

async fn d_un_dossier_rien_ne_reste_quand_ca_rate() {
    let mut reglage = regle();
    let essai = Essai::nouveau(&reglage).await;
    let dossier = essai.en_dossier();
    let avant = noms(&dossier);
    let premier = avant.iter().find(|nom| nom.ends_with(".safetensors")).unwrap();
    let demande = json!({ "path": dossier.join(premier), "go": 8, "context": 131_072 });
    // Le convertisseur refuse avant tout calcul : ses mots, et rien d'écrit.
    let dit = "llama.cpp ne sait pas encore convertir l’architecture Neuve. Cherchez sa version .gguf en 16 bits.";
    reglage["refuse"] = json!(dit);
    essai.regler(&reglage);
    let refus = essai.poster("/api/lab/preview", demande.clone()).await;
    assert_eq!(
        (refus.statut / 100, &refus.corps["error"]),
        (4, &json!(dit)),
        "{}",
        refus.corps
    );
    assert!(essai.appels("llama-quantize").is_empty());
    assert_eq!((noms(&dossier), gguf_dans_les_notes(&essai)), (avant.clone(), 0));
    // Le moteur s'arrête au milieu, puis l'utilisateur : le fichier de passage part aussi.
    reglage["refuse"] = Value::Null;
    reglage["rate"] = json!(true);
    essai.regler(&reglage);
    essai.poster("/api/lab/convert", demande.clone()).await;
    let ratee = essai.finie().await;
    assert_eq!(ratee["state"], "error", "{ratee}");
    assert_eq!(noms(&dossier), avant);
    reglage["rate"] = json!(false);
    reglage["lenteur"] = json!(300);
    essai.regler(&reglage);
    essai.poster("/api/lab/convert", demande.clone()).await;
    let seize = petit_modele().len() as u64;
    let avance = essai.conversion(|etat| etat["written"].as_u64() > Some(seize)).await;
    assert!(avance["written"].as_u64() < avance["total"].as_u64(), "{avance}");
    essai.poster("/api/generation/conversion/cancel", json!({})).await;
    assert_eq!(essai.finie().await["state"], "cancelled");
    assert_eq!(noms(&dossier), avant);
}

async fn ce_qui_ne_se_peut_pas_dit_pourquoi() {
    let essai = Essai::nouveau(&regle()).await;
    let original = essai.original("Petit-BF16.gguf");
    let refus = async |go: u64, contexte: u32| {
        let demande = json!({ "path": original, "go": go, "context": contexte });
        essai.poster("/api/lab/convert", demande).await.corps["code"].clone()
    };
    assert_eq!(refus(8, 65_536).await, "lab-contexte-pas-compte");
    // Trop petit, ou inutile : la conversion se fait quand même. Le plus léger dans un cas, 8 bits partout dans l'autre.
    for (contexte, nom, attendu) in [
        (262_144, "Petit-8Go-256K-estimation.gguf", "q2_K"),
        (32_768, "Petit-8Go-32K-estimation.gguf", "q8_0"),
    ] {
        let demande = json!({ "path": original, "go": 8, "context": contexte });
        let lance = essai.poster("/api/lab/convert", demande).await;
        assert_eq!(lance.statut, 202, "{}", lance.corps);
        assert_eq!(essai.finie().await["state"], "done");
        let ecrits = types_de(&original.with_file_name(nom));
        let libres = ecrits.iter().filter(|(nom, _)| nom != "output_norm.weight");
        assert!(libres.clone().all(|(_, genre)| genre == attendu), "{ecrits:?}");
    }
    // Un modèle que ce moteur ne connaît pas : ses mots.
    let neuf = essai.original("Tout-neuf-F16.gguf");
    essai.regler(&json!({ "inconnue": "tout_neuf" }));
    let mut octets = petit_modele();
    *octets.last_mut().unwrap() = 1;
    fs::write(&neuf, octets).unwrap();
    let vue = essai.poster("/api/lab/preview", json!({ "path": neuf })).await;
    let dit = "llama.cpp ne sait pas ouvrir Tout-neuf-F16.gguf : architecture « tout_neuf »";
    assert_eq!((vue.statut, &vue.corps["error"]), (409, &json!(dit)), "{}", vue.corps);
    // Plus de moteur du tout.
    fs::remove_dir_all(essai.moteur()).unwrap();
    let sans = essai.poster("/api/lab/preview", json!({ "path": original })).await;
    assert_eq!(sans.corps["code"], "lab-chat-sans-moteur", "{}", sans.corps);
}
