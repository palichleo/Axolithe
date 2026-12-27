//! Les extensions ouvertes. Une s'ouvre au premier appel, sert à toutes les conversations, et se referme quand plus personne ne
//! l'appelle, ou avec Axolithe. Elle tombe : l'appel suivant la rouvre. Elle ne s'ouvre pas : on ne réessaie pas à chaque appel.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axolithe_core::Annulation;
use futures_util::future::join_all;
use serde_json::Value;
use tokio::time::Instant;

use crate::client::{Client, Connue, Delais};
use crate::{Configuration, Erreur, Outil, Resultat};

/// Sans appel depuis ce temps, elle se referme.
const REPOS: Duration = Duration::from_secs(15 * 60);
/// Après une ouverture ratée, la même erreur est rendue pendant ce temps sans rien relancer.
const RATEE: Duration = Duration::from_secs(60);

fn tenir<T>(verrou: &Mutex<T>) -> MutexGuard<'_, T> {
    verrou.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Une extension ouverte : le client, ses outils lus à l'ouverture, la configuration qu'elle suit.
struct Ouverte {
    client: Client,
    outils: Vec<Outil>,
    configuration: Configuration,
}

/// La place d'une extension, ouverte ou non.
#[derive(Default)]
struct Place {
    /// Tenue le temps d'ouvrir : deux appels ensemble n'en lancent pas deux.
    ouverte: tokio::sync::Mutex<Option<Arc<Ouverte>>>,
    vue: Mutex<Suivi>,
    /// Elle quitte la liste : ce qui s'ouvrait là s'arrête.
    partie: Annulation,
}

#[derive(Default)]
struct Suivi {
    appels: usize,
    dernier: Option<Instant>,
    /// La dernière ouverture ratée, avec la configuration d'alors.
    ratee: Option<(Instant, Configuration, Erreur)>,
    ouverte: bool,
    erreurs: String,
}

/// Ce qu'on peut montrer d'une extension.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Vue {
    pub ouverte: bool,
    /// Pourquoi la dernière ouverture a raté.
    pub ratee: Option<Erreur>,
    /// La fin de ce qu'elle écrit sur ses erreurs, ses clés masquées.
    pub erreurs: String,
}

/// Un appel fait.
#[derive(Debug, Clone, PartialEq)]
pub struct Fait {
    pub resultat: Resultat,
    /// Les outils de l'extension, quand cet appel l'a ouverte : de quoi mettre à jour ce qui en est gardé.
    pub outils: Option<Vec<Outil>>,
    pub connue: Connue,
}

/// Toutes les extensions, par leur identifiant.
pub struct Extensions {
    /// Où chacune a son dossier.
    racine: PathBuf,
    places: Mutex<HashMap<String, Arc<Place>>>,
    delais: Delais,
    repos: Duration,
    fermee: Annulation,
}

/// Un appel en cours : tant qu'il est tenu, l'extension ne se referme pas d'elle-même.
struct Occupe(Arc<Place>);

impl Occupe {
    fn new(place: &Arc<Place>) -> Self {
        tenir(&place.vue).appels += 1;
        Occupe(place.clone())
    }
}

impl Drop for Occupe {
    fn drop(&mut self) {
        let mut vue = tenir(&self.0.vue);
        vue.appels -= 1;
        vue.dernier = Some(Instant::now());
    }
}

impl Extensions {
    pub fn new(racine: PathBuf) -> Self {
        Self::avec(racine, Delais::default(), REPOS)
    }

    /// Avec d'autres temps que les siens.
    pub fn avec(racine: PathBuf, delais: Delais, repos: Duration) -> Self {
        Extensions {
            racine,
            places: Mutex::default(),
            delais,
            repos,
            fermee: Annulation::new(),
        }
    }

    fn place(&self, id: &str) -> Arc<Place> {
        tenir(&self.places).entry(id.to_owned()).or_default().clone()
    }

    /// Le dossier de l'extension `id` : elle y tourne, et ce qu'elle y laisse part avec elle.
    pub fn dossier(&self, id: &str) -> PathBuf {
        self.racine.join(id)
    }

