//! Les skills de l'utilisateur (`axolithe_outils::skills`), pour les Paramètres. Ceux d'un projet vivent dans son dossier.
//!
//! - `GET /api/skills` : `{skills, illisibles}`, chacun avec son dossier, `allume`, et pourquoi il ne se lit pas.
//! - `POST /api/skills/allumer` (`{dossier, allume}`) : éteint, le modèle ne sait plus qu'il existe. Rend la liste à jour.
//! - `POST /api/skills/ouvrir` : montre leur dossier dans l'explorateur, créé s'il n'y est pas : en poser un là l'ajoute.

use std::path::Path;

use axolithe_core::textes::texte;
use axolithe_core::{Code, Probleme};
use axolithe_outils::skills::{DOSSIER, Illisible, Skill};
use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get as route_get, post as route_post};
use serde_json::{Value, json};

use crate::etat::Etat;
use crate::reponse::{Resultat, json};
use crate::routes::tours::outils_d_agent::les_skills;

pub fn routes() -> Router<Etat> {
    Router::new()
        .route("/api/skills", route_get(lister))
        .route("/api/skills/allumer", route_post(allumer))
        .route("/api/skills/ouvrir", route_post(ouvrir))
}

fn pourquoi(raison: Illisible) -> String {
    let code = match raison {
        Illisible::SansDescription => Code::SkillSansDescription,
        Illisible::PasDuTexte => Code::SkillPasDuTexte,
        Illisible::TropGros => Code::SkillTropGros,
        Illisible::Ailleurs => Code::SkillAilleurs,
        Illisible::Disque => Code::SkillDisque,
    };
    texte(code, &[])
}

async fn la_liste(etat: &Etat) -> Resultat {
    let trouves = les_skills(etat, None).await?;
    let vue = |skill: &Skill, allume: bool| json!({"nom": skill.nom, "description": skill.description, "dossier": skill.dossier, "allume": allume});
    let mut skills: Vec<Value> = trouves.skills.iter().map(|skill| vue(skill, true)).collect();
    skills.extend(trouves.eteints.iter().map(|skill| vue(skill, false)));
    skills.sort_by(|un, autre| un["nom"].as_str().cmp(&autre["nom"].as_str()));
    let illisibles: Vec<Value> = trouves
        .illisibles
        .iter()
        .map(|(dossier, _, raison)| {
            let nom = dossier.file_name().unwrap_or_default().to_string_lossy();
            json!({"nom": nom, "dossier": dossier, "dit": pourquoi(*raison)})
        })
        .collect();
    Ok(json(
        StatusCode::OK,
        &json!({"skills": skills, "illisibles": illisibles}),
    ))
}

async fn lister(State(etat): State<Etat>) -> Resultat {
    la_liste(&etat).await
}

async fn allumer(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let entree = crate::corps::objet(&entetes, corps, crate::corps::LIMITE).await?;
    let dossier = entree
        .get("dossier")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let eteint = entree.get("allume") == Some(&Value::Bool(false));
    let trouves = les_skills(&etat, None).await?;
    let mut siens = trouves.skills.iter().chain(&trouves.eteints);
    if !siens.any(|skill| skill.dossier == Path::new(&dossier)) {
        return Err(Probleme::new(Code::SkillInconnu).into());
    }
    etat.base
        .faire(move |connexion| axolithe_store::skills::eteindre(connexion, &dossier, eteint))
        .await?;
    la_liste(&etat).await
}

async fn ouvrir(State(etat): State<Etat>) -> Resultat {
    let dossier = etat.dossiers.donnees.join(DOSSIER);
    tokio::task::spawn_blocking(move || {
        std::fs::create_dir_all(&dossier).map_err(Probleme::interne)?;
        axolithe_machine::systeme::montrer_le_dossier(&dossier)
    })
    .await
    .map_err(Probleme::interne)??;
    Ok(json(StatusCode::OK, &json!({ "ouvert": true })))
}
