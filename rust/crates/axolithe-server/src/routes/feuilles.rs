//! Les feuilles de calcul d'une conversation (l'outil `worksheet`, `axolithe_outils::feuille`). La page ne calcule rien : elle
//! demande, et montre des textes.
//! - `GET /api/feuilles/{conversation}` : ses versions, sans leurs blocs ; elles ont changé : événement `feuilles` du fil.
//! - `GET /api/feuilles/{conversation}/{numero}` : une version entière.
//! - `POST /api/feuilles/{conversation}/{numero}/changer` `{nom}` ou `{table, colonne, ligne}`, et `{texte}` ou `{crans}` : un
//!   nombre de la dernière version, changé par l'utilisateur. Impossible : `{raison}`, et rien n'est gardé.
//! - `POST /api/feuilles/{conversation}/{numero}/revenir` : cette version redevient la dernière.

use std::path::Path as Chemin;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use axum::Router;
use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use axum::routing::{get as route_get, post as route_post};
use futures_util::future::BoxFuture;
use serde_json::{Map, Value, json};

use axolithe_core::evenements::Genre;
use axolithe_core::{Code, Probleme};
use axolithe_outils::feuille::{self, Carnet, Gardee, Geste, Place, Tenue, vue};
use axolithe_store::feuilles::{self, Auteur, Neuve, Version};

use crate::corps;
use crate::etat::{Etat, Interieur};
use crate::reponse::{Resultat, json};

pub fn routes() -> Router<Etat> {
    Router::new()
        .route("/api/feuilles/{conversation}", route_get(lister))
        .route("/api/feuilles/{conversation}/{numero}", route_get(ouvrir))
        .route("/api/feuilles/{conversation}/{numero}/changer", route_post(changer))
        .route("/api/feuilles/{conversation}/{numero}/revenir", route_post(revenir))
}

fn numero_lu(numero: &str) -> Result<u32, Probleme> {
    numero.parse().map_err(|_| Probleme::new(Code::FeuilleIntrouvable))
}

/// Les feuilles d'une conversation ont changé : les pages qui les montrent les relisent.
fn dire(etat: &Etat, conversation: &str) {
    etat.fil
        .publier(Genre::Feuilles, json!({ "conversationId": conversation }));
}

/// Une version telle que la page la lit ; sa source est l'affaire du modèle.
fn entiere(version: &Version, toutes: &[Version]) -> Value {
    let mut dite = version.json();
    dite["derniere"] = json!(est_la_derniere(version, toutes));
    if let Some(objet) = dite.as_object_mut() {
        objet.remove("source");
    }
    dite
}

fn est_la_derniere(version: &Version, toutes: &[Version]) -> bool {
    feuilles::dernieres(toutes)
        .iter()
        .any(|derniere| derniere.numero == version.numero)
}

async fn lister(State(etat): State<Etat>, Path(conversation): Path<String>) -> Resultat {
    let versions = etat.sur_les_versions(move |historique| {
        let toutes = feuilles::liste(historique, &conversation)?;
        let courte = |version: &Version| {
            let mut dite = entiere(version, &toutes);
            dite["vue"] = vue::carte(&version.vue);
            dite
        };
        Ok(toutes.iter().map(courte).collect::<Vec<_>>())
    });
    Ok(json(StatusCode::OK, &json!({ "versions": versions.await? })))
}

async fn ouvrir(State(etat): State<Etat>, Path((conversation, numero)): Path<(String, String)>) -> Resultat {
    let numero = numero_lu(&numero)?;
    let version = etat.sur_les_versions(move |historique| {
        let toutes = feuilles::liste(historique, &conversation)?;
        Ok(entiere(&la(&toutes, numero)?, &toutes))
    });
    Ok(json(StatusCode::OK, &json!({ "version": version.await? })))
}

fn la(toutes: &[Version], numero: u32) -> Result<Version, Probleme> {
    let elle = toutes.iter().find(|version| version.numero == numero).cloned();
    elle.ok_or_else(|| Probleme::new(Code::FeuilleIntrouvable))
}

/// Le nombre que l'utilisateur vise, et ce qu'il en fait.
fn geste(demande: &Map<String, Value>) -> Option<(Place, Geste)> {
    let texte = |cle: &str| demande.get(cle).and_then(Value::as_str).map(str::to_owned);
    let place = match texte("nom") {
        Some(nom) => Place::Nom(nom),
        None => {
            let ligne = usize::try_from(demande.get("ligne")?.as_u64()?).ok()?;
            Place::Case(texte("table")?, texte("colonne")?, ligne)
        }
    };
    let geste = match demande.get("crans").and_then(Value::as_i64) {
        Some(crans) => Geste::Pousser(crans),
        None => Geste::Taper(texte("texte")?),
    };
    Some((place, geste))
}

async fn changer(
    State(etat): State<Etat>,
    Path((conversation, numero)): Path<(String, String)>,
    requete: Request,
) -> Resultat {
    let (parties, corps_) = requete.into_parts();
    let demande = corps::objet(&parties.headers, corps_, corps::LIMITE).await?;
    let (place, geste) = geste(&demande).ok_or_else(|| Probleme::new(Code::FeuilleIntrouvable))?;
    let (id, numero) = (conversation.clone(), numero_lu(&numero)?);
    let fait = etat.sur_les_versions(move |historique| {
        let toutes = feuilles::liste(historique, &id)?;
        let base = la(&toutes, numero)?;
        if !est_la_derniere(&base, &toutes) {
            return Err(Probleme::new(Code::FeuilleAncienne));
        }
        let (source, vue) = match feuille::changer(&base.source, &base.titre, &place, &geste, vue::douteuses(&base.vue))
        {
            Ok(changee) => changee,
            Err(raison) => return Ok(json!({ "raison": vue::raison(&raison, &|cle| cle.to_string()) })),
        };
        garder_la_votre(historique, &id, &base, source, vue, None)
    });
    let fait = fait.await?;
    if fait.get("version").is_some() {
        dire(&etat, &conversation);
    }
    Ok(json(StatusCode::OK, &fait))
}

