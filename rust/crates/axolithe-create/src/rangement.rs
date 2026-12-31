//! Ranger une création de cet ordinateur : sa fiche gardée avant que le moteur ne la fasse, sa prise rangée d'après ce qu'il
//! rend, ce qu'elle laisse effacé quand elle n'aboutit pas (`#saveRecord` de lib/tool-runtime.mjs).

use std::path::{Path, PathBuf};

use axolithe_core::Probleme;
use axolithe_store::en_cours::{self, EnCours, guide_garde};
use serde_json::{Map, Value, json};

use crate::Media;
use crate::createur::Createur;
use crate::proposition::{self, Maquette, Proposition};

impl Createur {
    /// La création gardée en base avant que le moteur ne la fasse : sa prise se rangera même si le serveur s'arrête.
    pub(crate) async fn garder_en_cours(
        &self,
        proposition: &Proposition,
        travail: &Value,
    ) -> Result<EnCours, Probleme> {
        let id = self.etat().travail.as_ref().map(|t| t.id.clone()).unwrap_or_default();
        let mut fiche = self.fiche_sans_sorties(proposition, travail, &id);
        let ecrite = self.historique_garde().await;
        if ecrite && let Some(Maquette::Guidee(guide)) = &proposition.maquette {
            self.garder_le_guide(guide, travail, &mut fiche).await;
        }
        let en_cours = EnCours {
            id,
            conversation: proposition.conversation.clone(),
            appel: proposition.id_d_appel().map(str::to_string),
            nom_de_sortie: axolithe_agent::valeur::dit(travail.get("outputName")),
            media: proposition.media.nom().to_string(),
            ecrite,
            commencee_le: axolithe_store::instants::maintenant(),
            fiche,
        };
        let garde = en_cours.clone();
        self.options()
            .base
            .faire(move |connexion| en_cours::garder(connexion, &garde))
            .await?;
        Ok(en_cours)
    }

    /// Le guide d'un clip gardé avec sa prise, pour « Refaire », et sa caméra dans sa fiche.
    async fn garder_le_guide(&self, guide: &proposition::Guide, travail: &Value, fiche: &mut Map<String, Value>) {
        let nom = axolithe_agent::valeur::dit(travail.get("outputName"));
        let (de, vers) = (PathBuf::from(&guide.chemin), guide_garde(&self.options().donnees, &nom));
        let copie = tokio::task::spawn_blocking(move || {
            std::fs::create_dir_all(vers.parent().unwrap_or(Path::new(".")))?;
            std::fs::copy(de, &vers)
        })
        .await;
        let Some(parametres) = fiche.get_mut("parameters").and_then(Value::as_object_mut) else {
            return;
        };
        if let Some(camera) = &guide.camera {
            parametres.insert("guide_camera".into(), camera.clone());
        }
        match copie {
            Ok(Ok(_)) => {
                parametres.insert("guide".into(), json!(nom));
            }
            Ok(Err(erreur)) => tracing::warn!("guide de la prise non gardé : {erreur}"),
            Err(erreur) => tracing::warn!("guide de la prise non gardé : {erreur}"),
        }
    }

    /// Efface ce qu'une création sans prise a laissé sous son nom : ses fichiers temporaires, son guide.
    pub(crate) async fn effacer_les_restes(&self, nom: String) {
        let sorties = self.options().sorties.clone();
        let donnees = self.options().donnees.clone();
        let _ = tokio::task::spawn_blocking(move || en_cours::effacer_les_restes(&sorties, &donnees, &nom)).await;
    }

    /// Ce que le moteur a écrit d'une création, quand tout y est (`en_cours::reponse_ecrite`).
    pub(crate) async fn reponse_ecrite(&self, creation: &EnCours) -> Option<Value> {
        en_cours::reponse_ecrite(&self.options().sorties, &self.options().donnees, creation).await
    }

