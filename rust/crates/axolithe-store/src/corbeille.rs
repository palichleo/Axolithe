//! Les corbeilles, ce qui traverse plusieurs fiches : une conversation ou une prise effacée pour de bon ne laisse
//! rien (« Il faut pas une seule trace de ce qui a été supprimé ») ; ce qui a attendu 30 jours part une fois Axolithe ouvert, les
//! souvenirs oubliés aussi (`purge`) ;
//! un projet supprimé envoie tout ce qui est à lui dans « Sans projet ».
//!
//! Chaque effacement est une transaction : la ligne, les prises, leurs numéros gardés seuls, leurs vignettes, et
//! leurs fichiers mis dans la file des effacements ; puis la file est vidée hors de la transaction (`effacement::finir`,
//! `vider`).

use std::path::Path;

use axolithe_core::{Code, Probleme};
use rusqlite::Connection;
use serde_json::{Map, Value, json};

mod purge;

pub use purge::{purger, purger_une};

use crate::copies::Geste;
use crate::effacement::{self, Bilan, Lieux};
use crate::prises::{self, Partie, Session};
use crate::{Sql, conversations, dossiers, journal, projets, souvenirs, tours, vignettes};

/// Ce qui part avec des prises effacées pour de bon et vit dans un autre domaine : les références tirées de leurs
/// images (« Première image · PRISE 12 »), dont l'origine commence par ces préfixes (`references::retirer_par_origines`,
/// appelé par le serveur après la transaction, comme l'ancien `eraseAround`).
pub fn origines(conversation: &str, parties: &[Partie]) -> Vec<String> {
    parties
        .iter()
        .map(|partie| format!("take/{conversation}/{}/{}/", partie.creation, partie.rang))
        .collect()
}

/// Où vivent les fichiers que les corbeilles touchent.
pub struct Dossiers<'a> {
    pub historique: &'a Path,
    pub sorties: &'a Path,
    pub donnees: &'a Path,
}

impl Dossiers<'_> {
    fn lieux(&self) -> Lieux<'_> {
        Lieux {
            sorties: self.sorties,
            donnees: self.donnees,
        }
    }
}

/// Les fichiers des sorties à effacer : ceux du moteur seulement, jamais d'un ComfyUI d'avant.
fn fichiers(parties: &[Partie]) -> Vec<crate::medias::Source> {
    parties
        .iter()
        .filter(|partie| partie.native)
        .filter_map(|partie| partie.source.clone())
        .collect()
}

fn autour(
    connexion: &Connection,
    dossiers: &Dossiers<'_>,
    conversation: &str,
    parties: &[Partie],
) -> Result<(), Probleme> {
    for partie in parties {
        let oubli = vignettes::Oubli::Sortie(
            conversation.to_string(),
            partie.creation.clone(),
            u32::try_from(partie.rang).unwrap_or(u32::MAX),
        );
        vignettes::oublier_dans(connexion, dossiers.donnees, &oubli)?;
    }
    Ok(())
}

/// Pourquoi une conversation est effacée, pour le journal : par l'utilisateur (`user`, « effacée »), ou après ses
/// 30 jours (`trente-jours`, « purgée »), et l'onglet qui l'a demandé.
pub struct Pourquoi<'a> {
    pub raison: &'a str,
    pub evenement: &'a str,
    pub onglet: &'a str,
}

/// Ce qu'un effacement laisse à faire hors de la base.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Suites {
    /// Les origines des références à retirer avec ses prises (`origines`).
    pub origines: Vec<String>,
    /// Les conversations effacées, et celles qui en citaient une et ne la citent plus.
    pub effacees: Vec<String>,
    pub touchees: Vec<String>,
}

