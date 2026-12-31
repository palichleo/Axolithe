//! Ce que nos moteurs tiennent de la mémoire et des cartes, rendu : par l'utilisateur (« Arrêter », « Libérer la mémoire ») ou parce
//! qu'un autre programme en a besoin (`au_jeu`). Une seule façon de le faire ; rien n'y regarde si quelque chose travaille.

use axolithe_engines::etat::EtatModele;
use axolithe_engines::llama::Raison;
use serde_json::{Value, json};

use crate::etat::Etat;
use crate::routes::creation::garde_les_conversations;

/// Les moteurs qui rendent ce qu'ils tiennent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lesquels {
    pub chat: bool,
    pub creations: bool,
    pub dictee: bool,
    pub voix: bool,
}

pub const TOUS: Lesquels = Lesquels {
    chat: true,
    creations: true,
    dictee: true,
    voix: true,
};

/// Le modèle de chat arrêté, sa conversation gardée pour son retour ; les modèles que le moteur des créations garde entre deux
/// créations ; les moteurs de la dictée et de la voix. Le moteur des créations lui-même reste démarré. Dit ce qui est parti, dont
/// ce qu'une création a laissé sur la carte (`card`).
pub async fn rendre(etat: &Etat, lesquels: Lesquels, raison: Raison) -> Value {
    let chat = lesquels.chat && matches!(etat.moteurs.chat.etat_seul(), EtatModele::Loading | EtatModele::Ready);
    if lesquels.chat {
        // (Personne ne la demande : la conversation gardée est celle où l'utilisateur a parlé en dernier.)
        let garder = garde_les_conversations(etat).await.then_some("");
        etat.moteurs.laisser_le_chat(&etat.file, garder, raison).await;
    }
    let (mut carte, mut modeles) = (false, false);
    if lesquels.creations {
        carte = etat.createur.rendre_la_carte().await;
        match etat.moteur_python.decharger().await {
            Ok(rendu) => {
                let plus = |cle: &str| {
                    rendu
                        .get(cle)
                        .and_then(Value::as_f64)
                        .is_some_and(|valeur| valeur > 0.0)
                };
                modeles = plus("freedRamGiB") || plus("allocatedGiB");
            }
            Err(probleme) => tracing::warn!("déchargement des modèles : {probleme}"),
        }
    }
    let dictee = async {
        if lesquels.dictee {
            etat.moteurs.dictee.decharger().await;
        }
    };
    let voix = async {
        if lesquels.voix {
            etat.moteurs.voix.decharger().await;
        }
    };
    tokio::join!(dictee, voix);
    json!({ "chat": chat, "card": carte, "models": modeles, "dictation": lesquels.dictee, "voice": lesquels.voix })
}
