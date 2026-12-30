//! Créer à côté du modèle de chat ouvert : sur sa carte, dans la place qu'il y laisse, ou sur une autre. Le moteur calcule
//! les temps (`place`, runner/beside.py) ; ici, ce qu'il lui faut savoir : ce qui est libre, ce que le modèle tient, et ce
//! qu'il a mis à laisser sa carte puis à revenir. Aucun seuil : la façon la plus courte, et, dès qu'une chose manque, celle de
//! toujours, le modèle sorti.

use std::sync::atomic::Ordering;
use std::time::Duration;

use axolithe_core::Probleme;
use axolithe_create::monde::Placee;
use axolithe_engines::etat::EtatModele;
use axolithe_engines::llama::Pose;
use axolithe_machine::affectation::creation::Choisie;
use axolithe_machine::cartes::{CAPACITE_GENERATION, Carte};
use axolithe_store::reglages::{self, Cle};
use futures_util::future::join_all;
use serde_json::{Value, json};

use super::{Affectation, local};
use crate::etat::Etat;

const GIO: f64 = 1024.0 * 1024.0 * 1024.0;
/// Les modèles dont les temps sont gardés : les derniers vus.
const GARDES: usize = 24;
/// Tous les combien voir s'il répond, pendant une création à côté de lui.
const REGARD: Duration = Duration::from_millis(250);

/// Ce qu'un modèle de chat a mis, la dernière fois, à laisser sa carte à une création (la conversation gardée comprise) et à
/// revenir, en secondes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Temps {
    sortie: f64,
    retour: f64,
}

/// Lequel des deux.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trajet {
    Sortie,
    Retour,
}

impl Trajet {
    fn nom(self) -> &'static str {
        match self {
            Trajet::Sortie => "sortie",
            Trajet::Retour => "retour",
        }
    }
}

/// Les temps gardés, celui-ci à jour : le modèle (`cle`, avec ses réglages) passe en dernier, les plus vieux partent.
fn garder(avant: Option<&Value>, cle: &str, trajet: Trajet, secondes: f64) -> Value {
    let mut tous: Vec<Value> = avant.and_then(Value::as_array).cloned().unwrap_or_default();
    let mut sien = tous
        .iter()
        .position(|un| un.get("cle").and_then(Value::as_str) == Some(cle))
        .map_or_else(|| json!({ "cle": cle }), |rang| tous.remove(rang));
    sien[trajet.nom()] = json!(secondes);
    tous.push(sien);
    let trop = tous.len().saturating_sub(GARDES);
    tous.drain(..trop);
    Value::Array(tous)
}

fn temps(gardes: Option<&Value>, cle: &str) -> Option<Temps> {
    let sien = gardes?
        .as_array()?
        .iter()
        .find(|un| un.get("cle").and_then(Value::as_str) == Some(cle))?;
    let lu = |trajet: Trajet| sien.get(trajet.nom()).and_then(Value::as_f64);
    Some(Temps {
        sortie: lu(Trajet::Sortie)?,
        retour: lu(Trajet::Retour)?,
    })
}

/// Le modèle de chat vient de faire ce trajet pour une création.
pub async fn retenir(etat: &Etat, pose: Option<Pose>, trajet: Trajet, duree: Duration) {
    let Some(pose) = pose else { return };
    let garde: Result<Value, Probleme> = reglages::changer(&etat.base, Cle::DureesDuChat, move |avant| {
        Ok(garder(avant, &pose.cle, trajet, duree.as_secs_f64()))
    })
    .await;
    if let Err(probleme) = garde {
        tracing::warn!("temps du modèle de chat pas gardé : {probleme}");
    }
}