/// Une conversation de la corbeille effacée pour de bon, avec tout ce qui est à elle. Rien si elle n'y était plus.
pub fn effacer_conversation(
    connexion: &mut Connection,
    session: &Session,
    dossiers: &Dossiers<'_>,
    id: &str,
    pourquoi: &Pourquoi<'_>,
    occupe: bool,
) -> Result<Option<Suites>, Probleme> {
    let suites = effacer_sans_vider(connexion, session, dossiers, id, pourquoi)?;
    if suites.is_some() {
        vider(connexion, session, dossiers, occupe);
    }
    Ok(suites)
}

/// La même, ce qui est à faire hors de la base laissé à `vider`.
fn effacer_sans_vider(
    connexion: &mut Connection,
    session: &Session,
    dossiers: &Dossiers<'_>,
    id: &str,
    pourquoi: &Pourquoi<'_>,
) -> Result<Option<Suites>, Probleme> {
    let transaction = connexion.transaction().sql()?;
    let effacee = conversations::effacer(&transaction, id, pourquoi.raison, pourquoi.evenement, pourquoi.onglet)?;
    let Some(effacee) = effacee else {
        return Ok(None);
    };
    let parties = prises::effacer_conversation(&transaction, id, &effacee.projet)?;
    effacement::retenir(&transaction, &fichiers(&parties))?;
    autour(&transaction, dossiers, id, &parties)?;
    vignettes::oublier_dans(
        &transaction,
        dossiers.donnees,
        &vignettes::Oubli::Conversation(id.to_string()),
    )?;
    transaction.commit().sql()?;
    session.oublier_conversation(id);
    Ok(Some(Suites {
        origines: origines(id, &parties),
        effacees: vec![id.to_owned()],
        touchees: effacee.touchees,
    }))
}

/// La même conversation effacée d'une copie de la base (`copies`), qu'elle y soit à la corbeille ou non. `vide` : un dossier sans
/// rien d'elle ; ses fichiers sont partis avec celle de la base.
pub(crate) fn effacer_d_une_copie(
    copie: &mut Connection,
    vide: &Path,
    id: &str,
    par_l_utilisateur: bool,
) -> Result<(), Probleme> {
    copie
        .execute(
            "UPDATE conversations SET corbeille_le = ?2 WHERE id = ?1 AND corbeille_le IS NULL",
            rusqlite::params![id, crate::instants::maintenant()],
        )
        .sql()?;
    let dossiers = Dossiers {
        historique: vide,
        sorties: vide,
        donnees: vide,
    };
    let pourquoi = Pourquoi {
        raison: if par_l_utilisateur {
            "user"
        } else {
            conversations::EXPIREE
        },
        evenement: "effacée",
        onglet: "",
    };
    effacer_sans_vider(copie, &Session::default(), &dossiers, id, &pourquoi).map(|_| ())
}

/// Une prise de la corbeille des prises effacée pour de bon, avec son fichier. Rien si elle n'y était plus ;
/// sinon les origines des références à retirer avec elle.
pub fn effacer_prise(
    connexion: &mut Connection,
    session: &Session,
    dossiers: &Dossiers<'_>,
    conversation: Option<&Value>,
    lot: Option<&Value>,
    occupe: bool,
) -> Result<Option<Vec<String>>, Probleme> {
    let entree = prises::entree(connexion, conversation, lot)?;
    let conversation = entree["conversationId"].as_str().unwrap_or_default().to_string();
    let lot = entree["id"].as_str().unwrap_or_default().to_string();
    let transaction = connexion.transaction().sql()?;
    let Some((_, parties)) = prises::effacer_entree(&transaction, &conversation, &lot)? else {
        return Ok(None);
    };
    effacement::retenir(&transaction, &fichiers(&parties))?;
    let partie = parties.first().map(|partie| Geste::Prise {
        conversation: conversation.clone(),
        creation: partie.creation.clone(),
        rangs: parties.iter().map(|partie| partie.rang).collect(),
    });
    effacement::pour_de_bon(&transaction, partie)?;
    autour(&transaction, dossiers, &conversation, &parties)?;
    transaction.commit().sql()?;
    vider(connexion, session, dossiers, occupe);
    Ok(Some(origines(&conversation, &parties)))
}

