//! Ce que le modèle fait demander à l'utilisateur (`axolithe_outils::posees` : ses questions, un bloc à ajouter) : le tour attend, comme
//! pour un accord (`Attente::Accord`, `kind: questions` ou `bloc`), et ce qu'il répond est le résultat de l'appel. Les questions d'un
//! sous-agent que sa réponse attend passent par la conversation principale, avec son nom. Axolithe arrêté pendant l'attente, elles
//! reviennent au lancement suivant (`reprise`).

use serde_json::Value;
use tokio::sync::{mpsc, oneshot};

use super::agent::{DemandeALaConduite, Demandeur, Pose, Retour};
use super::{Arret, Conduite, Reponse};
use crate::tour::{Attente, Effet, EtatTour};
use axolithe_outils::posees::Posee;
use axolithe_store::etapes::Genre;

/// Ce que le modèle lira ; rien : arrêté avant la réponse.
type Dites = Option<Value>;

/// Des questions en route vers la conduite qui les pose.
pub(super) struct Interrogation {
    questions: Posee,
    /// Le sous-agent qui les pose ; rien : la conversation elle-même.
    qui: Option<Demandeur>,
    pose: Pose,
    retour: Retour<Dites>,
}

impl Interrogation {
    /// Celles d'un outil de cette conduite, et où viendra la réponse.
    pub(super) fn de_l_outil(questions: &Posee) -> (Interrogation, oneshot::Receiver<Dites>) {
        let (retour, recu) = Retour::neuf(None);
        let demande = Interrogation {
            questions: questions.clone(),
            qui: None,
            pose: Pose::neuve(),
            retour,
        };
        (demande, recu)
    }
}

impl Conduite {
    /// Les questions posées, et leur réponse donnée à qui l'attend. Un sous-agent passé en fond avant la réponse les pose lui-même.
    pub(super) async fn interroger(&mut self, effet: &Effet, demande: Interrogation) -> Result<(), Arret> {
        let Interrogation {
            questions,
            qui,
            pose,
            mut retour,
        } = demande;
        let mut dites = None;
        if let Some((principale, demandeur)) = self.principale_qui_attend() {
            dites = self
                .interroger_par_la_principale(effet, &principale, &questions, demandeur, &pose)
                .await?;
        }
        if dites.is_none() {
            dites = self
                .poser_les_questions(effet, &questions, qui.as_ref(), pose, &mut retour)
                .await?;
        }
        if let Some(dites) = dites {
            retour.donner(dites);
        }
        Ok(())
    }

    /// Un sous-agent : la conversation principale les pose, où l'utilisateur les voit. Rien : il est passé en fond entre-temps.
    async fn interroger_par_la_principale(
        &mut self,
        effet: &Effet,
        principale: &mpsc::UnboundedSender<DemandeALaConduite>,
        questions: &Posee,
        demandeur: Demandeur,
        pose: &Pose,
    ) -> Result<Option<Dites>, Arret> {
        let (retour, recu) = Retour::neuf(Some(self.vivant.clone()));
        let (confiee, est_posee) = pose.confiee(false);
        let _ = principale.send(DemandeALaConduite::Questions(Interrogation {
            questions: questions.clone(),
            qui: Some(demandeur),
            pose: confiee,
            retour,
        }));
        self.vivant.etape_attend_l_accord("", Some(effet.appel()));
        self.ecrire(EtatTour::Effet, Some(effet), false).await?;
        let dites = match self.vivant.question_posee(est_posee).await {
            Some(_) => self.vivant.question_decidee(recu, || None).await,
            None => None,
        };
        self.vivant.etape_finie(None);
        self.ecrire(EtatTour::Effet, Some(effet), false).await?;
        Ok(dites)
    }

    /// Posées dans cette conversation, le tour en attente jusqu'à la réponse. Rien : plus personne ne l'attend ici.
    async fn poser_les_questions(
        &mut self,
        effet: &Effet,
        questions: &Posee,
        qui: Option<&Demandeur>,
        pose: Pose,
        demandeur: &mut Retour<Dites>,
    ) -> Result<Option<Dites>, Arret> {
        if demandeur.est_parti() {
            return Ok(None);
        }
        let demande = questions.json(&pose.id, self.nom_montre(qui));
        let suspendue = self.vivant.etape_suspendue();
        let reprise = match qui {
            // Sa ligne, dans la réponse, dit qu'il vous attend.
            Some(lui) => {
                self.vivant.etape_attend_l_accord("", Some(&lui.appel));
                self.a_reprendre(effet.appel(), None)
            }
            None => {
                self.vivant.etape_commence(Genre::Attend, "");
                self.a_reprendre_aux_questions(effet.appel(), questions)
            }
        };
        self.changer(|d| {
            d.attente = Some(Attente::Accord {
                appel: effet.appel().to_string(),
                demande,
                reprise,
            });
        });
        self.ecrire(EtatTour::Attente, Some(effet), false).await?;
        if let Some(posee) = pose.posee {
            let _ = posee.send(());
        }
        let dites = self.reponses_aux_questions(&pose.id, Some(demandeur)).await;
        self.vivant.etape_finie(None);
        self.vivant.etape_reprise(suspendue);
        self.changer(|d| d.attente = None);
        if !self.vivant.annulation.est_annulee() {
            self.ecrire(EtatTour::Effet, Some(effet), false).await?;
        }
        Ok(dites.map(Some))
    }

    /// Ce que l'utilisateur répond aux questions `id`. Rien : le tour s'arrête, ou plus personne ne l'attend ici.
    pub(super) async fn reponses_aux_questions(
        &mut self,
        id: &str,
        demandeur: Option<&mut Retour<Dites>>,
    ) -> Option<Value> {
        let siennes = |recue| match recue {
            Reponse::Questions { id: dit, reponses } if dit == id => Some(reponses),
            Reponse::SurPrises(_)
            | Reponse::Decision(_)
            | Reponse::Revue(_)
            | Reponse::Personnage { .. }
            | Reponse::Accord { .. }
            | Reponse::Questions { .. } => None,
        };
        self.reponse_lue(demandeur, None, siennes).await
    }
}
