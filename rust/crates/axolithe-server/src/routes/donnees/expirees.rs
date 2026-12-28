//! Les conversations qui ont attendu 30 jours dans la corbeille, effacées l’une après l’autre : la base est rendue entre deux, et
//! Axolithe répond.

use axolithe_store::{conversations, corbeille};

use super::lieux;
use crate::etat::Etat;

pub(super) async fn effacer(etat: &Etat) -> corbeille::Suites {
    let mut suites = corbeille::Suites::default();
    let vieilles = |connexion: &mut _| conversations::expirees(connexion, axolithe_store::instants::maintenant_ms());
    let vieilles = etat.base.faire(vieilles).await.unwrap_or_default();
    for id in vieilles {
        if etat.arret.est_annulee() {
            break;
        }
        let session = etat.session.clone();
        let (historique, sorties, donnees) = lieux(etat);
        let une = move |connexion: &mut _| {
            let dossiers = corbeille::Dossiers {
                historique: &historique,
                sorties: &sorties,
                donnees: &donnees,
            };
            corbeille::purger_une(connexion, &session, &dossiers, &id)
        };
        match etat.base.faire(une).await {
            Ok(siennes) => suites.ajouter(siennes.unwrap_or_default()),
            Err(erreur) => tracing::warn!("purge d'une conversation : {erreur}"),
        }
        // (La base n'est pas donnée dans l'ordre des demandes : ce court repos laisse passer celle qui l'attend.)
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    suites
}