/// La file des effacements vidée de ce qui peut partir ; une erreur va au journal, jamais en travers.
pub fn vider(connexion: &Connection, session: &Session, dossiers: &Dossiers<'_>, occupe: bool) -> Bilan {
    let bilan = effacement::vider(connexion, session, &dossiers.lieux(), occupe).unwrap_or_else(|erreur| {
        tracing::warn!("effacement des fichiers : {erreur}");
        Bilan::default()
    });
    effacement::finir(connexion);
    bilan
}

impl Suites {
    pub fn ajouter(&mut self, siennes: Suites) {
        self.origines.extend(siennes.origines);
        self.effacees.extend(siennes.effacees);
        self.touchees.extend(siennes.touchees);
    }
}

/// Un projet supprimé : ses conversations vont dans « Sans projet », leurs prises y prennent les numéros qui
/// suivent (d'abord, pour qu'une suppression arrêtée là se refasse entière), chacune dite au journal.
/// Les références, les bobines et la Distribution ont déjà suivi : le serveur les déplace avant. Les résumés des
/// conversations déplacées.
pub fn supprimer_projet(
    connexion: &mut Connection,
    session: &Session,
    id: &str,
    onglet: &str,
) -> Result<Vec<Value>, Probleme> {
    let deplacees = supprimer_dans(connexion, session, id, onglet)?;
    effacement::finir(connexion);
    Ok(deplacees)
}

/// Le même projet supprimé d'une copie de la base (`copies`), avec ce que le serveur déplace avant.
pub(crate) fn supprimer_projet_d_une_copie(
    copie: &mut Connection,
    session: &Session,
    id: &str,
) -> Result<(), Probleme> {
    match projets::exiger(copie, id) {
        Ok(_) => {}
        Err(probleme) if probleme.code == Code::ProjetIntrouvable => return Ok(()),
        Err(probleme) => return Err(probleme),
    }
    let transaction = copie.transaction().sql()?;
    crate::references::deplacer_dans(&transaction, id, projets::INBOX)?;
    crate::file_creations::deplacer_projet(&transaction, id, projets::INBOX)?;
    crate::distribution::deplacer_dans(&transaction, id, projets::INBOX)?;
    transaction.commit().sql()?;
    supprimer_dans(copie, session, id, "").map(|_| ())
}

fn supprimer_dans(
    connexion: &mut Connection,
    session: &Session,
    id: &str,
    onglet: &str,
) -> Result<Vec<Value>, Probleme> {
    let transaction = connexion.transaction().sql()?;
    projets::exiger(&transaction, id)?;
    let partantes = conversations::ids_du_projet(&transaction, id)?;
    prises::renumeroter(&transaction, session, &partantes, projets::INBOX)?;
    let mut deplacees = Vec::with_capacity(partantes.len());
    for conversation in &partantes {
        conversations::changer_de_projet(&transaction, conversation, projets::INBOX)?;
        let resume = conversations::resume_de(&transaction, conversation)?.unwrap_or(Value::Null);
        journal::noter(
            &transaction,
            "déplacée",
            crate::entree! {
                "id": conversation, "title": resume["title"].as_str().unwrap_or_default(), "from": id,
                "to": projets::INBOX, "reason": "projet supprimé", "tab": onglet,
            },
        )
        .sql()?;
        deplacees.push(resume);
    }
    souvenirs::suivre::projet_supprime(&transaction, id)?;
    projets::retirer(&transaction, id)?;
    effacement::pour_de_bon(&transaction, [Geste::Projet(id.to_owned())])?;
    transaction.commit().sql()?;
    Ok(deplacees)
}

/// Une conversation de la corbeille rendue à l'historique (`conversations::rendre`). Son projet supprimé entre-temps,
/// elle va dans « Sans projet », comme celles qu'il avait encore : ses prises y prennent les numéros qui suivent.
pub fn rendre_conversation(
    connexion: &mut Connection,
    session: &Session,
    id: Option<&Value>,
    onglet: &str,
) -> Result<Value, Probleme> {
    let transaction = connexion.transaction().sql()?;
    let resume = rendre_dans(&transaction, session, id, onglet)?;
    transaction.commit().sql()?;
    Ok(resume)
}

