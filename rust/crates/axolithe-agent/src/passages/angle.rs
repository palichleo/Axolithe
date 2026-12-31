//! Un autre angle demandé avec des mots (l'outil `change_angle` du modèle de chat) : un côté, une hauteur, une distance, et d'où la
//! caméra part quand elle bouge. Le modèle ne dit jamais un degré : un mot couvre une étendue, et la caméra prend, dans ce mot, la
//! place la plus proche que le modèle de vidéo ou d'image sache faire. Aucune : la plus proche de toutes, et c'est dit.

use axolithe_core::textes::texte as phrase;
use axolithe_core::{Code, Probleme};
use serde_json::{Map, Value, json};

use super::orbite::{self, Bornes, Intervalle, Pose};
use crate::camera::{self, Camera};
use crate::places::{Mot, du_plus_pres, mot, sans_tour, table};

pub const CHANGER_D_ANGLE: &str = "change_angle";
/// Ce que l'appel dit de la caméra ; le reste est la prise.
pub const MOTS: [&str; 4] = ["side", "height", "distance", "from"];
const HAUTEUR: &str = "level";
const PLAN: &str = "medium";
const COTE: &str = "front";

/// Une place, dans les mots de la table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub cote: &'static Mot,
    pub hauteur: &'static Mot,
    pub plan: &'static Mot,
}

/// Ce qui est demandé : la place tenue, ou celle de la fin avec celle du début.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Demandee {
    pub fin: Place,
    pub debut: Option<Place>,
}

