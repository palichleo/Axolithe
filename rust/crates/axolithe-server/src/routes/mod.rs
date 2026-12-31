//! L'assemblage des routes : celles de chaque domaine, puis ce qu'aucune ne prend (la page, les routes pas encore
//! portées, les refus de l'ancien serveur), le tout derrière le garde de sécurité.

mod a_reprendre;
mod agent;
mod ancien;
pub mod apercus;
pub mod blocs;
mod bobines;
pub mod capacites;
pub mod cartes;
pub mod catalogue;
mod changements;
mod chemins;
mod cloud;
pub mod conversion;
mod copies;
pub mod copies_des_conversations;
pub mod creation;
pub mod distants;
pub mod donnees;
pub mod dossier_modeles;
pub mod feuilles;
// Seulement pour le contrôle d'interface : absentes du programme livré.
#[cfg(debug_assertions)]
mod essai;
pub mod exports;
pub(crate) mod extensions;
pub mod file;
mod film;
pub mod installation;
pub mod lab;
pub mod lab_chat;
pub mod lab_etude;
pub mod lectures;
pub mod llama;
pub mod loras;
pub mod machine;
pub mod maquette;
pub mod medias;
pub mod memoire;
pub mod modeles;
pub mod moteur_python;
pub mod moteurs;
mod prises_lues;
pub mod programmes;
pub mod recherche;
mod references;
mod reglage_agent;
pub(crate) mod skills;
pub mod systeme;
pub mod tours;
pub(crate) mod traces;
mod travaux;
mod vignettes;
pub mod web;

use axum::Router;
use axum::middleware;

use crate::ailleurs::ailleurs;
use crate::etat::Etat;
use crate::securite::garde;

pub fn routeur(etat: Etat) -> Router {
    let qui_creent = creation::routes_qui_creent()
        .merge(file::routes_qui_creent())
        .route_layer(middleware::from_fn_with_state(etat.clone(), blocs::exiger_la_creation));
    let routes = Router::new()
        .merge(systeme::routes())
        .merge(donnees::routes())
        .merge(references::routes())
        .merge(bobines::routes())
        .merge(vignettes::routes())
        .merge(chemins::routes())
        .merge(machine::routes())
        .merge(llama::routes())
        .merge(modeles::routes())
        .merge(copies::routes())
        .merge(copies_des_conversations::routes())
        .merge(ancien::routes())
        .merge(capacites::routes())
        .merge(moteurs::routes())
        .merge(catalogue::routes())
        .merge(conversion::routes())
        .merge(lab::routes())
        .merge(blocs::routes())
        .merge(creation::routes())
        .merge(qui_creent)
        .merge(file::routes())
        .merge(film::vue::routes())
        .merge(maquette::routes())
        .merge(loras::routes())
        .merge(cloud::routes())
        .merge(agent::routes())
        .merge(apercus::routes())
        .merge(feuilles::routes())
        .merge(changements::routes())
        .merge(reglage_agent::routes())
        .merge(tours::routes())
        .merge(travaux::routes())
        .merge(distants::routes())
        .merge(medias::routes())
        .merge(exports::routes())
        .merge(installation::routes())
        .merge(programmes::routes())
        .merge(lectures::routes())
        .merge(memoire::routes())
        .merge(web::routes())
        .merge(extensions::routes())
        .merge(skills::routes());
    #[cfg(debug_assertions)]
    let routes = routes.merge(essai::routes());
    routes
        .fallback(ailleurs)
        .layer(middleware::from_fn_with_state(etat.clone(), onglet_vu))
        .layer(middleware::from_fn_with_state(etat.clone(), garde))
        .with_state(etat)
}

/// L'onglet qui a lancé la création parle (`X-Axolithe-Tab`, à chaque demande de la page) : il est là, et aucun autre ne
/// reprend la création (`runtime.seen`). La page qui demande quelque chose est aussi le moment de revoir le dossier des
/// modèles (`dossier_modeles.rs`).
async fn onglet_vu(
    axum::extract::State(etat): axum::extract::State<Etat>,
    requete: axum::extract::Request,
    suite: middleware::Next,
) -> axum::response::Response {
    if requete.uri().path().starts_with("/api/") {
        etat.createur.vu(&creation::onglet(requete.headers()));
        etat.dossier_modeles.demander();
    }
    suite.run(requete).await
}
