//! Aucune attente n'est invisible : un tour que la page ne montre pas encore ne vous demande rien.

use super::*;

/// La suite d'une création (« une image, puis sa vidéo ») part sans se montrer. Le dossier choisi a disparu depuis : elle le demandait,
/// sans que rien ne montre la question, et ne se faisait jamais.
#[tokio::test(flavor = "multi_thread")]
async fn la_suite_d_une_creation_se_fait_meme_sans_le_dossier_choisi() {
    let monde = monde(vec![vec![texte("Rien à ajouter."), fin("stop")]]);
    let appel = json!({"id": "call_1", "type": "function", "function": {"name": "create_image", "arguments": "{}"}});
    let messages = json!([
        {"role": "user", "content": "Un phare, puis sa vidéo."},
        {"role": "assistant", "content": "", "tool_calls": [appel]},
        {"role": "tool", "tool_call_id": "call_1", "content": json!({"status": "success", "takes": [1]}).to_string()},
        {"role": "user", "content": "Bonjour."},
        {"role": "assistant", "content": "Bonjour."},
    ]);
    let entree = json!({"id": CONVERSATION, "messages": messages, "projectId": "inbox"});
    let ligne = axolithe_store::tours::Ligne {
        id: "b0000000-3f2a-4b1c-8d7e-9a0b1c2d3e4f".into(),
        conversation: CONVERSATION.into(),
        etat: "fini".into(),
        cree_le: axolithe_store::instants::maintenant(),
        modifie_le: String::new(),
        en_cours: None,
        json: json!({"projet": "inbox", "demande": {}, "compteurs": axolithe_boucle::tour::Compteurs::default(), "suiteDue": "call_1"}),
    };
    let dossier = monde.services.historique_dossier.clone();
    let garder = move |connexion: &mut _| {
        let options = axolithe_store::conversations::Options::default();
        axolithe_store::conversations::enregistrer(connexion, &dossier, entree.as_object().unwrap(), &options)?;
        axolithe_store::tours::ecrire(connexion, &ligne)
    };
    monde.services.base.faire(garder).await.unwrap();
    let ici = axolithe_essais::dossier().unwrap();
    let sien = ici.path().join("Recettes");
    std::fs::create_dir(&sien).unwrap();
    choisir_en_route(&monde, &sien).await;
    std::fs::remove_dir(&sien).unwrap();

    monde.boucle.enchainer(CONVERSATION.into(), None).await;
    for _ in 0..500 {
        if !monde.modele.recus.lock().unwrap().is_empty() && !monde.boucle.pas_fini(CONVERSATION).await {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(
        monde.modele.recus.lock().unwrap().len(),
        1,
        "la suite n'est jamais partie"
    );
    assert!(
        !monde.boucle.pas_fini(CONVERSATION).await,
        "la suite attend une réponse que personne ne peut donner"
    );
}
