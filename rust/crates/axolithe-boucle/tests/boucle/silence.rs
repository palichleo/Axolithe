//! Après une création faite, le modèle est rappelé pour la suite du travail demandé, et rien d'autre : il n'a pas vu ce qu'il a
//! créé. Les mots qu'il écrit alors ne paraissent jamais, même un instant ; ceux qui annoncent la suite viennent avec elle. Sauf si
//! la demande en veut encore (« …puis raconte-moi une histoire »), ce qu'une question à part dit d'abord : ils se lisent alors à
//! mesure, et restent.

use super::*;

/// Ce que le fil a dit du tour depuis le début, dans l'ordre, jusqu'à ce qu'`assez` y soit.
async fn dits(monde: &Monde, assez: impl Fn(&[Value]) -> bool) -> Vec<Value> {
    let mut suite = monde.services.fil.suivre(Some(0));
    let mut dits = Vec::new();
    let tous = async {
        while !assez(&dits) {
            match suite.prochain().await {
                axolithe_core::evenements::Recu::Evenement(evenement) => dits.push(evenement.donnees.clone()),
                axolithe_core::evenements::Recu::Trou => panic!("le fil n'a pas tout gardé"),
            }
        }
    };
    tokio::time::timeout(axolithe_essais::AU_PLUS, tous)
        .await
        .expect("le fil n'a jamais tout dit");
    dits
}

fn morceaux(dits: &[Value]) -> Vec<&Value> {
    dits.iter().filter_map(|dit| dit.get("morceau")).collect()
}

/// L'image proposée est acceptée et faite ; puis le modèle répond `apres`.
async fn une_image_puis(apres: Ecrite) -> (Monde, String) {
    une_image_dont_il_reste(&[], apres).await
}

/// La même ; `reste` : ce que le modèle répond aux questions posées à part, dans l'ordre.
async fn une_image_dont_il_reste(reste: &[&str], apres: Ecrite) -> (Monde, String) {
    let creations = Arc::new(FaussesCreations::default());
    creations.finie.store(true, Ordering::SeqCst);
    let (monde, id) = un_tour_qui_propose(creations).await;
    *monde.modele.reponses.lock().unwrap() = vec![apres];
    *monde.modele.reste.lock().unwrap() = reste.iter().map(|dit| dit.to_string()).collect();
    generer(&monde, &id, PROPOSITION).await;
    (monde, id)
}

#[tokio::test(flavor = "multi_thread")]
async fn ses_mots_apres_une_creation_ne_paraissent_jamais() {
    let lit = json!({"choices": [], "prompt_progress": {"total": 900, "cache": 100, "processed": 500, "time_ms": 40}});
    let mut ecrit = texte("Voilà votre phare.");
    ecrit["timings"] = json!({"prompt_n": 800, "prompt_ms": 80, "predicted_n": 4, "predicted_ms": 50});
    let mut dernier = fin("stop");
    dernier["usage"] = json!({"prompt_tokens": 900, "completion_tokens": 4});
    let (monde, _) = une_image_puis(Ecrite::Morceaux(vec![lit.clone(), ecrit, dernier])).await;
    let dits = dits(&monde, |dits| dits.last().is_some_and(|dit| dit["etat"] == "fini")).await;
    let montre = json!(dits).to_string();
    assert!(!montre.contains("Voilà"), "{montre}");
    assert_eq!(dits.iter().filter(|dit| dit["quoi"] == "silence").count(), 1);
    // Où il en est de sa lecture et ce qu'elle a compté se disent toujours ; qu'il écrit, non.
    let morceaux = morceaux(&dits);
    assert!(morceaux.contains(&&lit), "{morceaux:?}");
    assert!(
        morceaux.iter().any(|m| m["usage"]["prompt_tokens"] == 900),
        "{morceaux:?}"
    );
    assert!(morceaux.iter().all(|m| m.get("timings").is_none()), "{morceaux:?}");
    let (gardes, _) = messages(&monde).await;
    assert_eq!(gardes.last().unwrap()["role"], "tool", "{gardes:?}");
}

/// La page qui revient pendant qu'il les écrit ne les voit pas ; « Interrompre » ne les rend pas.
#[tokio::test(flavor = "multi_thread")]
async fn ni_la_page_qui_revient_ni_un_arret_ne_les_montrent() {
    let (monde, id) = une_image_puis(Ecrite::SansFin(vec![texte("Voilà votre phare.")])).await;
    // Ils sont arrivés : le premier morceau de ce passage-là.
    let ce_passage = |dits: &[Value]| dits.iter().rposition(|dit| dit["quoi"] == "suite").map(|rang| rang + 1);
    dits(&monde, |dits| {
        ce_passage(dits).is_some_and(|rang| !morceaux(&dits[rang..]).is_empty())
    })
    .await;
    let vue = monde.boucle.lire(&id).await.unwrap();
    assert_eq!((&vue["etat"], &vue["texte"]), (&json!("modele"), &json!("")));
    monde.boucle.arreter(&id).await.unwrap();
    let fini = attendre_l_etat(&monde.boucle, &id, "interrompu").await;
    assert_eq!(fini["texte"], "", "{fini}");
    let (gardes, _) = messages(&monde).await;
    assert_eq!(gardes.last().unwrap()["role"], "tool", "{gardes:?}");
}