fn rendre_dans(connexion: &Connection, session: &Session, id: Option<&Value>, onglet: &str) -> Result<Value, Probleme> {
    let resume = conversations::rendre(connexion, id, onglet)?;
    let id = conversations::verifier_id(id)?;
    match projets::exiger(connexion, resume["projectId"].as_str().unwrap_or(projets::INBOX)) {
        Ok(_) => Ok(resume),
        Err(probleme) if probleme.code == Code::ProjetIntrouvable => {
            prises::renumeroter(connexion, session, std::slice::from_ref(&id), projets::INBOX)?;
            conversations::changer_de_projet(connexion, &id, projets::INBOX)?;
            Ok(conversations::resume_de(connexion, &id)?.unwrap_or(Value::Null))
        }
        Err(probleme) => Err(probleme),
    }
}

/// Une conversation enregistrée par une page (`conversations::enregistrer`). À la corbeille depuis une autre fenêtre, elle
/// en sort d'abord, comme rendue. Une réponse qui s'y fait l'écrit seule, et ce que la page n'avait pas lu ne se retire
/// pas : périmée, elle relit la conversation, sortie de la corbeille quand même.
pub fn enregistrer(
    connexion: &mut Connection,
    session: &Session,
    historique: &Path,
    entree: &Map<String, Value>,
    options: &conversations::Options,
) -> Result<Value, Probleme> {
    let transaction = connexion.transaction().sql()?;
    let id = conversations::verifier_id(entree.get("id"))?;
    let rendue = conversations::a_la_corbeille(&transaction, &id)?;
    if rendue {
        rendre_dans(&transaction, session, entree.get("id"), &options.onglet)?;
    }
    let resume = match tours::ouvert_de(&transaction, &id)? {
        Some(_) => Err(conversations::perimee()),
        None => conversations::enregistrer_dans(&transaction, historique, entree, options),
    };
    let perimee = matches!(&resume, Err(probleme) if probleme.code == Code::ConversationPerimee);
    if resume.is_ok() || (rendue && perimee) {
        transaction.commit().sql()?;
        effacement::finir(connexion);
    }
    resume
}

/// Une conversation déplacée dans un autre projet : ses prises y prennent les numéros qui suivent (d'abord), sa
/// révision reste, et le journal le dit avec le nombre de prises renumérotées. Son résumé.
pub fn deplacer(
    connexion: &mut Connection,
    session: &Session,
    conversation: &Value,
    projet: &Value,
    onglet: &str,
) -> Result<Value, Probleme> {
    let projet = projets::verifier_id(Some(projet))?;
    let transaction = connexion.transaction().sql()?;
    projets::exiger(&transaction, &projet)?;
    let id = conversations::verifier_id(Some(conversation))?;
    let resume = deplacer_dans(&transaction, session, &id, &projet, onglet)?;
    transaction.commit().sql()?;
    Ok(resume)
}

fn deplacer_dans(
    connexion: &Connection,
    session: &Session,
    id: &str,
    projet: &str,
    onglet: &str,
) -> Result<Value, Probleme> {
    let Some(avant) = conversations::projet_de(connexion, id)? else {
        return Err(Probleme::new(Code::ConversationOuImageIntrouvable));
    };
    if avant == projet {
        return Ok(conversations::resume_de(connexion, id)?.unwrap_or(Value::Null));
    }
    let renumerotees = prises::renumeroter(connexion, session, &[id.to_string()], projet)?;
    conversations::changer_de_projet(connexion, id, projet)?;
    // Elle travaille maintenant dans le dossier du projet.
    dossiers::oublier(connexion, id)?;
    let resume = conversations::resume_de(connexion, id)?.unwrap_or(Value::Null);
    journal::noter(
        connexion,
        "déplacée",
        crate::entree! {
            "id": id, "title": resume["title"].as_str().unwrap_or_default(), "from": avant, "to": projet,
            "takes": renumerotees, "tab": onglet,
        },
    )
    .sql()?;
    souvenirs::suivre::conversation_deplacee(connexion, id)?;
    Ok(resume)
}