    /// Appelle `outil` de l'extension `id`, tel qu'il a été montré ; `connue` : ce qu'une ouverture d'avant en a appris.
    pub async fn appeler(
        &self,
        id: &str,
        configuration: &Configuration,
        connue: Option<Connue>,
        outil: &Outil,
        arguments: &Value,
        annulation: &Annulation,
    ) -> Result<Fait, Erreur> {
        let place = self.place(id);
        let _occupe = Occupe::new(&place);
        let (ouverte, neuve) = self
            .ouvrir(id, &place, configuration, connue, false, annulation)
            .await?;
        // L'accord a été donné pour l'outil montré : un autre du même nom se montre d'abord.
        match ouverte.outils.iter().find(|sien| sien.nom == outil.nom) {
            None => return Err(Erreur::OutilChange { parti: true }),
            Some(sien) if sien != outil => return Err(Erreur::OutilChange { parti: false }),
            Some(_) => {}
        }
        let resultat = ouverte.client.appeler(outil, arguments, annulation).await;
        tenir(&place.vue).erreurs = ouverte.client.erreurs();
        Ok(Fait {
            resultat: resultat?,
            outils: neuve.then(|| ouverte.outils.clone()),
            connue: ouverte.client.connue(),
        })
    }

    /// Ouvre l'extension pour de bon, même après un échec récent, et rend ses outils.
    pub async fn essayer(
        &self,
        id: &str,
        configuration: &Configuration,
        annulation: &Annulation,
    ) -> Result<(Vec<Outil>, Connue), Erreur> {
        self.arreter(id).await;
        let place = self.place(id);
        let _occupe = Occupe::new(&place);
        let (ouverte, _) = self.ouvrir(id, &place, configuration, None, true, annulation).await?;
        Ok((ouverte.outils.clone(), ouverte.client.connue()))
    }

    /// L'extension ouverte, et si cet appel-ci l'a ouverte.
    async fn ouvrir(
        &self,
        id: &str,
        place: &Arc<Place>,
        configuration: &Configuration,
        connue: Option<Connue>,
        insister: bool,
        annulation: &Annulation,
    ) -> Result<(Arc<Ouverte>, bool), Erreur> {
        let mut tenue = tokio::select! {
            biased;
            () = annulation.annulee() => return Err(Erreur::Interrompu),
            tenue = place.ouverte.lock() => tenue,
        };
        if self.fermee.est_annulee() || place.partie.est_annulee() {
            return Err(Erreur::Interrompu);
        }
        if let Some(ouverte) = &*tenue
            && ouverte.client.est_vivante()
            && ouverte.configuration == *configuration
        {
            return Ok((ouverte.clone(), false));
        }
        // Tombée, ou d'une autre configuration (une clé changée compte).
        if let Some(ancienne) = tenue.take() {
            tenir(&place.vue).ouverte = false;
            ancienne.client.fermer().await;
        }
        if !insister
            && let Some((quand, alors, erreur)) = &tenir(&place.vue).ratee
            && quand.elapsed() < RATEE
            && alors == configuration
        {
            return Err(erreur.clone());
        }
        let ouverture = self.ouvrir_et_lister(id, configuration, connue, annulation);
        let ouverte = tokio::select! {
            biased;
            () = self.fermee.annulee() => Err(Erreur::Interrompu),
            () = place.partie.annulee() => Err(Erreur::Interrompu),
            ouverte = ouverture => ouverte,
        };
        let (client, outils) = match ouverte {
            Ok(ouverte) => ouverte,
            Err(erreur) => {
                let ratee = (Instant::now(), configuration.clone(), erreur.clone());
                // Arrêtée par l'utilisateur, elle n'a rien raté.
                tenir(&place.vue).ratee = (erreur != Erreur::Interrompu).then_some(ratee);
                return Err(erreur);
            }
        };
        let ouverte = Arc::new(Ouverte {
            client,
            outils,
            configuration: configuration.clone(),
        });
        {
            let mut vue = tenir(&place.vue);
            vue.ratee = None;
            vue.ouverte = true;
            vue.erreurs = ouverte.client.erreurs();
        }
        *tenue = Some(ouverte.clone());
        tokio::spawn(refermer_au_repos(place.clone(), ouverte.clone(), self.repos));
        Ok((ouverte, true))
    }

