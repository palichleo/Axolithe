//! La conversation du modèle : gardée quand il laisse sa carte et rendue à son retour, son début lu
//! d'avance ; et ce que son gabarit écoute de la réflexion.

use std::path::Path;

use axolithe_core::Annulation;
use axolithe_core::file::{Case, Conversation, Rang, empreinte};
use axolithe_models::effort::Effort;
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::porte::Porte;
use super::reprise::{self, Ouvert, verrou};
use super::reserve::{Depart, Poids, REPONSE, Voulue};
use super::{Contexte, Lancement, Moteur, Pour, Raison};
use crate::etat::EtatModele;

impl Moteur {
    /// Laisse la carte à une création, à un autre programme. Cette conversation, que le modèle a lue, est gardée pour son
    /// retour quand il y gagne
    /// (reprise.rs) ; sinon le journal dit pourquoi. `garder` : elle, ou pourquoi il n'y en a pas.
    pub async fn quitter_la_carte(&self, garder: Result<Conversation, &str>, raison: Raison) {
        let etait_pret = self.etat_seul() == EtatModele::Ready;
        let mut gardee = false;
        if etait_pret {
            let faite = match garder {
                Ok(elle) => self.garder_la_conversation(elle).await,
                Err(pourquoi) => Err(pourquoi.to_string()),
            };
            gardee = faite.is_ok();
            match faite {
                Ok(quoi) => tracing::info!("Conversation gardée pour son retour : {quoi}."),
                Err(pourquoi) => tracing::info!("Conversation pas gardée pour son retour : {pourquoi}."),
            }
        }
        self.arreter_pour(raison).await;
        if etait_pret && !gardee {
            self.oublier_la_reprise();
        }
    }

    /// La conversation gardée pour le retour du modèle n'est plus sur le disque.
    pub fn oublier_la_reprise(&self) {
        if let Some(reprise) = &self.reprise {
            reprise.oublier();
        }
    }

    /// Elle, et tout ce que l'utilisateur a écrit : les débuts où sont ses consignes.
    pub fn oublier_la_conversation(&self) {
        *verrou(&self.derniere) = None;
        self.oublier_la_reprise();
        if let Some(debuts) = &self.debuts {
            debuts.oublier_les_consignes();
        }
    }

    /// À appeler avant d'envoyer `corps` à cette place : elle y attend que la réserve commune ait de quoi la tenir (reserve),
    /// et, vide, reçoit le début que le modèle a déjà lu (debut.rs). Ce qui est rendu se garde jusqu'à la fin de la réponse.
    pub async fn preparer_la_place(&self, case: Case, corps: &Value, pour: Pour, arret: &Annulation) -> Option<Depart> {
        let porte = self.porte()?;
        if let Some(qui) = case.qui.filter(|_| pour.historique && case.rang == Rang::Utilisateur) {
            *verrou(&self.derniere) = Some((qui, corps.clone()));
        }
        let depart = self.partir(&porte, case, corps, arret).await;
        if let Some(debuts) = &self.debuts {
            if depart.as_ref().is_some_and(|depart| depart.revient) {
                debuts.revient(case.numero, corps);
            } else {
                let lecture = self.lecture();
                debuts.preparer(&porte, case.numero, corps, pour, lecture, arret).await;
            }
        }
        depart
    }

    /// Une demande à part, que personne ne suivra (la suite proposée), peut-elle passer sans que la conversation ait à être
    /// relue ? Oui à plusieurs places, où elle en prend une autre ; à une, seulement si le moteur a de quoi la ranger.
    pub async fn demande_a_part_sans_perte(&self) -> bool {
        if self.places() > 1 {
            return true;
        }
        let Some(porte) = self.porte() else { return false };
        let tenue = porte.vues().await.and_then(|vues| vues.first().map(|vue| vue.jetons));
        tenue.is_some_and(|jetons| self.reserve.tient_rangee(jetons))
    }

    /// Avant de prendre une case pour un sous-agent : il y attend que la mémoire tienne une conversation de plus, s'il n'a encore
    /// rien lu.
    pub async fn accueillir(&self, conversation: &str, arret: &Annulation) {
        if let Some(porte) = self.porte().filter(|_| self.reserve.compte()) {
            self.reserve.accueillir(&porte, empreinte(conversation), arret).await;
        }
    }

