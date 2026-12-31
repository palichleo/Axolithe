//! Le programme qui s'ouvre : attendu tant que son chargement avance, sa place regardée, sa part lue dite à la page ;
//! puis, prêt, sa conversation rendue et sa carte regardée.

use std::sync::Arc;
use std::time::{Duration, Instant};

use axolithe_core::{Annulation, Code, Probleme};
use axolithe_models::placement::marge_de_carte;
use serde_json::Value;

use super::carte::EtatCarte;
use super::lora::Forces;
use super::patience::{Patience, Signes};
use super::retrait::ouvertures;
use super::veille::Veille;
use super::{Moteur, places};
use crate::etat::EtatModele;

/// Un chargement est regardé toutes ces secondes : avance-t-il encore (patience.rs) ?
const REGARD: Duration = Duration::from_secs(10);
/// Et sa place toutes ces secondes : tient-elle encore (veille.rs) ?
const REGARD_DE_LA_PLACE: Duration = Duration::from_secs(1);
const DIT_PRET: &str = "Moteur prêt.";
const DIT_REPRISE: &str = "Conversation reprise où elle en était : rien à relire.";
/// Une carte à qui il reste moins que cette part de sa marge est pleine.
const CARTE_PLEINE: f64 = 0.25;

impl Moteur {
    /// Le modèle est prêt : reste-t-il de la place sur ses cartes ? Sous Windows, une carte NVIDIA pleine ne refuse
    /// rien : son pilote met la suite en mémoire vive, et le modèle devient lent sans que llama.cpp le sache.
    pub(super) async fn regarder_la_carte(&self, id: u64, cartes: Option<Vec<String>>, a_la_main: bool) {
        let cartes: Vec<Option<String>> = match cartes {
            Some(cartes) if !cartes.is_empty() => cartes.into_iter().map(Some).collect(),
            Some(_) | None => vec![None],
        };
        let mut lues = Vec::new();
        for carte in cartes {
            let lue = (self.options.lire_carte)(carte.clone()).await;
            lues.extend(lue.map(|lue| (carte, lue)));
        }
        if lues.is_empty() {
            return;
        }
        let libres = lues.iter().map(|(carte, lue)| (carte.clone(), lue.libre)).collect();
        let lues: Vec<EtatCarte> = lues.into_iter().map(|(_, lue)| lue).collect();
        let creation = self.creation_en_cours();
        let marges = |carte: &EtatCarte| carte.libre / marge_de_carte(carte.totale);
        let deborde = lues.iter().any(|carte| marges(carte) < CARTE_PLEINE);
        let mut interieur = self.verrou();
        if !interieur.est_le_sien(id) {
            return;
        }
        interieur.constat.deborde = deborde;
        interieur.constat.libres = libres;
        let (constat, places) = (interieur.constat.cle.clone(), interieur.places);
        let avis = deborde.then(|| {
            // Des couches choisies à la main le restent : à l'utilisateur de les baisser.
            Probleme::new(if a_la_main {
                Code::MoteurCartePleineCouches
            } else {
                Code::MoteurCartePleine
            })
            .texte()
        });
        if let Some(avis) = &avis {
            interieur.ajouter_a_l_avis(avis);
        }
        drop(interieur);
        // À côté d'une création, une carte pleine ne dit rien de ce réglage.
        if creation {
            return self.dire_la_carte(avis);
        }
        let crans = f64::from(self.options.constats.lire(&constat).crans);
        let a_l_aise = lues.iter().all(|carte| marges(carte) >= crans + 2.0);
        if deborde && places > 1 {
            // Ses places s'en vont, dès la première fois : la marge de ce réglage ne bouge pas.
            let restent = self.options.constats.retirer(&places::cle(&constat));
            self.ecrire(&format!(
                "La carte a débordé avec {places} réponses à la fois : une seule pendant {}, puis un nouvel essai.",
                ouvertures(restent)
            ));
        } else {
            self.options.constats.carte(&constat, deborde && !a_la_main, a_l_aise);
        }
        self.dire_la_carte(avis);
    }

    fn dire_la_carte(&self, avis: Option<String>) {
        if let Some(avis) = avis {
            self.ecrire(&avis);
            self.avertir();
        }
    }

    /// Le programme `id` s'ouvre encore.
    fn s_ouvre(&self, id: u64) -> bool {
        let interieur = self.verrou();
        interieur.etat == EtatModele::Loading && interieur.est_le_sien(id)
    }

    /// Regarde chaque seconde la place des cartes et de la mémoire vive pendant que le programme `id` lit ses poids, et
    /// l'arrête quand la suite ne peut plus tenir (veille.rs).
    pub(super) async fn veiller(
        self: Arc<Self>,
        id: u64,
        pid: u32,
        tuer: Annulation,
        cartes: Vec<Option<String>>,
        mut veille: Veille,
    ) {
        while self.s_ouvre(id) {
            tokio::time::sleep(REGARD_DE_LA_PLACE).await;
            let lire_lus = self.options.lire_lus.clone();
            let Ok(Some(lus)) = tokio::task::spawn_blocking(move || lire_lus(pid)).await else {
                return;
            };
            if veille.finie(lus as f64) {
                return;
            }
            let lues = cartes.iter().map(|carte| (self.options.lire_carte)(carte.clone()));
            let libres: Vec<Option<f64>> = futures_util::future::join_all(lues)
                .await
                .into_iter()
                .map(|carte| carte.map(|carte| carte.libre))
                .collect();
            let vive = (self.options.lire_memoire)().libre;
            if veille.arreter(lus as f64, &libres, vive) && self.s_ouvre(id) {
                self.verrou().a_l_etroit = Some(id);
                tuer.annuler();
                return;
            }
        }
    }

