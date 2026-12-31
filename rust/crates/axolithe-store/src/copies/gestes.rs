//! Ce qui s'est effacé pour de bon dans la base, par ses seuls identifiants, pour l'effacer de même dans une copie : le code qui
//! efface est le même, la preuve aussi (`effacement/mot_rare.rs`). Ce qui ne se refait pas (`Tout`) efface la copie.

use std::path::Path;

use axolithe_core::Probleme;
use rusqlite::{Connection, params};
use serde_json::{Value, json};

use crate::prises::{self, Session};
use crate::{Sql, corbeille, distribution, souvenirs};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Geste {
    /// `par_l_utilisateur` : ce qu'il en retenait ailleurs part aussi.
    Conversation {
        id: String,
        par_l_utilisateur: bool,
    },
    Prise {
        conversation: String,
        creation: String,
        rangs: Vec<usize>,
    },
    Bobine(String),
    Reference(String),
    Membre(String),
    Souvenir(String),
    TousLesSouvenirs,
    Projet(String),
    /// Rien ne dit comment l'effacer d'une copie : elle part tout entière.
    Tout,
}

impl Geste {
    pub(crate) fn json(&self) -> Value {
        match self {
            Geste::Conversation { id, par_l_utilisateur } => json!({"conversation": id, "user": par_l_utilisateur}),
            Geste::Prise {
                conversation,
                creation,
                rangs,
            } => {
                json!({"take": creation, "of": conversation, "indices": rangs})
            }
            Geste::Bobine(id) => json!({ "reel": id }),
            Geste::Reference(id) => json!({ "reference": id }),
            Geste::Membre(id) => json!({ "member": id }),
            Geste::Souvenir(id) => json!({ "memory": id }),
            Geste::TousLesSouvenirs => json!({"memories": true}),
            Geste::Projet(id) => json!({ "project": id }),
            Geste::Tout => json!({"all": true}),
        }
    }

    /// Illisible, ou d'une version plus récente : `Tout`.
    pub(crate) fn lire(lu: &Value) -> Geste {
        let mot = |cle: &str| lu.get(cle).and_then(Value::as_str).map(str::to_owned);
        if let Some(id) = mot("conversation") {
            let par_l_utilisateur = lu["user"] != json!(false);
            return Geste::Conversation { id, par_l_utilisateur };
        }
        if let (Some(creation), Some(conversation), Some(rangs)) = (mot("take"), mot("of"), lu["indices"].as_array()) {
            let rangs = rangs
                .iter()
                .filter_map(Value::as_u64)
                .filter_map(|rang| usize::try_from(rang).ok());
            return Geste::Prise {
                conversation,
                creation,
                rangs: rangs.collect(),
            };
        }
        if lu["memories"] == json!(true) {
            return Geste::TousLesSouvenirs;
        }
        let un = |cle: &str, fait: fn(String) -> Geste| mot(cle).map(fait);
        un("reel", Geste::Bobine)
            .or_else(|| un("reference", Geste::Reference))
            .or_else(|| un("member", Geste::Membre))
            .or_else(|| un("memory", Geste::Souvenir))
            .or_else(|| un("project", Geste::Projet))
            .unwrap_or(Geste::Tout)
    }

    /// Ce qu'une copie porte forcément, tel quel, si ce geste a quelque chose à y effacer : l'identifiant, au début d'une ligne ou
    /// dans un index. Rien : il faut l'ouvrir pour le savoir.
    pub(super) fn trace(&self) -> Option<&str> {
        match self {
            Geste::Conversation { id, .. }
            | Geste::Prise { creation: id, .. }
            | Geste::Bobine(id)
            | Geste::Reference(id)
            | Geste::Souvenir(id)
            | Geste::Projet(id) => Some(id),
            Geste::Membre(_) | Geste::TousLesSouvenirs | Geste::Tout => None,
        }
    }

    /// Le geste refait dans `copie`. `vide` : un dossier sans rien d'autre, à la place de celui des données.
    pub(super) fn refaire(&self, copie: &mut Connection, vide: &Path) -> Result<(), Probleme> {
        let supprimer = |table: &str, id: &str| {
            copie
                .execute(&format!("DELETE FROM {table} WHERE id = ?1"), params![id])
                .map(|_| ())
                .sql()
        };
        match self {
            Geste::Conversation { id, par_l_utilisateur } => {
                corbeille::effacer_d_une_copie(copie, vide, id, *par_l_utilisateur)
            }
            Geste::Prise {
                conversation,
                creation,
                rangs,
            } => prises::effacer_d_une_copie(copie, conversation, creation, rangs),
            Geste::Bobine(id) => supprimer("bobines", id),
            Geste::Reference(id) => supprimer("references_projet", id),
            Geste::Membre(id) => distribution::retirer_partout(copie, id),
            Geste::Souvenir(id) => souvenirs::gestes::effacer_dans(copie, id),
            Geste::TousLesSouvenirs => souvenirs::gestes::tout_effacer_dans(copie),
            Geste::Projet(id) => corbeille::supprimer_projet_d_une_copie(copie, &Session::default(), id),
            Geste::Tout => Ok(()),
        }
    }
}
