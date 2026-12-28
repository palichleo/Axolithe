//! Les fichiers que lancent les extensions acceptées : y écrire se demande (`Workspace::avec_axolithe`), même dans le dossier du
//! projet. Sans cela, le modèle réécrivait un programme déjà accepté, qui repartait sans être relu.

use std::path::PathBuf;

use axolithe_core::Probleme;
use axolithe_extensions::configuration::empreinte_de;
use axolithe_store::extensions as gardees;

use super::configuration;
use crate::etat::Etat;

/// Ceux des extensions acceptées, éteintes comprises : rallumées, elles ne se relisent pas.
pub(crate) async fn fichiers(etat: &Etat) -> Result<Vec<PathBuf>, Probleme> {
    let toutes = etat.base.faire(|connexion| gardees::liste(connexion)).await?;
    let acceptees = toutes
        .iter()
        .filter(|une| une.acceptee.as_deref() == Some(empreinte_de(&une.configuration).as_str()));
    let mut fichiers = Vec::new();
    for une in acceptees {
        // Ses clés illisibles, elle ne part pas : rien de ce qu'elle nomme ne se lancera.
        let Ok(configuration) = configuration(etat, une).await else {
            continue;
        };
        let dossier = etat.extensions.dossier(&une.id.to_string());
        fichiers.extend(axolithe_extensions::fichiers_lances(&configuration, &dossier));
    }
    Ok(fichiers)
}

#[cfg(test)]
mod essais {
    use std::sync::Arc;

    use axolithe_extensions::configuration::lire;
    use axolithe_outils::Lieu;
    use axolithe_store::extensions::Extension;
    use axolithe_store::projets::INBOX;
    use serde_json::json;
    use uuid::Uuid;

    use super::*;

    #[tokio::test(flavor = "multi_thread")]
    async fn le_programme_d_une_extension_acceptee_ne_se_reecrit_pas_sans_accord() {
        let [donnees, public, projet] = [0; 3].map(|_| axolithe_essais::dossier().unwrap());
        std::fs::write(public.path().join("index.html"), "<!doctype html>").unwrap();
        let dossiers =
            axolithe_core::chemins::Dossiers::depuis(donnees.path().to_path_buf(), None, public.path().to_path_buf());
        let options = crate::Options {
            port: 0,
            dossiers,
            coffre: crate::ChoixCoffre::Memoire,
            controle: Default::default(),
        };
        let lance = crate::lancer(options).await.unwrap();
        let etat = &lance.etat;
        let script = projet.path().join("serveur.js");
        std::fs::write(&script, "// le mien").unwrap();
        let colle = json!({"mcpServers": {"a": {"command": "node", "args": [script.to_string_lossy()]}}});
        let configuration = lire(&colle.to_string()).unwrap().prises.remove(0);
        let mut extension = Extension {
            id: Uuid::new_v4(),
            nom: configuration.nom.clone(),
            configuration: configuration.json(),
            acceptee: None,
            allumee: false,
            outils: Vec::new(),
            ancienne: None,
        };
        let garder = async |extension: Extension| {
            let ecrire = move |connexion: &mut _| gardees::garder(connexion, extension);
            etat.base.faire(ecrire).await.unwrap();
        };
        // Ce qu'écrire dans ce fichier demande, pour un tour de l'agent.
        let lieu = async || {
            let memoire = Arc::default();
            let tour = crate::routes::tours::outils_d_agent::boite(
                etat,
                INBOX,
                "aaaaaaaa-0000-4000-8000-000000000001",
                &memoire,
            );
            tour.await.unwrap().unwrap().workspace.lieu_d_ecriture(&script)
        };
        garder(extension.clone()).await;
        assert_ne!(lieu().await, Lieu::SeLance);
        // Acceptée, même éteinte : rallumée, elle ne se relit pas.
        extension.acceptee = Some(configuration.empreinte());
        garder(extension).await;
        assert_eq!(lieu().await, Lieu::SeLance);
        lance.etat.arret.annuler();
        lance.fini.await.unwrap();
    }
}