/// « Une image, puis une autre » : ce qu'il écrit au-dessus de la suite vient avec elle, en entier, et reste.
#[tokio::test(flavor = "multi_thread")]
async fn les_mots_qui_annoncent_la_suite_viennent_avec_elle() {
    let Ecrite::Morceaux(seconde) = suite::seconde() else {
        unreachable!()
    };
    let annonce = "Et maintenant le moulin.";
    let mut ecrits = vec![texte("Et maintenant "), texte("le moulin.")];
    ecrits.extend(seconde);
    let (monde, _) = une_image_puis(Ecrite::Morceaux(ecrits)).await;
    let attente = |dit: &&Value| dit["etat"] == "attente";
    let dits = dits(&monde, |dits| dits.iter().filter(attente).count() == 2).await;
    let rang = |quoi: &str| dits.iter().rposition(|dit| dit["quoi"] == quoi);
    let texte = rang("texte").expect("ses mots");
    assert_eq!(dits[texte]["texte"], annonce);
    assert!(Some(texte) < rang("appel"), "ses mots d'abord");
    assert!(!json!(morceaux(&dits)).to_string().contains("moulin"));
    let (gardes, _) = messages(&monde).await;
    assert!(
        gardes
            .iter()
            .any(|m| m["content"] == annonce && m["tool_calls"].is_array()),
        "{gardes:?}"
    );
}

/// Les mots qu'une page a reçus depuis la création, dans l'ordre.
fn mots_apres(dits: &[Value]) -> String {
    let depuis = dits
        .iter()
        .rposition(|dit| dit["quoi"] == "suite")
        .map_or(0, |rang| rang + 1);
    let recus = morceaux(&dits[depuis..]).into_iter();
    recus
        .filter_map(|m| m.pointer("/choices/0/delta/content")?.as_str())
        .collect()
}

/// « Fais-moi l'image d'un phare, puis raconte-moi une histoire » : la suite demandée se lit à mesure, et reste.
#[tokio::test(flavor = "multi_thread")]
async fn la_suite_demandee_se_lit_et_reste() {
    let ecrits = vec![texte("Il était "), texte("une fois un phare."), fin("stop")];
    let (monde, _) = une_image_dont_il_reste(&[r#"{"else": "a story"}"#], Ecrite::Morceaux(ecrits)).await;
    let dits = dits(&monde, |dits| dits.last().is_some_and(|dit| dit["etat"] == "fini")).await;
    assert!(dits.iter().all(|dit| dit["quoi"] != "silence"), "{dits:?}");
    assert_eq!(mots_apres(&dits), "Il était une fois un phare.");
    let (gardes, _) = messages(&monde).await;
    let dernier = gardes.last().unwrap();
    assert_eq!(
        (&dernier["role"], &dernier["content"]),
        (&json!("assistant"), &json!("Il était une fois un phare."))
    );
    // Une question, qui cite la demande ; puis le modèle apprend ce qu'il reste à faire, sans que la conversation le garde.
    let demande = gardes[0]["content"].as_str().unwrap();
    let questions = monde.modele.a_part.lock().unwrap().clone();
    assert_eq!(questions.len(), 1);
    assert!(questions[0]["messages"].to_string().contains(demande), "{questions:?}");
    let recu = monde.modele.recus.lock().unwrap().last().unwrap().clone();
    let dernier = recu["messages"].as_array().unwrap().last().unwrap().clone();
    let consigne = dernier["content"].as_str().unwrap();
    assert!(
        consigne.contains("asks for something more") && consigne.contains(demande),
        "{dernier}"
    );
    assert!(!json!(gardes).to_string().contains("asks for something more"));
}

/// Une histoire, puis une autre image : l'histoire se lit, l'image part, et la question d'après dit ce qui est déjà écrit.
#[tokio::test(flavor = "multi_thread")]
async fn ce_qui_est_deja_ecrit_ne_se_demande_plus() {
    let Ecrite::Morceaux(seconde) = suite::seconde() else {
        unreachable!()
    };
    let mut ecrits = vec![texte("Il était une fois un phare.")];
    ecrits.extend(seconde);
    let reste = [r#"{"else": "a story"}"#, r#"{"else": "nothing"}"#];
    let (monde, id) = une_image_dont_il_reste(&reste, Ecrite::Morceaux(ecrits)).await;
    let attente = |dit: &&Value| dit["etat"] == "attente";
    let dits_avant = dits(&monde, |dits| dits.iter().filter(attente).count() == 2).await;
    assert_eq!(mots_apres(&dits_avant), "Il était une fois un phare.");
    *monde.modele.reponses.lock().unwrap() = vec![Ecrite::Morceaux(vec![texte("Voilà le moulin."), fin("stop")])];
    let vue = monde.boucle.lire(&id).await.unwrap();
    let proposition = vue["attente"]["requestId"].as_str().unwrap().to_string();
    generer(&monde, &id, &proposition).await;
    attendre_l_etat(&monde.boucle, &id, "fini").await;
    let questions = monde.modele.a_part.lock().unwrap().clone();
    assert_eq!(questions.len(), 2);
    assert!(
        questions[1]["messages"]
            .to_string()
            .contains("Il était une fois un phare.")
    );
    let (gardes, _) = messages(&monde).await;
    assert_eq!(gardes.last().unwrap()["role"], "tool", "{gardes:?}");
}

/// Arrêtée au milieu, ce qui se lisait reste.
#[tokio::test(flavor = "multi_thread")]
async fn la_suite_arretee_garde_ce_qui_se_lisait() {
    let ecrite = Ecrite::SansFin(vec![texte("Il était une fois")]);
    let (monde, id) = une_image_dont_il_reste(&[r#"{"else": "a story"}"#], ecrite).await;
    dits(&monde, |dits| mots_apres(dits).contains("Il était une fois")).await;
    monde.boucle.arreter(&id).await.unwrap();
    attendre_l_etat(&monde.boucle, &id, "interrompu").await;
    let (gardes, _) = messages(&monde).await;
    let dernier = json!(gardes.last().unwrap()).to_string();
    assert!(dernier.contains("Il était une fois"), "{gardes:?}");
}
