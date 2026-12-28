//! Le garde-fou d'un message qui ne finirait pas : les réponses demandées au modèle, comptées pour toute la famille
//! d'un tour (le tour et ses sous-agents, qui partagent ce même compte). Passé chaque bloc de
//! `PASSAGES_MAX` réponses, l'utilisateur dit s'il faut continuer (« Continuer ? », Continuer ou Arrêter), dans la zone
//! des accords au-dessus de la saisie ; Continuer ouvre un nouveau bloc du même nombre.

use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{Value, json};
use tokio::sync::{Mutex, mpsc};

use super::agent::{DemandeALaConduite, Jugee, Pose, Retour};
use super::{Arret, Conduite, Reponse};
use crate::accords::Choix;
use crate::tour::{Attente, Effet, EtatTour};
use axolithe_core::{Code, Probleme};
use axolithe_store::etapes::Genre;

/// Le compte des réponses d'une famille de tours.
#[derive(Debug)]
pub struct Reponses {
    /// Les réponses demandées depuis le message de l'utilisateur.
    faites: AtomicU32,
    /// Au-delà, la question est posée.
    seuil: AtomicU32,
    /// La taille d'un bloc (`Modeles::passages_max`).
    bloc: u32,
    /// Un seul membre de la famille pose la question à la fois ; les autres attendent sa réponse.
    question: Mutex<()>,
}

impl Reponses {
    pub fn new(bloc: u32) -> Self {
        Reponses {
            faites: AtomicU32::new(0),
            seuil: AtomicU32::new(bloc),
            bloc,
            question: Mutex::new(()),
        }
    }

    /// Une réponse de plus ; vrai quand elle dépasse le bloc en cours (la question est à poser avant elle).
    pub fn compter(&self) -> bool {
        let faites = self.faites.fetch_add(1, Ordering::SeqCst) + 1;
        faites > self.seuil.load(Ordering::SeqCst)
    }

    /// Une réponse comptée qui n'est pas partie (la demande allégée d'abord, ou refusée par le modèle pour sa taille).
    pub fn rendre(&self) {
        let mut faites = self.faites.load(Ordering::SeqCst);
        while faites > 0 {
            match self
                .faites
                .compare_exchange(faites, faites - 1, Ordering::SeqCst, Ordering::SeqCst)
            {
                Ok(_) => return,
                Err(lu) => faites = lu,
            }
        }
    }

    /// Les réponses demandées jusque-là.
    pub fn faites(&self) -> u32 {
        self.faites.load(Ordering::SeqCst)
    }

    /// Le bloc en cours, en réponses (ce que la question dit).
    pub fn seuil(&self) -> u32 {
        self.seuil.load(Ordering::SeqCst)
    }

    /// Continuer : un nouveau bloc, compté depuis les réponses déjà faites.
    fn continuer(&self) {
        let faites = self.faites();
        self.seuil.store(faites.saturating_sub(1) + self.bloc, Ordering::SeqCst);
    }

    /// Toujours au-delà du seuil (un autre membre de la famille a déjà eu sa réponse, ou non) ?
    fn depasse(&self) -> bool {
        self.faites() > self.seuil()
    }
}

/// Ce que la page montre au-dessus de la saisie : la question, et le nombre de réponses déjà faites ; `qui` : le sous-agent en fond
/// qui la pose.
/// `sur_place` : ce n'est pas leur nombre, rien n'avance.
fn question(id: &str, faites: u32, qui: Option<&str>, sur_place: bool) -> Value {
    let mut question = json!({"kind": "continuer", "id": id, "reponses": faites});
    if let Some(qui) = qui {
        question["qui"] = json!(qui);
    }
    if sur_place {
        question["surPlace"] = json!(true);
    }
    question
}

impl Conduite {
    /// La réponse qui part dépasse le bloc : la question est posée dans la conversation principale, et la famille attend
    /// la réponse. Continuer : un nouveau bloc. Arrêter (ou « Arrêter » de la réponse) : le tour s'arrête, sans erreur.
    pub(super) async fn continuer_ou_arreter(&mut self) -> Result<(), Arret> {
        let reponses = self.reponses_du_tour.clone();
        let annulation = self.vivant.annulation.clone();
        let _seul = tokio::select! {
            seul = reponses.question.lock() => seul,
            () = annulation.annulee() => return Err(Arret::Arrete),
        };
        // Un autre membre de la famille a posé la question pendant l'attente et l'utilisateur a dit de continuer.
        let sur_place = self.sur_place.tourne();
        if !reponses.depasse() && !sur_place {
            return Ok(());
        }
        let mut pose = Pose::neuve();
        pose.sur_place = sur_place && !reponses.depasse();
        let mut continuer = None;
        let famille = self.famille.as_ref().filter(|_| !self.vivant.en_fond());
        if let Some(principale) = famille.and_then(|famille| famille.accords.clone()) {
            continuer = self.continuer_par_la_principale(&principale, &mut pose).await?;
        }
        if continuer.is_none() {
            continuer = self.demander_de_continuer(pose, None, None).await?;
        }
        if continuer == Some(true) {
            self.sur_place.repartir();
            Ok(())
        } else {
            Err(Arret::Arrete)
        }
    }

    /// Un sous-agent : la conversation principale pose la question, où l'utilisateur la voit ; lui attend. Rien : il est passé en
    /// fond avant la réponse, et la pose lui-même.
    async fn continuer_par_la_principale(
        &mut self,
        principale: &mpsc::UnboundedSender<DemandeALaConduite>,
        pose: &mut Pose,
    ) -> Result<Option<bool>, Arret> {
        let (retour, recu) = Retour::neuf(Some(self.vivant.clone()));
        let (confiee, est_posee) = pose.confiee(false);
        let _ = principale.send(DemandeALaConduite::Continuer(confiee, retour));
        self.vivant.etape_attend_l_accord("", None);
        self.ecrire(EtatTour::Contexte, None, false).await?;
        let continuer = match self.vivant.question_posee(est_posee).await {
            Some(_) => self.vivant.question_decidee(recu, || Jugee::Refusee).await,
            None => None,
        };
        self.vivant.etape_finie(None);
        self.ecrire(EtatTour::Contexte, None, false).await?;
        Ok(continuer.map(|jugee| jugee == Jugee::Accordee))
    }