    /// Le sous-agent de cette conversation a rendu son travail : elle laisse sa place aux autres.
    pub fn congedier(&self, conversation: &str) {
        self.reserve.congedier(empreinte(conversation));
    }

    async fn partir(&self, porte: &Porte, case: Case, corps: &Value, arret: &Annulation) -> Option<Depart> {
        if !self.reserve.compte() {
            return None;
        }
        let (client, adresse) = (self.client().ok()?, self.adresse()?);
        // Pas compté, un jeton fait deux octets au moins, presque toujours.
        let lue = match crate::contexte::compter(client, &adresse, corps).await {
            Ok(compte) => compte.used,
            Err(_) => corps.to_string().len() as u64 / 2,
        };
        let ecrite = corps.get("max_tokens").and_then(Value::as_u64).unwrap_or(REPONSE);
        let voulue = Voulue {
            place: case.numero,
            qui: case.qui,
            rang: case.rang,
            jetons: lue + ecrite.min(REPONSE),
        };
        let vider = |place| {
            if let Some(debuts) = &self.debuts {
                debuts.vider(place);
            }
        };
        self.reserve.partir(porte, voulue, vider, arret).await
    }

    /// À appeler dès qu'il répond : un début manque peut-être.
    pub fn dire_le_debut_qui_manque(&self) {
        if let Some(debuts) = &self.debuts {
            debuts.dire_ce_qui_manque();
        }
    }

    /// Attend qu'un début soit à lire, pour `lire_le_debut`.
    pub async fn debut_voulu(&self) {
        match &self.debuts {
            Some(debuts) => debuts.voulu().await,
            None => std::future::pending().await,
        }
    }

    /// Lit d'avance, à cette place vide, le début qui manque, et le garde ; à lâcher dès que quelqu'un lui demande autre chose.
    pub async fn lire_le_debut(&self, place: u16) {
        let (par_jeton, ferme) = {
            let interieur = self.verrou();
            let par_jeton = interieur.ouvert.as_ref().map(|ouvert| ouvert.par_jeton);
            let ferme = interieur.demarrage.as_ref().map(|demarrage| demarrage.arret.clone());
            (par_jeton, ferme)
        };
        let (Some(debuts), Some(porte), Some(par_jeton), Some(ferme)) = (&self.debuts, self.porte(), par_jeton, ferme)
        else {
            return;
        };
        tokio::select! {
            () = debuts.lire(&porte, place, self.lecture(), par_jeton) => {}
            () = ferme.annulee() => {}
        }
    }

    /// De quoi parler au programme lancé.
    pub(super) fn porte(&self) -> Option<Porte> {
        let (port, cle) = self.verrou().adresse.clone()?;
        let client = self.client().ok()?.clone();
        Some(Porte { client, port, cle })
    }

    /// Les jetons qu'il lit par seconde, au mieux de ce qu'il a montré.
    pub(super) fn lecture(&self) -> Option<f64> {
        let (constat, vue) = {
            let interieur = self.verrou();
            (interieur.constat.cle.clone(), interieur.constat.lecture)
        };
        reprise::lecture(&self.options.constats.lire(&constat).reponses, vue)
    }

