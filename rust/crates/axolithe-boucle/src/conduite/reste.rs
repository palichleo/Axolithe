//! Une création faite, ce qui reste de la demande : « …puis raconte-moi une histoire ». Le modèle n'a pas vu ce qu'il a créé, et ses
//! mots d'après ne paraissent pas ; sauf si la demande en veut, ce qu'une question courte dit d'abord
//! (`axolithe_agent::passages::reste`). Oui : la réponse continue comme toute autre. Non, ou pas de réponse : elle reste muette, et
//! seul un autre appel la prolonge.

use axolithe_agent::passages::reste;
use axolithe_agent::valeur::ecrit_par_l_utilisateur;
use serde_json::Value;

use super::Conduite;

impl Conduite {
    /// La demande veut encore des mots, ou un fichier : le modèle l'apprend avec sa prochaine demande.
    pub(super) async fn reste_a_ecrire(&mut self) -> bool {
        let Some(rang) = self.messages.iter().rposition(ecrit_par_l_utilisateur) else {
            return false;
        };
        let (demande, suite) = self.messages[rang..].split_at(1);
        let Some(demande) = reste::demande(&demande[0]) else {
            return false;
        };
        let ecrits: Vec<Value> = suite.iter().filter(|m| m["role"] == "assistant").cloned().collect();
        let quoi = fait(suite);
        let question = reste::question(&demande, quoi, &ecrits, !self.services.modeles.distant());
        let annulation = self.vivant.annulation.clone();
        let reponse = self.services.modeles.demander_a_part(question, &annulation).await;
        let oui = reponse.is_some_and(|dit| reste::oui(&dit));
        if oui {
            self.manques.dire(reste::a_faire(&demande, quoi));
        }
        oui
    }
}

/// Ce que la dernière création de `messages` a fait, comme son résultat le dit.
fn fait(messages: &[Value]) -> &'static str {
    let genre = messages.iter().rev().filter(|m| m["role"] == "tool").find_map(|m| {
        let resultat = axolithe_agent::json::lire(m["content"].as_str()?)?;
        Some(resultat["media_type"].as_str()?.to_string())
    });
    match genre.as_deref() {
        Some("video") => "video",
        Some("audio") => "sound",
        Some("object") => "3D object",
        _ => "image",
    }
}
