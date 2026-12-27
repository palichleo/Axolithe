//! Après une création faite, le modèle est rappelé pour la suite du travail demandé, et rien d'autre : il n'a pas vu ce qu'il a
//! créé. Les mots qu'il écrit alors ne paraissent jamais, même un instant ; ceux qui annoncent la suite viennent avec elle.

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
    let creations = Arc::new(FaussesCreations::default());
    creations.finie.store(true, Ordering::SeqCst);
    let (monde, id) = un_tour_qui_propose(creations).await;
    *monde.modele.reponses.lock().unwrap() = vec![apres];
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
