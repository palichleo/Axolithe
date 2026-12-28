//! Ce qui a attendu 30 jours dans les corbeilles des conversations et des prises, effacé pour de bon.

use super::*;

/// Une conversation qui a attendu 30 jours effacée pour de bon ; `purger`, après la dernière, finit hors de la base. Rien si elle n'y
/// est plus. Une à la fois : effacer tout un historique prend des minutes, et la base sert à tout le reste.
pub fn purger_une(
    connexion: &mut Connection,
    session: &Session,
    dossiers: &Dossiers<'_>,
    id: &str,
) -> Result<Option<Suites>, Probleme> {
    let pourquoi = Pourquoi {
        raison: conversations::EXPIREE,
        evenement: "purgée",
        onglet: "",
    };
    effacer_sans_vider(connexion, session, dossiers, id, &pourquoi)
}

/// Ce qui a attendu 30 jours dans les corbeilles (conversations et prises) effacé pour de bon, les copies de la base aussi
/// vieilles aussi ; puis ce que Windows tenait au passage d'avant. Combien, et ce qui en reste à faire.
pub fn purger(
    connexion: &mut Connection,
    session: &Session,
    dossiers: &Dossiers<'_>,
    maintenant_ms: i64,
    occupe: bool,
) -> Result<(usize, Suites), Probleme> {
    let mut purgees = 0;
    let mut suites = Suites::default();
    for id in conversations::expirees(connexion, maintenant_ms)? {
        match purger_une(connexion, session, dossiers, &id) {
            Ok(Some(siennes)) => {
                purgees += 1;
                suites.ajouter(siennes);
            }
            Ok(None) => {}
            Err(erreur) => tracing::warn!("purge d'une conversation : {erreur}"),
        }
    }
    for entree in prises::corbeille(connexion, None)? {
        let depuis = entree["deletedAt"].as_str().and_then(crate::instants::ms);
        if depuis.is_some_and(|depuis| maintenant_ms - depuis > conversations::CORBEILLE_MS) {
            match effacer_prise(
                connexion,
                session,
                dossiers,
                entree.get("conversationId"),
                entree.get("id"),
                occupe,
            ) {
                Ok(Some(origines)) => {
                    purgees += 1;
                    suites.origines.extend(origines);
                }
                Ok(None) => {}
                Err(erreur) => tracing::warn!("purge d'une prise : {erreur}"),
            }
        }
    }
    souvenirs::gestes::purger(connexion, maintenant_ms)?;
    effacement::effacer_les_vieilles(connexion, maintenant_ms);
    vider(connexion, session, dossiers, occupe);
    Ok((purgees, suites))
}