fn lu(donnee: Option<&Value>, cle: &str, liste: &'static [Mot], sinon: &str) -> Result<&'static Mot, Probleme> {
    let refus = || {
        let connus: Vec<&str> = liste.iter().map(|mot| mot.id.as_str()).collect();
        Probleme::new(Code::AngleMotInconnu)
            .avec("cle", cle)
            .avec("liste", connus.join(", "))
    };
    match donnee.and_then(|d| d.get(cle)) {
        None | Some(Value::Null) => mot(liste, sinon),
        Some(Value::String(dit)) => mot(liste, dit),
        Some(_) => None,
    }
    .ok_or_else(refus)
}

impl Place {
    fn mots(&self) -> [&'static Mot; 3] {
        [self.cote, self.hauteur, self.plan]
    }

    /// Celle de la prise : rien n'y change.
    fn de_face(&self) -> bool {
        self.cote.id == COTE && self.hauteur.id == HAUTEUR
    }

    /// « Profil gauche, plongée » : le côté, puis ce qui s'écarte de l'ordinaire, comme sous la boule.
    pub fn dite(&self) -> String {
        let [cote, reste @ ..] = self.mots();
        std::iter::once(cote.name.clone())
            .chain(
                reste
                    .iter()
                    .filter(|mot| !mot.said.is_empty())
                    .map(|mot| mot.name.to_lowercase()),
            )
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn pose(&self, distance: f64) -> Pose {
        Pose {
            azimut: self.cote.at,
            elevation: self.hauteur.at,
            distance,
        }
    }
}

/// La demande d'un appel ; rien quand il ne dit aucun de ces mots (la caméra placée à la main, en degrés).
pub fn lire(arguments: &Value) -> Result<Option<Demandee>, Probleme> {
    if !MOTS.iter().any(|cle| arguments.get(cle).is_some_and(|v| !v.is_null())) {
        return Ok(None);
    }
    let table = table();
    let place = |donnee: Option<&Value>, cote: &str, hauteur: &str, plan: &'static Mot| {
        Ok::<_, Probleme>(Place {
            cote: lu(donnee, "side", &table.sides, cote)?,
            hauteur: lu(donnee, "height", &table.heights, hauteur)?,
            plan,
        })
    };
    let plan = lu(Some(arguments), "distance", &table.shots, PLAN)?;
    let fin = place(Some(arguments), COTE, HAUTEUR, plan)?;
    // Ce que le départ ne dit pas est comme à l'arrivée : « de face à profil » garde sa hauteur.
    let debut = match arguments.get("from") {
        None | Some(Value::Null) => None,
        depart => Some(place(depart, &fin.cote.id, &fin.hauteur.id, plan)?).filter(|debut| *debut != fin),
    };
    Ok(Some(Demandee { fin, debut }))
}

fn mots_de(pose: &Pose) -> (Option<&'static Mot>, Option<&'static Mot>) {
    let table = table();
    (
        du_plus_pres(&table.sides, pose.azimut, true),
        du_plus_pres(&table.heights, pose.elevation, false),
    )
}

/// Ce que le modèle fait de plus proche de cette place : dans les mêmes mots s'il le peut. Vrai : ce sont les mêmes.
fn a_sa_portee(place: &Place, distance: f64, bornes: &Bornes) -> Option<(Pose, bool)> {
    let voulue = place.pose(distance);
    let entre = |valeur: f64, bornes: Intervalle| valeur >= bornes.min && valeur <= bornes.max;
    let tient = |pose: &Pose| {
        entre(pose.azimut, bornes.azimut)
            && entre(pose.elevation, bornes.elevation)
            && orbite::zone(pose, bornes) != orbite::Place::Hors
    };
    if tient(&voulue) {
        return Some((voulue, true));
    }
    let siens = mots_de(&voulue);
    let autres_mots = |pose: &Pose| mots_de(pose) != siens;
    let loin = |pose: &Pose| sans_tour(pose.azimut - voulue.azimut).hypot(pose.elevation - voulue.elevation);
    let degres = |bornes: Intervalle| (bornes.min.ceil() as i64..=bornes.max.floor() as i64).rev();
    let proche = degres(bornes.azimut)
        .flat_map(|azimut| degres(bornes.elevation).map(move |elevation| (azimut as f64, elevation as f64)))
        .map(|(azimut, elevation)| Pose {
            azimut,
            elevation,
            distance,
        })
        .filter(tient)
        .min_by(|a, b| autres_mots(a).cmp(&autres_mots(b)).then(loin(a).total_cmp(&loin(b))))?;
    if !autres_mots(&proche) {
        return Some((proche, true));
    }
    // D'autres mots : leur place à eux, quand elle se fait.
    let nette = match mots_de(&proche) {
        (Some(cote), Some(hauteur)) => Some(
            Place {
                cote,
                hauteur,
                ..*place
            }
            .pose(distance),
        )
        .filter(tient),
        _ => None,
    };
    Some((nette.unwrap_or(proche), false))
}

fn note_du_plus_proche(place: &Place) -> String {
    phrase(Code::AngleLePlusProche, &[("demande", place.dite().to_lowercase())])
}

/// La caméra d'une vidéo à refilmer, telle que `refilm::camera` la lit, et ce qui s'en écarte de la demande.
pub fn d_une_video(demandee: &Demandee, bornes: &Bornes) -> Result<(Value, Vec<String>), Probleme> {
    let voulue = demandee.fin.plan.at;
    let distance = voulue.clamp(bornes.distance.min, bornes.distance.max);
    let sans_la_distance = || match &bornes.distance.indisponible {
        Some(dit) => dit.clone(),
        None => note_du_plus_proche(&demandee.fin),
    };
    let poses = [Some(demandee.fin), demandee.debut];
    if poses.iter().flatten().all(Place::de_face) && (distance == 1.0 || bornes.pres > 0.0) {
        return Err(if distance != voulue {
            Probleme::new(Code::RaisonDite).avec("raison", sans_la_distance())
        } else if distance == 1.0 {
            Probleme::new(Code::AngleInchange)
        } else {
            Probleme::new(Code::OrbitePres)
        });
    }
    let mut notes = Vec::new();
    let mut camera = Map::new();
    for (cle, place) in ["camera", "camera_start"].into_iter().zip(poses) {
        let Some(place) = place else { continue };
        let (pose, exacte) = a_sa_portee(&place, distance, bornes).ok_or_else(|| Probleme::new(Code::OrbiteHors))?;
        if !exacte {
            notes.push(note_du_plus_proche(&Place {
                plan: ordinaire(),
                ..place
            }));
        }
        camera.insert(cle.into(), pose.json());
    }
    if distance != voulue {
        notes.push(sans_la_distance());
    }
    Ok((Value::Object(camera), notes))
}

fn ordinaire() -> &'static Mot {
    let plans = &table().shots;
    mot(plans, PLAN).unwrap_or(&plans[0])
}

