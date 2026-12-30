//! `/api/chat/proposition` : ce que l'utilisateur écrirait sans doute après la dernière réponse, affiché en gris dans la
//! zone de saisie. Une demande brève au modèle de cet ordinateur (`axolithe_agent::passages::proposition`), qui ne coûte
//! rien à la conversation : rien chez un modèle en ligne (chaque demande s'y paie), ni au processeur seul, ni pendant une
//! réponse ou une création, ni quand la conversation devrait être relue ensuite. La page la lâche dès que l'utilisateur écrit : la connexion fermée, la demande s'arrête.

use axum::Router;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::routing::post as route_post;
use serde_json::{Value, json};

use axolithe_agent::formulation::Formulation;
use axolithe_agent::passages::demande::EtatModele as EtatDuPassage;
use axolithe_core::file::{Demande, Genre, Politique, Rang};
use axolithe_engines::etat::EtatModele;

use super::{PourUnPassage, cases_du_chat, formulation, modele_actuel, objet};
use crate::etat::Etat;
use crate::reponse::{Resultat, json};

pub fn routes() -> Router<Etat> {
    Router::new().route("/api/chat/proposition", route_post(proposer))
}

/// Vrai quand rien n'est à proposer sans même demander : voir l'en-tête du module.
async fn hors_de_propos(etat: &Etat) -> bool {
    let occupe = etat
        .file
        .vue()
        .iter()
        .any(|travail| matches!(travail.genre, Genre::ReponseChat | Genre::Creation));
    if occupe || etat.distants.modele.connexion().is_some() || etat.moteurs.chat.etat_seul() != EtatModele::Ready {
        return true;
    }
    match crate::routes::moteurs::config(etat).await {
        Ok(config) => formulation(etat) != Formulation::Capable && config.gpu_layers == 0,
        Err(_) => true,
    }
}

/// `{message, reponse}` : `{proposition}`, `null` quand il n'y a rien de bon à proposer.
async fn proposer(State(etat): State<Etat>, requete: Request) -> Resultat {
    let entree = objet(requete).await?;
    let dit = |cle: &str| entree.get(cle).and_then(Value::as_str).unwrap_or_default();
    let rien = || Ok(json(StatusCode::OK, &json!({ "proposition": null })));
    if hors_de_propos(&etat).await {
        return rien();
    }
    // Un travail de fond comme la mémoire, qui lui laisse sa place (`File`) ; à l'écart de ce que l'utilisateur attend.
    let demande = Demande::new(Genre::Proposition, &cases_du_chat(&etat), true)
        .de_rang(Rang::Fond)
        .a_l_ecart();
    let Ok(place) = etat.file.prendre(demande, Politique::Attendre).await else {
        return rien();
    };
    // Parti pendant l'attente.
    if hors_de_propos(&etat).await || !etat.moteurs.chat.demande_a_part_sans_perte().await {
        return rien();
    }
    let (fournisseur, vue) = modele_actuel(&etat).await?;
    let modele = PourUnPassage {
        fournisseur,
        etat: EtatDuPassage {
            pret: true,
            vision: vue.vision,
            local: vue.local,
        },
        case: place.case(),
    };
    let proposition = tokio::select! {
        proposition = axolithe_agent::passages::proposition::proposer(&modele, dit("message"), dit("reponse")) => proposition,
        () = place.annulation().annulee() => None,
    };
    Ok(json(StatusCode::OK, &json!({ "proposition": proposition })))
}
