//! Une extension qui est un service, à son adresse (« Streamable HTTP ») : chaque message est un `POST` ; la réponse est un objet
//! JSON, ou un flux d'événements qui finit par elle.
//!
//! Aucune redirection n'est suivie : la demande, ses arguments et la clé partiraient chez qui la réponse nomme. Fermer la connexion
//! abandonne une demande chez une extension moderne ; une ancienne le lit dans un avis.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axolithe_core::Annulation;
use reqwest::header::{ACCEPT, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue};
use reqwest::{Response, StatusCode};
use serde_json::Value;
use tokio::sync::Semaphore;
use tokio::time::Instant;
use url::Url;

use crate::flux::Evenements;
use crate::message::{self, Recu};
use crate::tuyau::{MESSAGE_MAX, Repondu, Temps};
use crate::{Configuration, Erreur, Lien};

/// Le temps donné à un message qui n'attend pas de réponse.
const AVIS: Duration = Duration::from_secs(10);
/// Les messages partis sans attendre, ensemble, au plus : un service qui interroge sans cesse n'ouvre pas mille connexions.
const GLISSES: usize = 16;
const SESSION: &str = "mcp-session-id";
const VERSION: &str = "mcp-protocol-version";

pub(crate) struct Reseau {
    client: reqwest::Client,
    adresse: Url,
    /// Ceux de sa configuration.
    entetes: HeaderMap,
    /// La session et la révision convenues (les anciennes).
    convenu: Arc<Mutex<Convenu>>,
    suivant: AtomicI64,
    glisses: Arc<Semaphore>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Convenu {
    pub session: Option<HeaderValue>,
    pub version: Option<HeaderValue>,
}

fn tenir<T>(verrou: &Mutex<T>) -> MutexGuard<'_, T> {
    verrou.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ce que le réseau a refusé, sans l'adresse : une clé peut s'y trouver.
fn du_reseau(erreur: reqwest::Error, partie: bool) -> Erreur {
    let partie = partie && !erreur.is_connect();
    let erreur = erreur.without_url();
    let mut cause: &dyn std::error::Error = &erreur;
    while let Some(suivante) = cause.source() {
        cause = suivante;
    }
    Erreur::Reseau {
        detail: cause.to_string(),
        partie,
    }
}

/// Un `POST` prêt à partir.
#[derive(Clone)]
struct Poste {
    client: reqwest::Client,
    adresse: Url,
    entetes: HeaderMap,
}

impl Poste {
    async fn envoyer(self, message: &Value) -> Result<Response, reqwest::Error> {
        let requete = self.client.post(self.adresse).headers(self.entetes);
        requete.body(message.to_string()).send().await
    }
}

impl Reseau {
    pub fn new(configuration: &Configuration) -> Result<Reseau, Erreur> {
        let Lien::Service { adresse } = &configuration.lien else {
            return Err(Erreur::PasLance("not a service".into()));
        };
        let mut adresse = Url::parse(adresse).map_err(|erreur| Erreur::PasLance(erreur.to_string()))?;
        adresse.set_query(configuration.secrets.requete.as_deref());
        let mut entetes = HeaderMap::new();
        for (nom, valeur) in configuration.entetes()? {
            let faux = || Erreur::ValeurManque(nom.clone());
            let cle = HeaderName::try_from(nom.as_str()).map_err(|_| faux())?;
            let mut valeur = HeaderValue::try_from(valeur.trim()).map_err(|_| faux())?;
            valeur.set_sensitive(true);
            entetes.insert(cle, valeur);
        }
        entetes.insert(ACCEPT, HeaderValue::from_static("application/json, text/event-stream"));
        entetes.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        // Vers la maison, jamais par le proxy de l'ordinateur.
        let client = if crate::configuration::est_proche(&adresse) {
            axolithe_net::client_local()
        } else {
            axolithe_net::service::client()
        };
        Ok(Reseau {
            client: client.map_err(|probleme| Erreur::PasLance(probleme.texte()))?,
            adresse,
            entetes,
            convenu: Arc::default(),
            suivant: AtomicI64::new(1),
            glisses: Arc::new(Semaphore::new(GLISSES)),
        })
    }

    pub fn numero(&self) -> i64 {
        self.suivant.fetch_add(1, Ordering::Relaxed)
    }

    pub fn convenir(&self, convenu: Convenu) {
        *tenir(&self.convenu) = convenu;
    }

    pub fn a_une_session(&self) -> bool {
        tenir(&self.convenu).session.is_some()
    }

    fn poste(&self, plus: &[(HeaderName, HeaderValue)]) -> Poste {
        let mut entetes = self.entetes.clone();
        let convenu = tenir(&self.convenu).clone();
        for (nom, valeur) in [(SESSION, convenu.session), (VERSION, convenu.version)] {
            if let Some(valeur) = valeur {
                entetes.insert(nom, valeur);
            }
        }
        entetes.extend(plus.iter().cloned().map(|(nom, valeur)| (Some(nom), valeur)));
        Poste {
            client: self.client.clone(),
            adresse: self.adresse.clone(),
            entetes,
        }
    }

