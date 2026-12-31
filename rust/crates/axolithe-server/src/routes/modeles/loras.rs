//! Les LoRA d'un LLM (`axolithe_models::loras_llm`) : ceux que sa page propose, ceux qu'on lui ajoute, et le modèle ouvert qui les
//! prend pour sa réponse suivante.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use axolithe_core::Probleme;
use axolithe_core::file::{Acces, Demande, Genre, Lieu, Politique};
use axolithe_engines::llama::Raison;
use axolithe_models::arbre;
use axolithe_models::bibliotheque::{self, Bibliotheque};
use axolithe_models::loras_llm::{self, Base, Livre, Loras};
use axum::extract::{Query, State};
use axum::http::StatusCode;
use serde_json::{Map, Value, json};

use super::{config, dossiers, la_bibliotheque, lire_donnees, meme_chemin, preparer, un_llm};
use crate::etat::Etat;
use crate::reponse::{Resultat, json};

/// Ces fichiers vont-ils tous à `modele` ? Le premier qui ne va pas, avec sa raison.
pub(super) fn verifier(modele: &Path, chemins: &[String]) -> Result<(), Probleme> {
    if chemins.is_empty() {
        return Ok(());
    }
    let base = Base::lire(modele)?;
    for chemin in chemins {
        base.accepte(Path::new(chemin))?;
    }
    Ok(())
}

/// Un LLM et les LoRA de ses réglages.
pub(super) struct Sien {
    pub modele: PathBuf,
    pub loras: Loras,
}

impl Sien {
    /// Rien : il a été retiré.
    pub async fn lire(etat: &Etat, id: &str) -> Result<Option<Sien>, Probleme> {
        let config = config(etat).await?;
        let bibliotheque = la_bibliotheque(etat).await?;
        let donnees = lire_donnees(etat, &bibliotheque).await?;
        let lu = |cle: &str| config.get(cle).and_then(Value::as_str).unwrap_or_default().to_string();
        let (du_chat, vision) = (lu("modelPath"), lu("projectorPath"));
        // Celui que config.json fait tourner n'est pas toujours dans la liste.
        let modele = if !du_chat.is_empty() && bibliotheque::identifiant(&du_chat, &vision) == id {
            du_chat
        } else {
            match un_llm(etat, &bibliotheque, &donnees, id).await? {
                Some(llm) => llm.model_path,
                None => return Ok(None),
            }
        };
        Ok(Some(Sien {
            modele: modele.into(),
            loras: Bibliotheque::options(&donnees, id, &config).loras,
        }))
    }
}

/// `GET /api/models/loras?id=…` : les LoRA de ce LLM, puis ceux qui sont posés à côté de lui ou dans les dossiers `loras`,
/// chacun avec la raison pour laquelle il ne lui va pas (vide : il lui va). `preparing` : ceux qui se préparent pour lui
/// (`preparer`).
pub(super) async fn lister(State(etat): State<Etat>, Query(question): Query<HashMap<String, String>>) -> Resultat {
    let id = question.get("id").map(String::as_str).unwrap_or_default();
    // Retiré entre-temps, sa page pas encore quittée : rien à proposer.
    let Some(Sien { modele, loras: siens }) = Sien::lire(&etat, id).await? else {
        return Ok(json(StatusCode::OK, &json!({ "files": [], "preparing": [] })));
    };
    let dossiers = arbre::loras(&[&dossiers(&etat).await?, &etat.dossiers.modeles]);
    let (suivi, llm) = (etat.clone(), id.to_string());
    let fichiers = tokio::task::spawn_blocking(move || {
        preparer::refaire(&suivi, &llm, &modele, &siens);
        let preparations = &suivi.loras;
        let mut chemins: Vec<String> = siens.0.into_iter().map(|lora| lora.path).collect();
        for trouve in loras_llm::trouver(&modele, &dossiers, &preparations.atelier) {
            let trouve = trouve.to_string_lossy().into_owned();
            if !chemins.iter().any(|sien| meme_chemin(sien, &trouve)) {
                chemins.push(trouve);
            }
        }
        let base = Base::lire(&modele);
        chemins
            .into_iter()
            .map(|chemin| {
                let publie = Livre::de(Path::new(&chemin));
                let refus = match (&base, &publie) {
                    (Ok(base), Some(livre)) => preparations.refus(livre, &modele, base),
                    (Ok(base), None) => base.accepte(Path::new(&chemin)).err().map(|refus| refus.texte()),
                    (Err(probleme), _) => Some(probleme.texte()),
                };
                let tige = || {
                    Path::new(&chemin)
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                };
                let nom = publie.map_or_else(tige, |livre| livre.nom);
                json!({ "path": chemin, "name": nom, "reason": refus.unwrap_or_default() })
            })
            .collect::<Vec<_>>()
    })
    .await
    .map_err(Probleme::interne)?;
    let preparing = etat.loras.vues(id);
    Ok(json(
        StatusCode::OK,
        &json!({ "files": fichiers, "preparing": preparing }),
    ))
}