/// Garde ce que l'utilisateur vient de faire de la feuille de `base`.
fn garder_la_votre(
    historique: &Chemin,
    id: &str,
    base: &Version,
    source: String,
    vue: Value,
    revenue: Option<u32>,
) -> Result<Value, Probleme> {
    let neuve = Neuve {
        titre: base.titre.clone(),
        auteur: Auteur::Vous,
        source,
        vue,
        revenue,
    };
    let gardee = feuilles::garder(historique, id, neuve, None)?;
    Ok(json!({ "version": entiere(&gardee, &feuilles::liste(historique, id)?) }))
}

async fn revenir(State(etat): State<Etat>, Path((conversation, numero)): Path<(String, String)>) -> Resultat {
    let (id, numero) = (conversation.clone(), numero_lu(&numero)?);
    let fait = etat.sur_les_versions(move |historique| {
        let voulue = la(&feuilles::liste(historique, &id)?, numero)?;
        let (source, vue) = (voulue.source.clone(), voulue.vue.clone());
        garder_la_votre(historique, &id, &voulue, source, vue, Some(voulue.version))
    });
    let fait = fait.await?;
    dire(&etat, &conversation);
    Ok(json(StatusCode::OK, &fait))
}

/// Ce que le modèle doit savoir des feuilles que l'utilisateur a changées depuis qu'il les a écrites ; rien : elles sont comme il les
/// a laissées.
pub(super) async fn changees(etat: &Etat, conversation: &str) -> Option<String> {
    let id = conversation.to_owned();
    let dites = etat.sur_les_versions(move |historique| {
        let toutes = feuilles::liste(historique, &id)?;
        let dire = |apres: &&Version| {
            let avant = feuilles::connue_du_modele(&toutes, apres)?;
            feuille::changee(&apres.titre, apres.version, apres.revenue, &avant.source, &apres.source)
        };
        Ok(feuilles::dernieres(&toutes).iter().filter_map(dire).collect::<Vec<_>>())
    });
    let dites = dites
        .await
        .inspect_err(|probleme| tracing::warn!("Feuilles non dites : {probleme}"))
        .ok()?;
    (!dites.is_empty()).then(|| dites.join("\n"))
}

/// Le message qui le dit est parti : ce que l'utilisateur changera ensuite fera une autre version.
pub(super) async fn dites(etat: &Etat, conversation: &str) {
    let id = conversation.to_owned();
    if let Err(probleme) = etat
        .sur_les_versions(move |historique| feuilles::fermer(historique, &id))
        .await
    {
        tracing::warn!("Feuilles non fermées : {probleme}");
    }
}

/// Les feuilles d'une conversation, pour l'outil d'une réponse.
pub struct CarnetDuServeur {
    etat: Weak<Interieur>,
    conversation: String,
    /// La version que cette réponse a déjà montrée : ses autres appels la continuent.
    montree: Mutex<Option<u32>>,
}

impl CarnetDuServeur {
    pub fn new(etat: &Etat, conversation: &str) -> Arc<Self> {
        Arc::new(Self {
            etat: etat.faible(),
            conversation: conversation.to_owned(),
            montree: Mutex::default(),
        })
    }

    fn etat(&self) -> Result<Etat, Probleme> {
        Etat::depuis(&self.etat).ok_or_else(|| Probleme::new(Code::ApplicationFermeture))
    }

    async fn garder_ici(&self, titre: String, source: String, vue: Value) -> Result<Gardee, Probleme> {
        let etat = self.etat()?;
        let id = self.conversation.clone();
        let deja = *self.montree.lock().unwrap_or_else(PoisonError::into_inner);
        let neuve = Neuve {
            titre,
            auteur: Auteur::Axolithe,
            source,
            vue,
            revenue: None,
        };
        let version = etat
            .sur_les_versions(move |historique| feuilles::garder(historique, &id, neuve, deja))
            .await?;
        *self.montree.lock().unwrap_or_else(PoisonError::into_inner) = Some(version.numero);
        dire(&etat, &self.conversation);
        Ok(Gardee {
            numero: version.numero,
            version: version.version,
        })
    }
}

impl Carnet for CarnetDuServeur {
    fn derniere<'a>(&'a self, titre: Option<&'a str>) -> BoxFuture<'a, Result<Option<Tenue>, Probleme>> {
        Box::pin(async move {
            let (id, titre) = (self.conversation.clone(), titre.map(str::to_owned));
            let lire = move |historique: &Chemin| {
                let toutes = feuilles::liste(historique, &id)?;
                let dernieres = feuilles::dernieres(&toutes);
                let elle = dernieres
                    .into_iter()
                    .find(|version| titre.as_ref().is_none_or(|titre| *titre == version.titre));
                Ok(elle.map(|elle| Tenue {
                    titre: elle.titre.clone(),
                    source: elle.source.clone(),
                    connue: elle
                        .ouverte
                        .then(|| feuilles::precedente(&toutes, elle).map(|avant| avant.source.clone()))
                        .flatten(),
                    douteuses: vue::douteuses(&elle.vue),
                }))
            };
            self.etat()?.sur_les_versions(lire).await
        })
    }

    fn garder(&self, titre: String, source: String, vue: Value) -> BoxFuture<'_, Result<Gardee, Probleme>> {
        Box::pin(self.garder_ici(titre, source, vue))
    }
}
