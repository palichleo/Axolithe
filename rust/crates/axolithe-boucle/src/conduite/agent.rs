//! Les appels d'agent d'une réponse, faits dans l'ordre (`axolithe-outils`). Chacun est noté comme l'effet en cours,
//! la conversation écrite, avant de partir : après un arrêt du serveur, il n'est jamais refait (`reprendre` finit le
//! tour, et son appel sans résultat reçoit « resté sans suite »). Son résultat est rendu au modèle tel que l'outil le
//! donne, erreur exacte comprise. Une image lue lui est montrée dans un message à part, après tous les résultats :
//! un résultat d'outil n'est que du texte pour les gabarits de llama.cpp, et les résultats d'une même réponse doivent
//! se suivre.
//!
//! Les lectures qui se suivent (`read`, `glob`, `grep`, `webfetch`, `websearch`) partent ensemble (`Lecture`), et chacune
//! est attendue à son tour : étapes, accords et résultats restent dans l'ordre des appels. Une écriture ou une commande
//! attend ce qui la précède et se fait seule.
//!
//! L'accord de l'utilisateur (une lecture hors du Workspace, une écriture, une commande) : l'outil le demande
//! (`Contexte::obtenir`), la demande arrive ici, qui applique la règle (`crate::accords` : le niveau du fournisseur du
//! modèle qui répond, ce qui est retenu pour le projet), puis, s'il le faut, la pose à la page : le tour attend (`Attente::Accord`, l'étape « attend »), l'effet en
//! cours toujours noté, et lit sa réponse sur `reponses` (Autoriser, Refuser). Un refus est rendu
//! au modèle par l'outil, qui garde ses outils. Arrêté pendant l'attente, rien n'est lancé ; le serveur arrêté
//! pendant l'attente, la question revient au lancement suivant (`reprise`) ; la page fermée, le tour attend sa réponse. Ce que le
//! modèle demande à l'utilisateur (`ask_user`) suit le même chemin (`questions`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use futures_util::future::BoxFuture;
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinSet;

use super::questions::Interrogation;
use super::sous_agents::Lance;
use super::{Arret, Conduite, Vivant};
use crate::accords::{self, Choix, Decision, Niveau, Question};
use crate::changements::ouvrir_a_soi;
use crate::changements::{Auteur, TemoinDuTour};
use crate::etapes::Ouverte;
use crate::evenement::EvenementTour;
use crate::tour::{Attente, Effet, EnCours, EtatTour};
use axolithe_core::{Code, Probleme};
use axolithe_outils::changements::Temoin;
use axolithe_outils::posees::Posee;
use axolithe_outils::sous_agent::Fin;
use axolithe_outils::{
    Accord, Boite, Contexte, Demande, Ecoute, FinDeCommande, Genre as Demandee, Rendu, Sortie, Suivant, plan,
};
use axolithe_store::etapes::{Essai, Genre, Issue};
use axolithe_store::projets::INBOX;
use axolithe_store::recherche::vues::Anciennes;
use axolithe_store::reglages::{self, Cle};

/// Les lectures d'une réponse qui se font ensemble, au plus.
const LECTURES_ENSEMBLE: usize = 8;
/// Dans une question, le fournisseur du modèle qui répond : ce que « Ne plus rien demander » règle (`routes::reglage_agent`).
const FOURNISSEUR: &str = "fournisseur";
/// … et le nom du dossier choisi où le tour travaille, s'il en a un.
const CHOISI: &str = "choisi";
/// … et que la conversation n'est d'aucun projet : ce qu'« Autoriser » retient vaut pour toutes celles-là.
const SANS_PROJET: &str = "sansProjet";
/// Ce que la conduite ajoute à une question ; le reste est d'`accords::Question`.
pub(super) const AJOUTES: [&str; 4] = ["qui", FOURNISSEUR, CHOISI, SANS_PROJET];

/// Une lecture partie avec ses voisines : ce qu'elle rend, et si son accord a été refusé. Laissée là, elle s'arrête.
type Lecture = JoinSet<(Result<Sortie, Probleme>, bool)>;

/// Ce qui est parti avant le tour de son appel, par identifiant d'appel.
#[derive(Default)]
struct Partis {
    sous_agents: HashMap<String, Lance>,
    lectures: HashMap<String, Lecture>,
    /// Ce que rendent les appels partis avant un arrêt d'Axolithe (`reprise`) : ils ne se refont pas.
    rendus: HashMap<String, String>,
    /// L'étape des sous-agents, de côté tant qu'un autre appel de la réponse se fait.
    delegue: Option<Ouverte>,
}

/// Le sous-agent qui demande un accord : son nom, l'appel `task` qui l'a lancé, et le dossier du projet où il travaille.
pub(super) struct Demandeur {
    nom: String,
    pub(super) appel: String,
    dossier: Option<String>,
}

/// Comment une question se pose à l'utilisateur, s'il le faut.
#[derive(Default)]
pub(super) struct Pose {
    /// Son identifiant : le même quand un sous-agent passé en fond la reprend à la réponse qui la posait pour lui.
    pub id: String,
    /// L'adresse de la page est déjà dans la conversation du sous-agent (`vues::vue`).
    vue: bool,
    /// Où dire qu'elle est posée à l'utilisateur : une demande que la règle décide ne l'est jamais.
    pub posee: Option<oneshot::Sender<()>>,
    /// « Continuer ? » parce que rien n'avance (`sur_place`), pas pour le nombre de réponses.
    pub sur_place: bool,
}

impl Pose {
    pub(super) fn neuve() -> Pose {
        Pose {
            id: uuid::Uuid::new_v4().to_string(),
            ..Pose::default()
        }
    }

    /// La même, confiée à la réponse principale : la question, et ce qui dit qu'elle est posée.
    pub(super) fn confiee(&self, vue: bool) -> (Pose, oneshot::Receiver<()>) {
        let (posee, est_posee) = oneshot::channel();
        let pose = Pose {
            id: self.id.clone(),
            vue,
            posee: Some(posee),
            sur_place: self.sur_place,
        };
        (pose, est_posee)
    }
}

/// Ce que devient une demande d'accord.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Jugee {
    Accordee,
    /// Accordée par la règle : l'utilisateur n'a rien vu, et n'a rien dit de la suite.
    Permise,
    Refusee,
    /// L'utilisateur a choisi un autre dossier avant d'y répondre : l'appel s'y refait depuis le début (`dossier`).
    ARefaire,
}

impl From<bool> for Jugee {
    fn from(accordee: bool) -> Self {
        if accordee { Jugee::Accordee } else { Jugee::Refusee }
    }
}

/// À qui va la réponse d'une question. Lâché sans être donné : elle n'est pas décidée.
pub(super) struct Retour<T = Jugee> {
    envoi: oneshot::Sender<T>,
    /// Le sous-agent qui la fait poser.
    sous_agent: Option<Arc<Vivant>>,
}

impl<T> Retour<T> {
    pub(super) fn neuf(sous_agent: Option<Arc<Vivant>>) -> (Retour<T>, oneshot::Receiver<T>) {
        let (envoi, recu) = oneshot::channel();
        (Retour { envoi, sous_agent }, recu)
    }

    /// Plus personne n'attend la réponse ici : son outil arrêté, ou le sous-agent passé en fond, qui la demande lui-même.
    pub(super) fn est_parti(&self) -> bool {
        self.envoi.is_closed() || self.sous_agent.as_ref().is_some_and(|lui| lui.en_fond())
    }

    /// Rend la main quand plus personne ne l'attend.
    pub(super) async fn parti(&mut self) {
        match &self.sous_agent {
            None => self.envoi.closed().await,
            Some(lui) => tokio::select! {
                () = self.envoi.closed() => {}
                () = lui.passe_en_fond() => {}
            },
        }
    }

