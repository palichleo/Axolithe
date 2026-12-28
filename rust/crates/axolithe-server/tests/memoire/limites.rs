//! Quand tout ne passe pas : un service qui refuse, un modèle qui n’a pas la place de tout lire.

use axolithe_store::Sql;

use super::*;

/// Un service qui refuse, ou qu'Internet coupé empêche de joindre, ne fait rien perdre : ce qui a été dit est retenu quand il répond.
#[tokio::test(flavor = "multi_thread")]
async fn un_service_qui_refuse_ne_fait_rien_perdre() {
    let banc = Banc::new().await;
    banc.vu.lock().unwrap().refuse = true;
    banc.parler(UNE, ZOE).await;
    for fois in 1..=3 {
        banc.questions(fois).await;
        // Le modèle choisi de nouveau réveille le veilleur, sans attendre.
        banc.choisir_le_modele().await;
    }
    banc.questions(4).await;
    banc.vu.lock().unwrap().refuse = false;
    banc.choisir_le_modele().await;
    assert_eq!(banc.souvenirs(1).await[0]["texte"], "S'appelle Zoé.");
    banc.fermer().await;
}

/// Plus de souvenirs que le modèle n'a de place : la page l'apprend, et seulement alors.
#[tokio::test(flavor = "multi_thread")]
async fn la_page_apprend_quand_tout_ne_tient_pas() {
    let banc = Banc::new().await;
    let remplir = async |de: usize, a: usize| {
        let ecrits = banc.lance.etat.base.faire(move |connexion| {
            for rang in de..a {
                let ligne = "INSERT INTO souvenirs (id, ou, texte, dit, le) VALUES (?1, 'partout', ?2, '', 'x')";
                let texte = format!("Aime les phares numéro {rang:02}, ceux de Bretagne surtout.");
                connexion.execute(ligne, [rang.to_string(), texte]).sql()?;
            }
            Ok(())
        });
        ecrits.await.unwrap();
    };
    remplir(0, 20).await;
    assert!(banc.lire("/api/memoire").await.get("partiel").is_none());
    remplir(20, 40).await;
    assert_eq!(banc.lire("/api/memoire").await["partiel"], true);
    banc.fermer().await;
}
