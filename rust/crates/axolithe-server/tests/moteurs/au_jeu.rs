//! Un jeu qui n'existe pas demande la carte : elle lui est rendue quand plus rien ne s'en sert, et l'utilisateur retrouve tout.

use axolithe_machine::besoin::{Programme, Vue};
use axolithe_server::Guet;

use super::*;

const GIO: u64 = 1024 * 1024 * 1024;
const PATIENCE: Duration = Duration::from_secs(20);

/// Un jeu à l'étroit sur une carte dont nos moteurs (le chat, les créations, la dictée, la voix) tiennent tant de Go.
fn jeu(moteurs: [u64; 4]) -> Vue {
    Vue::Programme(Programme {
        dessine: 90.0,
        autres: 3.0,
        tenu: 6 * GIO,
        libre: GIO,
        moteurs: moteurs.map(|tenu| tenu * GIO).to_vec(),
        ..Programme::default()
    })
}

/// Un guet dont les instants se donnent en secondes.
struct Partie<'a> {
    lance: &'a Lance,
    guet: Guet,
    debut: Instant,
}

impl Partie<'_> {
    fn new(lance: &Lance) -> Partie<'_> {
        Partie {
            lance,
            guet: Guet::new(PATIENCE),
            debut: Instant::now(),
        }
    }

    async fn voir(&mut self, secondes: u64, vue: &Vue) -> bool {
        let instant = self.debut + Duration::from_secs(secondes);
        self.guet.voir(&self.lance.etat, vue, instant).await
    }
}

/// Un message parti dans `conversation` : son tour, et ce qu'il est devenu une fois dans l'état `voulu`.
async fn parler(lance: &Lance, conversation: &str, mots: &str, voulu: &str) -> Value {
    let message =
        json!({ "conversationId": conversation, "thinking": false, "message": { "role": "user", "content": mots } });
    let parti = demander(lance, "POST", "/api/tours", &message.to_string()).await;
    assert_eq!(parti.statut, 202, "{}", parti.texte());
    suivre(lance, parti.json()["id"].as_str().unwrap(), voulu).await
}

async fn suivre(lance: &Lance, tour: &str, voulu: &str) -> Value {
    attendre_que(&format!("le tour {voulu}"), async || {
        let vue = demander(lance, "GET", &format!("/api/tours/{tour}"), "").await.json();
        if vue["etat"] == voulu { Ok(vue) } else { Err(vue) }
    })
    .await
}

fn lignes(dossier: &Path, nom: &str) -> Vec<Value> {
    let journal = std::fs::read_to_string(dossier.join(nom)).unwrap_or_default();
    journal
        .lines()
        .map(|ligne| serde_json::from_str(ligne).unwrap())
        .collect()
}

/// Ce que le modèle a gardé et repris de ses conversations.
fn gardees(dossier: &Path) -> Vec<Value> {
    let notes = lignes(dossier, "slots.jsonl")
        .into_iter()
        .filter(|note| note["action"] != "erase");
    notes.map(|note| json!([note["action"], note["place"]])).collect()
}

async fn ouvert(nom: &str) -> (Lieu, Lance, PathBuf) {
    let lieu = Lieu::new(nom);
    let lance = lieu.lancer().await;
    let plus = json!({ "gabarit": { "pense": true }, "jetons": 5000 });
    let dossier = chat_a_places(&lieu, &lance, true, plus).await;
    sans_la_memoire(&lance).await;
    ouvrir_avec(&lance, 8000.0).await;
    (lieu, lance, dossier)
}

