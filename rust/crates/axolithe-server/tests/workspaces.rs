//! Le dossier où Axolithe travaille et ce qu'il a le droit d'y faire, changés pendant qu'il répond : par le serveur lancé pour de
//! vrai et un faux modèle (un service « compatible OpenAI » sur cet ordinateur), dont chaque réponse est écrite d'avance.

// Les aides ci-dessous sont des essais elles aussi : leurs `unwrap` font échouer l’essai qui les appelle.
#![cfg(test)]

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axolithe_core::chemins::Dossiers;
use axolithe_essais::{AU_PLUS, attendre_que};
use axolithe_server::{ChoixCoffre, Lance, Options, lancer};
use axolithe_store::accords::{self, Retenu};
use serde_json::{Value, json};

const UNE: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const AUTRE: &str = "aaaaaaaa-0000-4000-8000-000000000002";

fn recevoir(flux: &mut TcpStream) -> Option<Value> {
    let (mut lu, mut morceau) = (Vec::new(), [0u8; 8192]);
    loop {
        if let Some(fin) = lu.windows(4).position(|f| f == b"\r\n\r\n") {
            let tete = String::from_utf8_lossy(&lu[..fin]).to_lowercase();
            let longueur = tete.lines().find_map(|ligne| ligne.strip_prefix("content-length:"));
            let longueur: usize = longueur.and_then(|n| n.trim().parse().ok()).unwrap_or(0);
            if lu.len() >= fin + 4 + longueur {
                return Some(serde_json::from_slice(&lu[fin + 4..]).unwrap_or_default());
            }
        }
        let n = flux.read(&mut morceau).ok().filter(|n| *n > 0)?;
        lu.extend_from_slice(&morceau[..n]);
    }
}

/// Une réponse du faux modèle : des mots, ou des appels ; `porte` : elle ne vient qu'une fois cette porte ouverte.
struct Ecrite {
    porte: Option<&'static str>,
    delta: Value,
    fin: &'static str,
}

fn mots(texte: &str) -> Ecrite {
    Ecrite {
        porte: None,
        delta: json!({"content": texte}),
        fin: "stop",
    }
}

fn appels(faits: &[(&str, Value)]) -> Ecrite {
    let appel = |(rang, (nom, arguments)): (usize, &(&str, Value))| {
        json!({"index": rang, "id": format!("call_{}", uuid::Uuid::new_v4().simple()), "type": "function",
               "function": {"name": nom, "arguments": arguments.to_string()}})
    };
    Ecrite {
        porte: None,
        delta: json!({"tool_calls": faits.iter().enumerate().map(appel).collect::<Vec<_>>()}),
        fin: "tool_calls",
    }
}

fn ecrire(chemin: impl AsRef<Path>, contenu: &str) -> Ecrite {
    appels(&[(
        "write",
        json!({"path": chemin.as_ref().to_string_lossy(), "content": contenu}),
    )])
}

impl Ecrite {
    fn derriere(self, porte: &'static str) -> Self {
        Ecrite {
            porte: Some(porte),
            ..self
        }
    }
}

#[derive(Default)]
struct FauxModele {
    /// Ses réponses à la conversation, et celles à ses sous-agents.
    reponses: Mutex<VecDeque<Ecrite>>,
    aux_sous_agents: Mutex<VecDeque<Ecrite>>,
    ouvertes: Mutex<HashSet<&'static str>>,
    /// Les demandes reçues, dans l'ordre.
    recus: Mutex<Vec<Value>>,
}

impl FauxModele {
    fn ouvrir(&self, porte: &'static str) {
        self.ouvertes.lock().unwrap().insert(porte);
    }

