//! Ce que devient une ligne de la file, écrit dans la base : tout de suite, ou dès qu'elle peut de nouveau.

use axolithe_core::Probleme;
use axolithe_store::file_creations;
use serde_json::Value;

use super::{finir, prise_de, ranger_du_chat};
use crate::etat::Etat;
use crate::routes::file::chat;
use crate::routes::traces;

/// Ce qu'une ligne devient.
#[derive(Debug, Clone)]
pub(in crate::routes::file) enum Suite {
    /// Faite, arrêtée, ou plus rien à faire (son plan est fait, ou parti avec sa bobine).
    Finie,
    /// À refaire du début : son départ n'a rien laissé.
    Attend {
        essais: i64,
    },
    Echouee(String),
}

async fn poser(etat: &Etat, id: &str, suite: Suite) -> Result<(), Probleme> {
    let id = id.to_string();
    etat.base
        .faire(move |connexion| match suite {
            Suite::Finie => file_creations::finir(connexion, &id),
            Suite::Echouee(raison) => file_creations::echouer(connexion, &id, &raison),
            Suite::Attend { essais } => file_creations::attendre(connexion, &id, essais),
        })
        .await
}

/// Écrit ce que devient une ligne, et le dit aux pages ; vrai : la file avance. Faux : la base ne peut pas écrire,
/// `regler` le fera dès qu'elle pourra.
pub(super) async fn ecrire(etat: &Etat, id: &str, suite: Suite) -> bool {
    if let Err(probleme) = poser(etat, id, suite.clone()).await {
        tracing::warn!("file des créations non écrite : {probleme}");
        let mut en_retard = etat.a_creer.a_ecrire();
        en_retard.retain(|(sienne, _)| sienne != id);
        en_retard.push((id.to_string(), suite));
        return false;
    }
    crate::routes::file::dire(etat).await;
    true
}

/// Ce que des lignes sont devenues et que la base n'a pas pu écrire (le disque plein), écrit maintenant. Faux : elle ne le
/// peut toujours pas. Restée « en cours », une ligne que personne ne suit retenait la file et le Chat jusqu'au redémarrage.
pub(super) async fn regler(etat: &Etat) -> bool {
    let en_retard = etat.a_creer.a_ecrire().clone();
    for (id, suite) in en_retard {
        let sienne = id.clone();
        let lue = etat
            .base
            .faire(move |connexion| Ok(file_creations::toutes(connexion)?.into_iter().find(|l| l.id == sienne)))
            .await;
        let Ok(ligne) = lue else { return false };
        // Sa prise a pu se ranger quand même : elle est faite.
        let prise = match ligne.as_ref().and_then(|l| Some((l, l.appel.clone()?))) {
            Some((ligne, appel)) => prise_de(etat, ligne, &appel).await,
            None => None,
        };
        let faite = prise.is_some();
        let reglee = match (&ligne, prise) {
            (Some(ligne), Some(fiche)) if chat::de(ligne).is_some() => {
                ranger_du_chat(etat, ligne, &Value::Null, Some(&fiche)).await
            }
            (Some(ligne), Some(fiche)) => finir(etat, ligne, &fiche).await,
            (Some(_) | None, _) => poser(etat, &id, suite.clone()).await,
        };
        if let Err(probleme) = reglee {
            tracing::debug!("la file attend de pouvoir écrire : {probleme}");
            return false;
        }
        if let (false, Some(ligne), Suite::Echouee(raison)) = (faite, &ligne, &suite) {
            chat::echouee(etat, ligne, raison).await;
            traces::echouee(etat, ligne, raison).await;
        }
        tracing::info!("la file écrit de nouveau, une création est réglée : {id}");
        etat.a_creer.a_ecrire().retain(|(sienne, _)| *sienne != id);
        crate::routes::file::dire(etat).await;
    }
    true
}

#[cfg(test)]
mod essais {
    use axolithe_store::file_creations::{EtatDeLigne, Ligne};
    use axolithe_store::traces::Lieu;
    use serde_json::json;

    use super::super::PAS;
    use super::super::essais::{CONVERSATION, la_file, un_serveur};
    use super::*;

    /// (28/12) Le disque plein à la fin d'une création de la file : elle restait « en cours », et plus rien ne partait avant
    /// un redémarrage, ni de la file ni du Chat. La place revenue, elle est réglée et la file repart.
    #[tokio::test]
    async fn la_file_repart_des_que_la_base_peut_ecrire() {
        let (_donnees, _public, lance) = un_serveur().await;
        let etat = &lance.etat;
        etat.mises_a_jour.annoncer(true);
        let ligne = |etat: EtatDeLigne| Ligne {
            media: "image".into(),
            demande: json!({ "name": "create_image", "arguments": { "prompt": "Un phare." } }),
            etat,
            ..crate::routes::file::ligne_neuve(CONVERSATION.into(), "inbox".into(), Lieu::Studio)
        };
        let (premiere, suivante) = (ligne(EtatDeLigne::EnCours), ligne(EtatDeLigne::Attend));
        let gardees = [premiere.clone(), suivante.clone()];
        etat.base
            .faire(move |connexion| {
                for gardee in &gardees {
                    file_creations::recevoir(connexion, gardee)?;
                }
                connexion
                    .execute_batch(
                        "CREATE TRIGGER plein BEFORE UPDATE ON file_creations BEGIN SELECT RAISE(ABORT, 'plein'); END",
                    )
                    .map_err(Probleme::interne)
            })
            .await
            .unwrap();
        assert!(!ecrire(etat, &premiere.id, Suite::Echouee("Plus de place.".into())).await);
        // Dans Axolithe, c’est la file elle-même qui écrit : elle est éveillée. D’ici, elle peut dormir, vide à son lancement.
        etat.a_creer.reveiller();
        tokio::time::sleep(PAS * 2).await;
        assert_eq!(la_file(etat).await[0].etat, EtatDeLigne::EnCours, "la base n'écrit pas");
        etat.base
            .faire(|connexion| connexion.execute_batch("DROP TRIGGER plein").map_err(Probleme::interne))
            .await
            .unwrap();
        axolithe_essais::attendre_que("la première réglée", async || {
            let restent = la_file(etat).await;
            match restent.iter().find(|l| l.id == premiere.id) {
                Some(l) if l.etat == EtatDeLigne::Echec && l.erreur.as_deref() == Some("Plus de place.") => Ok(()),
                _ => Err(format!("{restent:?}")),
            }
        })
        .await;
        let id = suivante.id.clone();
        let part = etat
            .base
            .faire(move |connexion| file_creations::partir(connexion, &id, "b", None));
        assert!(part.await.unwrap(), "la suivante peut partir");
        lance.etat.arret.annuler();
        lance.fini.await.unwrap();
    }
}