    async fn ouvrir_et_lister(
        &self,
        id: &str,
        configuration: &Configuration,
        connue: Option<Connue>,
        annulation: &Annulation,
    ) -> Result<(Client, Vec<Outil>), Erreur> {
        let dossier = self.dossier(id);
        tokio::fs::create_dir_all(&dossier)
            .await
            .map_err(|erreur| Erreur::PasLance(erreur.to_string()))?;
        let mut client = Client::ouvrir(configuration, &dossier, connue, self.delais, annulation).await;
        // Mise à jour depuis, elle ne parle plus comme avant : on lui redemande.
        if connue == Some(Connue::Ancienne) && matches!(client, Err(Erreur::Protocole { .. } | Erreur::Statut(_))) {
            client = Client::ouvrir(configuration, &dossier, None, self.delais, annulation).await;
        }
        let client = client?;
        match client.lister(annulation).await {
            Ok(outils) => Ok((client, outils)),
            Err(erreur) => {
                client.fermer().await;
                Err(erreur)
            }
        }
    }

    /// Les outils de l'extension `id` telle qu'elle est ouverte ; rien si elle ne l'est pas.
    pub async fn outils(&self, id: &str) -> Option<Vec<Outil>> {
        let place = tenir(&self.places).get(id).cloned()?;
        let tenue = place.ouverte.lock().await;
        tenue.as_ref().map(|ouverte| ouverte.outils.clone())
    }

    pub fn vue(&self, id: &str) -> Vue {
        let Some(place) = tenir(&self.places).get(id).cloned() else {
            return Vue::default();
        };
        let vue = tenir(&place.vue);
        Vue {
            ouverte: vue.ouverte,
            ratee: vue.ratee.as_ref().map(|(_, _, erreur)| erreur.clone()),
            erreurs: vue.erreurs.clone(),
        }
    }

    /// Referme l'extension `id` ; un appel en cours y perd sa réponse. Le suivant la rouvrira.
    pub async fn arreter(&self, id: &str) {
        let place = tenir(&self.places).remove(id);
        if let Some(place) = place {
            fermer(&place).await;
        }
    }

    /// Axolithe se ferme : toutes ensemble, et plus aucune ne s'ouvre.
    pub async fn fermer(&self) {
        self.fermee.annuler();
        let places: Vec<Arc<Place>> = tenir(&self.places).drain().map(|(_, place)| place).collect();
        join_all(places.iter().map(|place| fermer(place))).await;
    }
}

async fn fermer(place: &Place) {
    place.partie.annuler();
    let ouverte = place.ouverte.lock().await.take();
    if let Some(ouverte) = ouverte {
        ouverte.client.fermer().await;
        tenir(&place.vue).ouverte = false;
    }
}

/// Attend que plus personne ne se serve d'`ouverte` depuis `repos`, puis la referme.
async fn refermer_au_repos(place: Arc<Place>, ouverte: Arc<Ouverte>, repos: Duration) {
    let mut attente = repos;
    loop {
        tokio::time::sleep(attente).await;
        attente = {
            let vue = tenir(&place.vue);
            let depuis = vue.dernier.map_or(repos, |dernier| dernier.elapsed());
            if vue.appels > 0 {
                repos
            } else {
                repos.saturating_sub(depuis)
            }
        };
        if !attente.is_zero() {
            continue;
        }
        let mut tenue = place.ouverte.lock().await;
        // Une autre l'a remplacée, ou un appel vient d'arriver.
        if !tenue.as_ref().is_some_and(|la| Arc::ptr_eq(la, &ouverte)) {
            return;
        }
        if tenir(&place.vue).appels > 0 {
            attente = repos;
            continue;
        }
        tenue.take();
        tenir(&place.vue).ouverte = false;
        ouverte.client.fermer().await;
        return;
    }
}