    fn repondre(&self, prise: &mut TcpStream) {
        let Some(demande) = recevoir(prise) else { return };
        let messages = demande["messages"].as_array().cloned().unwrap_or_default();
        let premier = messages.iter().find(|un| un["role"] == "user");
        let sous_agent = premier
            .and_then(|un| un["content"].as_str())
            .is_some_and(|dit| dit.starts_with("You are a subagent"));
        let outils = demande["tools"].as_array().is_some_and(|outils| !outils.is_empty());
        let (genre, corps) = if messages.is_empty() {
            ("application/json", json!({"data": [{"id": "essai"}]}).to_string())
        } else {
            // Ce qu'Axolithe demande pour lui-même (un titre, un souvenir) n'a pas d'outil, et ne prend la réponse de personne.
            let ecrite = match (outils, sous_agent) {
                (false, _) => None,
                (true, true) => self.aux_sous_agents.lock().unwrap().pop_front(),
                (true, false) => self.reponses.lock().unwrap().pop_front(),
            };
            if outils {
                self.recus.lock().unwrap().push(demande);
            }
            let ecrite = ecrite.unwrap_or_else(|| mots("Voilà."));
            let depuis = std::time::Instant::now();
            while ecrite
                .porte
                .is_some_and(|porte| !self.ouvertes.lock().unwrap().contains(porte))
            {
                if depuis.elapsed() > AU_PLUS {
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            let choix = json!({"choices": [{"index": 0, "delta": ecrite.delta, "finish_reason": ecrite.fin}]});
            ("text/event-stream", format!("data: {choix}\n\ndata: [DONE]\n\n"))
        };
        let texte = format!(
            "HTTP/1.1 200 X\r\nContent-Type: {genre}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corps}",
            corps.len()
        );
        let _ = prise.write_all(texte.as_bytes());
    }
}

struct Banc {
    lance: Lance,
    modele: Arc<FauxModele>,
    /// La clé de son service, telle que les Autorisations la règlent.
    fournisseur: String,
    donnees: PathBuf,
    _dossiers: [axolithe_essais::Dossier; 2],
}

impl Banc {
    async fn new(reponses: Vec<Ecrite>) -> Self {
        let [donnees, public] = [0; 2].map(|_| axolithe_essais::dossier().unwrap());
        fs::write(public.path().join("index.html"), "<!doctype html>").unwrap();
        let modele = Arc::new(FauxModele::default());
        modele.reponses.lock().unwrap().extend(reponses);
        let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
        let adresse = format!("http://{}/v1", ecoute.local_addr().unwrap());
        let sien = modele.clone();
        std::thread::spawn(move || {
            for prise in ecoute.incoming() {
                let (mut prise, modele) = (prise.unwrap(), sien.clone());
                std::thread::spawn(move || modele.repondre(&mut prise));
            }
        });
        let mut banc = Banc {
            lance: lancer(Options {
                port: 0,
                dossiers: Dossiers::depuis(donnees.path().to_path_buf(), None, public.path().to_path_buf()),
                coffre: ChoixCoffre::Memoire,
                controle: Default::default(),
            })
            .await
            .unwrap(),
            modele,
            fournisseur: String::new(),
            donnees: donnees.path().to_path_buf(),
            _dossiers: [donnees, public],
        };
        let connexion = json!({ "preset": "custom", "name": "Essai", "baseUrl": adresse, "model": "essai", "key": "", "contextSize": 131_072 });
        let gardee = banc.poster("/api/remote/save", connexion).await;
        banc.poster("/api/remote/select", json!({ "id": gardee["saved"]["id"] }))
            .await;
        let connues = banc.lire("/api/remote").await;
        banc.fournisseur = connues["connections"][0]["fournisseur"].as_str().unwrap().to_string();
        banc
    }

    async fn demander(&self, ligne: &str, corps: Value) -> (u16, Value) {
        let (port, jeton) = (self.lance.adresse.port(), self.lance.etat.jeton.clone());
        let (ligne, corps) = (ligne.to_string(), corps.to_string());
        let texte = tokio::task::spawn_blocking(move || {
            let mut flux = TcpStream::connect(("127.0.0.1", port)).unwrap();
            flux.set_read_timeout(Some(AU_PLUS)).unwrap();
            let demande = format!(
                "{ligne} HTTP/1.1\r\nConnection: close\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {jeton}\r\n\
                 Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{corps}",
                corps.len()
            );
            flux.write_all(demande.as_bytes()).unwrap();
            let mut texte = String::new();
            flux.read_to_string(&mut texte).unwrap();
            texte
        })
        .await
        .unwrap();
        let (tete, corps) = texte.split_once("\r\n\r\n").unwrap();
        let statut = tete.split(' ').nth(1).unwrap().parse().unwrap();
        (statut, serde_json::from_str(corps).unwrap_or(Value::Null))
    }

    async fn poster(&self, chemin: &str, corps: Value) -> Value {
        let (statut, dit) = self.demander(&format!("POST {chemin}"), corps).await;
        assert!(statut < 300, "{chemin} : {statut} {dit}");
        dit
    }

    async fn lire(&self, chemin: &str) -> Value {
        self.demander(&format!("GET {chemin}"), json!({})).await.1
    }

    /// Les dossiers qu'Axolithe a faits de lui-même, dans ses données.
    fn travaux(&self) -> Vec<String> {
        let mut noms: Vec<String> = fs::read_dir(self.donnees.join("travaux"))
            .into_iter()
            .flatten()
            .map(|entree| entree.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        noms.sort();
        noms
    }

    /// Un message part ; son tour.
    async fn envoyer(&self, conversation: &str, projet: &str, dit: &str) -> String {
        let message =
            json!({ "conversationId": conversation, "project": projet, "message": { "role": "user", "content": dit } });
        let vue = self.poster("/api/tours", message).await;
        vue["id"].as_str().unwrap_or_default().to_string()
    }

    /// Le dossier du projet ou, hors d'un projet, celui de la conversation `UNE`.
    async fn choisir(&self, projet: &str, dossier: Option<&Path>) -> Value {
        self.choisir_dans(UNE, projet, dossier).await
    }

    async fn choisir_dans(&self, conversation: &str, projet: &str, dossier: Option<&Path>) -> Value {
        let chemin = dossier.map(|dossier| dossier.to_string_lossy().into_owned());
        let choix = json!({"project": projet, "conversation": conversation, "path": chemin});
        self.poster("/api/agent/workspace", choix).await
    }

    /// Le projet où est cette conversation.
    async fn projet_de(&self, conversation: &str) -> Value {
        let liste = self.lire("/api/history").await;
        let une = |une: &&Value| une["id"] == conversation;
        liste["conversations"].as_array().unwrap().iter().find(une).unwrap()["projectId"].clone()
    }

    async fn regler(&self, niveau: &str) {
        self.poster(
            "/api/agent/settings",
            json!({"fournisseur": self.fournisseur, "niveau": niveau}),
        )
        .await;
    }

    async fn repondre(&self, tour: &str, question: &Value, choix: &str) {
        let accord = json!({"accord": {"id": question["id"], "choix": choix}});
        self.poster(&format!("/api/tours/{tour}/reponse"), accord).await;
    }

    async fn attendre_le_modele(&self, combien: usize) {
        attendre_que("la demande au modèle", async || {
            let recus = self.modele.recus.lock().unwrap().len();
            if recus >= combien { Ok(()) } else { Err(json!(recus)) }
        })
        .await;
    }

    /// Sa question suivante, autre que `avant`.
    async fn question(&self, tour: &str, avant: Option<&Value>) -> Value {
        attendre_que("une question", async || {
            let vue = self.lire(&format!("/api/tours/{tour}")).await;
            let attente = &vue["attente"];
            if attente["id"].is_string() && avant.is_none_or(|avant| avant["id"] != attente["id"]) {
                Ok(attente.clone())
            } else {
                Err(vue)
            }
        })
        .await
    }

    /// Le tour finit sans plus rien demander : la question qu'il poserait est dite.
    async fn finir(&self, tour: &str) -> Value {
        let fini = attendre_que("la fin sans question", async || {
            let vue = self.lire(&format!("/api/tours/{tour}")).await;
            if ["fini", "interrompu", "echec"].contains(&vue["etat"].as_str().unwrap_or_default()) {
                Ok(vue)
            } else {
                Err(vue)
            }
        })
        .await;
        assert_eq!(fini["etat"], "fini", "{fini}");
        fini
    }

    /// Le message système de la demande `rang`.
    fn consignes(&self, rang: usize) -> String {
        let recus = self.modele.recus.lock().unwrap();
        recus[rang]["messages"][0]["content"].as_str().unwrap().to_string()
    }

    fn dernier_resultat(&self, rang: usize) -> String {
        let recus = self.modele.recus.lock().unwrap();
        let messages = recus[rang]["messages"].as_array().unwrap();
        let rendu = messages.iter().rfind(|message| message["role"] == "tool").unwrap();
        rendu["content"].as_str().unwrap().to_string()
    }
}

fn lu(dossier: &Path, fichier: &str) -> String {
    fs::read_to_string(dossier.join(fichier)).unwrap_or_else(|cause| format!("{fichier} : {cause}"))
}

fn dossier() -> axolithe_essais::Dossier {
    axolithe_essais::dossier().unwrap()
}

/// Le dossier choisi pendant qu'Axolithe écrit sa réponse : ses gestes suivants s'y font, sans rien demander, et aucun dossier ne se
/// fait dans ses données.
#[tokio::test(flavor = "multi_thread")]
async fn un_dossier_choisi_pendant_la_reponse_est_aussitot_celui_ou_elle_travaille() {
    let banc = Banc::new(vec![
        ecrire("compteur/compter.py", "print(1)").derriere("choisi"),
        ecrire("compteur/AGENTS.md", "# Compteur"),
        mots("C'est fait."),
    ])
    .await;
    let choisi = dossier();
    let tour = banc.envoyer(UNE, "inbox", "Compte les mots.").await;
    banc.attendre_le_modele(1).await;
    banc.choisir("inbox", Some(choisi.path())).await;
    banc.modele.ouvrir("choisi");
    banc.finir(&tour).await;
    assert_eq!(lu(choisi.path(), "compteur/compter.py"), "print(1)");
    assert_eq!(lu(choisi.path(), "compteur/AGENTS.md"), "# Compteur");
    assert_eq!(banc.travaux(), [""; 0]);
    // Le modèle le lit dès sa réponse suivante, avec les mots d'un message neuf.
    let ligne = format!("- Working directory: {}\n", choisi.path().display());
    assert!(!banc.consignes(0).contains(&ligne));
    assert!(banc.consignes(1).contains(&ligne), "{}", banc.consignes(1));
    assert!(!banc.consignes(1).contains("one folder per piece of work"));
}

/// La fenêtre où choisir le dossier d'un projet s'ouvre aussi pendant qu'Axolithe répond. (Un départ illisible l'arrête juste avant :
/// aucune fenêtre ne s'ouvre ici.) Celle d'un modèle attend toujours la fin.
#[tokio::test(flavor = "multi_thread")]
async fn le_dossier_d_un_projet_se_choisit_pendant_une_reponse() {
    let banc = Banc::new(vec![mots("Voilà.").derriere("fin")]).await;
    let tour = banc.envoyer(UNE, "inbox", "Bonjour.").await;
    banc.attendre_le_modele(1).await;
    let choisir = async |genre: &str| {
        let demande = json!({"kind": genre, "initialPath": 3});
        banc.demander("POST /api/files/choose", demande).await.1["code"].clone()
    };
    assert_eq!(choisir("project").await, "chemin-initial-invalide");
    assert_eq!(choisir("directory").await, "arretez-le-modele");
    banc.modele.ouvrir("fin");
    banc.finir(&tour).await;
}

/// Un projet dont le dossier a disparu entre deux messages : le banc, son projet, le dossier (qui reste à remettre), et le tour qui attend.
async fn sans_son_dossier(reponses: Vec<Ecrite>) -> (Banc, String, axolithe_essais::Dossier, String, Value) {
    let banc = Banc::new(reponses).await;
    let fait = banc.poster("/api/projects/save", json!({"name": "Recettes"})).await;
    let projet = fait["project"]["id"].as_str().unwrap().to_string();
    let ici = dossier();
    let sien = ici.path().join("Recettes");
    fs::create_dir(&sien).unwrap();
    banc.choisir(&projet, Some(&sien)).await;
    fs::rename(&sien, ici.path().join("Recettes 2026")).unwrap();
    let tour = banc.envoyer(UNE, &projet, "Range mes recettes.").await;
    let question = banc.question(&tour, None).await;
    assert_eq!(
        (&question["kind"], &question["nom"], &question["encore"]),
        (&json!("dossier"), &json!("Recettes"), &json!(false)),
        "{question}"
    );
    assert!(question["chemin"].as_str().unwrap().ends_with("Recettes"), "{question}");
    // Rien n'est encore demandé au modèle.
    assert!(banc.modele.recus.lock().unwrap().is_empty());
    (banc, projet, ici, tour, question)
}

/// Renommé, supprimé, disque débranché : le message attend. Le dossier revenu, « Réessayer » le fait partir, tel quel.
#[tokio::test(flavor = "multi_thread")]
async fn un_dossier_introuvable_fait_attendre_le_message_jusqu_a_ce_qu_il_revienne() {
    let (banc, _, ici, tour, question) = sans_son_dossier(vec![ecrire("ete.md", "melon"), mots("Fait.")]).await;
    banc.repondre(&tour, &question, "retry").await;
    let encore = banc.question(&tour, Some(&question)).await;
    assert_eq!((&encore["kind"], &encore["encore"]), (&json!("dossier"), &json!(true)));
    fs::rename(ici.path().join("Recettes 2026"), ici.path().join("Recettes")).unwrap();
    banc.repondre(&tour, &encore, "retry").await;
    banc.finir(&tour).await;
    assert_eq!(lu(&ici.path().join("Recettes"), "ete.md"), "melon");
}

/// … un autre dossier choisi, par la question ou par la puce, le fait partir aussi.
#[tokio::test(flavor = "multi_thread")]
async fn un_autre_dossier_choisi_repond_au_dossier_introuvable() {
    let (banc, projet, ici, tour, _) = sans_son_dossier(vec![ecrire("ete.md", "melon"), mots("Fait.")]).await;
    let neuf = ici.path().join("Recettes 2026");
    banc.choisir(&projet, Some(&neuf)).await;
    banc.finir(&tour).await;
    assert_eq!(lu(&neuf, "ete.md"), "melon");
    assert!(!ici.path().join("Recettes").exists());
}

/// … « Répondre sans fichiers » : il répond, sans ses outils ; le message suivant attend de nouveau.
#[tokio::test(flavor = "multi_thread")]
async fn repondre_sans_fichiers_ne_vaut_que_pour_ce_message() {
    let (banc, projet, _ici, tour, question) = sans_son_dossier(Vec::new()).await;
    banc.repondre(&tour, &question, "deny").await;
    let fini = banc.finir(&tour).await;
    assert_eq!(fini["texte"], "Voilà.");
    let suivant = banc.envoyer(UNE, &projet, "Et l'hiver ?").await;
    assert_eq!(banc.question(&suivant, None).await["kind"], "dossier");
}

/// Il disparaît pendant la réponse : le modèle lit l'erreur du système, rien n'est refait à sa place, et la question se pose avant sa
/// réponse suivante.
#[tokio::test(flavor = "multi_thread")]
async fn un_dossier_disparu_pendant_la_reponse_n_est_pas_refait() {
    let banc = Banc::new(vec![
        ecrire("ete.md", "melon"),
        ecrire("hiver.md", "potiron").derriere("disparu"),
        ecrire("hiver.md", "potiron"),
        mots("Fait."),
    ])
    .await;
    let ici = dossier();
    let (sien, ailleurs) = (ici.path().join("Recettes"), ici.path().join("Ailleurs"));
    fs::create_dir(&sien).unwrap();
    banc.choisir("inbox", Some(&sien)).await;
    let tour = banc.envoyer(UNE, "inbox", "Range.").await;
    banc.attendre_le_modele(2).await;
    fs::rename(&sien, &ailleurs).unwrap();
    banc.modele.ouvrir("disparu");
    let question = banc.question(&tour, None).await;
    assert_eq!(question["kind"], "dossier");
    assert!(!sien.exists());
    fs::rename(&ailleurs, &sien).unwrap();
    banc.repondre(&tour, &question, "retry").await;
    banc.finir(&tour).await;
    let dit = banc.dernier_resultat(2);
    assert!(dit.contains("Unable to write hiver.md"), "{dit}");
    assert_eq!(lu(&sien, "hiver.md"), "potiron");
}

/// Choisi pendant qu'une question est à l'écran, par la puce : la question s'en va, et ce qui l'attendait se fait dans ce dossier.
#[tokio::test(flavor = "multi_thread")]
async fn un_dossier_choisi_pendant_une_question_la_regle() {
    let choisi = dossier();
    let banc = Banc::new(vec![
        ecrire(choisi.path().join("compteur/compter.py"), "print(1)"),
        ecrire("compteur/AGENTS.md", "# Compteur"),
        mots("C'est fait."),
    ])
    .await;
    let tour = banc.envoyer(UNE, "inbox", "Compte les mots.").await;
    let question = banc.question(&tour, None).await;
    assert_eq!(question["raison"], "sans-workspace");
    banc.choisir("inbox", Some(choisi.path())).await;
    let fini = banc.finir(&tour).await;
    assert_eq!(lu(choisi.path(), "compteur/compter.py"), "print(1)");
    assert_eq!(lu(choisi.path(), "compteur/AGENTS.md"), "# Compteur");
    assert_eq!(banc.travaux(), [""; 0]);
    let genres: Vec<&Value> = fini["etapes"].as_array().unwrap().iter().map(|e| &e["genre"]).collect();
    assert_eq!(genres, ["attend", "ecrit", "ecrit"]);
}

/// « Tout autoriser », réglé pendant qu'une question est à l'écran : elle s'en va d'elle-même, dans chaque conversation. Celles d'un
/// autre fournisseur ne sont pas réglées pour autant.
#[tokio::test(flavor = "multi_thread")]
async fn tout_autoriser_regle_aussi_la_question_deja_posee() {
    let banc = Banc::new(vec![
        appels(&[("shell", json!({"command": "echo 1 > un.txt"}))]),
        appels(&[("shell", json!({"command": "echo 2 > deux.txt"}))]),
        appels(&[("shell", json!({"command": "echo 3 > trois.txt"}))]),
        mots("C'est fait."),
        mots("C'est fait."),
    ])
    .await;
    let choisi = dossier();
    banc.choisir("inbox", Some(choisi.path())).await;
    banc.choisir_dans(AUTRE, "inbox", Some(choisi.path())).await;
    let une = banc.envoyer(UNE, "inbox", "Lance.").await;
    let question = banc.question(&une, None).await;
    let autre = banc.envoyer(AUTRE, "inbox", "Lance aussi.").await;
    banc.question(&autre, None).await;
    // Un autre fournisseur : rien ne change ici, et la même question garde son identifiant.
    banc.poster(
        "/api/agent/settings",
        json!({"fournisseur": "claude", "niveau": "tout-autoriser"}),
    )
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let vue = banc.lire(&format!("/api/tours/{une}")).await;
    assert_eq!(vue["attente"], question);
    assert!(!choisi.path().join("un.txt").exists());
    banc.regler("tout-autoriser").await;
    banc.finir(&une).await;
    banc.finir(&autre).await;
    for fichier in ["un.txt", "deux.txt", "trois.txt"] {
        assert!(choisi.path().join(fichier).exists(), "{fichier}");
    }
}

/// Deux réglages gardés au même instant : aucun ne se perd.
#[tokio::test(flavor = "multi_thread")]
async fn des_niveaux_regles_ensemble_sont_tous_gardes() {
    let banc = Banc::new(Vec::new()).await;
    let regler = |rang: usize| {
        let reglage = json!({"fournisseur": format!("service:s{rang}"), "niveau": "tout-autoriser"});
        let annonce = json!({"service": format!("s{rang}"), "path": "F:\\phare"});
        let banc = &banc;
        async move {
            futures_util::future::join(
                banc.poster("/api/agent/settings", reglage),
                banc.poster("/api/agent/averti", annonce),
            )
            .await
        }
    };
    futures_util::future::join_all((0..12).map(regler)).await;
    let vue = banc.lire("/api/agent").await;
    assert_eq!(vue["niveaux"].as_object().unwrap().len(), 12, "{vue}");
    assert_eq!(vue["avertis"].as_array().unwrap().len(), 12, "{vue}");
}

/// Le dossier retiré pendant la réponse : y écrire se demande de nouveau, et elle repart des dossiers de travail d'Axolithe, où
/// écrire est libre.
#[tokio::test(flavor = "multi_thread")]
async fn un_dossier_retire_pendant_la_reponse_ne_laisse_aucun_droit() {
    let choisi = dossier();
    let banc = Banc::new(vec![
        ecrire("un.txt", "1"),
        ecrire(choisi.path().join("site/trois.txt"), "3").derriere("retiré"),
        ecrire("site/deux.txt", "2"),
        mots("C'est fait."),
    ])
    .await;
    banc.choisir("inbox", Some(choisi.path())).await;
    let tour = banc.envoyer(UNE, "inbox", "Écris.").await;
    banc.attendre_le_modele(2).await;
    assert_eq!(lu(choisi.path(), "un.txt"), "1");
    banc.choisir("inbox", None).await;
    banc.modele.ouvrir("retiré");
    let question = banc.question(&tour, None).await;
    assert_eq!(question["raison"], "sans-workspace");
    assert!(!choisi.path().join("site").exists());
    banc.repondre(&tour, &question, "deny").await;
    banc.finir(&tour).await;
    assert!(!choisi.path().join("site").exists());
    assert_eq!(lu(&banc.donnees.join("travaux"), "site/deux.txt"), "2");
}

/// Un autre dossier que le premier, dans un projet nommé : les réponses en cours de ses conversations y passent toutes, celles d'un
/// autre projet restent chez elles.
#[tokio::test(flavor = "multi_thread")]
async fn changer_de_dossier_vaut_pour_les_conversations_du_projet_seulement() {
    let banc = Banc::new(vec![
        ecrire("note.txt", "une").derriere("choisi"),
        ecrire("note.txt", "autre").derriere("choisi"),
    ])
    .await;
    let creer =
        async |nom: &str| banc.poster("/api/projects/save", json!({"name": nom})).await["project"]["id"].clone();
    let (projet, voisin) = (creer("Site").await, creer("Voisin").await);
    let (projet, voisin) = (projet.as_str().unwrap(), voisin.as_str().unwrap());
    let [avant, apres, sien] = [0; 3].map(|_| dossier());
    banc.choisir(projet, Some(avant.path())).await;
    banc.choisir(voisin, Some(sien.path())).await;
    let une = banc.envoyer(UNE, projet, "Note.").await;
    banc.attendre_le_modele(1).await;
    let autre = banc.envoyer(AUTRE, voisin, "Note.").await;
    banc.attendre_le_modele(2).await;
    banc.choisir(projet, Some(apres.path())).await;
    banc.modele.ouvrir("choisi");
    banc.finir(&une).await;
    banc.finir(&autre).await;
    assert_eq!(lu(apres.path(), "note.txt"), "une");
    assert_eq!(lu(sien.path(), "note.txt"), "autre");
    assert!(!avant.path().join("note.txt").exists());
}

/// Ce que le dossier choisi en route n'ouvre pas, à « Dans le Workspace » : ce qui se lance tout seul, un chemin entier hors de lui
/// (celui d'où la réponse travaillait compris), une commande.
#[tokio::test(flavor = "multi_thread")]
async fn le_dossier_choisi_en_route_garde_ses_protections() {
    let banc = Banc::new(Vec::new()).await;
    let ancien = banc.donnees.join("travaux/site/page.html");
    banc.modele.reponses.lock().unwrap().extend([
        ecrire(".git/hooks/pre-commit", "echo").derriere("choisi"),
        ecrire(&ancien, "<p>"),
        appels(&[("shell", json!({"command": "echo 1 > commande.txt"}))]),
        ecrire("libre.txt", "oui"),
        mots("C'est fait."),
    ]);
    let choisi = dossier();
    let tour = banc.envoyer(UNE, "inbox", "Écris.").await;
    banc.attendre_le_modele(1).await;
    banc.choisir("inbox", Some(choisi.path())).await;
    banc.modele.ouvrir("choisi");
    let mut avant = None;
    for raison in ["se-lance", "dehors", "commande"] {
        let question = banc.question(&tour, avant.as_ref()).await;
        assert_eq!(question["raison"], raison, "{question}");
        banc.repondre(&tour, &question, "deny").await;
        avant = Some(question);
    }
    banc.finir(&tour).await;
    assert_eq!(lu(choisi.path(), "libre.txt"), "oui");
    let faits: Vec<_> = fs::read_dir(choisi.path())
        .unwrap()
        .map(|entree| entree.unwrap().file_name())
        .collect();
    assert_eq!(faits, ["libre.txt"]);
    assert!(!ancien.exists());
}

/// Le dossier choisi tient les données d'Axolithe : ses conversations, leurs copies et ses journaux ne se changent pas sans vous, comme
/// sa base. Vos créations, ses travaux et vos fichiers restent libres.
#[tokio::test(flavor = "multi_thread")]
async fn les_conversations_d_axolithe_se_demandent_dans_le_dossier_choisi() {
    let a_lui = [
        "history/a/piece.txt",
        "history/a/neuf.txt",
        "journaux/axolithe.log",
        "sauvegardes/avant-1/axolithe.sqlite",
        "axolithe.sqlite.format-16.sauvegarde",
    ];
    let libres = ["travaux/site/page.html", "output/legende.txt", "a-vous.txt"];
    let ecrits = a_lui.iter().chain(&libres).map(|chemin| ecrire(chemin, "changé"));
    let deplace = json!({"moves": [{"from": "history/a", "to": "ailleurs"}]});
    let banc = Banc::new([appels(&[("move", deplace)])].into_iter().chain(ecrits).collect()).await;
    for garde in ["history/a/piece.txt", "axolithe.sqlite.format-16.sauvegarde"] {
        let garde = banc.donnees.join(garde);
        fs::create_dir_all(garde.parent().unwrap()).unwrap();
        fs::write(garde, "à vous").unwrap();
    }
    banc.choisir("inbox", Some(&banc.donnees)).await;
    let tour = banc.envoyer(UNE, "inbox", "Range.").await;
    let mut avant = None;
    for refuse in ["ailleurs"].iter().chain(&a_lui) {
        let question = banc.question(&tour, avant.as_ref()).await;
        assert!(question["detail"].as_str().unwrap().contains(refuse), "{question}");
        assert_eq!(question["raison"], "d-axolithe", "{question}");
        banc.repondre(&tour, &question, "deny").await;
        avant = Some(question);
    }
    banc.finir(&tour).await;
    assert_eq!(lu(&banc.donnees, "history/a/piece.txt"), "à vous");
    assert_eq!(lu(&banc.donnees, "axolithe.sqlite.format-16.sauvegarde"), "à vous");
    assert!(!banc.donnees.join("history/a/neuf.txt").exists());
    for libre in libres {
        assert_eq!(lu(&banc.donnees, libre), "changé");
    }
}

/// À « Toujours demander », choisir un dossier pendant la question la repose, avec sa nouvelle raison : écrire s'y demande encore. Une
/// réponse à l'ancienne ne vaut plus rien.
#[tokio::test(flavor = "multi_thread")]
async fn a_toujours_demander_le_dossier_choisi_repose_la_question() {
    // (Les travaux compris : « Toujours demander » demande, là aussi.)
    let banc = Banc::new(vec![ecrire("site/page.html", "<p>"), mots("C'est fait.")]).await;
    banc.regler("toujours-demander").await;
    let choisi = dossier();
    let tour = banc.envoyer(UNE, "inbox", "Écris.").await;
    let question = banc.question(&tour, None).await;
    assert_eq!(
        (&question["raison"], &question["lieu"], &question["unique"]),
        (&json!("niveau"), &json!("dedans"), &json!(false))
    );
    banc.choisir("inbox", Some(choisi.path())).await;
    let suivante = banc.question(&tour, Some(&question)).await;
    assert_eq!(
        (&suivante["raison"], &suivante["lieu"], suivante.get("toujours")),
        (&json!("niveau"), &json!("dedans"), None)
    );
    let ancienne = json!({"accord": {"id": question["id"], "choix": "allow"}});
    let route = format!("POST /api/tours/{tour}/reponse");
    assert_eq!(banc.demander(&route, ancienne).await.0, 409);
    assert!(!choisi.path().join("site").exists());
    banc.repondre(&tour, &suivante, "allow").await;
    let fini = banc.finir(&tour).await;
    assert_eq!(lu(choisi.path(), "site/page.html"), "<p>");
    assert_eq!(banc.travaux(), [""; 0]);
    // Une seule attente, puis l'écriture.
    let genres: Vec<&Value> = fini["etapes"].as_array().unwrap().iter().map(|e| &e["genre"]).collect();
    assert_eq!(genres, ["attend", "ecrit"]);
}

/// Refusée, une écriture le reste : choisir un dossier ensuite ne la refait pas.
#[tokio::test(flavor = "multi_thread")]
async fn une_question_refusee_le_reste_apres_le_choix_d_un_dossier() {
    let choisi = dossier();
    let banc = Banc::new(vec![
        ecrire(choisi.path().join("site/page.html"), "<p>"),
        ecrire("note.txt", "1").derriere("choisi"),
        mots("C'est fait."),
    ])
    .await;
    let tour = banc.envoyer(UNE, "inbox", "Écris.").await;
    let question = banc.question(&tour, None).await;
    banc.repondre(&tour, &question, "deny").await;
    banc.attendre_le_modele(2).await;
    assert!(
        banc.dernier_resultat(1)
            .contains("the user did not allow this write call")
    );
    banc.choisir("inbox", Some(choisi.path())).await;
    banc.modele.ouvrir("choisi");
    banc.finir(&tour).await;
    assert_eq!(lu(choisi.path(), "note.txt"), "1");
    assert!(!choisi.path().join("site").exists());
    assert_eq!(banc.travaux(), [""; 0]);
}

/// La question d'un sous-agent : le dossier choisi la règle aussi, et c'est là que lui, puis la conversation, écrivent.
#[tokio::test(flavor = "multi_thread")]
async fn le_sous_agent_qui_demandait_passe_lui_aussi_dans_le_dossier_choisi() {
    let choisi = dossier();
    let banc = Banc::new(vec![
        appels(&[(
            "task",
            json!({"description": "Faire le site", "prompt": "Écris.", "subagent_type": "general"}),
        )]),
        ecrire("site/fin.txt", "fin"),
        mots("C'est fait."),
    ])
    .await;
    banc.modele.aux_sous_agents.lock().unwrap().extend([
        ecrire(choisi.path().join("site/page.html"), "<p>"),
        ecrire("site/style.css", "p{}"),
        mots("Fait."),
    ]);
    let tour = banc.envoyer(UNE, "inbox", "Fais un site.").await;
    let question = banc.question(&tour, None).await;
    assert_eq!(question["qui"], "Faire le site");
    banc.choisir("inbox", Some(choisi.path())).await;
    banc.finir(&tour).await;
    for (fichier, contenu) in [("page.html", "<p>"), ("style.css", "p{}"), ("fin.txt", "fin")] {
        assert_eq!(lu(choisi.path(), &format!("site/{fichier}")), contenu);
    }
    assert_eq!(banc.travaux(), [""; 0]);
}

/// Passé en fond, un sous-agent pose sa question lui-même : le dossier choisi la règle aussi.
#[tokio::test(flavor = "multi_thread")]
async fn un_sous_agent_en_fond_suit_le_dossier_choisi() {
    let choisi = dossier();
    let banc = Banc::new(vec![appels(&[(
        "task",
        json!({"description": "Faire le site", "prompt": "Écris.", "subagent_type": "general"}),
    )])])
    .await;
    banc.modele.aux_sous_agents.lock().unwrap().extend([
        ecrire(choisi.path().join("site/page.html"), "<p>").derriere("en fond"),
        ecrire("site/style.css", "p{}"),
        mots("Fait."),
    ]);
    banc.envoyer(UNE, "inbox", "Fais un site.").await;
    banc.attendre_le_modele(2).await;
    banc.envoyer(UNE, "inbox", "Et sinon ?").await;
    let sien = attendre_que("le sous-agent en fond", async || {
        let tours = banc.lire("/api/tours").await;
        let en_fond = tours["tours"]
            .as_array()
            .unwrap()
            .iter()
            .find(|un| un["fond"].is_object());
        match en_fond {
            Some(lui) => Ok(lui["id"].as_str().unwrap().to_string()),
            None => Err(tours.clone()),
        }
    })
    .await;
    banc.modele.ouvrir("en fond");
    let question = banc.question(&sien, None).await;
    assert_eq!(
        (&question["qui"], &question["raison"]),
        (&json!("Faire le site"), &json!("sans-workspace"))
    );
    banc.choisir("inbox", Some(choisi.path())).await;
    banc.finir(&sien).await;
    assert_eq!(lu(choisi.path(), "site/page.html"), "<p>");
    assert_eq!(lu(choisi.path(), "site/style.css"), "p{}");
    assert_eq!(banc.travaux(), [""; 0]);
}

/// Un message écrit pendant la réponse part avant sa suite : le dossier choisi avec lui aussi.
#[tokio::test(flavor = "multi_thread")]
async fn un_message_en_attente_part_avec_le_dossier_choisi() {
    let banc = Banc::new(vec![
        appels(&[("glob", json!({"pattern": "*.md"}))]).derriere("choisi"),
        ecrire("note.txt", "1"),
        mots("C'est fait."),
    ])
    .await;
    let choisi = dossier();
    let tour = banc.envoyer(UNE, "inbox", "Note.").await;
    banc.attendre_le_modele(1).await;
    banc.choisir("inbox", Some(choisi.path())).await;
    let attend = banc
        .poster(
            "/api/tours",
            json!({"conversationId": UNE, "project": "inbox", "message": {"role": "user", "content": "Dans ce dossier-là."}}),
        )
        .await;
    assert!(attend["enAttente"].is_object(), "{attend}");
    banc.modele.ouvrir("choisi");
    banc.finir(&tour).await;
    assert_eq!(lu(choisi.path(), "note.txt"), "1");
    assert_eq!(banc.travaux(), [""; 0]);
}

/// Des lectures parties ensemble, dont une attend : le dossier choisi, elles s'y font toutes, et la question s'en va.
#[tokio::test(flavor = "multi_thread")]
async fn les_lectures_parties_ensemble_se_refont_dans_le_dossier_choisi() {
    let banc = Banc::new(vec![
        appels(&[
            ("read", json!({"path": "un.txt"})),
            ("read", json!({"path": "deux.txt"})),
        ]),
        mots("Lu."),
    ])
    .await;
    banc.regler("toujours-demander").await;
    let choisi = dossier();
    fs::write(choisi.path().join("un.txt"), "le premier").unwrap();
    fs::write(choisi.path().join("deux.txt"), "le second").unwrap();
    let tour = banc.envoyer(UNE, "inbox", "Lis.").await;
    let question = banc.question(&tour, None).await;
    assert_eq!(question["raison"], "sans-workspace");
    banc.choisir("inbox", Some(choisi.path())).await;
    banc.finir(&tour).await;
    let recus = banc.modele.recus.lock().unwrap();
    let rendus: Vec<&str> = recus[1]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|message| message["role"] == "tool")
        .map(|message| message["content"].as_str().unwrap())
        .collect();
    assert!(
        rendus[0].contains("le premier") && rendus[1].contains("le second"),
        "{rendus:?}"
    );
}

/// Ce qui était « toujours autorisé » pour ce projet et ne dit rien du dossier (un site, chercher, un autre dossier nommé) ne se
/// redemande pas après en avoir changé ; ce qui valait pour l'ancien dossier, si.
#[tokio::test(flavor = "multi_thread")]
async fn changer_de_dossier_n_oublie_que_ce_qui_valait_pour_lui() {
    let banc = Banc::new(Vec::new()).await;
    let fait = banc.poster("/api/projects/save", json!({"name": "Site"})).await;
    let projet = fait["project"]["id"].as_str().unwrap().to_string();
    let [premier, second, ailleurs] = [0; 3].map(|_| dossier());
    banc.choisir(&projet, Some(premier.path())).await;
    let du_projet = [
        Retenu::Site("docs.rs".into()),
        Retenu::Recherche,
        Retenu::Conversations,
        Retenu::EcritureDossier(ailleurs.path().to_string_lossy().into_owned()),
    ];
    let du_dossier = [
        Retenu::Commande("npm test".into()),
        Retenu::EcritureDedans,
        Retenu::EcritureDehors,
        Retenu::LecturePartout,
    ];
    let tous = [du_projet.clone().to_vec(), du_dossier.to_vec()].concat();
    let (base, ici) = (&banc.lance.etat.base, projet.clone());
    base.faire(move |connexion| {
        tous.iter()
            .try_for_each(|retenu| accords::retenir(connexion, &ici, retenu))
    })
    .await
    .unwrap();
    let vue = banc.choisir(&projet, Some(second.path())).await;
    let attendus: Vec<Value> = du_projet.iter().map(Retenu::json).collect();
    assert_eq!(vue["retenus"], json!(attendus));
}

/// « En faire un projet » emmène les conversations qui ont travaillé dans ce dossier, celle qui en a rempli deux comprise ; les autres
/// restent où elles sont. La suite se fait dans le dossier du projet.
#[tokio::test(flavor = "multi_thread")]
async fn en_faire_un_projet_emmene_les_conversations_qui_y_ont_travaille() {
    const VOISINE: &str = "aaaaaaaa-0000-4000-8000-000000000003";
    let banc = Banc::new(vec![
        ecrire("compteur/compter.py", "print(1)"),
        mots("Fait."),
        ecrire("compteur/AGENTS.md", "# Compteur"),
        ecrire("site/index.html", "<p>"),
        mots("Fait."),
        ecrire("site/AGENTS.md", "# Site"),
        mots("Fait."),
        ecrire("suite.py", "print(2)").derriere("suite"),
        mots("Fait."),
    ])
    .await;
    banc.regler("tout-autoriser").await;
    for (conversation, dit) in [
        (UNE, "Compte."),
        (AUTRE, "Compte, puis un site."),
        (VOISINE, "Un site."),
    ] {
        let tour = banc.envoyer(conversation, "inbox", dit).await;
        banc.finir(&tour).await;
    }

    let avant = banc.lire("/api/agent/travaux/conversations?folder=compteur").await;
    assert_eq!(
        avant,
        json!({"name": "Compteur", "conversations": [UNE, AUTRE], "count": 0})
    );

    let fait = banc
        .poster("/api/agent/travaux/projet", json!({"folder": "compteur"}))
        .await;
    let projet = fait["project"]["id"].as_str().unwrap();
    let emmenees: Vec<&Value> = fait["moved"].as_array().unwrap().iter().map(|une| &une["id"]).collect();
    assert_eq!(emmenees, [UNE, AUTRE]);
    assert_eq!(
        [
            banc.projet_de(UNE).await,
            banc.projet_de(AUTRE).await,
            banc.projet_de(VOISINE).await
        ],
        [projet, projet, "inbox"]
    );

    let tour = banc.envoyer(UNE, projet, "Continue.").await;
    banc.modele.ouvrir("suite");
    banc.finir(&tour).await;
    assert_eq!(lu(&banc.donnees, "travaux/compteur/suite.py"), "print(2)");
}

/// Sans dossier choisi, la page dit celui que cette conversation remplit, le dernier d'abord, et pas celui d'une autre.
#[tokio::test(flavor = "multi_thread")]
async fn la_page_dit_le_dossier_de_travail_de_chaque_conversation() {
    let banc = Banc::new(vec![
        ecrire("compteur/compter.py", "print(1)"),
        ecrire("site/index.html", "<p>"),
        mots("Fait."),
        ecrire("recettes/ete.md", "melon"),
        mots("Fait."),
    ])
    .await;
    banc.regler("tout-autoriser").await;
    let ou = async |conversation: &str| {
        let vue = banc
            .lire(&format!("/api/agent?project=inbox&conversation={conversation}"))
            .await;
        let chemin = vue["travail"].as_str().map(PathBuf::from);
        chemin.map(|chemin| chemin.file_name().unwrap().to_string_lossy().into_owned())
    };
    assert_eq!(ou(UNE).await, None);
    for (conversation, dit) in [(UNE, "Compte, puis un site."), (AUTRE, "Des recettes.")] {
        let tour = banc.envoyer(conversation, "inbox", dit).await;
        banc.finir(&tour).await;
    }
    assert_eq!(
        [ou(UNE).await, ou(AUTRE).await],
        [Some("site".into()), Some("recettes".into())]
    );
    // Il l'a perdu : celui d'avant, qui est toujours là.
    fs::remove_dir_all(banc.donnees.join("travaux/site")).unwrap();
    assert_eq!(ou(UNE).await, Some("compteur".into()));
}

/// Hors d'un projet, choisir un dossier dans une conversation ne change rien aux autres : ni à celle qui attend votre accord, ni à une
/// neuve, qui part sans dossier. Les derniers choisis sont dits, sauf celui qu'elle a déjà, et sauf ceux qui ne sont plus là.
#[tokio::test(flavor = "multi_thread")]
async fn hors_d_un_projet_chaque_conversation_a_son_dossier() {
    const NEUVE: &str = "aaaaaaaa-0000-4000-8000-000000000003";
    let [recettes, site, parti] = [0; 3].map(|_| dossier());
    let banc = Banc::new(vec![
        ecrire("note.txt", "une"),
        mots("Fait."),
        ecrire(site.path().join("note.txt"), "autre"),
        mots("Fait."),
    ])
    .await;
    let parti_la = parti.path().join("parti");
    fs::create_dir(&parti_la).unwrap();
    // Une conversation neuve, sans un message encore : son dossier l'attend.
    banc.choisir_dans(UNE, "inbox", Some(recettes.path())).await;
    banc.choisir_dans(NEUVE, "inbox", Some(&parti_la)).await;
    banc.choisir_dans(NEUVE, "inbox", None).await;
    let tour = banc.envoyer(UNE, "inbox", "Note.").await;
    banc.finir(&tour).await;
    assert_eq!(lu(recettes.path(), "note.txt"), "une");

    // L'autre n'a rien choisi : elle demande. Un dossier pris dans la première n'y répond pas ; pris dans elle, si.
    let tour = banc.envoyer(AUTRE, "inbox", "Note.").await;
    let question = banc.question(&tour, None).await;
    assert_eq!(question["raison"], "sans-workspace");
    banc.choisir_dans(UNE, "inbox", Some(site.path())).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(banc.question(&tour, None).await["id"], question["id"]);
    banc.choisir_dans(AUTRE, "inbox", Some(site.path())).await;
    banc.finir(&tour).await;
    assert_eq!(lu(site.path(), "note.txt"), "autre");

    banc.choisir_dans(UNE, "inbox", Some(recettes.path())).await;
    let vue = async |conversation: &str| {
        banc.lire(&format!("/api/agent?project=inbox&conversation={conversation}"))
            .await
    };
    let neuve = vue(NEUVE).await;
    assert_eq!(neuve["workspace"], Value::Null);
    let noms = |vue: &Value| -> Vec<PathBuf> {
        let derniers = vue["derniers"].as_array().unwrap().iter();
        derniers.map(|un| PathBuf::from(un["path"].as_str().unwrap())).collect()
    };
    let reel = |dossier: &Path| {
        let dit = dossier.canonicalize().unwrap().to_string_lossy().into_owned();
        PathBuf::from(dit.strip_prefix(r"\\?\").unwrap_or(&dit))
    };
    assert_eq!(noms(&neuve), [reel(recettes.path()), reel(site.path())]);
    assert_eq!(noms(&vue(UNE).await), [reel(site.path())]);
    // Sans dire laquelle, rien n'est choisi.
    let sans = json!({"project": "inbox", "path": site.path().to_string_lossy()});
    assert_eq!(banc.demander("POST /api/agent/workspace", sans).await.0, 400);
}

/// Depuis la puce : le dossier choisi devient celui du projet, et n'emmène que cette conversation, même si une autre l'a choisi aussi.
#[tokio::test(flavor = "multi_thread")]
async fn en_faire_un_projet_depuis_une_conversation_n_emmene_qu_elle() {
    let banc = Banc::new(vec![mots("Oui."), mots("Oui.")]).await;
    let ici = dossier();
    let choisi = ici.path().join("Recettes");
    fs::create_dir(&choisi).unwrap();
    for conversation in [UNE, AUTRE] {
        banc.choisir_dans(conversation, "inbox", Some(&choisi)).await;
        let tour = banc.envoyer(conversation, "inbox", "Bonjour.").await;
        banc.finir(&tour).await;
    }
    let fait = banc
        .poster("/api/agent/travaux/projet", json!({"conversation": UNE}))
        .await;
    let projet = fait["project"]["id"].as_str().unwrap();
    assert_eq!(fait["project"]["name"], "Recettes");
    assert_eq!(
        [banc.projet_de(UNE).await, banc.projet_de(AUTRE).await],
        [projet, "inbox"]
    );
    let vue = banc
        .lire(&format!("/api/agent?project={projet}&conversation={UNE}"))
        .await;
    assert_eq!(vue["workspace"]["name"], "Recettes");
    // Revenue hors du projet, elle repart sans dossier ; l'autre a toujours le sien.
    banc.poster("/api/projects/move", json!({"id": UNE, "projectId": "inbox"}))
        .await;
    let ou = async |conversation: &str| {
        let vue = banc
            .lire(&format!("/api/agent?project=inbox&conversation={conversation}"))
            .await;
        vue["workspace"]["name"].clone()
    };
    assert_eq!([ou(UNE).await, ou(AUTRE).await], [Value::Null, json!("Recettes")]);
    // Sans dossier, ni travail : rien dont faire un projet.
    let rien = banc
        .demander("POST /api/agent/travaux/projet", json!({"conversation": UNE}))
        .await;
    assert_eq!(rien.0, 404, "{}", rien.1);
}

/// « Ne plus rien demander », depuis la question : elle dit pour quel fournisseur, le régler y répond, et rien ne se retient. « Redemander »
/// lui rend le niveau qu'il avait ; sans niveau d'avant, son défaut.
#[tokio::test(flavor = "multi_thread")]
async fn ne_plus_rien_demander_regle_la_question_et_redemander_revient_au_niveau_d_avant() {
    let shell = |commande: &str| appels(&[("shell", json!({"command": commande}))]);
    let banc = Banc::new(vec![
        shell("echo 1 > un.txt"),
        mots("Fait."),
        shell("echo 2 > deux.txt"),
        mots("Fait."),
    ])
    .await;
    let choisi = dossier();
    banc.choisir("inbox", Some(choisi.path())).await;
    let regler = async |plus: Value| {
        let mut corps = json!({"project": "inbox", "conversation": UNE, "fournisseur": banc.fournisseur});
        corps.as_object_mut().unwrap().extend(plus.as_object().unwrap().clone());
        let vue = banc.poster("/api/agent/settings", corps).await;
        assert_eq!(vue["fournisseur"]["cle"], json!(banc.fournisseur));
        vue["niveaux"].get(&banc.fournisseur).cloned()
    };
    regler(json!({"niveau": "toujours-demander"})).await;
    let tour = banc.envoyer(UNE, "inbox", "Lance.").await;
    let question = banc.question(&tour, None).await;
    assert_eq!(question["fournisseur"], json!(banc.fournisseur));
    // … et d'où il travaille, dans cette conversation-là.
    let nom = choisi.path().file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(question["choisi"], json!(nom));
    assert_eq!(
        regler(json!({"niveau": "tout-autoriser"})).await,
        Some(json!("tout-autoriser"))
    );
    let fini = banc.finir(&tour).await;
    assert!(choisi.path().join("un.txt").exists(), "{fini}");
    let retenus = banc.lire(&format!("/api/agent?project=inbox&conversation={UNE}")).await["retenus"].clone();
    assert_eq!(retenus, json!([]));
    // Réglé une seconde fois, le niveau d'avant est toujours celui d'avant.
    regler(json!({"niveau": "tout-autoriser"})).await;
    assert_eq!(
        regler(json!({"redemander": true})).await,
        Some(json!("toujours-demander"))
    );
    let tour = banc.envoyer(UNE, "inbox", "Encore.").await;
    let question = banc.question(&tour, None).await;
    banc.repondre(&tour, &question, "deny").await;
    banc.finir(&tour).await;
    assert_eq!(regler(json!({"redemander": true})).await, None);
    regler(json!({"niveau": "tout-autoriser"})).await;
    assert_eq!(regler(json!({"redemander": true})).await, None);
    // Les deux à la fois, ou une page d'avant qui dirait « toujours » : refusés.
    let deux = json!({"fournisseur": banc.fournisseur, "niveau": "workspace", "redemander": true});
    assert_eq!(banc.demander("POST /api/agent/settings", deux).await.0, 400);
}

/// Tant qu'une conversation qu'il emmènerait n'a pas fini, rien ne se fait : ni projet, ni déplacement.
#[tokio::test(flavor = "multi_thread")]
async fn en_faire_un_projet_attend_la_fin_de_la_conversation_qui_y_travaille() {
    let banc = Banc::new(vec![
        ecrire("compteur/compter.py", "print(1)"),
        mots("Fait.").derriere("fin"),
    ])
    .await;
    banc.regler("tout-autoriser").await;
    let tour = banc.envoyer(UNE, "inbox", "Compte.").await;
    banc.attendre_le_modele(2).await;
    let demande = json!({"folder": "compteur"});
    let (statut, dit) = banc.demander("POST /api/agent/travaux/projet", demande.clone()).await;
    assert_eq!((statut, &dit["code"]), (409, &json!("operation-en-cours")), "{dit}");
    assert_eq!(
        banc.lire("/api/projects").await["projects"].as_array().unwrap().len(),
        1
    );
    banc.modele.ouvrir("fin");
    banc.finir(&tour).await;
    let fait = banc.poster("/api/agent/travaux/projet", demande).await;
    assert_eq!(fait["moved"][0]["id"], UNE);
}

/// Ce qu'un accord « tout l'ordinateur » ouvrait (Léo, 28/12) : sans dossier choisi, un script s'écrit dans les travaux sans rien
/// demander, puis un fichier d'ailleurs se demande, chacun le sien.
#[tokio::test(flavor = "multi_thread")]
async fn sans_dossier_choisi_seuls_les_travaux_s_ecrivent_sans_demander() {
    let documents = dossier();
    fs::write(documents.path().join("lettre.txt"), "à vous").unwrap();
    let banc = Banc::new(Vec::new()).await;
    let travaux = banc.donnees.join("travaux");
    let lettre = documents.path().join("lettre.txt");
    let renomme = json!({"moves": [{"from": "script", "to": "rangé"}]});
    let sortie = json!({"moves": [{"from": "rangé", "to": documents.path().join("sorti").to_string_lossy()}]});
    banc.modele.reponses.lock().unwrap().extend([
        ecrire("script/compter.py", "print(1)"),
        // Renommé dans les travaux : libre aussi.
        appels(&[("move", renomme)]),
        ecrire(&lettre, "changée"),
        ecrire(documents.path().join("neuf.txt"), "neuf"),
        appels(&[("move", sortie)]),
        mots("C'est fait."),
    ]);
    let tour = banc.envoyer(UNE, "inbox", "Compte les mots.").await;
    let mut avant = None;
    for refuse in ["lettre.txt", "neuf.txt", "sorti"] {
        let question = banc.question(&tour, avant.as_ref()).await;
        assert_eq!(
            (&question["raison"], &question["unique"]),
            (&json!("sans-workspace"), &json!(false)),
            "{question}"
        );
        if question["rangement"].is_null() {
            assert_eq!(question["lieu"], "dehors", "{question}");
        }
        assert!(question.to_string().contains(refuse), "{refuse} : {question}");
        // Dès la première, le script est écrit et son dossier renommé, sans une question.
        assert_eq!(lu(&travaux, "rangé/compter.py"), "print(1)");
        banc.repondre(&tour, &question, "deny").await;
        avant = Some(question);
    }
    banc.finir(&tour).await;
    assert_eq!(lu(documents.path(), "lettre.txt"), "à vous");
    assert!(!documents.path().join("neuf.txt").exists());
    assert!(!documents.path().join("sorti").exists());
    let retenus = banc.lire(&format!("/api/agent?project=inbox&conversation={UNE}")).await["retenus"].clone();
    assert_eq!(retenus, json!([]));
}

/// Un projet qui a un nom et pas de dossier : « Autoriser » vaut pour le projet, la deuxième écriture ne redemande pas.
#[tokio::test(flavor = "multi_thread")]
async fn un_projet_sans_dossier_ne_demande_qu_une_fois_pour_ecrire() {
    let documents = dossier();
    let banc = Banc::new(vec![
        ecrire(documents.path().join("une.txt"), "1"),
        ecrire(documents.path().join("deux.txt"), "2"),
        mots("C'est fait."),
    ])
    .await;
    let fait = banc.poster("/api/projects/save", json!({"name": "Site"})).await;
    let projet = fait["project"]["id"].as_str().unwrap().to_string();
    let tour = banc.envoyer(UNE, &projet, "Écris.").await;
    let question = banc.question(&tour, None).await;
    assert_eq!(
        (&question["raison"], &question["lieu"], &question["unique"]),
        (&json!("sans-workspace"), &json!("partout"), &json!(true)),
        "{question}"
    );
    banc.repondre(&tour, &question, "allow").await;
    // Finie sans une autre question.
    banc.finir(&tour).await;
    assert_eq!(
        (lu(documents.path(), "une.txt"), lu(documents.path(), "deux.txt")),
        ("1".into(), "2".into())
    );
}
