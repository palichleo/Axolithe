//! « Changer d'angle » pour le modèle de chat : un seul outil pour une vidéo et pour une image, donné quand un modèle d'ici sait le
//! faire. Il est lu à chaque tour : il ne liste ni ses modèles ni leurs réglages, et ne dit que ce qu'ils savent.

use axolithe_core::{Code, Probleme};
use serde_json::{Map, Value, json};

use super::{Catalogue, Disponibles, schema_de_role, schema_disponible};
use crate::camera::genre_d_angle;
use crate::passages::angle::CHANGER_D_ANGLE;
use crate::passages::refilm::{self, REFILM};
use crate::places::{Mot, table};
use crate::usages::usage_de;
use crate::valeur::{champ, vaut};

const IMAGE: &str = "image";
const VIDEO: &str = "video";

fn ids(liste: &[Mot]) -> Vec<&str> {
    liste.iter().map(|mot| mot.id.as_str()).collect()
}

impl Catalogue<'_> {
    /// Ce workflow montre une image déjà faite d'un autre angle.
    pub(super) fn tourne_une_image(&self, workflow: &Value) -> bool {
        self.sert(workflow, "create_image")
            && genre_d_angle(self.famille(workflow), "create_image") == "turn"
            && vaut(champ(champ(Some(workflow), "parameters"), "prompt"), "policy", "model")
            && self
                .places(workflow, "source", "create_image")
                .iter()
                .any(|place| self.media_de_place(workflow, place) == Some(IMAGE))
    }

    fn change_l_angle(&self, workflow: &Value, media: &str) -> bool {
        if media == VIDEO {
            self.sert(workflow, REFILM)
        } else {
            media == IMAGE && self.tourne_une_image(workflow)
        }
    }

    /// Le modèle qui montre une prise de ce média d'un autre angle : le meilleur de ceux d'ici ; sinon un modèle libre, à
    /// télécharger. Un modèle à conditions absent n'est que nommé.
    pub fn qui_change_l_angle(&self, media: &str) -> Result<&Value, Probleme> {
        let (usage, verbe, quoi) = if media == VIDEO {
            ("camera", REFILM, "d’une vidéo")
        } else {
            ("image_edit", "create_image", "d’une image")
        };
        let sait = |workflow: &&Value| self.change_l_angle(workflow, media);
        let ici = self
            .workflows
            .iter()
            .filter(|w| Self::propose(w))
            .filter(sait)
            .collect();
        let libres = self.a_proposer(verbe).into_iter().filter(sait).collect();
        [ici, libres]
            .into_iter()
            .find_map(|liste| self.du_meilleur(liste, usage_de(usage)).first().copied())
            .ok_or_else(
                || match self.aucun_libre(verbe, "refilme une vidéo").filter(|_| media == VIDEO) {
                    Some(dit) => Probleme::new(Code::RaisonDite).avec("raison", dit),
                    None => Probleme::new(Code::AngleAucunModele).avec("quoi", quoi),
                },
            )
    }

    /// L'outil, tel que le modèle de chat le reçoit ; rien sans modèle ici, ni tant que la conversation n'a rien à montrer.
    pub(super) fn outil_d_angle(&self, disponibles: Option<&Disponibles>, capable: bool) -> Option<Value> {
        if !capable && disponibles.is_some_and(Disponibles::aucune) {
            return None;
        }
        let ici: Vec<&Value> = self.workflows.iter().filter(|w| Self::propose(w)).collect();
        let medias: Vec<&str> = [VIDEO, IMAGE]
            .into_iter()
            .filter(|media| ici.iter().any(|w| self.change_l_angle(w, media)))
            .collect();
        let quoi = match medias.as_slice() {
            [] => return None,
            [VIDEO] => "a video",
            [_] => "an image",
            _ => "a video or an image",
        };
        let video = medias.contains(&VIDEO);
        // La distance d'une vidéo, quand un modèle d'ici la prend.
        let loin = ici
            .iter()
            .filter(|w| self.sert(w, REFILM))
            .any(|w| refilm::bornes(self.famille(w)).is_some_and(|b| b.orbite.distance.min < b.orbite.distance.max));
        let medias = json!(medias);
        let mut source = match disponibles.filter(|_| !capable) {
            Some(disponibles) => schema_disponible(&medias, disponibles),
            None => schema_de_role(&medias, None, capable),
        };
        source["description"] = json!("The take to show from elsewhere.");
        let table = table();
        let cote = json!({"type": "string", "enum": ids(&table.sides)});
        let hauteur = json!({"type": "string", "enum": ids(&table.heights)});
        let avec = |mut schema: Value, dit: &str| {
            schema["description"] = json!(dit);
            schema
        };
        let mut proprietes = Map::new();
        proprietes.insert("source".into(), source);
        proprietes.insert(
            "side".into(),
            avec(
                cote.clone(),
                "Where the camera stands. left, right: in profile. Omit it to stay in front.",
            ),
        );
        proprietes.insert(
            "height".into(),
            avec(
                hauteur.clone(),
                "low: looking up. elevated, high: looking down. Omit it to stay level.",
            ),
        );
        if loin || medias.as_array().is_some_and(|m| m.contains(&json!(IMAGE))) {
            let dit = if video && !loin {
                "Only when asked: nearer or farther. Images only."
            } else {
                "Only when asked: nearer or farther."
            };
            proprietes.insert(
                "distance".into(),
                json!({"type": "string", "enum": ids(&table.shots), "description": dit}),
            );
        }
        if video {
            proprietes.insert(
                "from".into(),
                json!({
                    "type": "object",
                    "properties": {"side": cote, "height": hauteur},
                    // (Avec ces deux exemples, Qwen 4 donne le départ douze fois sur douze, neuf sans eux : mesuré le 31/12.)
                    "description": "When the camera moves during the video, as in « tourne autour » or « de face à profil »: where it starts. side and height are then where it ends.",
                }),
            );
        }
        Some(json!({
            "type": "function",
            "function": {
                "name": CHANGER_D_ANGLE,
                "description": format!("Show {quoi} already made from another camera angle: same scene, same moment. A new take is made, the first one stays. Not to make it again, nor to change what it shows."),
                "parameters": {"type": "object", "properties": proprietes, "required": ["source"], "additionalProperties": false},
            },
        }))
    }
}
