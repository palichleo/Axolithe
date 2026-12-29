//! Les cartes, le temps d'une étude ou d'une version qu'elles écrivent. Elles se prennent comme pour une création, sous le même genre dans
//! la file, et tout ce qui en découle est donc déjà réglé : la réponse qui s'écrit finit d'abord, les suivantes attendent puis reprennent seules, une création attend son
//! tour, le modèle de chat revient après.

use axolithe_core::file::{Acces, Demande, Genre, Lieu, Place, Politique};
use axolithe_core::{Annulation, Code, Probleme};

use crate::etat::Etat;
use crate::routes::creation::garde_les_conversations;
use crate::routes::moteurs;

struct Prises {
    place: Place,
    /// Ce qui arrête ce travail quand la file l'arrête : « Tout arrêter », ou Axolithe qui se ferme.
    relais: tokio::task::JoinHandle<()>,
    /// Le modèle de chat était là.
    etait: bool,
}

/// Rien : elles sont à qui les veut.
#[derive(Default)]
pub struct Tenues(Option<Prises>);

impl Tenues {
    /// `attendre` : dit ce qui est attendu (`quoi`), puis plus rien ; pas appelé quand elles sont déjà là.
    pub async fn prendre(
        &mut self,
        etat: &Etat,
        annulation: &Annulation,
        (quoi, attendre): (Code, &(dyn Fn(Option<String>) + Send + Sync)),
    ) -> Result<(), Probleme> {
        if self.0.is_some() {
            return Ok(());
        }
        let cartes = etat.moteurs.cartes.memoires().await.len().max(1);
        let des_cartes = (0..cartes).map(|rang| (Lieu::Carte(rang as u32), Acces::Seul));
        let moteurs = [Lieu::MoteurCreation, Lieu::ModeleChat].map(|lieu| (lieu, Acces::Seul));
        let lieux: Vec<(Lieu, Acces)> = des_cartes.chain(moteurs).collect();
        attendre(Some(Probleme::new(quoi).texte()));
        let demande = Demande::new(Genre::Creation, &lieux, true);
        let place = tokio::select! {
            prise = etat.file.prendre(demande, Politique::Attendre) => {
                prise.map_err(|_| Probleme::new(Code::ApplicationFermeture))?
            }
            () = annulation.annulee() => return Err(Probleme::new(Code::OperationAnnulee)),
        };
        let (sien, celui_de_la_file) = (annulation.clone(), place.annulation().clone());
        let relais = tokio::spawn(async move {
            celui_de_la_file.annulee().await;
            sien.annuler();
        });
        etat.createur.rendre_la_carte().await;
        // (Personne ne la demande : la conversation gardée est celle où l'utilisateur a parlé en dernier.)
        let garder = garde_les_conversations(etat).await.then_some("");
        let etait = etat.moteurs.ceder_la_carte(&etat.file, garder).await;
        if let Err(probleme) = etat.moteur_python.decharger().await {
            tracing::debug!("lab, moteur des créations pas déchargé : {probleme}");
        }
        self.0 = Some(Prises { place, relais, etait });
        attendre(None);
        Ok(())
    }

    /// Les rend, et le modèle de chat revient s'il était là.
    pub async fn rendre(&mut self, etat: &Etat) -> Result<(), Probleme> {
        let Some(prises) = self.0.take() else { return Ok(()) };
        prises.relais.abort();
        drop(prises.place);
        let config = moteurs::config(etat).await?;
        if let Err(probleme) = etat.moteurs.reprendre_la_carte(prises.etait, &config).await {
            tracing::warn!("lab, modèle de chat pas rouvert : {probleme}");
        }
        Ok(())
    }
}
