//! `add_to_axolithe` : le modèle propose un bloc qui manque (`axolithe_core::blocs`), par une carte au fil, et attend. Offert tant qu'il
//! en manque un ; ses mots viennent des fiches, aucun n'est nommé ici. Ajouté, d'ici ou d'ailleurs, l'appel rend la main et la demande
//! reprend avec les outils du bloc ; « Pas maintenant », le modèle répond sans lui.

use std::sync::Arc;

use axolithe_core::blocs::Fiche;
use futures_util::future::BoxFuture;
use serde_json::{Value, json};

use crate::accord::Contexte;
use crate::outil::{Echec, Outil, Rendu, Spec};
use crate::posees::Posee;

pub const NOM: &str = "add_to_axolithe";
/// Ce que la page en reçoit (`kind`).
pub const GENRE: &str = "bloc";
/// Ce qu'elle répond à « Pas maintenant ».
pub const PLUS_TARD: &str = "plus-tard";

const DESCRIPTION: &str = "Axolithe has parts that are not installed on this computer yet, listed below. This shows the user a card that installs one, and waits. Call it at once, before writing anything, when the user asks for a result that only this part can make: you have no other way to make it, and the card says everything. Do not call it for a question about how something is done, for words (a description, a script, a prompt), nor for what you can make yourself as text or code (an SVG, a page, a chart, a program). Declined, do not call it again until they ask for another such result.";

/// Où le bloc est-il ? Le serveur le sait.
pub trait Arrivee: Send + Sync {
    /// Rend la main quand le bloc `id` est là.
    fn attendre<'a>(&'a self, id: &'a str) -> BoxFuture<'a, ()>;
}

/// La demande telle que la page la montre : elle lit le reste dans `GET /api/blocs`.
pub(crate) fn json(bloc: &str, id: &str) -> Value {
    json!({ "kind": GENRE, "id": id, "bloc": bloc })
}

pub struct Proposer {
    spec: Spec,
    absents: Vec<&'static Fiche>,
    arrivee: Arc<dyn Arrivee>,
}

impl Proposer {
    /// Rien à proposer quand aucun bloc ne manque.
    pub fn new(absents: Vec<&'static Fiche>, arrivee: Arc<dyn Arrivee>) -> Option<Proposer> {
        if absents.is_empty() {
            return None;
        }
        let siens: Vec<String> = absents
            .iter()
            .map(|bloc| format!("- {}: {}", bloc.id, bloc.modele))
            .collect();
        let noms: Vec<&str> = absents.iter().map(|bloc| bloc.id.as_str()).collect();
        let spec = Spec {
            nom: NOM.into(),
            description: format!("{DESCRIPTION}\n{}", siens.join("\n")),
            parametres: json!({
                "additionalProperties": false,
                "properties": { "part": { "description": "The part to install", "enum": noms, "type": "string" } },
                "required": ["part"],
                "type": "object",
            }),
        };
        Some(Proposer { spec, absents, arrivee })
    }

    fn vise(&self, arguments: &Value) -> Option<&'static Fiche> {
        let voulu = arguments["part"].as_str()?;
        self.absents.iter().copied().find(|bloc| bloc.id == voulu)
    }
}

impl Outil for Proposer {
    fn spec(&self) -> &Spec {
        &self.spec
    }

    fn decrire(&self, arguments: &Value) -> String {
        self.vise(arguments).map(|bloc| bloc.nom.clone()).unwrap_or_default()
    }

