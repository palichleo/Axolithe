//! Deux messages restent dans l'ordre où ils ont été écrits, même quand le second arrive à l'instant où une réponse finit.

use super::*;

/// Le premier attendait dans la boîte ; la fin de la réponse l'en sortait avant de commencer la suivante, et un message écrit entre
/// les deux commençait la sienne sans lui : le modèle répondait d'abord au second.
#[tokio::test(flavor = "multi_thread")]
async fn un_message_ecrit_quand_la_reponse_finit_passe_apres_celui_qui_attendait() {
    for essai in 0..60 {
        let mut reponses = vec![vec![json!({"attendre": true}), texte("Un."), fin("stop")]];
        reponses.extend((0..6).map(|_| vec![texte("Suite."), fin("stop")]));
        let monde = monde(reponses);
        let vue = monde.boucle.commencer(nouveau("Premier.")).await.unwrap();
        let tour = vue["id"].as_str().unwrap().to_string();
        attendre_l_etat(&monde.boucle, &tour, "modele").await;
        let attend = monde.boucle.commencer(nouveau("Deuxième.")).await.unwrap();
        assert!(attend["enAttente"].is_object(), "{attend}");
        monde.modele.porte.notify_one();
        while monde.boucle.lire(&tour).await.unwrap()["etat"] != "fini" {
            tokio::task::yield_now().await;
        }
        monde.boucle.commencer(nouveau("Troisième.")).await.unwrap();
        // Tout s'est posé : plus rien ne tourne, et les trois messages sont dans la conversation.
        let ecrits = |gardes: &[Value]| -> Vec<String> {
            let siens = gardes.iter().filter(|m| m["role"] == "user");
            siens
                .map(|m| m["content"].as_str().unwrap_or_default().to_string())
                .collect()
        };
        let mut gardes = Vec::new();
        for _ in 0..500 {
            gardes = ecrits(&messages(&monde).await);
            if gardes.len() == 3 && !monde.boucle.pas_fini(CONVERSATION).await {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(gardes, ["Premier.", "Deuxième.", "Troisième."], "essai {essai}");
    }
}