/// Un projet dont `dossier` est le Workspace, avec les conversations qui y ont travaillé : tout est fait, ou rien. Le dossier a
/// déjà son projet : elles vont dans le sien, jamais dans un second. Le projet, et le résumé de chacune.
pub fn en_faire_un_projet(
    connexion: &mut Connection,
    session: &Session,
    nom: Value,
    dossier: &str,
    conversations: &[String],
    onglet: &str,
) -> Result<(Value, Vec<Value>), Probleme> {
    let transaction = connexion.transaction().sql()?;
    let projet = match projets::par_workspace(&transaction, dossier)? {
        Some(id) => projets::exiger(&transaction, &id)?,
        None => {
            let projet = projets::enregistrer(&transaction, &crate::entree! { "name": nom })?;
            projets::choisir_workspace(&transaction, projet["id"].as_str().unwrap_or_default(), Some(dossier))?;
            projet
        }
    };
    let id = projet["id"].as_str().unwrap_or_default();
    let deplacees = conversations
        .iter()
        .map(|une| deplacer_dans(&transaction, session, une, id, onglet))
        .collect::<Result<Vec<_>, _>>()?;
    transaction.commit().sql()?;
    Ok((projet, deplacees))
}

/// Ce qu'une suppression que la page demande d'elle-même trouve : refusée si la conversation a quelque chose à
/// elle, et le journal le dit.
pub fn refuser_si_elle_a_du_contenu(
    connexion: &Connection,
    session: &Session,
    historique: &Path,
    id: &str,
    raison: conversations::Raison,
    onglet: &str,
) -> Result<bool, Probleme> {
    let contenu = conversations::contenu(connexion, historique, id)?;
    let prises = prises::liste(connexion, session, id, false, false)?.len();
    if contenu.existe && (contenu.a_elle || prises > 0) {
        journal::noter(
            connexion,
            "suppression refusée",
            crate::entree! {
                "id": id, "title": contenu.titre, "messages": contenu.messages, "takes": prises,
                "reason": raison.nom(), "tab": onglet,
            },
        )
        .sql()?;
        return Ok(true);
    }
    Ok(false)
}

/// Ce que la corbeille des prises montre dans Paramètres : chacune sous ses numéros et le nom de sa conversation.
pub fn prises_a_la_corbeille(connexion: &Connection) -> Result<Vec<Value>, Probleme> {
    let titres: std::collections::HashMap<String, String> = conversations::liste(connexion)?
        .into_iter()
        .filter_map(|resume| {
            Some((
                resume["id"].as_str()?.to_string(),
                resume["title"].as_str()?.to_string(),
            ))
        })
        .collect();
    Ok(prises::corbeille(connexion, None)?
        .into_iter()
        .map(|entree| {
            let conversation = entree["conversationId"].as_str().unwrap_or_default().to_string();
            let fiche = &entree["record"];
            let numeros: Vec<Value> = entree["indices"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|rang| fiche["outputs"].get(rang.as_u64()? as usize)?.get("take").cloned())
                .filter(Value::is_i64)
                .collect();
            json!({
                "id": entree["id"],
                "conversationId": conversation,
                "from": if conversation == prises::STUDIO_ID { "Studio".to_string() } else { titres.get(&conversation).cloned().unwrap_or_default() },
                "takes": numeros,
                "mediaType": fiche.get("mediaType").and_then(Value::as_str).unwrap_or("image"),
                "workflowName": fiche["workflowName"],
                "deletedAt": entree["deletedAt"],
            })
        })
        .collect())
}

#[cfg(test)]
mod essais;