/// Rien de ce qui travaille ne s'arrête ; un modèle posé ailleurs reste ; rouvert pendant la partie, il n'est pas rangé de nouveau ;
/// une autre partie, si. La conversation revient du disque.
pub async fn un_jeu_a_la_carte_quand_plus_rien_ne_travaille() {
    let (_lieu, lance, dossier) = ouvert("jeu").await;
    let ici = "aaaaaaaa-0000-4000-8000-000000000001";
    parler(&lance, ici, "Bonjour.", "fini").await;
    // Ce que le modèle lit d'avance pour toutes a sa place dans la file, comme le reste.
    let au_repos = async || {
        attendre_que("plus rien ne travaille", async || {
            let vue = lance.etat.file.vue();
            if vue.is_empty() {
                Ok(())
            } else {
                Err(format!("{vue:?}"))
            }
        })
        .await;
    };
    au_repos().await;
    let etat_du_chat = async || etat(&lance).await["state"].clone();
    let mut partie = Partie::new(&lance);
    assert!(!partie.voir(0, &jeu([16, 0, 0, 0])).await, "un instant ne suffit pas");
    // N'importe quel travail de la file, même un que personne ici ne nomme.
    let travail = Demande::new(Genre::ImportSon, &[], false);
    let travail = lance.etat.file.prendre(travail, Politique::SiLibre).await.unwrap();
    assert!(!partie.voir(20, &jeu([16, 0, 0, 0])).await);
    drop(travail);
    let creation = lance.etat.eveil.garder();
    assert!(
        !partie.voir(21, &jeu([16, 0, 0, 0])).await,
        "une création partira seule"
    );
    drop(creation);
    assert!(
        !partie.voir(22, &jeu([0, 0, 0, 0])).await,
        "le modèle est sur l'autre carte"
    );
    assert_eq!(etat_du_chat().await, "ready");
    assert!(etat(&lance).await["cardGiven"].is_null());

    let mut partie = Partie::new(&lance);
    partie.voir(0, &jeu([16, 0, 0, 0])).await;
    assert!(partie.voir(20, &jeu([16, 0, 0, 0])).await);
    assert_eq!(etat_du_chat().await, "stopped");
    assert!(vivants(&dossier).is_empty());
    assert!(
        etat(&lance).await["cardGiven"]
            .as_str()
            .unwrap()
            .contains("La carte est rendue")
    );

    // Il écrit : le modèle revient, sa conversation avec lui, et reste pendant qu'il s'en sert.
    parler(&lance, ici, "Et ensuite ?", "fini").await;
    assert_eq!(gardees(&dossier), [json!(["save", 0]), json!(["restore", 0])]);
    assert!(etat(&lance).await["cardGiven"].is_null());
    au_repos().await;
    assert!(!partie.voir(200, &jeu([16, 0, 0, 0])).await);
    assert_eq!(etat_du_chat().await, "ready");
    // La partie finie, puis une autre.
    for (secondes, vue) in [(210, Vue::Personne), (230, Vue::Personne), (240, jeu([16, 0, 0, 0]))] {
        assert!(!partie.voir(secondes, &vue).await);
    }
    assert!(partie.voir(260, &jeu([16, 0, 0, 0])).await);
    // Le jeu fermé ne rouvre rien.
    partie.voir(300, &Vue::Personne).await;
    partie.voir(330, &Vue::Personne).await;
    assert_eq!(etat_du_chat().await, "stopped");
    arreter(lance).await;
}

/// Un agent qui attend l'utilisateur ne garde pas la carte : sa réponse donnée après la partie, la suite est celle qu'elle aurait été
/// sans jeu.
pub async fn un_agent_qui_attend_rend_la_carte_et_reprend() {
    let (_lieu, lance, dossier) = ouvert("agent").await;
    let mut suites = Vec::new();
    for (conversation, joue) in [
        ("aaaaaaaa-0000-4000-8000-000000000001", false),
        ("aaaaaaaa-0000-4000-8000-000000000002", true),
    ] {
        let vue = parler(&lance, conversation, "question", "attente").await;
        let (tour, demande) = (vue["id"].as_str().unwrap(), vue["attente"]["id"].clone());
        if joue {
            attendre_que("plus rien ne travaille", async || {
                let vue = lance.etat.file.vue();
                if vue.is_empty() {
                    Ok(())
                } else {
                    Err(format!("{vue:?}"))
                }
            })
            .await;
            let mut partie = Partie::new(&lance);
            partie.voir(0, &jeu([16, 0, 0, 0])).await;
            assert!(partie.voir(20, &jeu([16, 0, 0, 0])).await);
            assert_eq!(etat(&lance).await["state"], "stopped");
            assert_eq!(suivre(&lance, tour, "attente").await["attente"]["id"], demande);
        }
        let reponse = json!({ "questions": { "id": demande, "reponses": [{ "choix": [1] }] } });
        let recue = demander(
            &lance,
            "POST",
            &format!("/api/tours/{tour}/reponse"),
            &reponse.to_string(),
        )
        .await;
        assert!(recue.statut < 300, "{}", recue.texte());
        let fini = suivre(&lance, tour, "fini").await;
        // Ce que le modèle a lu pour l'écrire : les mêmes messages, la réponse comprise.
        let lue = lignes(&dossier, "demandes.jsonl").into_iter().rfind(|demande| {
            let messages = demande["messages"].as_array().unwrap();
            messages.last().unwrap()["role"] == "tool"
        });
        let messages = lue.unwrap()["messages"].as_array().unwrap()[1..].to_vec();
        suites.push((fini["texte"].clone(), messages));
    }
    assert_eq!(suites[0], suites[1]);
    assert_eq!(gardees(&dossier).len(), 2, "gardée, puis reprise");
    arreter(lance).await;
}