    fn executer<'a>(&'a self, arguments: &'a Value, contexte: &'a Contexte<'a>) -> BoxFuture<'a, Result<Rendu, Echec>> {
        Box::pin(async move {
            let bloc = self
                .vise(arguments)
                .ok_or_else(|| Echec::new("\"part\" must be one of the parts listed in this tool's description"))?;
            let posee = Posee::Bloc(bloc.id.clone());
            // Un arrêt pendant l'attente : l'appel est ensuite dit arrêté (`appel`).
            let ajoute = tokio::select! {
                biased;
                () = contexte.annulation.annulee() => None,
                () = self.arrivee.attendre(&bloc.id) => Some(true),
                dite = contexte.accord.interroger(&posee) => dite.map(|_| false),
            };
            match ajoute {
                Some(true) => Ok(Rendu::Texte(format!(
                    "The user added {}. Its tools are in your list now: do what they asked with them, without asking again.",
                    bloc.id
                ))),
                Some(false) => Ok(Rendu::Texte(format!(
                    "The user does not want it now, so this cannot be made. Say in one sentence, in their language, that it needs « {} », which the « + » at the top right adds. Offer it again only if they ask for another such result.",
                    bloc.nom
                ))),
                None => Err(Echec::new("the user cannot answer here: this cannot be made. Say so.")),
            }
        })
    }
}

#[cfg(test)]
mod essais {
    use std::sync::atomic::{AtomicBool, Ordering};

    use axolithe_core::Annulation;
    use axolithe_core::blocs::fiches;

    use super::*;
    use crate::accord::{Accord, Demande};

    /// Le bloc est là, ou non.
    struct Est(bool);
    impl Arrivee for Est {
        fn attendre<'a>(&'a self, _: &'a str) -> BoxFuture<'a, ()> {
            Box::pin(async move {
                if !self.0 {
                    std::future::pending::<()>().await;
                }
            })
        }
    }

    /// Qui répond « Pas maintenant ».
    #[derive(Default)]
    struct PasMaintenant(AtomicBool);
    impl Accord for PasMaintenant {
        fn demander<'a>(&'a self, _: &'a Demande) -> BoxFuture<'a, bool> {
            Box::pin(async { false })
        }
        fn interroger<'a>(&'a self, posee: &'a Posee) -> BoxFuture<'a, Option<Value>> {
            Box::pin(async move {
                self.0.store(true, Ordering::Relaxed);
                crate::posees::reponses(&posee.json("a", None), &json!(PLUS_TARD))
            })
        }
    }

    async fn rendu(la: bool, part: &str) -> (Result<String, String>, bool) {
        let outil = Proposer::new(fiches().iter().collect(), Arc::new(Est(la))).unwrap();
        let (qui, annulation) = (PasMaintenant::default(), Annulation::new());
        let contexte = Contexte {
            accord: &qui,
            annulation: &annulation,
            lanceur: None,
            messager: None,
            ecoute: None,
            temoin: None,
        };
        let fait = outil.executer(&json!({ "part": part }), &contexte).await;
        let fait = fait.map(|rendu| rendu.en_texte()).map_err(|echec| echec.0);
        (fait, qui.0.load(Ordering::Relaxed))
    }

    #[tokio::test]
    async fn un_bloc_se_propose_par_les_mots_de_sa_fiche_et_l_appel_attend_la_reponse_ou_le_bloc() {
        assert!(Proposer::new(Vec::new(), Arc::new(Est(false))).is_none());
        let outil = Proposer::new(fiches().iter().collect(), Arc::new(Est(false))).unwrap();
        for bloc in fiches() {
            assert!(
                outil
                    .spec()
                    .description
                    .ends_with(&format!("- {}: {}", bloc.id, bloc.modele))
            );
            let (refuse, posee) = rendu(false, &bloc.id).await;
            assert!(posee && refuse.unwrap().contains(&format!("« {} »", bloc.nom)));
            // Déjà là : rien n'est demandé.
            let (ajoute, posee) = rendu(true, &bloc.id).await;
            assert!(!posee && ajoute.unwrap().starts_with(&format!("The user added {}.", bloc.id)));
        }
        assert!(rendu(false, "inconnu").await.0.is_err());
        assert_eq!(crate::posees::reponses(&json!({"kind": GENRE}), &json!([])), None);
    }
}