    /// Ce qu'un chargement fait bouger, tel qu'il est maintenant.
    async fn signes(&self) -> Signes {
        let carte = {
            let interieur = self.verrou();
            let cartes = interieur.pose.as_ref().and_then(|pose| pose.cartes.as_ref());
            cartes.and_then(|cartes| cartes.first().cloned())
        };
        let carte = (self.options.lire_carte)(carte).await;
        Signes {
            lignes: self.verrou().ecrites,
            vive: (self.options.lire_memoire)().libre,
            carte: carte.map_or(0.0, |carte| carte.prise),
        }
    }

    /// Attend que le modèle réponde (`waitForReady`), tant que son chargement avance : vrai quand il répond.
    pub(super) async fn attendre_pret(
        self: Arc<Self>,
        id: u64,
        port: u16,
        arret: Annulation,
        tuer: Annulation,
        vision: bool,
    ) -> bool {
        let mut regard = Instant::now() + REGARD;
        let mut patience: Option<Patience> = None;
        let adresse = format!("http://127.0.0.1:{port}/health");
        while !arret.est_annulee() && self.verrou().est_le_sien(id) {
            let cle = self.cle_du_programme();
            let Ok(client) = self.client() else {
                break;
            };
            let demande = client
                .get(&adresse)
                .bearer_auth(cle)
                .timeout(Duration::from_secs(2))
                .send();
            let pret = tokio::select! {
                reponse = demande => match reponse {
                    Ok(reponse) if reponse.status().is_success() => crate::lire_json(reponse)
                        .await
                        .is_ok_and(|corps| corps.get("status").and_then(Value::as_str) == Some("ok")),
                    // Le port n'écoute pas encore pendant le chargement.
                    Ok(_) | Err(_) => false,
                },
                () = arret.annulee() => return false,
            };
            if pret {
                // Avant tout ce qu'il lira : ses LoRA aux forces réglées. Refusés, il ne répond pas sans eux.
                match self.poser_les_loras().await {
                    Forces::Posees => {}
                    Forces::Parti => return false,
                    Forces::Refusees => {
                        let mut interieur = self.verrou();
                        if arret.est_annulee() || !interieur.est_le_sien(id) {
                            return false;
                        }
                        interieur.erreur = Probleme::new(Code::MoteurLorasRefuses).texte();
                        interieur.etat = EtatModele::Error;
                        drop(interieur);
                        tuer.annuler();
                        self.avertir();
                        return false;
                    }
                }
                let rendue = self.rendre_la_conversation(&arret).await;
                if let (Some(debuts), Some(porte)) = (&self.debuts, self.porte()) {
                    let prise = rendue.map(|rendue| rendue.case);
                    debuts.au_depart(&porte, prise, self.lecture(), &arret).await;
                }
                let effort = self.ecouter(&arret).await;
                let mut interieur = self.verrou();
                if arret.est_annulee() || !interieur.est_le_sien(id) {
                    return false;
                }
                if let Some(vides) = &self.options.places_vides {
                    vides(rendue);
                }
                interieur.etat = EtatModele::Ready;
                interieur.chute = None;
                interieur.effort = effort;
                interieur.vision = vision;
                drop(interieur);
                if rendue.is_some() {
                    self.ecrire(DIT_REPRISE);
                }
                self.ecrire(DIT_PRET);
                self.avertir();
                self.dire_le_debut_qui_manque();
                return true;
            }
            let maintenant = Instant::now();
            let bloque = if maintenant < regard {
                false
            } else {
                regard = maintenant + REGARD;
                let signes = self.signes().await;
                !patience
                    .get_or_insert_with(|| Patience::new(maintenant, signes))
                    .encore(maintenant, signes)
            };
            if bloque {
                let mut interieur = self.verrou();
                if arret.est_annulee() || !interieur.est_le_sien(id) {
                    return false;
                }
                interieur.erreur = Probleme::new(Code::MoteurChargementTropLong).texte();
                interieur.etat = EtatModele::Error;
                drop(interieur);
                tuer.annuler();
                self.avertir();
                return false;
            }
            tokio::select! {
                () = tokio::time::sleep(Duration::from_millis(500)) => {}
                () = arret.annulee() => return false,
            }
        }
        false
    }

    /// Où en est le chargement d'un modèle dont le placement dit ce qu'il prend sur la carte : ce que la carte tient
    /// de plus qu'avant le lancement, sur ce qui est attendu, demandé chaque seconde jusqu'à ce qu'il soit prêt.
    pub(super) async fn suivre_chargement(self: Arc<Self>, id: u64, avant: f64, attendu: f64, carte: Option<String>) {
        while self.s_ouvre(id) {
            let lue = (self.options.lire_carte)(carte.clone()).await;
            if !self.s_ouvre(id) {
                break;
            }
            if let Some(lue) = lue {
                let part = (((lue.prise - avant) / attendu) * 100.0).round().min(99.0);
                let mut interieur = self.verrou();
                // Jamais en arrière : un autre programme rend parfois de la carte pendant le chargement.
                let avant = f64::from(interieur.progression.unwrap_or(0));
                interieur.progression = Some(part.max(avant).clamp(0.0, 99.0) as u8);
                drop(interieur);
                self.avertir();
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        let mut interieur = self.verrou();
        if interieur.enfant.is_none() || interieur.est_le_sien(id) {
            interieur.progression = None;
        }
    }
}