/// L'angle d'une image à remontrer : son modèle ne passe pas derrière le sujet. (Une image n'a pas de départ.)
pub fn d_une_image(demandee: &Demandee) -> Result<(Camera, Vec<String>), Probleme> {
    let place = demandee.fin;
    if place.de_face() && place.plan.id == PLAN {
        return Err(Probleme::new(Code::AngleInchange));
    }
    let table = table();
    let montre = |cote: &&Mot| cote.at.abs() <= table.turn;
    let (cote, notes) = if montre(&place.cote) {
        (place.cote, Vec::new())
    } else {
        let loin = |cote: &Mot| sans_tour(cote.at - place.cote.at).abs();
        let proche = table
            .sides
            .iter()
            .filter(montre)
            .min_by(|a, b| loin(a).total_cmp(&loin(b)));
        (proche.unwrap_or(place.cote), vec![note_du_plus_proche(&place)])
    };
    Ok((camera::tourne_vers(&cote.id, &place.hauteur.id, &place.plan.id), notes))
}

/// L'appel d'une image, comme le Studio le demande : remontrée de là, sous le nom de son angle, par ce modèle.
pub fn appel_d_une_image(source: Value, camera: &Camera, workflow: &str) -> Map<String, Value> {
    Map::from_iter([
        ("source".to_string(), source),
        ("camera".to_string(), json!(camera.mouvement)),
        ("prompt".to_string(), json!(camera::nom(camera))),
        ("workflow".to_string(), json!(workflow)),
    ])
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::passages::refilm;

    fn bornes() -> Bornes {
        refilm::bornes(crate::passages::essais_communs::manifestes().get("ltx25_refilm"))
            .unwrap()
            .orbite
    }

    fn demandee(arguments: Value) -> Demandee {
        lire(&arguments).unwrap().unwrap()
    }

    /// Les mots que la page lira de la caméra faite, et ce qui est dit.
    fn faite(arguments: Value) -> (String, Vec<String>) {
        let (camera, notes) = d_une_video(&demandee(arguments), &bornes()).unwrap();
        let dite = |cle: &str| {
            let pose = camera.get(cle)?;
            let n = |cle: &str| pose[cle].as_f64().unwrap();
            let (cote, hauteur) = mots_de(&Pose {
                azimut: n("azimuth"),
                elevation: n("elevation"),
                distance: 1.0,
            });
            Some(
                Place {
                    cote: cote?,
                    hauteur: hauteur?,
                    plan: ordinaire(),
                }
                .dite(),
            )
        };
        // Tout ce qui sort d'ici est accepté par la caméra du Studio.
        let toutes = refilm::bornes(crate::passages::essais_communs::manifestes().get("ltx25_refilm")).unwrap();
        refilm::camera(&camera, &toutes).unwrap();
        let mots: Vec<String> = ["camera_start", "camera"].into_iter().filter_map(dite).collect();
        (mots.join(" → "), notes)
    }

    #[test]
    fn un_mot_devient_la_place_que_le_modele_sait_faire() {
        let nette = |arguments: Value| {
            let (mots, notes) = faite(arguments);
            assert!(notes.is_empty(), "{notes:?}");
            mots
        };
        assert_eq!(nette(json!({ "side": "left" })), "Profil gauche");
        // (90°, 30°) est hors de sa zone : la même place, un peu moins loin, garde ses deux mots.
        assert_eq!(
            nette(json!({ "side": "left", "height": "elevated" })),
            "Profil gauche, plongée"
        );
        assert_eq!(
            nette(json!({ "side": "right", "height": "low" })),
            "Profil droit, contre-plongée"
        );
        assert_eq!(nette(json!({ "height": "high" })), "Face, de haut");
        assert_eq!(
            nette(json!({ "side": "right", "from": { "side": "front" } })),
            "Face → Profil droit"
        );
        // Le départ garde la hauteur de l'arrivée.
        assert_eq!(
            nette(json!({ "side": "front_left", "height": "elevated", "from": { "side": "front" } })),
            "Face, plongée → 3/4 gauche, plongée"
        );
    }

    #[test]
    fn un_angle_qu_il_ne_fait_pas_est_dit_et_le_plus_proche_se_propose() {
        let (mots, notes) = faite(json!({ "side": "back" }));
        assert_eq!(mots, "Profil droit");
        assert_eq!(notes, ["Cet angle (dos) ne se fait pas : voici le plus proche."]);
        assert_eq!(faite(json!({ "side": "back_left" })).0, "Profil gauche");
        let (mots, notes) = faite(json!({ "side": "left", "height": "high" }));
        assert_eq!(mots, "Profil gauche, plongée");
        assert_eq!(
            notes,
            ["Cet angle (profil gauche, de haut) ne se fait pas : voici le plus proche."]
        );
        // La distance demandée avec un angle : l'angle se fait, et ce qui manque est dit.
        let (mots, notes) = faite(json!({ "side": "left", "distance": "close" }));
        assert_eq!(mots, "Profil gauche");
        assert_eq!(notes.len(), 1);
        assert!(notes[0].starts_with("La distance"), "{notes:?}");
    }

    #[test]
    fn ce_qui_ne_change_rien_est_refuse_avec_sa_raison() {
        let refus = |arguments: Value| d_une_video(&demandee(arguments), &bornes()).unwrap_err();
        assert_eq!(refus(json!({ "side": "front" })).code, Code::AngleInchange);
        // « De plus près », et ce modèle garde sa distance : c'est elle qui est dite.
        assert!(refus(json!({ "distance": "close" })).texte().starts_with("La distance"));
        let mut libre = bornes();
        libre.distance = orbite::Distance {
            min: 0.5,
            max: 2.0,
            indisponible: None,
        };
        libre.pres = 0.0;
        let (camera, notes) = d_une_video(&demandee(json!({ "side": "left", "distance": "close" })), &libre).unwrap();
        assert_eq!((camera["camera"]["distance"].as_f64(), notes.len()), (Some(0.6), 0));
        assert_eq!(lire(&json!({ "source": {} })).unwrap(), None);
        assert_eq!(
            lire(&json!({ "side": "profil" })).unwrap_err().code,
            Code::AngleMotInconnu
        );
        assert_eq!(lire(&json!({ "side": 90 })).unwrap_err().code, Code::AngleMotInconnu);
    }

    #[test]
    fn une_image_est_remontree_jusqu_au_profil() {
        let image = |arguments: Value| d_une_image(&demandee(arguments));
        let (camera, notes) = image(json!({ "side": "left", "height": "elevated", "distance": "close" })).unwrap();
        assert_eq!(
            (camera.mouvement.as_str(), notes.len()),
            ("turn:left:elevated:close", 0)
        );
        let (camera, notes) = image(json!({ "side": "back_left" })).unwrap();
        assert_eq!((camera.mouvement.as_str(), notes.len()), ("turn:left:level:medium", 1));
        assert!(image(json!({ "distance": "close" })).is_ok());
        assert_eq!(
            image(json!({ "from": { "side": "left" } })).unwrap_err().code,
            Code::AngleInchange
        );
    }
}