/// Cette demande de `POST /api/settings` ne change-t-elle que des LoRA ? Elle s'enregistre alors même pendant une réponse :
/// c'est le modèle qui les prend après elle (`appliquer`).
pub(crate) fn seuls(demande: &Map<String, Value>) -> bool {
    let des_loras = |valeurs: &Value| {
        valeurs
            .as_object()
            .is_some_and(|valeurs| valeurs.keys().all(|cle| cle == "loras"))
    };
    let llms = demande.get("llms").and_then(Value::as_object);
    demande.len() == 1 && llms.is_some_and(|llms| llms.values().all(des_loras))
}

/// Attend que le modèle de chat ait fini d'écrire, puis lui donne les LoRA gardés à ce moment-là ; il se ferme quand il ne peut
/// pas les prendre ouvert, et se rouvre à la demande suivante. Ce qui est demandé ensuite passe après.
pub(crate) async fn appliquer(etat: Etat) {
    let lieux = [(Lieu::ModeleChat, Acces::Seul)];
    let demande = Demande::new(Genre::ChargementModeleChat, &lieux, false);
    let Ok(_place) = etat.file.prendre(demande, Politique::Attendre).await else {
        return;
    };
    match crate::routes::moteurs::config(&etat).await {
        Ok(config) => {
            let chat = &etat.moteurs.chat;
            if !chat.regler_les_loras(&config.options.loras).await {
                chat.arreter_pour(Raison::AutresLoras).await;
            }
        }
        Err(probleme) => tracing::warn!("LoRA pas posés : {}", probleme.texte()),
    }
}

#[cfg(test)]
mod essais {
    use axolithe_core::chemins::Dossiers;
    use axum::body::Body;
    use axum::extract::Request;
    use tower::ServiceExt;

    use super::*;
    use crate::serveur::{ChoixCoffre, Options, lancer};

    /// Pendant qu'une réponse s'écrit, un LoRA se règle et s'enregistre ; le reste attend, comme avant.
    #[tokio::test]
    async fn un_lora_s_enregistre_pendant_une_reponse() {
        let (donnees, public) = (axolithe_essais::dossier().unwrap(), axolithe_essais::dossier().unwrap());
        std::fs::write(public.path().join("index.html"), "<!doctype html>").unwrap();
        let lance = lancer(Options {
            port: 0,
            dossiers: Dossiers::depuis(donnees.path().to_path_buf(), None, public.path().to_path_buf()),
            coffre: ChoixCoffre::Memoire,
            controle: Default::default(),
        })
        .await
        .unwrap();
        let reponse = Demande::new(Genre::ReponseChat, &[(Lieu::ModeleChat, Acces::Parmi(1))], true);
        let _reponse = lance.etat.file.prendre(reponse, Politique::Attendre).await.unwrap();
        let routes = crate::routes::moteurs::routes().with_state(lance.etat.clone());
        let regler = async |valeurs: Value| {
            let corps = json!({ "llms": { "0".repeat(64): valeurs } });
            let demande = Request::post("/api/settings")
                .header("content-type", "application/json")
                .body(Body::from(corps.to_string()))
                .unwrap();
            routes.clone().oneshot(demande).await.unwrap().status()
        };
        assert_eq!(regler(json!({ "loras": [] })).await, StatusCode::OK);
        assert_eq!(regler(json!({ "contextSize": 65536 })).await, StatusCode::CONFLICT);
        lance.etat.arret.annuler();
        lance.fini.await.unwrap();
    }

    /// Seuls des LoRA : rien d'autre ne passe pendant une réponse.
    #[test]
    fn seuls_les_lora_se_reglent_pendant_une_reponse() {
        let dit = |demande: Value| seuls(demande.as_object().unwrap());
        assert!(dit(json!({ "llms": { "a": { "loras": [] } } })));
        assert!(!dit(json!({ "llms": { "a": { "loras": [], "contextSize": 32768 } } })));
        assert!(!dit(json!({ "llms": { "a": { "loras": [] } }, "instructions": "" })));
        assert!(!dit(json!({ "config": {} })));
    }
}