    /// L'historique est gardé (les préférences de la page) : la prise s'écrit dans la base.
    pub(crate) async fn historique_garde(&self) -> bool {
        axolithe_store::reglages::lire(&self.options().base, axolithe_store::reglages::Cle::Preferences)
            .await
            .ok()
            .flatten()
            .and_then(|p| p.get("saveHistory").cloned())
            != Some(Value::Bool(false))
    }

    /// La fiche de la prise à venir, sans ce que le moteur dira (`#saveRecord`, ce qui se sait avant).
    fn fiche_sans_sorties(&self, proposition: &Proposition, travail: &Value, id: &str) -> Map<String, Value> {
        let mut parametres = proposition.parametres();
        // Filmé de nouveau : les poses données au moteur restent ; la taille de son clip, qu'il comparait au fichier,
        // non (sa taille est celle à laquelle il a été filmé).
        if let Some(refilm) = &proposition.refilm
            && let Value::Object(poses) = axolithe_agent::passages::refilm::parametres(&refilm.camera, None)
        {
            parametres.extend(poses);
        }
        let places = axolithe_models::workflows::travail::places_decrites(&proposition.workflow).len();
        let n = proposition.entrees.len();
        parametres.insert("reference_count".into(), json!(n));
        parametres.insert("reference_capacity".into(), json!(places));
        parametres.insert(
            "reference_mode".into(),
            json!(if n > 0 { "pixels" } else { "not_provided" }),
        );
        parametres.insert("reference_default_count".into(), json!(0));
        parametres.insert("reference_defaults".into(), json!([]));
        parametres.insert("workflow_digest".into(), json!(proposition.empreinte));
        parametres.insert(
            "pipeline".into(),
            travail.get("pipeline").cloned().unwrap_or(Value::Null),
        );
        let loras: Vec<Value> = proposition
            .travail
            .get("loras")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|l| json!({ "id": l.get("id"), "strength": l.get("strength") }))
            .collect();
        parametres.insert("loras".into(), Value::Array(loras));
        parametres.insert(
            "references".into(),
            Value::Array(
                proposition
                    .entrees
                    .iter()
                    .map(|e| {
                        let mut e = e.clone();
                        e.shift_remove("url");
                        Value::Object(e)
                    })
                    .collect(),
            ),
        );
        parametres.insert("replay_args".into(), Value::Object(proposition.arguments.clone()));
        parametres.insert(
            "native_components".into(),
            proposition.travail.get("components").cloned().unwrap_or(Value::Null),
        );
        if let Some(brouillon) = proposition
            .arguments
            .get("reuse_output")
            .filter(|b| axolithe_store::js::vrai(Some(b)))
        {
            parametres.insert("reused_from".into(), brouillon.clone());
        }
        if let Some(de) = &proposition.refaite_de {
            parametres.insert("remade_from".into(), Value::Object(de.clone()));
        }
        if let Some(versions) = &proposition.versions {
            parametres.insert("versions".into(), json!(versions));
        }
        if !proposition.changes.is_empty() {
            parametres.insert("user_overrides".into(), Value::Object(proposition.changes.clone()));
        }
        if !proposition.notes.is_empty() || !proposition.note_tenues.is_empty() {
            let mut notes = proposition.notes.clone();
            if !proposition.note_tenues.is_empty() {
                notes.push(proposition.note_tenues.clone());
            }
            parametres.insert("routing_notes".into(), json!(notes));
        }
        if !proposition.styles.is_empty() {
            parametres.insert("styles".into(), Value::Array(proposition.styles.clone()));
        }
        if proposition.graine_donnee || proposition.changes.contains_key("seed") {
            parametres.insert("seed_given".into(), json!(true));
        }
        if let Some(camera) = &proposition.camera {
            parametres.insert("camera".into(), camera.json());
            parametres.insert("camera_prompt".into(), json!(axolithe_agent::camera::phrase(camera)));
        }
        if !proposition.distribution.is_empty() {
            parametres.insert("cast_prompt".into(), json!(proposition.distribution));
        }
        if let Some(refilm) = &proposition.refilm {
            parametres.insert("refilm".into(), refilm.camera.fiche());
        }
        if matches!(proposition.maquette, Some(Maquette::Guidee(_))) {
            parametres.insert("maquette".into(), json!(true));
        }
        parametres.shift_remove("prompt");
        // Un clip filmé sous un autre angle est la même scène : son prompt est celui de son clip.
        let prompt = if let Some(refilm) = &proposition.refilm {
            Some(refilm.prompt.clone())
        } else if proposition.camera.is_some() || !proposition.distribution.is_empty() {
            proposition
                .parametres()
                .get("prompt")
                .and_then(Value::as_str)
                .map(str::to_string)
        } else {
            travail
                .get("parameters")
                .and_then(|p| p.get("prompt"))
                .and_then(Value::as_str)
                .map(str::to_string)
        }
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| {
            std::iter::once(axolithe_agent::transcription::nom_fait(proposition.verbe()))
                .chain(
                    proposition
                        .entrees
                        .iter()
                        .map(|e| axolithe_agent::valeur::dit(e.get("label"))),
                )
                .collect::<Vec<_>>()
                .join(" · ")
        });
        let mut fiche = Map::new();
        if proposition.media != Media::Image {
            fiche.insert("mediaType".into(), json!(proposition.media.nom()));
        }
        fiche.insert("provider".into(), json!("native"));
        fiche.insert("id".into(), json!(id));
        fiche.insert("conversationId".into(), json!(proposition.conversation));
        if let Some(appel) = proposition.id_d_appel() {
            fiche.insert("callId".into(), json!(appel));
        }
        if let Some(bobine) = &proposition.bobine {
            fiche.insert("bobine".into(), bobine.clone());
        }
        fiche.insert("workflowId".into(), json!(proposition.workflow.id()));
        fiche.insert("workflowName".into(), json!(proposition.workflow.nom()));
        fiche.insert("prompt".into(), json!(prompt));
        fiche.insert("parameters".into(), Value::Object(parametres));
        fiche
    }

    /// La prise rangée par la base (`en_cours::ranger`), puis sa fiche écrite dans son fichier.
    pub(crate) async fn ranger(
        &self,
        en_cours: &EnCours,
        reponse: &Value,
        durees: Option<&Value>,
    ) -> Result<Map<String, Value>, Probleme> {
        let options = self.options();
        let non_enregistree = |probleme: &Probleme| {
            let fait = match en_cours.media.as_str() {
                "video" => "de la vidéo",
                "audio" => "du son",
                "object" => "de l’objet 3D",
                _ => "de l’image",
            };
            if let Some(t) = self.etat().travail.as_mut() {
                t.avertissement = Some(format!(
                    "Historique {fait} non enregistré : {} Les liens restent disponibles dans cette session.",
                    probleme.texte()
                ));
            }
        };
        let (base, session) = (&options.base, &options.session);
        let rangee = en_cours::ranger(base, session, en_cours, reponse, durees, non_enregistree).await?;
        let sorties = self.options().sorties.clone();
        let version = self.options().version.clone();
        let ecrite_fiche = Value::Object(rangee.clone());
        let _ = tokio::task::spawn_blocking(move || {
            axolithe_media::fiche::ecrire_creation(&ecrite_fiche, &version, |rang| {
                let source = ecrite_fiche
                    .get("outputs")
                    .and_then(|s| s.get(rang))
                    .and_then(|s| s.get("source"))
                    .and_then(axolithe_store::medias::Source::depuis)?;
                axolithe_store::medias::fichier_genere(&sorties, &source)
                    .ok()
                    .map(|(chemin, _)| chemin)
            })
        })
        .await;
        Ok(rangee)
    }
}
