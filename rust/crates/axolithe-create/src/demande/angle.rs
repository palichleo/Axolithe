//! « Refilme la vidéo 3 vue de côté » : un autre angle, demandé avec des mots. Une vidéo est refilmée, une image remontrée ; le
//! modèle se choisit ici, et ce qu'il ne sait pas faire est dit.

use axolithe_agent::catalogue::Catalogue;
use axolithe_agent::passages::angle;
use axolithe_agent::passages::refilm::{self, REFILM, depart};
use axolithe_core::{Code, Probleme};
use axolithe_models::workflows::Workflow;
use serde_json::{Map, Value, json};

use crate::createur::Createur;

/// Ce qu'un angle demandé devient.
pub(super) enum Angle {
    /// Ce verbe, avec les arguments récrits.
    AFaire(&'static str),
    /// Le modèle libre qui le ferait se télécharge.
    Manque(Value),
}

impl Createur {
    pub(super) async fn angle_demande(
        &self,
        arguments: &mut Map<String, Value>,
        conversation: &str,
        notes: &mut Vec<String>,
    ) -> Result<Angle, Probleme> {
        let demandee =
            angle::lire(&Value::Object(arguments.clone()))?.ok_or_else(|| Probleme::new(Code::AngleInchange))?;
        let mut source = arguments
            .get("source")
            .and_then(Value::as_object)
            .cloned()
            .ok_or_else(|| Probleme::new(Code::SourceUneSeule).avec("role", "source"))?;
        let media = self.media_de(&mut source, conversation).await?;
        let workflows = self.monde().workflows().await?;
        let familles = self.monde().familles();
        let catalogue = Catalogue {
            workflows: &workflows,
            familles: &familles,
        };
        let workflow = catalogue.qui_change_l_angle(&media)?;
        if workflow.get("ready") == Some(&Value::Bool(false)) {
            return Ok(Angle::Manque(workflow.clone()));
        }
        // (D'une vidéo, les mots attendent son modèle : ses bornes disent la place de la caméra, `refilm`.)
        if media == "video" {
            return Ok(Angle::AFaire(REFILM));
        }
        let (camera, dites) = angle::d_une_image(&demandee)?;
        notes.extend(dites);
        let id = axolithe_agent::valeur::dit(workflow.get("id"));
        *arguments = angle::appel_d_une_image(Value::Object(source), &camera, &id);
        Ok(Angle::AFaire("create_image"))
    }

    /// La taille d'un clip refilmé que personne n'a choisie, d'après ce que cet ordinateur a déjà pris pour en refilmer.
    pub(super) async fn taille_de_depart(
        &self,
        workflow: &Workflow,
        fait: &refilm::Format,
        clip: &Value,
        bornes: &refilm::Bornes,
    ) -> refilm::Taille {
        let durees = self.durees().await;
        depart::taille_de_depart(fait, clip, bornes, |taille| {
            let parametres = Map::from_iter([
                ("width".to_string(), json!(taille.largeur)),
                ("height".to_string(), json!(taille.hauteur)),
                ("frames".to_string(), json!(fait.images)),
            ]);
            // (Une seule entrée : le clip.)
            durees.attendue(&self.cle_des_durees_de(workflow.id(), &parametres, 1), &parametres)
        })
    }
}