    pub(super) fn donner(self, reponse: T) {
        let _ = self.envoi.send(reponse);
    }
}

/// Ce qu'une commande écrit, dit à la page pendant qu'elle tourne.
struct EnDirect {
    vivant: Arc<Vivant>,
    fil: Arc<axolithe_core::evenements::Fil>,
    appel: String,
    /// Écrit pendant que son étape est de côté (la question d'un sous-agent) : elle le reprend en revenant.
    retenu: std::sync::Mutex<String>,
}

impl EnDirect {
    fn ranger(&self, texte: &str) {
        let mut retenu = self.retenu.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        retenu.push_str(texte);
        if self.vivant.etape_sortie(&self.appel, &retenu) {
            retenu.clear();
        }
    }
}

impl Ecoute for EnDirect {
    fn sortie(&self, texte: &str) {
        self.ranger(texte);
        crate::evenement::publier(
            &self.fil,
            &self.vivant.id,
            &self.vivant.conversation,
            &EvenementTour::Sortie {
                appel: self.appel.clone(),
                texte: texte.to_string(),
            },
        );
    }
}

/// L'étape des sous-agents lancés dans une réponse (`(appel, nom)`, dans son ordre) : le nom d'un seul, leur nombre
/// pour plusieurs. De côté jusqu'au premier de leurs appels ; rien quand il n'y en a pas.
fn etape_des_sous_agents(lances: &[(String, String)]) -> Option<Ouverte> {
    let resume = match lances {
        [] => return None,
        [(_, nom)] => nom.clone(),
        plusieurs => axolithe_core::textes::texte(Code::BoucleSousAgents, &[("nombre", plusieurs.len().to_string())]),
    };
    let mut ouverte = Ouverte::new(Genre::Delegue, &resume);
    ouverte.appels = lances.iter().map(|(appel, _)| appel.clone()).collect();
    Some(ouverte.de_cote())
}

/// Une demande d'accord en route vers la conduite qui la décide.
pub(super) struct DemandeDAccord {
    demande: Box<Demande>,
    /// Le sous-agent qui la fait ; rien : la conversation elle-même.
    qui: Option<Demandeur>,
    pose: Pose,
    /// L'appel de la lecture qui la fait, partie avec ses voisines : posée à son tour seulement.
    lecture: Option<String>,
    retour: Retour,
}

/// Ce qu'une conduite fait pour ses outils et ses sous-agents pendant qu'ils travaillent.
pub(super) enum DemandeALaConduite {
    Accord(DemandeDAccord),
    /// Un sous-agent passe le bloc de réponses : la question « Continuer ? » de toute la famille.
    Continuer(Pose, Retour),
    /// Le modèle demande quelque chose à l'utilisateur.
    Questions(Interrogation),
}

/// Les appels d'une réponse montrés avec un autre avant leur tour (`Demande::avec`), ce que l'utilisateur en a répondu, et l'empreinte
/// de ce qu'il a vu : un oui ne vaut que pour cela. L'outil a pu changer depuis (le premier appel ouvre l'extension).
type Repondus = Arc<Mutex<HashMap<String, (bool, String)>>>;

/// L'accord qu'un outil demande, passé à la conduite qui le décide : la règle, puis la page.
struct ParLaConduite {
    envoi: mpsc::UnboundedSender<DemandeALaConduite>,
    /// L'appel qui demande.
    appel: String,
    suivants: Vec<Suivant>,
    repondus: Repondus,
    /// `DemandeDAccord::lecture`.
    lecture: Option<String>,
    /// Un accord a été refusé à cet appel : son étape le dit.
    refuse: AtomicBool,
    /// Cet appel demande une commande qui ne fait pas que lire : lancée, elle essaie quelque chose.
    essaie: AtomicBool,
}

impl Accord for ParLaConduite {
    fn demander<'a>(&'a self, demande: &'a Demande) -> BoxFuture<'a, bool> {
        Box::pin(async move {
            let essaie = demande.genre == Demandee::Commande && !demande.lecture_seule;
            self.essaie.store(essaie, Ordering::Relaxed);
            let repondus = || self.repondus.lock().unwrap_or_else(PoisonError::into_inner);
            let deja = repondus().remove(&self.appel);
            let le_meme = |vu: &str| demande.actions.first().is_some_and(|action| action.empreinte == vu);
            if let Some((accorde, vu)) = deja
                && (!accorde || le_meme(&vu))
            {
                self.refuse.fetch_or(!accorde, Ordering::Relaxed);
                return accorde;
            }
            let (retour, recu) = Retour::neuf(None);
            let envoyee = self.envoi.send(DemandeALaConduite::Accord(DemandeDAccord {
                demande: Box::new(demande.clone()),
                qui: None,
                pose: Pose::neuve(),
                lecture: self.lecture.clone(),
                retour,
            }));
            let jugee = if envoyee.is_ok() { recu.await.ok() } else { None };
            let accorde = matches!(jugee, Some(Jugee::Accordee | Jugee::Permise));
            if !accorde {
                self.refuse.store(true, Ordering::Relaxed);
            }
            // Rien n'a été montré : chacun sera jugé à son tour, le niveau a pu changer d'ici là.
            if jugee != Some(Jugee::Permise) {
                let montres = demande.avec.iter().zip(demande.actions.iter().skip(1));
                repondus().extend(montres.map(|(avec, action)| (avec.clone(), (accorde, action.empreinte.clone()))));
            }
            accorde
        })
    }

    fn interroger<'a>(&'a self, questions: &'a Posee) -> BoxFuture<'a, Option<Value>> {
        Box::pin(async move {
            let (demande, recu) = Interrogation::de_l_outil(questions);
            self.envoi.send(DemandeALaConduite::Questions(demande)).ok()?;
            recu.await.ok().flatten()
        })
    }

    fn suivants(&self) -> &[Suivant] {
        &self.suivants
    }
}

/// Le message, interne au tour, qui montre au modèle l'image rendue par l'appel `id`, avec la ligne qui la nomme.
fn image_lue(id: &str, legende: &str, adresse: &str) -> Value {
    json!({
        "role": "user",
        "internal": true,
        crate::agent::IMAGE_LUE: id,
        "content": [
            {"type": "text", "text": legende},
            {"type": "image_url", "image_url": {"url": adresse}},
        ],
    })
}

/// L'adresse de la page que `demande` veut lire, ou le serveur du réseau, est-elle déjà dans cette conversation ?
pub(super) fn adresse_dite(messages: &[Value], demande: &Demande) -> bool {
    match demande.genre {
        Demandee::Web => crate::vues::vue(messages, &demande.detail),
        Demandee::Lecture => crate::vues::serveur_nomme(messages, &demande.chemin),
        Demandee::Ecriture
        | Demandee::Commande
        | Demandee::Recherche
        | Demandee::Envoi { .. }
        | Demandee::Conversations { .. }
        | Demandee::Skill { .. }
        | Demandee::Extension { .. } => false,
    }
}

/// L'empreinte du skill que `demande` veut suivre, telle qu'elle est gardée.
fn empreinte_du_skill(demande: &Demande) -> Option<String> {
    let Demandee::Skill { empreinte } = demande.genre else {
        return None;
    };
    Some(empreinte.iter().map(|octet| format!("{octet:02x}")).collect())
}

/// Ce que `demande` touche est quelque part sur le disque : le dossier du projet compte. Le web et les conversations ne sont nulle part.
fn a_un_lieu(demande: &Demande) -> bool {
    !matches!(
        demande.genre,
        Demandee::Web | Demandee::Recherche | Demandee::Conversations { .. } | Demandee::Extension { .. }
    )
}