    /// Ce que ce lancement fera de sa conversation, d'après ce que son moteur sait garder et ce qu'elle pèse.
    pub(super) fn ouvert(&self, contexte: &Contexte, devine: bool) -> Option<Ouvert> {
        self.reprise.as_ref().filter(|_| contexte.garde)?;
        let lancement = &contexte.lancement;
        let jetons = f64::from(lancement.contexte);
        let comptee = contexte.comptes(devine).a(1);
        let mesure = comptee.or_else(|| axolithe_models::moe::estimer(contexte.compte.as_ref()?, jetons))?;
        // Le même fichier au même endroit : un modèle ou un moteur remplacé ne reprend rien.
        let fichier = |chemin: &str| {
            let infos = std::fs::metadata(chemin).ok();
            infos.map(|infos| (infos.len(), infos.modified().ok()))
        };
        // Ses LoRA s'ajoutent à ces clés à la demande (`ouvert_courant`) : leurs forces changent sans rouvrir.
        let distinguer = |lancement: &Lancement| {
            let lancement = Lancement {
                options: lancement.options.sans_les_loras(),
                ..lancement.clone()
            };
            format!(
                "{lancement:?} {} {:?} {:?}",
                contexte.remplacement,
                fichier(&contexte.modele),
                fichier(&lancement.moteur)
            )
        };
        // Un début vaut à toutes les tailles de contexte ; pas quand ce qui devine les mots n'en a pas lu autant.
        let sans_contexte = Lancement {
            contexte: 0,
            ..lancement.clone()
        };
        let modele = Sha256::digest(format!("{} {devine}", distinguer(&sans_contexte)));
        Some(Ouvert {
            cle: format!("{} {devine}", distinguer(lancement)),
            modele: hex::encode(&modele[..8]),
            par_jeton: mesure.contexte / jetons,
            devine,
        })
    }

    /// Ce que le lancement en cours fait de sa conversation, avec ses LoRA aux forces du moment : lue autrement, elle ne
    /// revient pas.
    pub(super) fn ouvert_courant(&self) -> Option<Ouvert> {
        let interieur = self.verrou();
        let ouvert = interieur.ouvert.clone();
        ouvert.map(|ouvert| ouvert.avec(&interieur.loras.empreinte()))
    }

    /// Ce que pèse une conversation de ce lancement, rangée en mémoire vive.
    pub(super) fn poids(&self, contexte: &Contexte) -> Poids {
        let comptes = contexte.comptes(false);
        let fixe = comptes.par_place;
        let toute = comptes.a(1).map_or(0.0, |mesure| mesure.contexte);
        Poids {
            par_jeton: (toute - fixe).max(0.0) / f64::from(contexte.lancement.contexte),
            fixe,
        }
    }

    /// Ce qui est gardé ; sinon pourquoi rien ne l'est.
    async fn garder_la_conversation(&self, elle: Conversation) -> Result<String, String> {
        let ouvert = self.ouvert_courant();
        let reprise = self.reprise.as_ref().ok_or("aucun dossier où la garder")?;
        let ouvert = ouvert
            .ok_or("ce que pèse une conversation de ce modèle n'est pas connu, ou son moteur ne sait pas la garder")?;
        let porte = self.porte().ok_or("le moteur n'a plus d'adresse")?;
        let lecture = self
            .lecture()
            .ok_or("la vitesse de lecture de ce modèle n'est pas connue")?;
        if !elle.la {
            let derniere = verrou(&self.derniere).clone().filter(|(qui, _)| *qui == elle.qui);
            let (_, demande) = derniere.ok_or("une autre conversation est passée à sa place depuis")?;
            reprise.ramener(&porte, elle.case, &demande, &ouvert, lecture).await?;
        }
        reprise.garder(&porte, elle, &ouvert, lecture).await
    }

    /// Avant d'être dit prêt, le modèle qui revient d'une création reprend sa conversation.
    pub(super) async fn rendre_la_conversation(&self, arret: &Annulation) -> Option<Conversation> {
        let (ouvert, places) = (self.ouvert_courant(), self.verrou().places);
        let (reprise, porte) = self.reprise.as_ref().zip(self.porte())?;
        reprise.rendre(&porte, places, ouvert.as_ref(), arret).await
    }

    /// Ce que le gabarit du modèle de chat écoute de la réflexion (ecoute.rs), demandé avant sa première réponse. Retenu :
    /// fermé, sa page dit encore le tirage qu'il prend.
    pub(super) async fn ecouter(&self, arret: &Annulation) -> Option<Effort> {
        let (modele, tirage) = self.verrou().du_chat.clone()?;
        let porte = self.porte()?;
        let effort = tokio::select! {
            effort = porte.effort(tirage) => effort.ok()?,
            () = arret.annulee() => return None,
        };
        self.options
            .sondes
            .retenir_l_ecoute(Path::new(&modele), effort.is_some());
        effort
    }
}
