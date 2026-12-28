//! « Régénérer » : la réponse d'avant ne quitte la conversation qu'au premier mot, ou au premier outil, de la nouvelle. Jusque-là la
//! conversation n'est pas récrite (`ecriture.rs`), les pages la voient coupée, et un tour qui finit sans un mot la laisse où elle est.

use std::path::Path;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Conduite, Services, a_garder, arrivees, repartir};
use crate::tour::{Donnees, EtatTour, Fin};
use axolithe_core::Probleme;
use axolithe_core::evenements::Genre as GenreEvenement;
use axolithe_store::messages::ecrit_par_l_utilisateur;
use axolithe_store::{conversations, tours};

/// La réponse qu'un tour retient, gardée dans sa ligne tant qu'il n'a ni mot ni outil.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ancienne {
    /// Le message qui repart : combien de messages de l'utilisateur le précèdent.
    pub echange: usize,
    /// De quand date ce qui s'oubliera avec elle (`conversations::envoye_le`), lu avant que le nouveau tour ne s'écrive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depuis: Option<String>,
}

/// Ce que le tour qui la refait doit retenir d'elle. `avant` : les messages d'avant celui qui repart.
pub(super) async fn retenir(services: &Services, conversation: &str, avant: &[Value]) -> Result<Ancienne, Probleme> {
    let echange = avant.iter().filter(|m| ecrit_par_l_utilisateur(m)).count();
    let id = conversation.to_string();
    let depuis = services
        .base
        .faire(move |connexion| conversations::envoye_le(connexion, &id, echange as i64))
        .await?;
    Ok(Ancienne { echange, depuis })
}

/// La conversation telle que le modèle la lit pendant qu'elle se refait : jusqu'au message qui repart, précédé de `echange`
/// messages de l'utilisateur. Inchangée quand il n'y est pas, ou qu'on ne peut pas en repartir.
pub(super) fn sans_elle(messages: Vec<Value>, echange: usize) -> Vec<Value> {
    let ecrits = messages.iter().enumerate().filter(|(_, m)| ecrit_par_l_utilisateur(m));
    let Some(rang) = ecrits.map(|(rang, _)| rang).nth(echange) else {
        return messages;
    };
    match repartir::couper_a(messages.clone(), rang) {
        Ok(mut depart) => {
            depart.restent.push(depart.message);
            depart.restent
        }
        Err(_) => messages,
    }
}

/// La réponse d'avant quitte la conversation, avec tout ce qu'elle avait laissé, dans la transaction qui écrit la nouvelle : la
/// conversation s'enregistre d'abord coupée. (D'un seul coup, les deux feraient la même longueur, aucun message ne serait retiré,
/// et rien ne s'oublierait.) La révision d'après.
pub(super) fn retirer(connexion: &Connection, historique: &Path, id: &str, echange: usize) -> Result<Value, Probleme> {
    let Value::Object(mut entree) = conversations::lire(connexion, historique, id)? else {
        return Err(Probleme::interne("conversation inattendue"));
    };
    let coupee = sans_elle(repartir::messages_de(&Value::Object(entree.clone())), echange);
    entree.retain(|cle, _| ["id", "instructions", "revision", "incomplete"].contains(&cle.as_str()));
    entree.insert("messages".into(), Value::Array(coupee));
    let options = conversations::Options {
        onglet: "serveur".into(),
        ..conversations::Options::default()
    };
    let resume = conversations::enregistrer_dans(connexion, historique, &entree, &options)?;
    Ok(resume["revision"].clone())
}

/// Une page qui lit la conversation pendant qu'elle se refait la voit coupée, comme celle qui l'a demandé.
pub fn cacher_l_ancienne(
    connexion: &Connection,
    conversation: &str,
    messages: &mut Vec<Value>,
) -> Result<(), Probleme> {
    let echange = tours::ouvert_de(connexion, conversation)?.and_then(|tour| tour.json["ancienne"]["echange"].as_u64());
    if let Some(echange) = echange {
        *messages = sans_elle(std::mem::take(messages), echange as usize);
    }
    Ok(())
}

impl Conduite {
    /// Un mot à l'écran, ou un outil lancé : la réponse existe. Une réflexion seule n'en est pas une.
    pub(super) fn a_dit_quelque_chose(&self, donnees: &Donnees) -> bool {
        self.appele || !donnees.texte.trim().is_empty()
    }

    /// La réponse refaite n'a écrit aucun mot ni lancé aucun outil (le modèle n'a pas démarré, on l'a arrêtée avant…) : celle
    /// d'avant est toujours dans la conversation, et rien ne s'y écrit. Sa révision monte tout de même : une page qui la tient
    /// coupée la relit au lieu de l'enregistrer par-dessus.
    pub(super) async fn garder_l_ancienne(&mut self, etat: EtatTour, mut fin: Fin) {
        fin.ancienne = true;
        self.changer(|donnees| {
            donnees.fin = Some(fin);
            donnees.attente = None;
            donnees.texte.clear();
            donnees.raisonnement.clear();
        });
        // Un message pris dans la boîte attend de nouveau.
        arrivees::remettre(&self.services, std::mem::take(&mut self.a_effacer)).await;
        if let Err(probleme) = self.redire_l_ancienne().await {
            tracing::warn!("Réponse d'avant gardée, sa conversation pas redite : {probleme}");
        }
        if let Err(probleme) = self.ecrire(etat, None, false).await {
            tracing::warn!("Tour {} non écrit à sa fin : {probleme}", self.vivant.id);
        }
    }

    async fn redire_l_ancienne(&mut self) -> Result<(), Probleme> {
        let id = self.vivant.conversation.clone();
        if !self.historique {
            // Comme la page la donnait, réponse d'avant comprise.
            if let Some(messages) = self.avant_de_refaire.take() {
                let consignes = self.consignes.clone().unwrap_or_default();
                let entree = json!({"id": id, "messages": a_garder(&messages), "instructions": consignes,
                    "incomplete": false, "projectId": self.projet});
                self.vivant.garder_ceci(entree);
            }
            return Ok(());
        }
        let la = id.clone();
        let resume = self
            .services
            .base
            .faire(move |connexion| conversations::nouvelle_revision(connexion, &la))
            .await?;
        if let Some(resume) = resume {
            self.revision = resume.get("revision").and_then(Value::as_i64);
            self.services.fil.publier(
                GenreEvenement::Conversation,
                json!({"id": id, "revision": self.revision, "title": resume.get("title"), "echec": resume.get("echec")}),
            );
        }
        Ok(())
    }
}
