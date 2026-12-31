use super::*;
use crate::accord::{Accord, Demande, Refus};
use crate::{Boite, Workspace};
use axolithe_core::Annulation;
use std::sync::{Arc, Mutex};

fn deux(phrase: &str, choix: &[&str]) -> Value {
    json!({"question": phrase, "options": choix.iter().map(|mot| json!({"label": mot})).collect::<Vec<_>>()})
}

fn refus(questions: Value) -> String {
    Questions::lire(&json!({ "questions": questions })).unwrap_err().0
}

/// Quelqu'un répond : ce qu'on lui montre, et ses réponses.
struct Repond {
    dites: Value,
    montrees: Mutex<Vec<Value>>,
}

impl Accord for Repond {
    fn demander<'a>(&'a self, _: &'a Demande) -> BoxFuture<'a, bool> {
        Box::pin(async { false })
    }
    fn interroger<'a>(&'a self, questions: &'a crate::posees::Posee) -> BoxFuture<'a, Option<Value>> {
        let montree = questions.json("q1", None);
        let lues = reponses(&montree, &self.dites);
        self.montrees.lock().unwrap().push(montree);
        Box::pin(async move { lues })
    }
}

async fn appeler(accord: &dyn Accord, arguments: Value) -> crate::Sortie {
    let dossier = axolithe_essais::dossier().unwrap();
    let boite = Boite::new(
        Arc::new(Workspace::dossier(dossier.path()).unwrap()),
        vec![Box::new(Demander::new())],
    );
    let contexte = Contexte {
        accord,
        annulation: &Annulation::new(),
        lanceur: None,
        messager: None,
        ecoute: None,
        temoin: None,
    };
    boite.appeler(NOM, &arguments.to_string(), &contexte).await.unwrap()
}

#[tokio::test]
async fn les_questions_se_montrent_telles_que_lues_et_les_reponses_sont_le_resultat_de_l_appel() {
    let accord = Repond {
        dites: json!([{"choix": [1]}, {"choix": [2, 0, 0], "ecrit": "  Et les devis. "}]),
        montrees: Mutex::default(),
    };
    let sortie = appeler(
        &accord,
        json!({"questions": [
            {"question": " Que faire des\n11 doublons ? ", "options": [
                {"label": "Garder le plus récent", "description": "L’autre va dans « Doublons »"}, "Ne pas y toucher"]},
            {"question": "Que ranger en même temps ?", "options": [{"label": "Les relevés"}, {"label": "Les contrats"}, {"label": "Les garanties"}],
             "multiple": true},
        ]}),
    )
    .await;
    assert!(!sortie.echoue, "{sortie:?}");
    assert_eq!(
        (sortie.outil.as_str(), sortie.detail.as_str()),
        (NOM, "Que faire des 11 doublons ?")
    );
    assert_eq!(
        sortie.rendu.texte(),
        r#"{"answers":[{"question":"Que faire des 11 doublons ?","chosen":["Ne pas y toucher"]},{"question":"Que ranger en même temps ?","chosen":["Les relevés","Les garanties"],"written":"Et les devis."}]}"#
    );
    assert_eq!(
        accord.montrees.lock().unwrap()[0],
        json!({"kind": "questions", "id": "q1", "questions": [
            {"phrase": "Que faire des 11 doublons ?", "plusieurs": false, "choix": [
                {"mot": "Garder le plus récent", "precision": "L’autre va dans « Doublons »"}, {"mot": "Ne pas y toucher", "precision": ""}]},
            {"phrase": "Que ranger en même temps ?", "plusieurs": true, "choix": [
                {"mot": "Les relevés", "precision": ""}, {"mot": "Les contrats", "precision": ""}, {"mot": "Les garanties", "precision": ""}]},
        ]})
    );
}

#[test]
fn une_demande_mal_faite_dit_au_modele_ce_qui_ne_va_pas() {
    let bonne = || deux("Où ?", &["Ici", "Là"]);
    assert_eq!(refus(json!([])), "ask one to 4 questions at once, got 0");
    assert_eq!(
        refus(json!([bonne(), bonne(), bonne(), bonne(), bonne()])),
        "ask one to 4 questions at once, got 5"
    );
    assert_eq!(
        refus(json!([bonne(), {"options": ["a", "b"]}])),
        "questions[1].question must be a non-empty text"
    );
    assert_eq!(
        refus(json!([deux("Où ?", &["Ici"])])),
        "questions[0].options must be a list of 2 to 8 answers, got 1"
    );
    assert_eq!(
        refus(json!([{"question": "Où ?"}])),
        "questions[0].options must be a list of 2 to 8 answers, got 0"
    );
    assert_eq!(
        refus(json!([deux("Où ?", &["1", "2", "3", "4", "5", "6", "7", "8", "9"])])),
        "questions[0].options must be a list of 2 to 8 answers, got 9"
    );
    assert_eq!(
        refus(json!([deux("Où ?", &["Ici", "  "])])),
        "questions[0].options[1].label must be a non-empty text"
    );
    assert_eq!(
        refus(json!([deux("Où ?", &["Ici", " Ici "])])),
        "questions[0].options has \"Ici\" twice"
    );
    assert_eq!(
        refus(json!([deux(&"é".repeat(301), &["Ici", "Là"])])),
        "questions[0].question is too long (301 characters, at most 300)"
    );
    assert_eq!(
        Questions::lire(&json!({"questions": "Où ?"})).unwrap_err().0,
        "\"questions\" must be an array of {question, options} items"
    );
}

#[test]
fn une_reponse_qui_ne_repond_pas_a_tout_n_en_est_pas_une() {
    let montree = Questions::lire(&json!({"questions": [
        deux("Où ?", &["Ici", "Là"]),
        {"question": "Quoi ?", "options": ["Un", "Deux"], "multiple": true},
    ]}))
    .unwrap()
    .json("q1", Some("Ranger"));
    assert_eq!(montree["qui"], "Ranger");
    let lue = |dites: Value| reponses(&montree, &dites);
    let bien = json!({"choix": [0]});
    for mal in [
        json!([bien]),
        json!([bien, bien, bien]),
        json!([bien, {"choix": [], "ecrit": "  "}]),
        json!([bien, {}]),
        json!([bien, {"choix": [2]}]),
        json!([bien, {"choix": [-1]}]),
        json!([bien, {"choix": ["Un"]}]),
        // Une seule va : ni deux réponses, ni une réponse et des mots.
        json!([{"choix": [0, 1]}, bien]),
        json!([{"choix": [0], "ecrit": "Ailleurs"}, bien]),
        json!({"choix": [0]}),
        Value::Null,
    ] {
        assert_eq!(lue(mal.clone()), None, "{mal}");
    }
    assert_eq!(
        lue(json!([{"ecrit": "Ailleurs"}, {"choix": [1, 0]}])),
        Some(
            json!({"answers": [{"question": "Où ?", "written": "Ailleurs"}, {"question": "Quoi ?", "chosen": ["Un", "Deux"]}]})
        )
    );
}

#[tokio::test]
async fn sans_personne_pour_repondre_le_modele_apprend_a_decider_seul() {
    let sortie = appeler(&Refus, json!({"questions": [deux("Où ?", &["Ici", "Là"])]})).await;
    assert!(sortie.echoue);
    assert_eq!(
        sortie.rendu.texte(),
        "Error: the user cannot answer here. Decide yourself, and say what you chose."
    );
}
