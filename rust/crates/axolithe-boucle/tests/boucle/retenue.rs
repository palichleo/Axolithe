//! Une création demandée va prendre la carte du modèle : d'ici la fin du tour, ce que personne n'attend (un titre, un souvenir) ne le
//! fait pas travailler. À un modèle qui n'a qu'une place, cette question pousserait la conversation, relue ensuite en entier.

use axolithe_core::file::{Demande as Place, Genre, Politique, Rang, Refus};

use super::*;

/// Un souvenir demande sa place au modèle ; la prendrait-il maintenant ?
async fn un_souvenir_passe(monde: &Monde) -> bool {
    let demande = Place::new(Genre::Memoire, &[(Lieu::ModeleChat, Acces::Parmi(1))], true).de_rang(Rang::Fond);
    match monde.services.file.prendre(demande, Politique::SiLibre).await {
        Ok(_) => true,
        Err(Refus::Occupe { .. }) => false,
        Err(refus) => panic!("{refus:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn un_souvenir_attend_la_fin_du_tour_qui_cree() {
    let creations = Arc::new(FaussesCreations::default());
    let (monde, id) = un_tour_qui_propose(creations.clone()).await;
    assert!(!un_souvenir_passe(&monde).await, "elle attend « Générer »");
    generer(&monde, &id, PROPOSITION).await;
    creations.attendre_qu_elle_soit_suivie().await;
    assert!(!un_souvenir_passe(&monde).await, "elle se fait");
    creations.finie.store(true, Ordering::SeqCst);
    attendre_l_etat(&monde.boucle, &id, "fini").await;
    attendre_que("le souvenir passe", async || {
        if un_souvenir_passe(&monde).await {
            Ok(())
        } else {
            Err("retenu")
        }
    })
    .await;
}

/// Le modèle répond pendant qu'elle se fait (sur une autre carte, ou en ligne) : elle ne lui prend rien, rien n'attend.
#[tokio::test(flavor = "multi_thread")]
async fn il_passe_quand_elle_ne_prend_pas_la_carte_du_modele() {
    for distant in [false, true] {
        let monde = monde_avec(
            axolithe_essais::dossier().unwrap(),
            vec![Ecrite::Morceaux(vec![
                appel("create_image", &json!({"prompt": PROMPT})),
                fin("tool_calls"),
            ])],
            livres(),
            Arc::new(FaussesCreations::default()),
        );
        monde.modele.ouvert.store(!distant, Ordering::SeqCst);
        monde.modele.distant.store(distant, Ordering::SeqCst);
        let vue = monde.boucle.commencer(nouveau("Fais-moi un phare.")).await.unwrap();
        attendre_l_etat(&monde.boucle, vue["id"].as_str().unwrap(), "attente").await;
        assert!(un_souvenir_passe(&monde).await, "en ligne : {distant}");
    }
}
