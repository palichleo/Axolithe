use axolithe_core::chemins::Dossiers;
use axolithe_core::file::{Acces, Demande, Genre, Lieu, Politique};
use axolithe_essais::attendre_que;

use super::*;
use crate::serveur::{ChoixCoffre, Options, lancer};

/// Axolithe ouvert des semaines : ses bobines mises de côté partent au même passage que le reste des corbeilles, sans attendre
/// un lancement.
#[tokio::test]
async fn les_bobines_de_la_corbeille_partent_avec_le_reste() {
    let (donnees, public) = (axolithe_essais::dossier().unwrap(), axolithe_essais::dossier().unwrap());
    std::fs::write(public.path().join("index.html"), "<!doctype html>").unwrap();
    let lance = lancer(Options {
        port: 0,
        dossiers: Dossiers::depuis(donnees.path().to_path_buf(), None, public.path().to_path_buf()),
        coffre: ChoixCoffre::Memoire,
        controle: Default::default(),
    })
    .await
    .unwrap();
    let etat = &lance.etat;
    let maintenant = axolithe_store::instants::maintenant();
    let mut ids = Vec::new();
    for nom in ["Ancienne", "Récente"] {
        let id = uuid::Uuid::new_v4().to_string();
        let vide = bobines::modele::nouvelle(nom, "16:9", &id, &maintenant).unwrap();
        bobines::enregistrer(&etat.base, &Value::Object(vide), false)
            .await
            .unwrap();
        bobines::retirer(&etat.base, &id).await.unwrap();
        ids.push(id);
    }
    let ancienne = ids[0].clone();
    etat.base
        .faire(move |connexion| {
            let requete = "UPDATE bobines SET corbeille_le = '2020-01-01T00:00:00.000Z' WHERE id = ?1";
            connexion.execute(requete, [ancienne]).sql()
        })
        .await
        .unwrap();
    passer_les_corbeilles(etat).await;
    let restent = bobines::a_la_corbeille(&etat.base).await.unwrap();
    let restent: Vec<&str> = restent.iter().filter_map(|une| une["id"].as_str()).collect();
    assert_eq!(restent, [ids[1].as_str()]);
    lance.etat.arret.annuler();
    lance.fini.await.unwrap();
}

/// Un historique vidé il y a plus de 30 jours : Axolithe s'ouvre sans attendre qu'il soit effacé, puis l'efface.
#[tokio::test]
async fn axolithe_s_ouvre_avant_de_vider_ses_corbeilles() {
    let (donnees, public) = (axolithe_essais::dossier().unwrap(), axolithe_essais::dossier().unwrap());
    std::fs::write(public.path().join("index.html"), "<!doctype html>").unwrap();
    let ouvrir = || {
        lancer(Options {
            port: 0,
            dossiers: Dossiers::depuis(donnees.path().to_path_buf(), None, public.path().to_path_buf()),
            coffre: ChoixCoffre::Memoire,
            controle: Default::default(),
        })
    };
    // Ce bloc : le premier Axolithe rend le dossier des données avant que le second l'ouvre.
    {
        let lance = ouvrir().await.unwrap();
        let historique = lance.etat.dossiers.historique.clone();
        lance
            .etat
            .base
            .faire(move |connexion| {
                for rang in 1..=3 {
                    let id = format!("{rang:08}-3333-4333-8333-333333333333");
                    let entree =
                        json!({"id": id, "projectId": "inbox", "messages": [{"role": "user", "content": "Bonjour"}]});
                    let options = conversations::Options::default();
                    conversations::enregistrer(connexion, &historique, entree.as_object().unwrap(), &options)?;
                }
                let jeter = "UPDATE conversations SET corbeille_le = '2020-01-01T00:00:00.000Z' WHERE id < '00000003'";
                connexion.execute(jeter, []).sql()
            })
            .await
            .unwrap();
        lance.etat.arret.annuler();
        lance.fini.await.unwrap();
    }

    let lance = ouvrir().await.unwrap();
    // Un modèle se charge, comme souvent à l'ouverture : le premier passage a lieu quand même.
    let chargement = Demande::new(Genre::ChargementModeleChat, &[(Lieu::ModeleChat, Acces::Seul)], false);
    let chargement = lance.etat.file.prendre(chargement, Politique::Attendre).await.unwrap();
    let combien = async || -> i64 {
        let compte = "SELECT COUNT(*) FROM conversations";
        let base = &lance.etat.base;
        let lu = base.faire(move |connexion| connexion.query_row(compte, [], |ligne| ligne.get(0)).sql());
        lu.await.unwrap()
    };
    assert_eq!(combien().await, 3);
    attendre_que(
        "les deux conversations effacées une fois Axolithe ouvert",
        async || match combien().await {
            1 => Ok(()),
            autre => Err(autre),
        },
    )
    .await;
    drop(chargement);
    lance.etat.arret.annuler();
    lance.fini.await.unwrap();
}