    /// Envoie un message qui n'attend pas de réponse.
    pub async fn dire(&self, message: &Value) -> Result<(), Erreur> {
        let envoi = tokio::time::timeout(AVIS, self.poste(&[]).envoyer(message));
        let reponse = envoi
            .await
            .map_err(|_| Erreur::Delai(AVIS))?
            .map_err(|erreur| du_reseau(erreur, true))?;
        if reponse.status().is_success() {
            return Ok(());
        }
        Err(Erreur::Statut(reponse.status().as_u16()))
    }

    /// Le même, sans attendre ni savoir s'il est arrivé. Trop attendent déjà : il ne part pas.
    fn glisser(&self, message: Value) {
        let Ok(place) = self.glisses.clone().try_acquire_owned() else {
            return;
        };
        let poste = self.poste(&[]);
        tokio::spawn(async move {
            let _place = place;
            let _ = tokio::time::timeout(AVIS, poste.envoyer(&message)).await;
        });
    }

    /// Abandonne la demande `id` : une ancienne ne le comprend pas à la connexion fermée.
    pub fn abandonner(&self, id: i64) {
        self.glisser(message::abandon(id));
    }

    /// Fait la demande `id`, avec les en-têtes `plus` ; rend aussi ceux de la réponse.
    pub async fn demander(
        &self,
        id: i64,
        demande: &Value,
        plus: &[(HeaderName, HeaderValue)],
        temps: Temps,
        annulation: &Annulation,
    ) -> Result<(Repondu, HeaderMap), Erreur> {
        let debut = Instant::now();
        let au_plus = debut + temps.total;
        let suite = || au_plus.min(Instant::now() + temps.silence);
        let trop_long = || Erreur::Delai(debut.elapsed());
        let mut reponse = tokio::select! {
            biased;
            () = annulation.annulee() => return Err(Erreur::Interrompu),
            reponse = self.poste(plus).envoyer(demande) => reponse.map_err(|erreur| du_reseau(erreur, true))?,
            () = tokio::time::sleep_until(suite()) => return Err(trop_long()),
        };
        let statut = reponse.status();
        if matches!(statut, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
            return Err(Erreur::Acces(statut.as_u16()));
        }
        let entetes = reponse.headers().clone();
        let genre = entetes.get(CONTENT_TYPE).and_then(|genre| genre.to_str().ok());
        let en_flux = statut.is_success()
            && genre.is_some_and(|genre| genre.trim().to_ascii_lowercase().starts_with("text/event-stream"));
        let mut evenements = Evenements::default();
        let mut corps: Vec<u8> = Vec::new();
        loop {
            let morceau = tokio::select! {
                biased;
                () = annulation.annulee() => return Err(Erreur::Interrompu),
                morceau = reponse.chunk() => morceau.map_err(|erreur| du_reseau(erreur, true))?,
                () = tokio::time::sleep_until(suite()) => return Err(trop_long()),
            };
            let Some(morceau) = morceau else { break };
            if !en_flux {
                corps.extend_from_slice(&morceau);
                if corps.len() > MESSAGE_MAX {
                    return Err(Erreur::TropGros);
                }
                continue;
            }
            for donnees in evenements.ajouter(&morceau) {
                let recu = serde_json::from_slice(&donnees).ok().and_then(message::lire);
                match recu {
                    Some(Recu::Reponse { id: sienne, resultat }) if sienne == Some(id) => {
                        return Ok((resultat, entetes));
                    }
                    Some(Recu::Demande { id, methode }) => self.glisser(message::reponse_a(&id, &methode)),
                    Some(Recu::Reponse { .. } | Recu::Avancee(_) | Recu::Avis) | None => {}
                }
            }
            if evenements.poids() > MESSAGE_MAX {
                return Err(Erreur::TropGros);
            }
        }
        if en_flux {
            return Err(Erreur::Reseau {
                detail: "the connection closed before the answer".into(),
                partie: true,
            });
        }
        let recu = serde_json::from_slice(&corps).ok().and_then(message::lire);
        match recu {
            // Un refus ne sait pas toujours à quelle demande il répond ; il est le seul, dans sa réponse à lui.
            Some(Recu::Reponse { id: sienne, resultat })
                if sienne == Some(id) || (sienne.is_none() && resultat.is_err()) =>
            {
                Ok((resultat, entetes))
            }
            Some(_) | None if !statut.is_success() => Err(Erreur::Statut(statut.as_u16())),
            Some(_) | None => Err(Erreur::Illisible("no JSON-RPC response".into())),
        }
    }

    /// Dit la fin de la session à une ancienne, sans insister.
    pub async fn fermer(&self, delai: Duration) {
        if !self.a_une_session() {
            return;
        }
        let poste = self.poste(&[]);
        let requete = poste.client.delete(poste.adresse).headers(poste.entetes);
        let _ = tokio::time::timeout(delai, requete.send()).await;
    }
}
