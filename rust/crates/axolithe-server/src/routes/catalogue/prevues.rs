//! Ce que le chat tient pour acquis du moteur des créations avant qu'il soit prêt : sa liste d'outils ne bouge pas avec lui.

use axolithe_engines::python::MoteurPython;
use axolithe_engines::python::etat::EtatMoteur;
use axolithe_models::familles::Familles;
use axolithe_models::workflows::catalogue::Capacites;
use serde_json::{Value, json};

use super::capacites;
use crate::etat::Etat;

/// Les mêmes, pour qui va créer : un moteur préparé, qu'on vérifie, arrêté ou qui démarre, démarre avec la création. Ce qu'il fera se
/// dit donc comme s'il était prêt ; sinon la liste des outils du chat change quand il l'est, et le modèle relit toute la conversation.
pub(super) fn capacites_pour_creer(etat: &Etat, active: bool) -> Capacites {
    prevues_du_moteur(&etat.moteur_python, active, &etat.catalogue.familles).unwrap_or_else(|| capacites(etat, active))
}

/// Ce que le chat tient pour acquis de ce moteur ; rien : ce que le moteur dit lui-même.
fn prevues_du_moteur(moteur: &MoteurPython, active: bool, familles: &Familles) -> Option<Capacites> {
    let peut = active && moteur.impossible().is_none() && !moteur.pas_encore_prepare();
    let actuel = moteur.etat();
    peut.then(|| prevues(actuel.state, actuel.capabilities, familles))
        .flatten()
}

/// Ce que saura faire un moteur qui n'a plus qu'à démarrer : ce qu'il a déjà dit de chaque famille, sinon toutes. Rien pour les autres.
fn prevues(etat: EtatMoteur, mut dites: Capacites, familles: &Familles) -> Option<Capacites> {
    match etat {
        EtatMoteur::Stopped | EtatMoteur::Starting | EtatMoteur::Stopping | EtatMoteur::Installing => {}
        EtatMoteur::Ready | EtatMoteur::Unavailable => return None,
    }
    for (nom, manifeste) in &familles.manifestes {
        if !dites.contains_key(nom) {
            let media = manifeste.get("mediaType").cloned().unwrap_or(Value::Null);
            dites.insert(nom.clone(), json!({ "ready": true, "mediaType": media, "reason": "" }));
        }
    }
    Some(dites)
}

#[cfg(test)]
mod essais {
    use std::sync::Arc;

    use axolithe_core::file::File;
    use axolithe_engines::python::OptionsMoteurPython;
    use axolithe_engines::python::environnement::{
        EtatPreparation, OptionsEnvironnement, Os, Sortie, Systeme, VERSION_UV,
    };
    use futures_util::FutureExt;
    use serde_json::Map;

    use super::*;

    /// À chaque ouverture le moteur est vérifié, et un moment « il s'installe » : les modèles installés restent offerts,
    /// la même liste qu'arrêté.
    #[tokio::test]
    async fn pendant_que_le_moteur_se_prepare_ses_modeles_restent_offerts() {
        let dossier = tempfile::tempdir().unwrap();
        let runtime = dossier.path().join("donnees").join("runtime");
        // uv déjà là ; « uv sync » n'a pas fini tant qu'on ne le lâche pas.
        std::fs::create_dir_all(runtime.join("uv").join(VERSION_UV)).unwrap();
        std::fs::write(runtime.join("uv").join(VERSION_UV).join("uv"), "uv des essais").unwrap();
        // Linux : rien à demander à Windows.
        let systeme = Systeme {
            os: Os::Linux,
            x64: true,
        };
        let lache = Arc::new(tokio::sync::Notify::new());
        let mut environnement = OptionsEnvironnement::new(dossier.path().to_path_buf(), runtime);
        environnement.systeme = systeme;
        environnement.executeur = {
            let lache = lache.clone();
            Arc::new(move |appel| {
                let lache = lache.clone();
                async move {
                    if appel.arguments.first().is_some_and(|a| a == "sync") {
                        lache.notified().await;
                    }
                    Ok(Sortie::default())
                }
                .boxed()
            })
        };
        let mut options = OptionsMoteurPython::new(
            dossier.path().to_path_buf(),
            dossier.path().join("donnees"),
            dossier.path().join("sorties"),
        );
        options.systeme = systeme;
        options.environnement = Some(environnement);
        let moteur = MoteurPython::new(options, File::new());
        let familles = Familles {
            manifestes: Map::from_iter([("krea2".to_string(), json!({ "mediaType": "image" }))]),
            ..Familles::default()
        };

        let preparation = tokio::spawn(moteur.environnement().assurer(true));
        axolithe_essais::attendre_que("la préparation en cours", async || {
            let etat = moteur.environnement().statut().state;
            if etat == EtatPreparation::Installing {
                Ok(())
            } else {
                Err(format!("{etat:?}"))
            }
        })
        .await;
        assert_eq!(moteur.etat().state, EtatMoteur::Installing);
        let dites = prevues_du_moteur(&moteur, true, &familles);
        assert_eq!(dites, prevues(EtatMoteur::Stopped, Map::new(), &familles));
        assert_eq!(dites.unwrap()["krea2"]["ready"], json!(true));
        // La génération coupée : ce que le moteur dit lui-même.
        assert!(prevues_du_moteur(&moteur, false, &familles).is_none());
        lache.notify_one();
        preparation.await.unwrap().unwrap();
    }

    /// Du lancement à la première création, le chat lit la même liste : le moteur arrêté, qui démarre, puis prêt.
    #[test]
    fn un_moteur_qui_n_a_plus_qu_a_demarrer_fait_deja_ce_qu_il_fera() {
        let familles = Familles {
            manifestes: Map::from_iter([
                ("krea2".to_string(), json!({ "mediaType": "image" })),
                ("ltx25".to_string(), json!({ "mediaType": "video" })),
            ]),
            ..Familles::default()
        };
        let pret = json!({ "ready": true, "mediaType": "image", "reason": "" });
        for etat in [
            EtatMoteur::Stopped,
            EtatMoteur::Starting,
            EtatMoteur::Stopping,
            EtatMoteur::Installing,
        ] {
            let dites = prevues(etat, Map::new(), &familles).unwrap();
            assert_eq!(dites.len(), 2);
            assert_eq!(dites["krea2"], pret);
            assert_eq!(dites["ltx25"]["ready"], json!(true));
        }
        // Ce qu'il a déjà dit ne pas savoir faire reste dit.
        let sans = json!({ "ready": false, "mediaType": "video", "reason": "Il manque une bibliothèque." });
        let connues = Map::from_iter([("ltx25".to_string(), sans.clone())]);
        let dites = prevues(EtatMoteur::Stopped, connues, &familles).unwrap();
        assert_eq!((&dites["krea2"], &dites["ltx25"]), (&pret, &sans));
        // Prêt, il le dit lui-même ; en panne, il ne fait rien.
        for etat in [EtatMoteur::Ready, EtatMoteur::Unavailable] {
            assert!(prevues(etat, Map::new(), &familles).is_none());
        }
    }
}