    /// « Continuer ? » posé dans cette conversation, le tour en attente jusqu'à la réponse. `effet` et `demandeur` : un
    /// sous-agent la fait poser pendant cet appel ; arrêté ou passé en fond entre-temps, sa question s'efface d'ici (rien).
    pub(super) async fn demander_de_continuer(
        &mut self,
        pose: Pose,
        effet: Option<&Effet>,
        demandeur: Option<&mut Retour>,
    ) -> Result<Option<bool>, Arret> {
        let reponses = self.reponses_du_tour.clone();
        let faites = reponses.faites().saturating_sub(1);
        let montree = question(&pose.id, faites, self.nom_montre(None), pose.sur_place);
        let suspendue = self.vivant.etape_suspendue();
        self.vivant.etape_commence(Genre::Attend, "");
        let reprise = effet.and_then(|effet| self.a_reprendre(effet.appel(), None));
        self.changer(|d| {
            d.attente = Some(Attente::Accord {
                appel: effet.map(|effet| effet.appel().to_string()).unwrap_or_default(),
                demande: montree,
                reprise,
            });
        });
        self.ecrire(EtatTour::Attente, effet, false).await?;
        if let Some(posee) = pose.posee {
            let _ = posee.send(());
        }
        let choix = self.reponse_a(&pose.id, demandeur, false).await;
        self.vivant.etape_finie(None);
        self.vivant.etape_reprise(suspendue);
        self.changer(|d| d.attente = None);
        let continuer = match choix {
            Some(Choix::Autoriser) => {
                // Un bloc de plus seulement quand c'est lui qui manquait.
                if !pose.sur_place {
                    reponses.continuer();
                }
                Some(true)
            }
            None if !self.vivant.annulation.est_annulee() => None,
            Some(Choix::Refuser | Choix::Revoir) => {
                self.vivant.ne_continue_pas();
                return Err(Arret::Arrete);
            }
            None => return Err(Arret::Arrete),
        };
        let etat = if effet.is_some() {
            EtatTour::Effet
        } else {
            EtatTour::Contexte
        };
        self.ecrire(etat, effet, false).await?;
        Ok(continuer)
    }

    /// Ce que l'utilisateur répond à la demande `id`. Rien : le tour s'arrête, ou le sous-agent qui la faisait poser
    /// (`demandeur`) ne l'attend plus ici. Une réponse déjà là passe avant. `accord` : un réglage changé entre-temps la fait
    /// juger de nouveau (`Choix::Revoir`) ; « Continuer ? » n'a rien à juger.
    pub(super) async fn reponse_a(&mut self, id: &str, demandeur: Option<&mut Retour>, accord: bool) -> Option<Choix> {
        let sienne = |recue| match recue {
            Reponse::Accord { id: dit, choix } if dit == id => Some(choix),
            Reponse::SurPrises(_)
            | Reponse::Decision(_)
            | Reponse::Revue(_)
            | Reponse::Personnage { .. }
            | Reponse::Accord { .. }
            | Reponse::Questions { .. } => None,
        };
        self.reponse_lue(demandeur, accord.then_some(Choix::Revoir), sienne)
            .await
    }

    /// La première réponse que `sienne` reconnaît ; les autres sont à une demande d'avant. `revoir` : ce que vaut un réglage changé
    /// entre-temps ; rien : il ne compte pas.
    pub(super) async fn reponse_lue<T, R>(
        &mut self,
        demandeur: Option<&mut Retour<R>>,
        revoir: Option<T>,
        sienne: impl Fn(Reponse) -> Option<T>,
    ) -> Option<T> {
        let annulation = self.vivant.annulation.clone();
        let parti = async {
            match demandeur {
                Some(demandeur) => demandeur.parti().await,
                None => std::future::pending().await,
            }
        };
        tokio::pin!(parti);
        loop {
            let recue = tokio::select! {
                biased;
                reponse = self.reponses.recv() => reponse,
                () = annulation.annulee() => None,
                () = &mut parti => None,
                Ok(()) = self.a_revoir.changed(), if revoir.is_some() => return revoir,
            };
            match recue {
                // Une décision sur une proposition d'avant restée dans un autre onglet : refusée, la demande attend.
                Some(Reponse::Decision(decidee)) => {
                    let _ = decidee.retour.send(Err(Probleme::new(Code::BoucleTourSansAttente)));
                }
                Some(autre) => {
                    if let Some(lue) = sienne(autre) {
                        return Some(lue);
                    }
                }
                None => return None,
            }
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn la_question_vient_apres_chaque_bloc_et_continuer_en_ouvre_un_autre() {
        let reponses = Reponses::new(3);
        assert!(!reponses.compter());
        assert!(!reponses.compter());
        assert!(!reponses.compter());
        assert!(reponses.compter());
        reponses.continuer();
        assert!(!reponses.depasse());
        assert!(!reponses.compter());
        assert!(!reponses.compter());
        assert!(reponses.compter());
        assert_eq!(reponses.faites(), 7);
    }

    #[test]
    fn une_reponse_rendue_ne_compte_pas() {
        let reponses = Reponses::new(1);
        assert!(!reponses.compter());
        reponses.rendre();
        assert!(!reponses.compter());
        assert!(reponses.compter());
    }
}