/// L'outil qu'un appel nomme.
fn nom_de_l_appel(appel: &Value) -> &str {
    appel
        .pointer("/function/name")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// Les appels qui viennent après celui qui se fait et qui se feront : ni répétés, ni déjà rendus (`refaits`).
fn suivants(appels: &[Value], ecrits: &[String], refaits: &[Option<String>]) -> Vec<Suivant> {
    let restent = appels
        .iter()
        .zip(ecrits)
        .zip(refaits)
        .filter(|(_, refait)| refait.is_none());
    restent
        .map(|((appel, ecrit), _)| Suivant {
            id: appel["id"].as_str().unwrap_or_default().to_owned(),
            outil: nom_de_l_appel(appel).to_owned(),
            ecrit: ecrit.clone(),
        })
        .collect()
}

/// `appel` lit un fichier ou un dossier de l'ordinateur.
fn lit_un_fichier(boite: &Boite, appel: &Value) -> bool {
    let nom = crate::agent::outil_vise(boite, nom_de_l_appel(appel));
    nom.is_some_and(|nom| {
        crate::agent::ne_fait_que_lire(&nom)
            && ![axolithe_outils::web::lire::NOM, axolithe_outils::web::chercher::NOM].contains(&nom.as_str())
    })
}

/// Les lectures en tête de `appels`, parties ensemble ; une seule n'a pas à partir d'avance. Un appel répété
/// (`refaits`) ne se fait pas.
fn lire_ensemble(
    boite: &Arc<Boite>,
    appels: &[Value],
    ecrits: &[String],
    refaits: &[Option<String>],
    envoi: &mpsc::UnboundedSender<DemandeALaConduite>,
    annulation: &axolithe_core::Annulation,
) -> HashMap<String, Lecture> {
    let nom_vise = |appel: &Value| crate::agent::outil_vise(boite, nom_de_l_appel(appel));
    let ensemble: Vec<(&Value, &String)> = appels
        .iter()
        .zip(ecrits)
        .zip(refaits)
        .take_while(|((appel, _), _)| nom_vise(appel).is_some_and(|nom| crate::agent::ne_fait_que_lire(&nom)))
        // Chacun à son tour : l'accord donné au premier vaut pour les suivants.
        .filter(|((appel, _), _)| nom_vise(appel).is_none_or(|nom| nom != axolithe_outils::anciennes::NOM))
        .filter(|(_, refait)| refait.is_none())
        .map(|(lecture, _)| lecture)
        .take(LECTURES_ENSEMBLE)
        .collect();
    if ensemble.len() < 2 {
        return HashMap::new();
    }
    ensemble
        .into_iter()
        .map(|(appel, ecrit)| {
            let id = appel["id"].as_str().unwrap_or_default().to_string();
            let accord = ParLaConduite {
                envoi: envoi.clone(),
                appel: id.clone(),
                suivants: Vec::new(),
                repondus: Repondus::default(),
                lecture: Some(id.clone()),
                refuse: AtomicBool::new(false),
                essaie: AtomicBool::new(false),
            };
            let (boite, annulation) = (boite.clone(), annulation.clone());
            let (outil, ecrit) = (nom_de_l_appel(appel).to_string(), ecrit.clone());
            let mut lecture = Lecture::new();
            lecture.spawn(async move {
                let contexte = Contexte {
                    accord: &accord,
                    annulation: &annulation,
                    lanceur: None,
                    messager: None,
                    ecoute: None,
                    temoin: None,
                };
                let fait = boite.appeler(&outil, &ecrit, &contexte).await;
                (fait, accord.refuse.load(Ordering::Relaxed))
            });
            (id, lecture)
        })
        .collect()
}

impl Conduite {
    /// Les appels d'agent, dans l'ordre ; `ecrits` : les arguments que le modèle a écrits pour chacun. Coupés en route :
    /// chaque sous-agent lancé dit ce qu'il est devenu, pas seulement celui qui était attendu, et une lecture déjà
    /// finie garde son résultat. `laisses` : les appels de
    /// la réponse qui ne se font pas, dits au modèle après les résultats des autres.
    pub(super) async fn appels_d_agent(
        &mut self,
        appels: &[Value],
        ecrits: &[String],
        laisses: &[String],
    ) -> Result<(), Arret> {
        let mut partis = Partis {
            rendus: std::mem::take(&mut self.deja.rendus),
            ..Partis::default()
        };
        self.en_cours = Some(EnCours {
            appels: appels.to_vec(),
            ecrits: ecrits.to_vec(),
            laisses: laisses.to_vec(),
            repete: self.donnees().compteurs.repete,
            partis: partis.rendus.keys().cloned().collect(),
            ..EnCours::default()
        });
        let fait = self.faire_les_appels(appels, ecrits, &mut partis).await;
        self.en_cours = None;
        self.deja.reponse = None;
        // Un bloc vient peut-être d'arriver : les outils, et ce que l'agent dit de la création, ne sont plus les mêmes.
        if appels
            .iter()
            .any(|appel| nom_de_l_appel(appel) == axolithe_outils::bloc::NOM)
        {
            self.agent = None;
            self.lire_l_agent().await;
        }
        if let Err(arret) = &fait {
            let fin = match arret {
                Arret::Arrete => Fin::Arrete,
                Arret::Probleme { .. } => Fin::Interrompu,
            };
            for appel in appels {
                let id = appel["id"].as_str().unwrap_or_default();
                let mut resultats = self.messages.iter().rev().take_while(|m| m["role"] == "tool");
                if resultats.any(|m| m["tool_call_id"] == id) {
                    continue;
                }
                if let Some(rendu) = partis.rendus.remove(id) {
                    self.resultat_texte(id, rendu);
                } else if let Some(rendu) = partis.sous_agents.get(id).and_then(|lance| lance.a_l_arret(&fin)) {
                    self.resultat_texte(id, rendu);
                } else if let Some(Ok((Ok(sortie), _))) = partis.lectures.get_mut(id).and_then(JoinSet::try_join_next) {
                    self.resultat_texte(id, sortie.rendu.en_texte());
                }
            }
            // Coupée pendant un autre appel : cette étape-là finit, puis celle des sous-agents finira avec le tour.
            if let Some(delegue) = partis.delegue.take() {
                let issue = match arret {
                    Arret::Arrete => Issue::Arrete,
                    Arret::Probleme { .. } => Issue::Echec,
                };
                self.vivant.etape_issue(issue, None);
                self.vivant.etape_finie(None);
                self.vivant.etape_reprise(Some(delegue));
            }
        }
        if !laisses.is_empty() {
            self.messages
                .push(json!({"role": "user", "internal": true, "content": crate::agent::pas_faits(laisses)}));
        }
        fait
    }

    async fn faire_les_appels(
        &mut self,
        appels: &[Value],
        ecrits: &[String],
        partis: &mut Partis,
    ) -> Result<(), Arret> {
        let mut boite = self.boite()?;
        let annulation = self.vivant.annulation.clone();
        let mut images: Vec<Value> = Vec::new();
        // Les demandes d'accord de cette réponse : celles de ses outils, et celles que ses sous-agents relaient.
        let (envoi, mut demandes) = mpsc::unbounded_channel::<DemandeALaConduite>();
        // Les sous-agents de cette réponse travaillent ensemble : tous lancés d'abord, chaque appel attend le sien.
        // Ceux qui restent quand la réponse s'arrête en route s'arrêtent avec elle.
        let fin_des_appels = axolithe_core::Annulation::new();
        let _garde = super::sous_agents::ArretALaFin(fin_des_appels.clone());
        let mut prelances = HashMap::new();
        let mut delegues: Vec<(String, String)> = Vec::new();
        // Le même appel une troisième fois de suite : pas fait, le modèle lit pourquoi. Compté avant de lancer quoi que
        // ce soit : un sous-agent répété ne part pas. Parti avant un arrêt d'Axolithe, un appel ne l'est pas non plus.
        let mut repete = self.donnees().compteurs.repete;
        let refaits: Vec<Option<String>> = appels
            .iter()
            .zip(ecrits)
            .map(|(appel, ecrit)| {
                let refait = repete.compter(nom_de_l_appel(appel), ecrit);
                let rendu = partis.rendus.get(appel["id"].as_str().unwrap_or_default());
                rendu.cloned().or(refait)
            })
            .collect();
        self.changer(|d| d.compteurs.repete = repete);
        if self.famille.is_none() {
            for ((appel, ecrit), refait) in appels.iter().zip(ecrits).zip(&refaits) {
                let id = appel["id"].as_str().unwrap_or_default().to_string();
                if refait.is_none()
                    && nom_de_l_appel(appel) == axolithe_outils::sous_agent::NOM
                    && let Ok(lus) = axolithe_outils::arguments::lire(ecrit)
                    && let Ok(demande) = axolithe_outils::sous_agent::lire(&Value::Object(lus))
                {
                    delegues.push((id.clone(), demande.description.clone()));
                    self.note_parti(&id);
                    let lance = Lance::default();
                    partis.sous_agents.insert(id.clone(), lance.clone());
                    let lanceur = std::sync::Arc::new(self.lanceur(&id, &envoi, &fin_des_appels, None, lance));
                    let tache = tokio::spawn(async move {
                        axolithe_outils::sous_agent::Lanceur::lancer(lanceur.as_ref(), &demande).await
                    });
                    prelances.insert(id, tache);
                }
            }
        }
        partis.delegue = etape_des_sous_agents(&delegues);
        // Les demandes d'accord des lectures parties d'avance, jusqu'au tour de leur appel.
        let mut reportees: HashMap<String, DemandeDAccord> = HashMap::new();
        let repondus = Repondus::default();
        for (rang, (appel, ecrit)) in appels.iter().zip(ecrits).enumerate() {
            self.suivre_le_dossier().await;
            self.reprendre_la_boite(&mut boite, &appels[rang..], partis, &mut reportees)?;
            let id = appel["id"].as_str().unwrap_or_default().to_string();
            let outil = nom_de_l_appel(appel);
            if let Some(message) = &refaits[rang] {
                self.resultat_texte(&id, message.clone());
                continue;
            }
            // Le plan n'est pas une étape : il se montre à part (son appel reste noté comme les autres).
            let nom = crate::agent::outil_vise(&boite, outil).unwrap_or_else(|| outil.to_string());
            let etape = crate::agent::genre_de_l_appel(&nom, ecrit);
            let delegue = delegues.iter().any(|(autre, _)| *autre == id);
            if delegue && partis.delegue.is_some() {
                self.vivant.etape_reprise(partis.delegue.take());
            }
            if let Some(genre) = etape {
                if self.vivant.etape_delegue() {
                    partis.delegue = self.vivant.etape_suspendue();
                }
                let vise = crate::agent::vise(&boite, outil, ecrit);
                self.vivant.etape_de_l_outil((&nom, genre), &vise, &id);
            }
            let effet = Effet::Agent {
                appel: id.clone(),
                outil: outil.to_string(),
            };
            self.ecrire(EtatTour::Effet, Some(&effet), true).await?;
            // Refusé après un arrêt d'Axolithe : l'outil n'est pas appelé, quoi que les réglages permettent depuis.
            let mut refusee = self
                .deja
                .reponse
                .take_if(|donnee| donnee.appel == id && donnee.choix == Choix::Refuser)
                .map(|donnee| {
                    // Ceux qu'elle montrait avec lui le sont aussi.
                    let avec = donnee.avec().into_iter().map(|avec| (avec, (false, String::new())));
                    repondus.lock().unwrap_or_else(PoisonError::into_inner).extend(avec);
                    boite.refusee(outil, ecrit, &donnee.refus)
                });
            if refusee.is_none() && !partis.lectures.contains_key(&id) {
                let ensemble = lire_ensemble(
                    &boite,
                    &appels[rang..],
                    &ecrits[rang..],
                    &refaits[rang..],
                    &envoi,
                    &annulation,
                );
                partis.lectures.extend(ensemble);
            }
            let mut lecture = partis.lectures.remove(&id);
            let accord = ParLaConduite {
                envoi: envoi.clone(),
                appel: id.clone(),
                suivants: suivants(&appels[rang + 1..], &ecrits[rang + 1..], &refaits[rang + 1..]),
                repondus: repondus.clone(),
                lecture: None,
                refuse: AtomicBool::new(false),
                essaie: AtomicBool::new(false),
            };
            // Un appel de la conversation principale peut lancer un sous-agent (une seule profondeur) : lancé plus haut
            // avec les autres de la réponse, il est attendu ici.
            let lanceur = self.famille.is_none().then(|| {
                let lance = partis.sous_agents.entry(id.clone()).or_default().clone();
                self.lanceur(&id, &envoi, &fin_des_appels, prelances.remove(&id), lance)
            });
            // Un sous-agent écrit à la conversation principale (`send_message`).
            let messager = self
                .famille
                .clone()
                .map(|famille| super::sous_agents::MessagerDuSousAgent {
                    services: self.services.clone(),
                    famille,
                    vivant: self.vivant.clone(),
                });
            let en_direct = EnDirect {
                vivant: self.vivant.clone(),
                fil: self.services.fil.clone(),
                appel: id.clone(),
                retenu: Default::default(),
            };
            if let Some(outil) = boite.trouver(&nom) {
                outil.entendre(&self.messages);
            }
            let contexte = Contexte {
                accord: &accord,
                annulation: &annulation,
                lanceur: lanceur.as_ref().map(|l| l as &dyn axolithe_outils::sous_agent::Lanceur),
                messager: messager
                    .as_ref()
                    .map(|m| m as &dyn axolithe_outils::sous_agent::Messager),
                ecoute: Some(&en_direct),
                temoin: self.temoin(&id),
            };
            let mut a_refaire = match reportees.remove(&id) {
                Some(demande) => {
                    self.repondre_a_la_famille(&effet, DemandeALaConduite::Accord(demande))
                        .await?
                }
                None => false,
            };
            let (fait, refuse) = loop {
                if a_refaire {
                    // Dans le dossier que l'utilisateur vient de choisir. Lire n'y demande peut-être plus rien : la question s'en va.
                    self.reprendre_la_boite(&mut boite, &appels[rang..], partis, &mut reportees)?;
                    lecture = None;
                    if let (true, Some(genre)) = (crate::agent::ne_fait_que_lire(&nom), etape) {
                        let vise = crate::agent::vise(&boite, outil, ecrit);
                        self.ne_plus_attendre(&effet, |tour| {
                            tour.vivant.etape_de_l_outil((&nom, genre), &vise, &id);
                        })
                        .await?;
                    }
                }
                let en_cours = async {
                    if let Some(sortie) = refusee.take() {
                        return Ok((Ok(sortie), true));
                    }
                    match &mut lecture {
                        // Partie avec ses voisines : attendue ici, à son tour.
                        Some(lecture) => match lecture.join_next().await {
                            Some(Ok(fait)) => Ok(fait),
                            Some(Err(erreur)) => Err(Probleme::interne(erreur)),
                            None => Err(Probleme::new(Code::BoucleErreurInattendue)),
                        },
                        None => {
                            let fait = boite.appeler(outil, ecrit, &contexte).await;
                            Ok((fait, accord.refuse.load(Ordering::Relaxed)))
                        }
                    }
                };
                tokio::pin!(en_cours);
                let fait = loop {
                    tokio::select! {
                        fait = &mut en_cours => break Some(fait?),
                        Some(demande) = demandes.recv() => match demande {
                            // Une lecture dont ce n'est pas le tour : ce que la règle décide l'est aussitôt ; ce qui
                            // vous est demandé l'est à son tour, une question à la fois. Sauf chercher dans vos
                            // conversations : un seul accord vaut pour toute la réponse, et l'appel dont c'est le tour attend
                            // peut-être celui-là même.
                            DemandeALaConduite::Accord(accord)
                                if !matches!(accord.demande.genre, Demandee::Conversations { .. })
                                    && accord.lecture.as_ref().is_some_and(|autre| *autre != id) =>
                            {
                                if let Some(accorde) = self.decidee_d_avance(&accord.demande).await {
                                    // Une page part vers son site : après un arrêt, elle n'est pas redemandée. Un fichier
                                    // se relit sans rien changer.
                                    if let (true, Demandee::Web | Demandee::Recherche, Some(autre)) =
                                        (accorde, accord.demande.genre, &accord.lecture)
                                    {
                                        self.note_parti(autre);
                                    }
                                    accord.retour.donner(accorde.into());
                                } else if let Some(autre) = accord.lecture.clone() {
                                    reportees.insert(autre, accord);
                                }
                            }
                            // La question attend votre réponse : l'outil en cours continue, et ce que sa commande écrit
                            // se voit toujours.
                            demande @ (DemandeALaConduite::Accord(_)
                            | DemandeALaConduite::Continuer(..)
                            | DemandeALaConduite::Questions(_)) => {
                                let mut repond = std::pin::pin!(self.repondre_a_la_famille(&effet, demande));
                                let refaire = tokio::select! {
                                    repondu = &mut repond => repondu?,
                                    fait = &mut en_cours => {
                                        repond.await?;
                                        break Some(fait?);
                                    }
                                };
                                if refaire {
                                    break None;
                                }
                            }
                        },
                    }
                };
                match fait {
                    Some(fait) => break fait,
                    None => a_refaire = true,
                }
            };
            self.ne_plus_attendre(&effet, |_| {}).await?;
            en_direct.ranger("");
            let sortie = match fait {
                Ok(sortie) => sortie,
                // Arrêté par l'utilisateur : l'appel reste sans résultat, le tour s'arrête.
                Err(_) => return Err(Arret::Arrete),
            };
            if !refuse && !crate::agent::ne_fait_que_lire(&nom) {
                let conversation = self
                    .famille
                    .as_ref()
                    .map_or(&self.vivant.conversation, |famille| &famille.parent);
                crate::maquettes::suivre_et_dire(&self.services, conversation, Some(boite.workspace.clone())).await;
            }
            let essaie = accord.essaie.load(Ordering::Relaxed);
            self.noter_pour_le_controle(etape, &sortie, refuse, essaie).await;
            if let Some(genre) = etape {
                // Refusée : son étape s'est effacée devant l'attente de l'accord et n'a pas repris.
                if !self.vivant.etape_ouverte() {
                    self.vivant.etape_de_l_appel(genre, &sortie.detail, &id);
                }
                if let Rendu::Ecriture { lignes, .. } = &sortie.rendu {
                    self.vivant.etape_lignes(lignes.map(crate::agent::lignes));
                }
                if nom == axolithe_outils::apercu::NOM {
                    self.vivant
                        .etape_apercu(crate::agent::apercu(&sortie.detail, &sortie.rendu));
                }
                if let Rendu::Apercu { montree, .. } = &sortie.rendu
                    && let Some(joue) = &montree.joue
                {
                    self.vivant.etape_essai(crate::agent::essai_joue(joue.bilan));
                }
                if let Rendu::Feuille { montree, .. } = &sortie.rendu {
                    self.vivant.etape_feuille(montree.gardee);
                }
                if nom == axolithe_outils::web::lire::NOM {
                    self.vivant
                        .etape_web(crate::agent::page_lue(&sortie.detail, &sortie.rendu, sortie.echoue));
                }
                if nom == axolithe_outils::web::chercher::NOM {
                    self.vivant.etape_recherche(crate::agent::recherche_faite(
                        &sortie.detail,
                        &sortie.rendu,
                        sortie.echoue,
                    ));
                }
                if let Rendu::Conversations { vue, .. } = &sortie.rendu {
                    self.vivant.etape_anciennes(Anciennes::lire(vue));
                }
                if let Some((issue, code)) = crate::agent::issue(&sortie.rendu, sortie.echoue, refuse) {
                    self.vivant.etape_issue(issue, code);
                }
                // (Refusée ou jamais partie, elle ne rend pas une fin de commande : elle n'a rien essayé.)
                if let Rendu::Commande { fin, .. } = &sortie.rendu
                    && accord.essaie.load(Ordering::Relaxed)
                {
                    self.vivant.etape_essai(match fin {
                        FinDeCommande::Continue(_) => Essai::EnFond,
                        FinDeCommande::Code(_) | FinDeCommande::Delai => Essai::Fini,
                    });
                }
                self.vivant.etape_finie(Some(crate::agent::resume(&sortie)));
            } else if delegues.last().is_some_and(|(derniere, _)| *derniere == id) {
                self.vivant.etape_finie(None);
            }
            // Un plan accepté devient celui du tour : la page le montre, la conversation le garde.
            if nom == plan::NOM
                && !sortie.echoue
                && let Some(taches) = plan::Plan::new().lire_l_appel(ecrit)
            {
                self.changer(|d| d.taches = crate::taches::du_plan(&taches));
            }
            match sortie.rendu {
                Rendu::Apercu {
                    texte,
                    image: Some(adresse),
                    montree,
                } => {
                    let legende = format!("Picture of {} (version {})", montree.nom, montree.gardee.version);
                    images.push(image_lue(&id, &legende, &adresse));
                    self.resultat_texte(&id, texte);
                }
                Rendu::Texte(texte)
                | Rendu::Commande { texte, .. }
                | Rendu::Ecriture { texte, .. }
                | Rendu::Conversations { texte, .. }
                | Rendu::Feuille { texte, .. }
                | Rendu::Apercu { texte, image: None, .. } => self.resultat_texte(&id, texte),
                Rendu::Image { adresse, texte } => {
                    images.push(image_lue(&id, &texte, &adresse));
                    self.resultat_texte(&id, texte);
                }
            }
        }
        self.messages.extend(images);
        Ok(())
    }

    /// Ce que devient la demande d'accord d'un outil : la règle d'abord, puis l'utilisateur. Une erreur de lecture
    /// de la base vaut un refus.
    /// Un sous-agent `explore` ne fait que lire : une écriture, une commande qui ne fait pas que lire, est refusée sans
    /// rien demander ; une lecture suit la règle comme celle de la conversation principale.
    fn refuse_par_le_genre(&self, demande: &Demande) -> bool {
        self.famille
            .as_ref()
            .is_some_and(|f| f.genre == axolithe_outils::sous_agent::Genre::Explore)
            && !demande.lecture_seule
    }

    /// Ce qu'un outil de cette conduite, ou un de ses sous-agents, lui demande pendant l'appel `effet`. Vrai : l'appel est à refaire
    /// dans le dossier que l'utilisateur vient de choisir.
    async fn repondre_a_la_famille(&mut self, effet: &Effet, demande: DemandeALaConduite) -> Result<bool, Arret> {
        let (retour, jugee) = match demande {
            DemandeALaConduite::Questions(demande) => {
                self.interroger(effet, demande).await?;
                return Ok(false);
            }
            DemandeALaConduite::Continuer(pose, mut retour) => {
                let continuer = self.demander_de_continuer(pose, Some(effet), Some(&mut retour)).await?;
                (retour, continuer.map(Jugee::from))
            }
            DemandeALaConduite::Accord(DemandeDAccord {
                demande,
                qui,
                mut pose,
                lecture: _,
                mut retour,
            }) => {
                // Demandé d'un dossier qui n'est plus celui du projet : l'appel s'y refait, sans rien demander pour l'ancien.
                let change = self.suivre_le_dossier().await;
                let ailleurs = qui.as_ref().map_or(change, |lui| lui.dossier != self.dossier);
                if ailleurs && a_un_lieu(&demande) {
                    if qui.is_none() {
                        return Ok(true);
                    }
                    retour.donner(Jugee::ARefaire);
                    return Ok(false);
                }
                // Un sous-agent que sa réponse attend : sa demande va à la conversation principale, qui la pose avec son nom
                // (`explore` refuse d'abord tout ce qui ne fait pas que lire). En fond, ou passé en fond avant la réponse, il la
                // pose lui-même.
                let mut jugee = None;
                if let Some((principale, demandeur)) = self.principale_qui_attend()
                    && !self.refuse_par_le_genre(&demande)
                {
                    jugee = self
                        .accord_de_la_principale(effet, &principale, &demande, demandeur, &pose)
                        .await?;
                    // Elle a changé de dossier : lui aussi, et l'appel s'y refait. S'il ne le peut pas, rien ne se fait dans l'ancien.
                    if jugee == Some(Jugee::ARefaire) && !self.relire_le_dossier().await {
                        jugee = Some(Jugee::Refusee);
                    }
                }
                if jugee.is_none() {
                    pose.vue = pose.vue || self.vue_par_la_principale(&demande).await;
                    jugee = self.accord(effet, &demande, qui.as_ref(), pose, &mut retour).await?;
                }
                if qui.is_none() && jugee == Some(Jugee::ARefaire) {
                    return Ok(true);
                }
                // Ce qui ne fait pas que lire part : un contrôle en cours a essayé, arrêté ou non ensuite.
                if matches!(jugee, Some(Jugee::Accordee | Jugee::Permise)) && !demande.lecture_seule {
                    self.changer(|d| d.controle.lance());
                }
                (retour, jugee)
            }
        };
        if let Some(jugee) = jugee {
            retour.donner(jugee);
        }
        Ok(false)
    }

    /// Les outils du tour.
    fn boite(&self) -> Result<Arc<Boite>, Arret> {
        let boite = self.agent.clone();
        boite.ok_or_else(|| Probleme::new(Code::AgentOutilIndisponible).into())
    }

    /// `boite` redevient celle du tour. Il a changé de dossier : les fichiers d'`appels` lus d'avance l'étaient dans l'ancien, ils se
    /// relisent dans celui-ci, à leur tour.
    fn reprendre_la_boite(
        &self,
        boite: &mut Arc<Boite>,
        appels: &[Value],
        partis: &mut Partis,
        reportees: &mut HashMap<String, DemandeDAccord>,
    ) -> Result<(), Arret> {
        let avant = std::mem::replace(boite, self.boite()?);
        if Arc::ptr_eq(&avant, boite) {
            return Ok(());
        }
        for appel in appels.iter().filter(|appel| lit_un_fichier(boite, appel)) {
            let id = appel["id"].as_str().unwrap_or_default();
            partis.lectures.remove(id);
            reportees.remove(id);
        }
        Ok(())
    }

    /// L'appel `effet`, refait dans le dossier choisi, n'a plus rien à demander : sa question s'en va, `etape` dit ce qu'il fait.
    async fn ne_plus_attendre(&mut self, effet: &Effet, etape: impl FnOnce(&Conduite)) -> Result<(), Arret> {
        if !self.vivant.etape_attend(effet.appel()) {
            return Ok(());
        }
        self.vivant.etape_finie(None);
        self.changer(|d| d.attente = None);
        etape(self);
        self.ecrire(EtatTour::Effet, Some(effet), false).await?;
        Ok(())
    }

    /// La conversation principale, tant que l'une de ses réponses attend ce sous-agent, et le nom qu'elle lui donne.
    pub(super) fn principale_qui_attend(&self) -> Option<(mpsc::UnboundedSender<DemandeALaConduite>, Demandeur)> {
        let famille = self.famille.as_ref().filter(|_| !self.vivant.en_fond())?;
        let demandeur = Demandeur {
            nom: famille.nom.clone(),
            appel: famille.appel.clone(),
            dossier: self.dossier.clone(),
        };
        Some((famille.accords.clone()?, demandeur))
    }

    /// Qui demande, que la zone dit devant la question : le sous-agent qui passe par ici, ou celui-ci, en fond.
    pub(super) fn nom_montre<'a>(&'a self, qui: Option<&'a Demandeur>) -> Option<&'a str> {
        let soi = self.famille.as_ref().map(|famille| famille.nom.as_str());
        qui.map(|qui| qui.nom.as_str()).or(soi)
    }

    /// L'appel `id` est parti avant son tour : après un arrêt d'Axolithe, il ne se refait pas.
    fn note_parti(&mut self, id: &str) {
        if let Some(en_cours) = &mut self.en_cours {
            en_cours.partis.push(id.to_string());
        }
    }

    /// Le lanceur d'un appel `task` de la conversation principale : ses accords passent par `envoi`, il s'arrête avec
    /// la réponse ou à la fin de ses appels ; `prelance` : déjà lancé avec les autres de la réponse.
    fn lanceur(
        &self,
        appel: &str,
        envoi: &mpsc::UnboundedSender<DemandeALaConduite>,
        fin: &axolithe_core::Annulation,
        prelance: Option<tokio::task::JoinHandle<Result<String, axolithe_outils::outil::Echec>>>,
        lance: super::sous_agents::Lance,
    ) -> super::sous_agents::LanceurDuTour {
        super::sous_agents::LanceurDuTour {
            services: self.services.clone(),
            vivants: self.vivants.clone(),
            suivis: self.suivis.clone(),
            conversation: self.vivant.conversation.clone(),
            tour: self.vivant.id.clone(),
            projet: self.projet.clone(),
            demande: self.donnees().demande,
            historique: self.historique,
            reponses: self.reponses_du_tour.clone(),
            annulation: self.vivant.annulation.clone(),
            fin: fin.clone(),
            accords: envoi.clone(),
            appel: appel.to_string(),
            prelance: std::sync::Mutex::new(prelance),
            lance,
        }
    }

    /// La demande d'un sous-agent, décidée par la conversation principale. Le temps qu'elle vous est posée, son étape
    /// attend votre accord ; décidée par la règle, rien n'en paraît. Rien : il est passé en fond avant qu'elle ne réponde.
    async fn accord_de_la_principale(
        &mut self,
        effet: &Effet,
        principale: &mpsc::UnboundedSender<DemandeALaConduite>,
        demande: &Demande,
        demandeur: Demandeur,
        pose: &Pose,
    ) -> Result<Option<Jugee>, Arret> {
        let (retour, recu) = Retour::neuf(Some(self.vivant.clone()));
        // Une page que le sous-agent a vue (rendue par ses outils) l'est pour lui.
        let (confiee, est_posee) = pose.confiee(pose.vue || self.adresse_vue(demande));
        let _ = principale.send(DemandeALaConduite::Accord(DemandeDAccord {
            demande: Box::new(demande.clone()),
            qui: Some(demandeur),
            pose: confiee,
            lecture: None,
            retour,
        }));
        let Some(attend) = self.vivant.question_posee(est_posee).await else {
            return Ok(None);
        };
        if attend {
            self.vivant.etape_attend_l_accord(&demande.detail, Some(effet.appel()));
            self.ecrire(EtatTour::Effet, Some(effet), false).await?;
        }
        let jugee = self.vivant.question_decidee(recu, || Jugee::Refusee).await;
        if attend {
            self.vivant.etape_finie(None);
            if matches!(jugee, Some(Jugee::Accordee | Jugee::Permise | Jugee::ARefaire)) {
                self.etape_de_l_outil(demande, effet.appel());
            }
            self.ecrire(EtatTour::Effet, Some(effet), false).await?;
        }
        Ok(jugee)
    }

    /// L'étape d'un outil qui a demandé un accord : il fait maintenant ce qu'il a demandé.
    fn etape_de_l_outil(&self, demande: &Demande, appel: &str) {
        let ouvre = demande.genre == Demandee::Conversations { ouvre: true };
        let genre = if ouvre {
            Some(Genre::Lit)
        } else {
            crate::agent::genre(&demande.outil)
        };
        let Some(genre) = genre else {
            return;
        };
        self.vivant.etape_de_l_appel(genre, &demande.detail, appel);
        self.vivant.etape_outil(&demande.outil);
        if demande.outil == axolithe_outils::web::lire::NOM {
            self.vivant.etape_web(crate::agent::page_en_cours(&demande.detail));
        }
        if demande.outil == axolithe_outils::web::chercher::NOM {
            self.vivant
                .etape_recherche(crate::agent::recherche_en_cours(&demande.detail));
        }
    }

    /// L'adresse de la page que `demande` veut lire, ou le serveur du réseau, est-elle déjà dans cette conversation ?
    fn adresse_vue(&self, demande: &Demande) -> bool {
        adresse_dite(&self.messages, demande)
    }

    /// Rien : elle n'est pas décidée, plus personne ne l'attendant ici (`Retour::parti`), ou la réponse arrêtée.
    async fn accord(
        &mut self,
        effet: &Effet,
        demande: &Demande,
        qui: Option<&Demandeur>,
        pose: Pose,
        demandeur: &mut Retour,
    ) -> Result<Option<Jugee>, Arret> {
        if demandeur.est_parti() {
            return Ok(None);
        }
        if self.refuse_par_le_genre(demande) {
            return Ok(Some(Jugee::Refusee));
        }
        let decision = self.regle(demande, pose.vue).await;
        // La réponse donnée à cet appel après un arrêt d'Axolithe ne vaut que pour ce qui était montré : autre chose est
        // redemandé, même ce que les réglages permettent. Sauf quand l'utilisateur a tout autorisé : rien ne se demande.
        let donnee = self
            .deja
            .reponse
            .take_if(|donnee| qui.is_none() && donnee.appel == effet.appel());
        let reprise = donnee.is_some();
        let la_meme = donnee.filter(|donnee| donnee.vaut_pour(self.exacte(demande).as_deref()));
        let decision = match decision {
            Some(Decision::Accorde) if reprise && la_meme.is_none() && !self.tout_est_autorise().await => Some(
                accords::decider_vu(Niveau::ToujoursDemander, false, demande, &[], false),
            ),
            decision => decision,
        };
        let question = match decision {
            None => return Ok(Some(Jugee::Refusee)),
            Some(Decision::Accorde) => {
                self.ne_plus_attendre(effet, |tour| tour.etape_de_l_outil(demande, effet.appel()))
                    .await?;
                return Ok(Some(Jugee::Permise));
            }
            Some(Decision::Demander(question)) => question,
        };
        if let Some(donnee) = la_meme.filter(|donnee| donnee.repond_a(&question, &demande.outil)) {
            let (accorde, retenu) = accords::repondre(&question, donnee.choix);
            if accorde {
                self.noter_l_accord(demande).await;
            }
            if let Some(retenu) = retenu {
                self.retenir(retenu).await;
            }
            return Ok(Some(accorde.into()));
        }
        self.demander_l_accord(effet, demande, question, qui, pose, demandeur)
            .await
    }

    /// Ce que la règle dit d'une lecture dont ce n'est pas encore le tour ; rien : elle vous sera demandée, à son tour.
    /// Un sous-agent suit la même règle que la conversation principale (même projet, même modèle).
    async fn decidee_d_avance(&self, demande: &Demande) -> Option<bool> {
        if self.refuse_par_le_genre(demande) {
            return Some(false);
        }
        match self.regle(demande, false).await {
            None => Some(false),
            Some(Decision::Accorde) => Some(true),
            Some(Decision::Demander(_)) => None,
        }
    }

    /// La règle : le niveau du fournisseur qui répond, puis ce qui est retenu pour le projet. Rien : un réglage qui ne se
    /// lit pas, un refus.
    async fn regle(&self, demande: &Demande, vue: bool) -> Option<Decision> {
        // Le fournisseur du modèle qui répond (celui d'un sous-agent est le même : sa demande est décidée ici).
        let fournisseur = match self.services.modeles.actuel().await {
            Ok((_, vue)) => vue.fournisseur,
            Err(probleme) => {
                tracing::warn!("Accord refusé, modèle illisible : {probleme}");
                return None;
            }
        };
        let projet = self.projet.clone();
        let skill = empreinte_du_skill(demande);
        let lu = self
            .services
            .base
            .faire(move |connexion| {
                Ok((
                    reglages::lire_dans(connexion, Cle::Agent)?,
                    axolithe_store::accords::liste(connexion, &projet)?,
                    skill.map_or(Ok(false), |skill| axolithe_store::skills::est_lu(connexion, &skill))?,
                ))
            })
            .await;
        let (reglage, retenus, lu) = match lu {
            Ok(lu) => lu,
            Err(probleme) => {
                tracing::warn!("Accord refusé, réglage illisible : {probleme}");
                return None;
            }
        };
        let vue = vue || lu || self.adresse_vue(demande) || self.acceptees.couvrent(&demande.actions, &self.messages);
        let niveau = Niveau::lu(reglage.as_ref(), &fournisseur);
        Some(accords::decider_vu(niveau, fournisseur.proche, demande, &retenus, vue))
    }

    /// L'utilisateur vient d'accepter `demande` : le skill qu'elle montrait ne lui sera plus montré tant qu'il ne change pas ; une
    /// lecture d'extension pourra continuer.
    async fn noter_l_accord(&mut self, demande: &Demande) {
        self.acceptees.noter(&demande.actions);
        let Some(empreinte) = empreinte_du_skill(demande) else {
            return;
        };
        let note = move |connexion: &mut _| axolithe_store::skills::noter_lu(connexion, &empreinte);
        if let Err(probleme) = self.services.base.faire(note).await {
            tracing::warn!("Skill accepté, mais pas retenu : {probleme}");
        }
    }

    /// Le fournisseur qui répond est à « Tout autoriser ».
    async fn tout_est_autorise(&self) -> bool {
        let reglage = reglages::lire(&self.services.base, Cle::Agent).await;
        match (self.services.modeles.actuel().await, reglage) {
            (Ok((_, vue)), Ok(reglage)) => Niveau::lu(reglage.as_ref(), &vue.fournisseur) == Niveau::ToutAutoriser,
            (Err(_), _) | (_, Err(_)) => false,
        }
    }

    /// La demande posée à l'utilisateur, le tour en attente jusqu'à sa réponse. Arrêté : refusé (l'appel est ensuite
    /// dit arrêté). Le sous-agent qui demandait arrêté : la demande s'efface. Le dossier ou un niveau changé entre-temps : l'appel se
    /// refait dans ce dossier ; sinon, jugée de nouveau, elle est accordée sans rien demander, reposée avec sa raison du moment, ou
    /// reste telle qu'elle est à l'écran.
    async fn demander_l_accord(
        &mut self,
        effet: &Effet,
        demande: &Demande,
        mut question: Question,
        qui: Option<&Demandeur>,
        pose: Pose,
        demandeur: &mut Retour,
    ) -> Result<Option<Jugee>, Arret> {
        let Pose {
            mut id, vue, mut posee, ..
        } = pose;
        // La demande d'un sous-agent n'interrompt pas ce que la conversation principale fait elle-même : son étape
        // revient ensuite. Celle de son propre outil s'efface : il n'a encore rien fait.
        let suspendue = qui.and_then(|_| self.vivant.etape_suspendue());
        let appel = qui.map_or(effet.appel(), |demandeur| demandeur.appel.as_str());
        self.vivant.etape_attend_l_accord(&question.detail, Some(appel));
        let choisi = 'posee: loop {
            let reprise = self.a_reprendre(effet.appel(), qui.is_none().then_some(demande));
            let mut montree = question.json(&id, &demande.outil);
            if let (Some(nom), Some(objet)) = (self.nom_montre(qui), montree.as_object_mut()) {
                objet.insert("qui".into(), json!(nom));
            }
            // Celui que « Ne plus rien demander » règlerait.
            if let Ok((_, modele)) = self.services.modeles.actuel().await {
                montree[FOURNISSEUR] = json!(modele.fournisseur.cle);
            }
            let racine = self.agent.as_ref().and_then(|boite| boite.workspace.racine());
            if let Some(nom) = racine.and_then(std::path::Path::file_name) {
                montree[CHOISI] = json!(nom.to_string_lossy());
            }
            if self.projet == INBOX {
                montree[SANS_PROJET] = json!(true);
            }
            self.changer(|d| {
                d.attente = Some(Attente::Accord {
                    appel: effet.appel().to_string(),
                    demande: montree,
                    reprise,
                });
            });
            self.ecrire(EtatTour::Attente, Some(effet), false).await?;
            if let Some(posee) = posee.take() {
                let _ = posee.send(());
            }
            loop {
                match self.reponse_a(&id, Some(&mut *demandeur), true).await {
                    Some(Choix::Revoir) => {
                        if self.relire_le_dossier().await && a_un_lieu(demande) {
                            if qui.is_none() {
                                // Il la repose, l'efface ou se fait dans un instant : d'ici là, elle reste à l'écran.
                                return Ok(Some(Jugee::ARefaire));
                            }
                            break 'posee Some((Jugee::ARefaire, None));
                        }
                        match self.regle(demande, vue).await {
                            Some(Decision::Accorde) => break 'posee Some((Jugee::Accordee, None)),
                            Some(Decision::Demander(autre)) if autre == question => {}
                            Some(Decision::Demander(autre)) => {
                                question = autre;
                                id = uuid::Uuid::new_v4().to_string();
                                continue 'posee;
                            }
                            None => break 'posee Some((Jugee::Refusee, None)),
                        }
                    }
                    Some(choix) => {
                        let (accorde, retenu) = accords::repondre(&question, choix);
                        if accorde {
                            self.noter_l_accord(demande).await;
                        }
                        break 'posee Some((accorde.into(), retenu));
                    }
                    None => break 'posee None,
                }
            }
        };
        self.vivant.etape_finie(None);
        self.vivant.etape_reprise(suspendue);
        self.changer(|d| d.attente = None);
        let Some((jugee, retenu)) = choisi else {
            if !self.vivant.annulation.est_annulee() {
                self.ecrire(EtatTour::Effet, Some(effet), false).await?;
            }
            return Ok(None);
        };
        if let Some(retenu) = retenu {
            self.retenir(retenu).await;
        }
        // Refusé, l'outil ne fait rien : son étape ne reprend pas. Celle de l'outil d'un sous-agent est dans son tour.
        if jugee == Jugee::Accordee && qui.is_none() {
            self.etape_de_l_outil(demande, effet.appel());
        }
        self.ecrire(EtatTour::Effet, Some(effet), false).await?;
        Ok(Some(jugee))
    }

    /// La fin du tour pour les dossiers de travail du projet par défaut : une fiche à ceux que le modèle a laissés sans
    /// la leur. Un sous-agent laisse ce soin à la conversation principale.
    pub(super) fn ranger_les_dossiers(&self) {
        if self.famille.is_none()
            && let Some(boite) = &self.agent
            && let Err(erreur) = boite.finir_le_tour(&crate::agent::demande(&self.messages), self.temoin("").as_deref())
        {
            tracing::warn!("Dossier de travail laissé sans fiche : {erreur}");
        }
    }

    /// Qui garde de quoi défaire ce que l'appel `appel` change ; pour un sous-agent, avec la réponse principale qui l'a lancé.
    fn temoin(&self, appel: &str) -> Option<Arc<dyn Temoin>> {
        let (conversation, auteur) = match &self.famille {
            None => (
                &self.vivant.conversation,
                Auteur {
                    reponse: self.vivant.id.clone(),
                    appel: appel.to_string(),
                    sous_agent: None,
                },
            ),
            Some(famille) => (
                &famille.parent,
                Auteur {
                    reponse: famille.tour_parent.clone(),
                    appel: famille.appel.clone(),
                    sous_agent: Some(famille.nom.clone()),
                },
            ),
        };
        TemoinDuTour::de(&self.services.historique_dossier, conversation, auteur)
    }

    /// Les outils d'agent du tour, lus une fois : rien quand la capacité est éteinte, ou son réglage illisible.
    pub(super) async fn lire_l_agent(&mut self) {
        if self.agent.is_some() {
            return;
        }
        // Lu d'abord : changé juste après, il serait repris au geste suivant (`dossier`).
        self.dossier = self.dossier_choisi().await.unwrap_or_default();
        let boite = if self.sans_fichiers {
            Ok(None)
        } else {
            let modeles = &self.services.modeles;
            modeles.agent(&self.projet, &self.vivant.conversation).await
        };
        self.dossier_absent = matches!(&boite, Err(probleme) if probleme.code == Code::DossierAbsent);
        match boite {
            // La conversation principale lance des sous-agents ; un sous-agent n'a que les outils de son genre.
            Ok(boite) => {
                if let Some(boite) = &boite {
                    // Comme le témoin : ce qu'un sous-agent écrit est noté dans la conversation principale.
                    let conversation = self
                        .famille
                        .as_ref()
                        .map_or(&self.vivant.conversation, |famille| &famille.parent);
                    ouvrir_a_soi(&boite.workspace, &self.services.historique_dossier, conversation);
                }
                let boite = boite.map(|boite| match &self.famille {
                    Some(famille) => super::sous_agents::boite_du_genre(boite, famille.genre),
                    None => axolithe_outils::avec_les_sous_agents(boite),
                });
                let boite = self.avec_les_anciennes(boite).await;
                self.agent = self.avec_un_bloc_absent(boite).map(std::sync::Arc::new)
            }
            Err(probleme) => tracing::warn!("Outils d'agent non donnés : {probleme}"),
        }
    }

    /// Avec l'outil qui propose un bloc, tant qu'il en manque un (jamais à un sous-agent) : seul dans sa boîte, l'Agent éteint.
    fn avec_un_bloc_absent(&self, boite: Option<Boite>) -> Option<Boite> {
        // (Personne ne verrait la carte d'une conversation cachée.)
        let visible = self.famille.is_none() && !self.vivant.cachee();
        let Some(outil) = self.services.modeles.bloc_absent().filter(|_| visible) else {
            return boite;
        };
        let vide = || {
            let ailleurs = axolithe_outils::Workspace::aucun(&self.services.donnees);
            ailleurs.ok().map(|ailleurs| Boite::new(Arc::new(ailleurs), Vec::new()))
        };
        boite.or_else(vide).map(|boite| boite.avec(outil))
    }
}
