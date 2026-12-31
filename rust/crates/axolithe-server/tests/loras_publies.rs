//! Un LoRA publié choisi pour un LLM, par le vrai serveur : préparé une fois, en fond, il rejoint les réglages de son LLM. Le
//! convertisseur (runner/lora_to_gguf.py, qui a ses propres essais) est joué par ce programme, copié sous le nom de Python ;
//! `faux.json`, posé à côté, dit ce qu'il répond.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "un programme d'essais (sans le harnais de Rust, cfg(test) n'y est pas posé)"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use axolithe_core::chemins::Dossiers;
use axolithe_core::file::{Acces, Demande, Genre, Lieu, Politique};
use axolithe_essais::client::Client;
use axolithe_essais::{AU_PLUS, Dossier, attendre_que, jouer_les_essais};
use axolithe_server::{ChoixCoffre, Lance, Options, lancer};
use futures_util::FutureExt;
use futures_util::future::LocalBoxFuture;
use serde_json::{Value, json};

type Futur = fn() -> LocalBoxFuture<'static, ()>;

fn main() -> ExitCode {
    let moi = std::env::current_exe().unwrap();
    if moi.file_stem().is_some_and(|nom| nom == "python") {
        return convertir(&moi).into();
    }
    let essais: [(&'static str, Futur); 6] = [
        ("il_se_prepare_une_fois_et_rejoint_son_llm", || {
            il_se_prepare_une_fois_et_rejoint_son_llm().boxed_local()
        }),
        ("ce_qui_lui_manque_se_dit_et_rien_ne_se_prend_sans_un_clic", || {
            ce_qui_lui_manque_se_dit_et_rien_ne_se_prend_sans_un_clic().boxed_local()
        }),
        ("arrete_au_milieu_il_ne_laisse_rien", || {
            arrete_au_milieu_il_ne_laisse_rien().boxed_local()
        }),
        ("refuse_apres_coup_la_liste_s_en_souvient", || {
            refuse_apres_coup_la_liste_s_en_souvient().boxed_local()
        }),
        ("remplace_il_se_refait_sans_changer_ses_reglages", || {
            remplace_il_se_refait_sans_changer_ses_reglages().boxed_local()
        }),
        ("il_attend_son_tour_dans_la_file", || {
            il_attend_son_tour_dans_la_file().boxed_local()
        }),
    ];
    let joues = essais.map(|(nom, essai)| {
        axolithe_essais::Essai::new(nom, move || {
            let executeur = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .map_err(|erreur| erreur.to_string())?;
            executeur.block_on(essai());
            Ok(())
        })
    });
    jouer_les_essais(joues.into())
}

// ------------------------------------------------------------------------------------------------ le faux convertisseur

/// `-s -m runner.lora_to_gguf POIDS REGLAGES CIBLE --option valeur…`
fn convertir(moi: &Path) -> u8 {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.get(2).is_none_or(|module| module != "runner.lora_to_gguf") {
        return 1;
    }
    let ici = moi.parent().unwrap();
    let appels = ici.join("appels.jsonl");
    let deja = fs::read_to_string(&appels).unwrap_or_default();
    fs::write(&appels, format!("{deja}{}\n", json!(arguments))).unwrap();
    let regle: Value = serde_json::from_slice(&fs::read(ici.join("faux.json")).unwrap_or_default()).unwrap_or_default();
    let valeur = |nom: &str| {
        let rang = arguments.iter().position(|un| un == nom).unwrap();
        arguments[rang + 1].clone()
    };
    if let Some(dit) = regle["refuse"].as_str() {
        eprintln!("{dit}");
        return 1;
    }
    if regle["dit"].is_object() {
        println!("{}", regle["dit"]);
        return 0;
    }
    let cote = regle["cote"].as_u64().unwrap_or(16);
    let marques = [
        ("general.architecture", "muse"),
        ("general.type", "adapter"),
        ("adapter.type", "lora"),
        ("axolithe.original", &valeur("--print")),
        ("axolithe.poids", &valeur("--source")),
    ];
    let entier = gguf(
        &marques,
        &[
            ("blk.0.attn_q.weight.lora_a", [cote, 2]),
            ("blk.0.attn_q.weight.lora_b", [2, cote]),
        ],
    );
    fs::write(&arguments[5], &entier[..entier.len() / 2]).unwrap();
    std::thread::sleep(Duration::from_millis(regle["lenteur"].as_u64().unwrap_or(0)));
    fs::write(&arguments[5], entier).unwrap();
    println!("{}", json!({ "base": "ici" }));
    0
}

fn gguf(textes: &[(&str, &str)], tenseurs: &[(&str, [u64; 2])]) -> Vec<u8> {
    let mots = |mots: &str| [&(mots.len() as u64).to_le_bytes()[..], mots.as_bytes()].concat();
    let mut octets = [&b"GGUF\x03\0\0\0"[..], &(tenseurs.len() as u64).to_le_bytes()].concat();
    octets.extend((textes.len() as u64 + 1).to_le_bytes());
    for (cle, valeur) in textes {
        octets.extend([mots(cle), 8u32.to_le_bytes().to_vec(), mots(valeur)].concat());
    }
    octets.extend(
        [
            mots("muse.embedding_length"),
            4u32.to_le_bytes().to_vec(),
            16u32.to_le_bytes().to_vec(),
        ]
        .concat(),
    );
    let mut place = 0;
    for (nom, [largeur, hauteur]) in tenseurs {
        octets.extend(mots(nom));
        octets.extend(2u32.to_le_bytes());
        octets.extend([largeur.to_le_bytes(), hauteur.to_le_bytes()].concat());
        octets.extend(0u32.to_le_bytes());
        octets.extend(u64::to_le_bytes(place));
        place += (largeur * hauteur * 4).div_ceil(32) * 32;
    }
    octets.resize(octets.len().div_ceil(32) * 32 + place as usize, 0);
    octets
}

// ------------------------------------------------------------------------------------------------ un serveur, un LLM, un LoRA

struct Essai {
    racine: Dossier,
    lance: Lance,
    client: Client,
    llm: String,
}

impl Essai {
    /// Un LLM dans la liste, et le LoRA « Ton poli » dans son dossier.
    async fn new(regle: Value) -> Essai {
        let racine = axolithe_essais::dossier().unwrap();
        let ici = racine.path().join("ici");
        for dossier in ["public", "python", "ici/Ton poli"] {
            fs::create_dir_all(racine.path().join(dossier)).unwrap();
        }
        fs::write(racine.path().join("public/index.html"), "<!doctype html>").unwrap();
        let du_modele = [("general.architecture", "muse"), ("tokenizer.ggml.model", "gpt2")];
        fs::write(
            ici.join("m.gguf"),
            gguf(&du_modele, &[("blk.0.attn_q.weight", [16, 16])]),
        )
        .unwrap();
        let lance = lancer(Options {
            port: 0,
            dossiers: Dossiers::depuis(
                racine.path().join("donnees"),
                Some(racine.path().join("modeles")),
                racine.path().join("public"),
            ),
            coffre: ChoixCoffre::Memoire,
            controle: Default::default(),
        })
        .await
        .unwrap();
        let client = Client::nouveau(lance.adresse, &lance.etat.jeton);
        let mut essai = Essai {
            racine,
            lance,
            client,
            llm: String::new(),
        };
        let corps = json!({ "name": "m", "modelPath": ici.join("m.gguf"), "projectorPath": "" });
        let ajoute = essai.poster("/api/models/add", corps).await.1;
        essai.llm = ajoute["profile"]["id"].as_str().unwrap().to_string();
        essai.publier(json!({}));
        essai.decrire();
        essai.repondre(&regle);
        essai
    }

    async fn avec_python(self) -> Essai {
        let python = self
            .racine
            .path()
            .join("python")
            .join(format!("python{}", std::env::consts::EXE_SUFFIX));
        fs::copy(std::env::current_exe().unwrap(), &python).unwrap();
        let mut reglages = self.lance.etat.moteur_python.reglages_actuels();
        reglages.python = Some(python);
        self.lance.etat.moteur_python.regler(reglages).await;
        self
    }

    fn repondre(&self, regle: &Value) {
        fs::write(self.racine.path().join("python/faux.json"), regle.to_string()).unwrap();
    }

    /// Combien de fois le convertisseur a été lancé.
    fn conversions(&self) -> usize {
        let lus = fs::read_to_string(self.racine.path().join("python/appels.jsonl")).unwrap_or_default();
        lus.lines().count()
    }

    fn dossier(&self) -> PathBuf {
        self.racine.path().join("ici").join("Ton poli")
    }

    fn poids(&self) -> String {
        self.dossier()
            .join("adapter_model.safetensors")
            .to_string_lossy()
            .into_owned()
    }

    fn publier(&self, de_plus: Value) {
        let mut reglages =
            json!({ "peft_type": "LORA", "lora_alpha": 4, "base_model_name_or_path": "quelqu-un/Petit-1B" });
        reglages
            .as_object_mut()
            .unwrap()
            .extend(de_plus.as_object().unwrap().clone());
        fs::write(self.dossier().join("adapter_config.json"), reglages.to_string()).unwrap();
        let tenseur =
            |forme: [u64; 2], de: u64| json!({ "dtype": "F32", "shape": forme, "data_offsets": [de, de + 128] });
        let entete = json!({ "layers.0.q_proj.lora_A.weight": tenseur([2, 16], 0), "layers.0.q_proj.lora_B.weight": tenseur([16, 2], 128) });
        let entete = entete.to_string();
        let octets = [&(entete.len() as u64).to_le_bytes()[..], entete.as_bytes(), &[1; 256]].concat();
        fs::write(self.poids(), octets).unwrap();
    }

    /// La description du modèle, à côté de lui.
    fn decrire(&self) {
        let dite = json!({ "architectures": ["X"], "hidden_size": 16 }).to_string();
        fs::write(self.racine.path().join("ici/config.json"), dite).unwrap();
    }

    fn fichiers(&self) -> Vec<String> {
        let entrees = fs::read_dir(self.dossier()).unwrap();
        let mut noms: Vec<String> = entrees
            .map(|entree| entree.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        noms.sort();
        noms
    }

    async fn poster(&self, chemin: &str, corps: Value) -> (u16, Value) {
        let reponse = self
            .client
            .demander(&format!("POST {chemin}"), &corps.to_string())
            .await
            .unwrap();
        (
            reponse.statut,
            serde_json::from_slice(&reponse.corps).unwrap_or(Value::Null),
        )
    }

    async fn preparer(&self, de_plus: Value) -> (u16, Value) {
        let mut corps = json!({ "id": self.llm, "path": self.poids() });
        corps
            .as_object_mut()
            .unwrap()
            .extend(de_plus.as_object().unwrap().clone());
        self.poster("/api/models/loras/prepare", corps).await
    }

    /// Ce que sa page lit.
    async fn page(&self) -> Value {
        let ligne = format!("GET /api/models/loras?id={}", self.llm);
        serde_json::from_slice(&self.client.demander(&ligne, "").await.unwrap().corps).unwrap()
    }

    async fn page_ou(&self, attendu: &str, vu: impl Fn(&Value) -> bool) -> Value {
        attendre_que(attendu, async || {
            let page = self.page().await;
            if vu(&page) { Ok(page) } else { Err(page) }
        })
        .await
    }

    /// Ses LoRA, tels que ses réglages les gardent.
    async fn siens(&self) -> Value {
        let lus = self.client.demander("GET /api/models", "").await.unwrap();
        let lus: Value = serde_json::from_slice(&lus.corps).unwrap();
        lus["settings"][&self.llm]["loras"].clone()
    }

    async fn fermer(self) {
        drop(self.client);
        self.lance.etat.arret.annuler();
        tokio::time::timeout(AU_PLUS, self.lance.fini).await.unwrap().unwrap();
    }
}

fn plus_rien(page: &Value) -> bool {
    page["preparing"] == json!([])
}

const PUBLIES: [&str; 2] = ["adapter_config.json", "adapter_model.safetensors"];

// ------------------------------------------------------------------------------------------------ les essais

async fn il_se_prepare_une_fois_et_rejoint_son_llm() {
    let essai = Essai::new(json!({ "lenteur": 1500 })).await.avec_python().await;
    // Posé là, il se propose à son nom, et rien ne s'y oppose.
    let page = essai.page().await;
    assert_eq!(page["files"][0]["name"], "Ton poli");
    assert_eq!(
        (&page["files"][0]["reason"], page["files"].as_array().unwrap().len()),
        (&json!(""), 1)
    );
    let (statut, dit) = essai.preparer(json!({})).await;
    assert_eq!(
        (statut, &dit["preparing"][0]["state"]),
        (202, &json!("running")),
        "{dit}"
    );
    let avance = |page: &Value| page["preparing"][0]["written"].as_u64().is_some_and(|ecrit| ecrit > 0);
    let page = essai.page_ou("son avancée", avance).await;
    assert_eq!(page["preparing"][0]["total"], 256);
    essai.page_ou("la fin", plus_rien).await;
    let pret = essai.dossier().join("Ton poli.gguf");
    let attendu = json!([{ "path": pret, "strength": 1.0, "on": true }]);
    assert_eq!(essai.siens().await, attendu);
    // Le choisir de nouveau, retiré : tout de suite, sans rien refaire. Et le menu n'en montre qu'un.
    let (statut, dit) = essai.preparer(json!({})).await;
    assert_eq!((statut, dit), (200, json!({ "ready": pret })));
    let page = essai.page().await;
    assert_eq!(
        (&page["files"][0]["path"], page["files"].as_array().unwrap().len()),
        (&json!(pret), 1)
    );
    assert_eq!(essai.conversions(), 1);
    essai.fermer().await;
}

async fn ce_qui_lui_manque_se_dit_et_rien_ne_se_prend_sans_un_clic() {
    let essai = Essai::new(json!({})).await;
    let en_attente = |page: &Value| page["preparing"][0]["state"] == "error";
    // Sans Python : ce que propose le Lab, rien d'installé.
    assert_eq!(essai.preparer(json!({})).await.0, 202);
    let page = essai.page_ou("ce qui manque", en_attente).await;
    // (Il ne s'installe pas sur toutes les machines qui jouent ces essais.)
    let ici = essai.lance.etat.moteur_python.impossible().is_none();
    assert_eq!(
        page["preparing"][0]["need"],
        if ici { json!("engine") } else { Value::Null },
        "{page}"
    );
    assert!(essai.lance.etat.moteur_python.pas_encore_prepare());
    // Sans la description de son modèle : la page où elle est, et le convertisseur n'est pas lancé pour rien.
    let essai = essai.avec_python().await;
    fs::remove_file(essai.racine.path().join("ici/config.json")).unwrap();
    assert_eq!(essai.preparer(json!({})).await.0, 202);
    let manque = |page: &Value| page["preparing"][0]["need"] == "description";
    let page = essai.page_ou("la description qui manque", manque).await;
    let raison = page["preparing"][0]["reason"].as_str().unwrap();
    assert!(raison.contains("huggingface.co/quelqu-un/Petit-1B"), "{raison}");
    assert_eq!(essai.conversions(), 0);
    // Fait à partir d'un dossier de son auteur : aucune page où la prendre.
    essai.publier(json!({ "base_model_name_or_path": "/chez/moi/fusion" }));
    essai.preparer(json!({})).await;
    let a_poser = |page: &Value| page["preparing"][0]["need"] == "retry";
    let page = essai.page_ou("la description à poser", a_poser).await;
    let raison = page["preparing"][0]["reason"].as_str().unwrap();
    assert!(raison.contains("config.json"), "{raison}");
    // Il peut encore se choisir : rien ne s'y oppose, il attend. La description posée, il se prépare.
    assert_eq!(page["files"][0]["reason"], "");
    essai.decrire();
    essai.preparer(json!({})).await;
    essai.page_ou("la fin", plus_rien).await;
    assert_eq!(essai.siens().await.as_array().unwrap().len(), 1);
    essai.fermer().await;
}

async fn arrete_au_milieu_il_ne_laisse_rien() {
    let essai = Essai::new(json!({ "lenteur": 60_000 })).await.avec_python().await;
    let commence = async |essai: &Essai| {
        essai.preparer(json!({})).await;
        attendre_que("un fichier commencé", async || {
            let fichiers = essai.fichiers();
            if fichiers.len() == 3 {
                Ok(())
            } else {
                Err(fichiers.join(", "))
            }
        })
        .await;
    };
    let nettoye = async |dossier: &Path| {
        attendre_que("plus rien de commencé", async || {
            let restes = fs::read_dir(dossier).unwrap().count();
            if restes == PUBLIES.len() { Ok(()) } else { Err(restes) }
        })
        .await;
    };
    commence(&essai).await;
    let corps = json!({ "id": essai.llm, "path": essai.poids() });
    let (statut, dit) = essai.poster("/api/models/loras/prepare/cancel", corps).await;
    assert_eq!((statut, dit), (200, json!({ "preparing": [] })));
    nettoye(&essai.dossier()).await;
    assert_eq!(essai.fichiers(), PUBLIES);
    assert_eq!(essai.siens().await, Value::Null);
    // Axolithe fermé au milieu : de même, et la fermeture n'attend pas la fin.
    commence(&essai).await;
    let Essai {
        racine, lance, client, ..
    } = essai;
    drop(client);
    lance.etat.arret.annuler();
    tokio::time::timeout(Duration::from_secs(30), lance.fini)
        .await
        .unwrap()
        .unwrap();
    nettoye(&racine.path().join("ici").join("Ton poli")).await;
}

async fn refuse_apres_coup_la_liste_s_en_souvient() {
    let essai = Essai::new(json!({})).await.avec_python().await;
    // Ce qui se voit avant tout travail se refuse aussitôt.
    essai.publier(json!({ "use_dora": true }));
    let (statut, dit) = essai.preparer(json!({})).await;
    assert_eq!((statut, &dit["code"]), (400, &json!("llm-lora-genre")));
    assert!(
        essai.page().await["files"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("DoRA")
    );
    assert_eq!(essai.conversions(), 0);
    let cas = [
        (json!({ "dit": { "other": "Autre" } }), "Petit-1B"),
        (json!({ "dit": { "left": "vision.q" } }), "vision.q"),
        (json!({ "refuse": "Can not map tensor 'x'" }), "Can not map tensor 'x'"),
        // Préparé pour un modèle deux fois plus étroit que celui-ci : la vérification du GGUF le voit.
        (json!({ "cote": 8 }), "blk.0.attn_q.weight"),
    ];
    for (rang, (regle, mots)) in cas.into_iter().enumerate() {
        essai.repondre(&regle);
        // (Changé depuis, il se juge de nouveau.)
        essai.publier(json!({ "lora_alpha": rang + 1 }));
        assert_eq!(essai.page().await["files"][0]["reason"], "", "{mots}");
        assert_eq!(essai.preparer(json!({})).await.0, 202);
        // Sa ligne le dit, puis la liste.
        let dit = |ou: &Value| ou["reason"].as_str().unwrap_or_default().contains(mots);
        let raison = |page: &Value| dit(&page["preparing"][0]) && dit(&page["files"][0]);
        essai.page_ou(mots, raison).await;
        assert_eq!(
            (essai.fichiers(), essai.siens().await),
            (PUBLIES.map(String::from).to_vec(), Value::Null)
        );
    }
    essai.fermer().await;
}

async fn remplace_il_se_refait_sans_changer_ses_reglages() {
    let essai = Essai::new(json!({})).await.avec_python().await;
    essai.preparer(json!({})).await;
    essai.page_ou("la fin", plus_rien).await;
    let pret = essai.dossier().join("Ton poli.gguf");
    let choix = json!([{ "path": pret, "strength": 0.5, "on": false }]);
    essai
        .poster("/api/settings", json!({ "llms": { &essai.llm: { "loras": choix } } }))
        .await;
    essai.publier(json!({ "lora_alpha": 32 }));
    let avant = fs::read(&pret).unwrap();
    // Sa page ouverte suffit : il se refait à la même place.
    let page = essai.page().await;
    assert_eq!(page["preparing"][0]["replaces"], json!(pret), "{page}");
    essai.page_ou("la fin", plus_rien).await;
    assert_eq!(essai.siens().await, choix);
    assert_ne!(fs::read(&pret).unwrap(), avant);
    assert_eq!(essai.conversions(), 2);
    // Remplacé par un autre qui ne peut pas servir : c'est dit, celui d'avant sert encore, et la ligne retirée ne revient pas.
    essai.publier(json!({ "use_dora": true }));
    let refuse = |page: &Value| {
        page["preparing"][0]["reason"]
            .as_str()
            .unwrap_or_default()
            .contains("DoRA")
    };
    essai.page_ou("la raison", refuse).await;
    let corps = json!({ "id": essai.llm, "path": essai.poids() });
    essai.poster("/api/models/loras/prepare/cancel", corps).await;
    let page = essai.page().await;
    assert!(plus_rien(&page) && page["files"][0]["reason"] == "", "{page}");
    assert_eq!(essai.siens().await, choix);
    essai.fermer().await;
}

async fn il_attend_son_tour_dans_la_file() {
    let essai = Essai::new(json!({})).await.avec_python().await;
    let film = Demande::new(Genre::LectureFilm, &[(Lieu::Processeur, Acces::Seul)], true);
    let place = essai.lance.etat.file.prendre(film, Politique::Attendre).await.unwrap();
    essai.preparer(json!({})).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!((essai.conversions(), essai.fichiers().len()), (0, PUBLIES.len()));
    drop(place);
    essai.page_ou("la fin", plus_rien).await;
    assert_eq!(essai.conversions(), 1);
    essai.fermer().await;
}