/// Le modèle de chat revient depuis `depart` : son retour est retenu une fois prêt. Arrêté, ou en échec : rien.
pub async fn voir_revenir(etat: Etat, depart: std::time::Instant) {
    loop {
        match etat.moteurs.chat.etat_seul() {
            EtatModele::Ready => break,
            EtatModele::Loading => {}
            EtatModele::Stopped | EtatModele::Stopping | EtatModele::Error => return,
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let pose = etat.moteurs.chat.pose();
    retenir(&etat, pose, Trajet::Retour, depart.elapsed()).await;
}

/// Ce que le modèle de chat tient de chaque carte : ce qu'elles avaient de libre quand il s'est ouvert, moins ce qu'elles en
/// ont maintenant. Rien quand on ne l'a pas vu.
pub(super) fn tenu(pose: &Pose, carte: &str, a_l_ouverture: Option<f64>, libre: f64) -> Option<f64> {
    let dessus = pose
        .cartes
        .as_ref()
        .is_none_or(|cartes| cartes.is_empty() || cartes.iter().any(|sienne| sienne == carte));
    if dessus {
        a_l_ouverture.map(|avant| (avant - libre).max(0.0))
    } else {
        Some(0.0)
    }
}

/// Ce que ses cartes ne tiennent pas de lui : verrouillé en mémoire vive (`reserve`), ou lu dans son fichier à la demande.
fn en_memoire_vive(pose: &Pose, sur_les_cartes: f64) -> (f64, f64) {
    let reste = if pose.entier {
        0.0
    } else {
        (pose.fichiers as f64 - sur_les_cartes).max(0.0)
    };
    if pose.reserve { (reste, 0.0) } else { (0.0, reste) }
}

impl Affectation {
    /// La création (`travail`, tel que le moteur le reçoit) à côté du modèle de chat ouvert, quand c'est la façon la plus
    /// courte. Sinon, le journal dit pourquoi elle se fait comme toujours.
    pub async fn placer(&self, travail: &Value) -> Option<Placee> {
        self.calculer(travail)
            .await
            .inspect_err(|raison| tracing::info!("création, le modèle de chat ouvert : comme toujours ({raison})"))
            .ok()
    }

    async fn calculer(&self, travail: &Value) -> Result<Placee, &'static str> {
        let etat = self.etat().ok_or("Axolithe se ferme")?;
        let chat = &etat.moteurs.chat;
        let ouvert = local(&etat) && chat.etat_seul() == EtatModele::Ready;
        let pose = chat
            .pose()
            .filter(|pose| ouvert && pose.couches_gpu != 0)
            .ok_or("il n'est pas ouvert sur une carte")?;
        let gardes = reglages::lire(&etat.base, Cle::DureesDuChat).await.ok().flatten();
        let temps = temps(gardes.as_ref(), &pose.cle).ok_or("sa sortie et son retour n'ont pas encore été vus")?;
        let planificateur = self.deja_lu().ok_or("les cartes ne sont pas lues")?;
        let plan = self.dernier().ok_or("les cartes ne sont pas comptées")?;
        // `CUDA_VISIBLE_DEVICES` mis par l'utilisateur : laquelle est celle du moteur ne se sait pas.
        if planificateur.rien_a_choisir() && plan.cartes.len() > 1 {
            return Err("CUDA_VISIBLE_DEVICES est choisi à la main");
        }
        let cartes = eligibles(
            &plan.cartes,
            plan.placement.generation.first(),
            plan.choix.generation.as_str(),
        );
        let lues = join_all(cartes.iter().map(|carte| async {
            let libre = self.memoire_de(&carte.id).await?.libre + self.rendu_par_la_dictee(&carte.id);
            let avant = self.libre_a_l_ouverture(&carte.id);
            Some((carte.id.clone(), libre, tenu(&pose, &carte.id, avant, libre)?))
        }))
        .await;
        // La première est l'habituelle, celle où la création se ferait sans lui : sans elle, rien à comparer.
        if !lues.first().is_some_and(Option::is_some) {
            return Err("ce qu'il tient de la carte habituelle ne se sait pas");
        }
        let lues: Vec<(String, f64, f64)> = lues.into_iter().flatten().collect();
        let (verrouille, lu) = en_memoire_vive(&pose, lues.iter().map(|(_, _, tenu)| tenu).sum());
        let cartes: Vec<Value> = lues
            .iter()
            .map(|(id, libre, tenu)| json!({ "id": id, "freeGiB": libre / GIO, "heldGiB": tenu / GIO }))
            .collect();
        let demande = json!({
            "job": travail,
            "cards": cartes,
            "chat": {
                "lockedGiB": verrouille / GIO,
                "mappedGiB": lu / GIO,
                "leavesSeconds": temps.sortie,
                "returnsSeconds": temps.retour,
                "answered": self.a_repondu.swap(false, Ordering::Relaxed),
            },
        });
        let reponse = etat.moteur_python.placer(demande).await;
        let reponse = reponse.ok_or("le moteur n'a pas répondu à temps")?;
        tracing::info!("création, le modèle de chat ouvert : {reponse} (cartes : {cartes:?}, {temps:?})");
        match reponse.get("way").and_then(Value::as_str) {
            Some("beside") => {}
            Some(_) => return Err("le sortir est plus court"),
            None => return Err("le moteur n'a pas encore vu cette famille sur cette carte"),
        }
        let dit = |cle: &str| reponse.get(cle).ok_or("la réponse du moteur est incomplète");
        let carte = dit("card")?.as_str().unwrap_or_default().to_string();
        let place = dit("needs")?.clone();
        let ensemble = pose
            .cartes
            .as_ref()
            .is_none_or(|siennes| siennes.is_empty() || siennes.contains(&carte));
        // Un ordinateur d'une carte : le moteur y est.
        let deja = planificateur.rien_a_choisir() || self.carte_de_la_generation().as_ref() == Some(&carte);
        Ok(Placee {
            carte: self.nommer(Choisie {
                carte,
                chat_reste: true,
                ensemble,
            }),
            deja,
            place,
        })
    }

    /// Attend cette création, faite à côté du modèle de chat, et retient s'il a répondu à quelqu'un pendant : il l'a
    /// ralentie, et le temps qu'elle a mis ne dit rien de la suivante.
    pub async fn suivre<T>(&self, creation: impl Future<Output = T>, repond: impl Fn() -> bool) -> T {
        self.a_repondu.store(false, Ordering::Relaxed);
        tokio::pin!(creation);
        loop {
            tokio::select! {
                faite = &mut creation => return faite,
                () = tokio::time::sleep(REGARD) => {
                    if repond() {
                        self.a_repondu.store(true, Ordering::Relaxed);
                    }
                }
            }
        }
    }

    /// Le modèle de chat quitte la carte de la création en cours.
    pub fn seul(&self) {
        let mut choisie = self.choisie.write().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(choisie) = choisie.as_mut() {
            (choisie.chat_reste, choisie.ensemble) = (false, false);
        }
    }

    /// La création en cours se fait sur la carte du modèle de chat, qui y reste.
    pub(super) fn ensemble(&self) -> bool {
        self.en_cours().is_some_and(|choisie| choisie.ensemble)
    }

    pub(super) fn libre_a_l_ouverture(&self, carte: &str) -> Option<f64> {
        let libres = self.libres.read().unwrap_or_else(std::sync::PoisonError::into_inner);
        libres.get(carte).copied()
    }
}

/// Les cartes où la création pourrait se faire, l'habituelle d'abord ; elle seule quand l'utilisateur l'a choisie.
fn eligibles(cartes: &[Carte], habituelle: Option<&String>, choisie: &str) -> Vec<Carte> {
    let premiere = match (habituelle, cartes) {
        (_, [seule]) => Some(seule),
        (Some(habituelle), _) => cartes.iter().find(|carte| carte.id == *habituelle),
        (None, _) => None,
    };
    let Some(premiere) = premiere else { return Vec::new() };
    let autres = cartes
        .iter()
        .filter(|carte| carte.id != premiere.id && choisie != premiere.id)
        .filter(|carte| carte.compute_cap.is_none_or(|capacite| capacite >= CAPACITE_GENERATION));
    std::iter::once(premiere).chain(autres).cloned().collect()
}

#[cfg(test)]
mod essais {
    use super::*;

    /// (27/12) Une réponse pendant une image, faite en 29 s au lieu de 23 : le modèle de chat sortait aux suivantes.
    #[tokio::test]
    async fn une_reponse_pendant_la_creation_se_retient_jusqu_a_la_suivante() {
        let cartes = Affectation::default();
        let dure = async |repond: bool| {
            let creation = async {
                tokio::time::sleep(REGARD * 2).await;
                7
            };
            assert_eq!(cartes.suivre(creation, || repond).await, 7);
            cartes.a_repondu.load(Ordering::Relaxed)
        };
        assert!(!dure(false).await);
        assert!(dure(true).await);
        assert!(!dure(false).await, "celle d'avant ne compte plus");
    }

    fn pose(cartes: Option<Vec<&str>>, entier: bool, reserve: bool) -> Pose {
        Pose {
            cle: "un modèle".into(),
            cartes: cartes.map(|cartes| cartes.into_iter().map(str::to_string).collect()),
            entier,
            reserve,
            couches_gpu: 999,
            fichiers: (20.0 * GIO) as u64,
        }
    }

    #[test]
    fn les_temps_d_un_modele_sont_ceux_de_la_derniere_fois_et_il_faut_les_deux() {
        let un = garder(None, "a", Trajet::Sortie, 2.5);
        assert_eq!(temps(Some(&un), "a"), None);
        let deux = garder(Some(&un), "a", Trajet::Retour, 30.0);
        let trois = garder(Some(&deux), "b", Trajet::Sortie, 1.0);
        let quatre = garder(Some(&trois), "a", Trajet::Retour, 20.0);
        let attendu = Temps {
            sortie: 2.5,
            retour: 20.0,
        };
        assert_eq!(temps(Some(&quatre), "a"), Some(attendu));
        assert_eq!(temps(Some(&quatre), "b"), None);
        assert_eq!(temps(None, "a"), None);
        // Les plus vieux partent, celui qui vient de servir reste.
        let mut tous = quatre;
        for n in 0..GARDES - 1 {
            tous = garder(Some(&tous), &format!("autre {n}"), Trajet::Sortie, 1.0);
        }
        assert_eq!(tous.as_array().map(Vec::len), Some(GARDES));
        assert_eq!(temps(Some(&tous), "a"), Some(attendu));
        assert!(tous.as_array().unwrap().iter().all(|un| un["cle"] != "b"));
    }

    #[test]
    fn ce_que_le_modele_tient_se_voit_a_ce_que_sa_carte_avait_avant_lui() {
        let sur_la_une = pose(Some(vec!["1"]), true, false);
        assert_eq!(tenu(&sur_la_une, "1", Some(22.0), 6.0), Some(16.0));
        assert_eq!(tenu(&sur_la_une, "2", None, 11.0), Some(0.0));
        assert_eq!(
            tenu(&sur_la_une, "1", None, 6.0),
            None,
            "jamais vue : rien ne se compare"
        );
        // Une seule carte, que personne ne nomme.
        assert_eq!(tenu(&pose(None, true, false), "1", Some(11.0), 12.0), Some(0.0));
    }

    #[test]
    fn ce_que_ses_cartes_ne_tiennent_pas_est_verrouille_ou_lu_dans_son_fichier() {
        assert_eq!(en_memoire_vive(&pose(None, true, false), 5.0 * GIO), (0.0, 0.0));
        assert_eq!(en_memoire_vive(&pose(None, false, true), 5.0 * GIO), (15.0 * GIO, 0.0));
        assert_eq!(en_memoire_vive(&pose(None, false, false), 5.0 * GIO), (0.0, 15.0 * GIO));
        assert_eq!(en_memoire_vive(&pose(None, false, false), 25.0 * GIO), (0.0, 0.0));
    }

    #[test]
    fn l_habituelle_vient_d_abord_et_seule_quand_elle_est_choisie() {
        let carte = |id: &str, capacite: f64| Carte {
            id: id.into(),
            name: id.into(),
            memory: 0.0,
            size: String::new(),
            compute_cap: Some(capacite),
            absente: false,
        };
        let noms = |cartes: Vec<Carte>| cartes.into_iter().map(|carte| carte.id).collect::<Vec<_>>();
        let trois = [carte("vieille", 1.0), carte("petite", 8.9), carte("grande", 8.6)];
        let grande = "grande".to_string();
        assert_eq!(noms(eligibles(&trois, Some(&grande), "auto")), ["grande", "petite"]);
        assert_eq!(noms(eligibles(&trois, Some(&grande), "grande")), ["grande"]);
        assert_eq!(noms(eligibles(&trois[1..2], None, "auto")), ["petite"]);
        assert!(eligibles(&trois, None, "auto").is_empty());
    }
}
