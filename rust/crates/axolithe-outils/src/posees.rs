//! Ce que le modèle fait demander à l'utilisateur, et que le tour attend : ses questions (`questions`), ou un bloc à ajouter (`bloc`).
//! La boucle montre l'un comme l'autre, attend, et rend la réponse à l'outil sans la lire.

use serde_json::Value;

use crate::{bloc, questions};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Posee {
    Questions(questions::Questions),
    Bloc(String),
}

impl Posee {
    /// Son nom dans la demande que la page reçoit (`kind`).
    pub fn genre(&self) -> &'static str {
        match self {
            Posee::Questions(_) => questions::GENRE,
            Posee::Bloc(_) => bloc::GENRE,
        }
    }

    /// La demande telle que la page la montre ; `qui` : le sous-agent qui la fait.
    pub fn json(&self, id: &str, qui: Option<&str>) -> Value {
        match self {
            Posee::Questions(questions) => questions.json(id, qui),
            Posee::Bloc(bloc) => bloc::json(bloc, id),
        }
    }
}

/// La demande `demande` (son `kind`) en est une.
pub fn en_est_une(demande: &Value) -> bool {
    demande["kind"] == questions::GENRE || demande["kind"] == bloc::GENRE
}

/// Ce que l'utilisateur y répond, tel que l'outil le lit ; rien quand cela n'y répond pas.
pub fn reponses(demande: &Value, dites: &Value) -> Option<Value> {
    if demande["kind"] == bloc::GENRE {
        return (dites == bloc::PLUS_TARD).then(|| dites.clone());
    }
    questions::reponses(demande, dites)
}
