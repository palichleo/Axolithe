//! Les extensions que l'utilisateur a installées (`axolithe_store::extensions`, leurs clés au coffre), données à l'agent.
//!
//! Une extension ne sert que si elle est allumée et que sa configuration est celle que l'utilisateur a acceptée : la règle est ici,
//! au moment de la donner au modèle et au moment de l'appeler.
//!
//! - `GET /api/extensions` : `{extensions}`, chacune avec ce qu'elle lance ou joint, mot pour mot, une valeur qui vient du coffre dite
//!   cachée à sa place, les noms de ses clés (jamais leurs
//!   valeurs), son `empreinte`, `acceptee`, `allumee`, `ouverte`, ses outils, sa dernière erreur et la fin de ce qu'elle a écrit.
//! - `POST /api/extensions/ajouter` (`{texte}`) : le JSON que l'utilisateur colle. Rien ne se lance. Du même nom, elle remplace ; d'un nom
//!   qui se confondrait avec celui d'une autre, elle est refusée. La même commande reste acceptée, sauf si une de ses variables a changé
//!   de valeur : elle peut changer ce qui se lance (`NODE_OPTIONS`, un argument), et personne ne l'a relue.
//! - `POST /api/extensions/{id}/autoriser` (`{empreinte}`) : il a lu ce qu'elle lance, et c'est cela seul qu'il accepte ; elle s'ouvre.
//! - `POST /api/extensions/{id}/allumer` (`{allumee}`), `…/essayer`, `…/retirer` : ses clés et son dossier partent avec elle.
//!
//! Chacune rend la liste à jour. Une commande de l'agent n'y a jamais accès (`crate::client`).

use std::sync::Weak;

use axolithe_core::coffre::NomDeCle;
use axolithe_core::textes::texte;
use axolithe_core::{Annulation, Code, Probleme};
use axolithe_extensions::configuration::{self, Refus, empreinte_de, plat};
use axolithe_extensions::{Configuration, Connue, Erreur, Lien, Outil, Secrets};
use axolithe_outils::extensions::{Fait, Installee, Pont};
use axolithe_store::extensions::{self as gardees, Extension};
use axum::Router;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get as route_get, post as route_post};
use futures_util::future::BoxFuture;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::etat::{Etat, Interieur};
use crate::reponse::{Resultat, json};

mod montre;

pub fn routes() -> Router<Etat> {
    Router::new()
        .route("/api/extensions", route_get(lister))
        .route("/api/extensions/ajouter", route_post(ajouter))
        .route("/api/extensions/{id}/autoriser", route_post(autoriser))
        .route("/api/extensions/{id}/allumer", route_post(allumer))
        .route("/api/extensions/{id}/essayer", route_post(essayer))
        .route("/api/extensions/{id}/retirer", route_post(retirer))
}

pub(crate) mod lances;

/// Elle peut servir : allumée, et telle que l'utilisateur l'a acceptée.
fn sert(extension: &Extension) -> bool {
    extension.allumee && extension.acceptee.as_deref() == Some(empreinte_de(&extension.configuration).as_str())
}

fn outils(extension: &Extension) -> Vec<Outil> {
    let gardes = extension.outils.iter();
    gardes.filter_map(|garde| Outil::lire(garde).ok()).collect()
}

/// Celles dont l'agent peut se servir.
pub(crate) async fn installees(etat: &Etat) -> Result<Vec<Installee>, Probleme> {
    let gardees = etat.base.faire(|connexion| gardees::liste(connexion)).await?;
    let servent = gardees.iter().filter(|une| sert(une));
    Ok(servent
        .map(|une| Installee {
            nom: une.nom.clone(),
            outils: outils(une),
        })
        .collect())
}

/// Ce qui n'a pas marché, dit à l'utilisateur.
fn dite(erreur: &Erreur) -> String {
    let detail = |detail: &str| [("detail", detail.to_owned())];
    match erreur {
        Erreur::ProgrammeAbsent { programme, avec } => {
            let quoi = avec.map_or_else(|| programme.clone(), str::to_owned);
            texte(Code::ExtensionProgrammeAbsent, &[("quoi", quoi)])
        }
        Erreur::PasLance(pourquoi) => texte(Code::ExtensionPasLancee, &detail(pourquoi)),
        Erreur::ValeurManque(nom) => texte(Code::ExtensionValeurManque, &[("nom", nom.clone())]),
        Erreur::Muette(_) | Erreur::Delai(_) => texte(Code::ExtensionMuette, &[]),
        Erreur::Arretee { .. } => texte(Code::ExtensionArretee, &[]),
        Erreur::Acces(_) => texte(Code::ExtensionAcces, &[]),
        Erreur::Reseau { .. } => texte(Code::ExtensionReseau, &[]),
        Erreur::Version(_) => texte(Code::ExtensionVersion, &[]),
        Erreur::Statut(statut) => texte(Code::ExtensionAutre, &detail(&format!("HTTP {statut}"))),
        Erreur::Protocole { message, .. } | Erreur::Illisible(message) => texte(Code::ExtensionAutre, &detail(message)),
        Erreur::TropGros | Erreur::Saisie | Erreur::OutilChange { .. } | Erreur::Interrompu => {
            texte(Code::ExtensionAutre, &detail(erreur.code()))
        }
    }
}

fn refusee(refus: &Refus) -> Probleme {
    match refus {
        Refus::PasDuJson(ou) => Probleme::new(Code::ExtensionCollage).avec("detail", ou),
        Refus::Rien => Probleme::new(Code::ExtensionVide),
        Refus::SansLien => Probleme::new(Code::ExtensionSansLien),
        Refus::Nom => Probleme::new(Code::ExtensionNom),
        Refus::Adresse => Probleme::new(Code::ExtensionAdresse),
        Refus::Valeur(champ) => Probleme::new(Code::ExtensionValeur).avec("champ", champ),
    }
}

/// Une extension telle que la page la montre.
fn vue(etat: &Etat, extension: &Extension) -> Value {
    let gardee = &extension.configuration;
    let ouverte = etat.extensions.vue(&extension.id.to_string());
    let lien =
        Configuration::depuis(&extension.nom, gardee, Secrets::default()).map(|configuration| configuration.lien);
    let lance = lien.map(|lien| match lien {
        Lien::Programme {
            commande, arguments, ..
        } => {
            let mots = std::iter::once(&commande).chain(&arguments);
            let dits = mots.map(|mot| montre::sans_ses_valeurs(&montre::cite(mot), gardee));
            dits.collect::<Vec<_>>().join(" ")
        }
        Lien::Service { adresse } => adresse,
    });
    let outils: Vec<Value> = outils(extension)
        .into_iter()
        .map(|outil| json!({"nom": outil.nom, "titre": outil.titre, "description": outil.description}))
        .collect();
    let empreinte = empreinte_de(gardee);
    json!({
        "id": extension.id.to_string(),
        "nom": extension.nom,
        "lance": lance,
        "dossier": gardee["dossier"],
        "variables": gardee["variables"],
        "entetes": gardee["entetes"],
        "requete": gardee["requete"] == true,
        "acceptee": extension.acceptee.as_ref() == Some(&empreinte),
        "empreinte": empreinte,
        "allumee": extension.allumee,
        "ouverte": ouverte.ouverte,
        "erreur": ouverte.ratee.as_ref().map(dite),
        "sortie": ouverte.erreurs,
        "outils": outils,
    })
}

fn identifiant(dit: &str) -> Result<Uuid, Probleme> {
    dit.parse().map_err(|_| Probleme::new(Code::ExtensionInconnue))
}

async fn gardees_de(etat: &Etat) -> Result<Vec<Extension>, Probleme> {
    etat.base.faire(|connexion| gardees::liste(connexion)).await
}

async fn trouver(etat: &Etat, id: Uuid) -> Result<Extension, Probleme> {
    let gardees = gardees_de(etat).await?;
    let la = gardees.into_iter().find(|une| une.id == id);
    la.ok_or_else(|| Probleme::new(Code::ExtensionInconnue))
}

async fn changer(etat: &Etat, id: Uuid, change: impl FnOnce(&mut Extension) + Send + 'static) -> Result<(), Probleme> {
    let la = etat
        .base
        .faire(move |connexion| gardees::changer(connexion, id, change))
        .await?;
    if la {
        Ok(())
    } else {
        Err(Probleme::new(Code::ExtensionInconnue))
    }
}

async fn la_liste(etat: &Etat, refusees: &[Value]) -> Resultat {
    let extensions: Vec<Value> = gardees_de(etat).await?.iter().map(|une| vue(etat, une)).collect();
    let mut rendue = json!({ "extensions": extensions });
    if !refusees.is_empty() {
        rendue["refusees"] = json!(refusees);
    }
    Ok(json(StatusCode::OK, &rendue))
}

async fn lister(State(etat): State<Etat>) -> Resultat {
    la_liste(&etat, &[]).await
}

async fn ajouter(State(etat): State<Etat>, entetes: HeaderMap, corps: Body) -> Resultat {
    let entree = crate::corps::objet(&entetes, corps, crate::corps::LIMITE).await?;
    let colle = entree.get("texte").and_then(Value::as_str).unwrap_or_default();
    let mut lues = configuration::lire(colle).map_err(|refus| refusee(&refus))?;
    let gardees = gardees_de(&etat).await?;
    let le_meme = |un: &str, autre: &str| un.to_lowercase() == autre.to_lowercase();
    lues.prises.retain(|prise| {
        let se_confond = |une: &Extension| plat(&une.nom) == plat(&prise.nom) && !le_meme(&une.nom, &prise.nom);
        let refusee = gardees.iter().any(se_confond);
        if refusee {
            lues.refusees.push((prise.nom.clone(), Refus::Nom));
        }
        !refusee
    });
    // Une seule, refusée : sa raison est la réponse.
    if let ([], [(_, refus)]) = (lues.prises.as_slice(), lues.refusees.as_slice()) {
        return Err(refusee(refus).into());
    }
    for prise in lues.prises {
        let avant = gardees.iter().find(|une| le_meme(&une.nom, &prise.nom));
        let id = avant.map_or_else(Uuid::new_v4, |une| une.id);
        // La même commande avec une autre clé d'un service reste acceptée. Une autre commande se relit, et un programme dont une
        // variable a changé aussi. Lu avant que les neuves ne prennent leur place ; un coffre illisible fait relire.
        let meme = match avant.filter(|une| une.acceptee.as_deref() == Some(prise.empreinte().as_str())) {
            Some(une) if matches!(prise.lien, Lien::Programme { .. }) => {
                let gardes = secrets_de(&etat, id).await;
                gardes
                    .is_ok_and(|gardes| gardes.memes_variables(&prise.secrets))
                    .then_some(une)
            }
            autre => autre,
        };
        etat.extensions.arreter(&id.to_string()).await;
        // Ses clés d'abord : sans elles, elle ne partirait pas.
        let (coffre, secrets) = (etat.coffre.clone(), prise.secrets.clone());
        tokio::task::spawn_blocking(move || match secrets.sont_vides() {
            true => coffre.effacer(NomDeCle::Extension(id)),
            false => coffre.ecrire(NomDeCle::Extension(id), &secrets.json().to_string()),
        })
        .await
        .map_err(Probleme::interne)??;
        let extension = Extension {
            id,
            nom: prise.nom.clone(),
            configuration: prise.json(),
            acceptee: meme.and_then(|une| une.acceptee.clone()),
            allumee: meme.is_some_and(|une| une.allumee),
            outils: meme.map(|une| une.outils.clone()).unwrap_or_default(),
            ancienne: None,
        };
        etat.base
            .faire(move |connexion| gardees::garder(connexion, extension))
            .await?;
    }
    let refusees: Vec<Value> = lues
        .refusees
        .iter()
        .map(|(nom, refus)| json!({"nom": nom, "dit": refusee(refus).texte()}))
        .collect();
    la_liste(&etat, &refusees).await
}

/// L'ouvre pour de bon, et garde ses outils. Son échec se lit dans la liste.
async fn ouvrir(etat: &Etat, extension: &Extension) -> Result<(), Probleme> {
    if !sert(extension) {
        return Err(Probleme::new(Code::ExtensionARelire));
    }
    let id = extension.id;
    let Ok(configuration) = configuration(etat, extension).await else {
        return Err(Probleme::new(Code::ExtensionCles));
    };
    match etat
        .extensions
        .essayer(&id.to_string(), &configuration, &etat.arret)
        .await
    {
        Ok((outils, connue)) => {
            let gardes = outils.iter().map(Outil::json).collect();
            changer(etat, id, move |une| {
                une.outils = gardes;
                une.ancienne = Some(connue == Connue::Ancienne);
            })
            .await
        }
        Err(erreur) => {
            tracing::info!("Extension {} pas ouverte : {}", extension.nom, erreur.code());
            Ok(())
        }
    }
}

async fn autoriser(State(etat): State<Etat>, Path(id): Path<String>, entetes: HeaderMap, corps: Body) -> Resultat {
    let id = identifiant(&id)?;
    let entree = crate::corps::objet(&entetes, corps, crate::corps::LIMITE).await?;
    let montree = entree
        .get("empreinte")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    // Ce qui est accepté est cette empreinte, rien d'autre : l'extension changée ailleurs pendant qu'il lisait reste à relire.
    changer(&etat, id, |une| (une.acceptee, une.allumee) = (Some(montree), true)).await?;
    ouvrir(&etat, &trouver(&etat, id).await?).await?;
    la_liste(&etat, &[]).await
}

async fn allumer(State(etat): State<Etat>, Path(id): Path<String>, entetes: HeaderMap, corps: Body) -> Resultat {
    let id = identifiant(&id)?;
    let entree = crate::corps::objet(&entetes, corps, crate::corps::LIMITE).await?;
    let allumee = entree.get("allumee") == Some(&Value::Bool(true));
    changer(&etat, id, move |une| une.allumee = allumee).await?;
    if !allumee {
        etat.extensions.arreter(&id.to_string()).await;
    }
    la_liste(&etat, &[]).await
}

async fn essayer(State(etat): State<Etat>, Path(id): Path<String>) -> Resultat {
    let id = identifiant(&id)?;
    let extension = trouver(&etat, id).await?;
    ouvrir(&etat, &extension).await?;
    la_liste(&etat, &[]).await
}

async fn retirer(State(etat): State<Etat>, Path(id): Path<String>) -> Resultat {
    let id = identifiant(&id)?;
    trouver(&etat, id).await?;
    // Hors de la liste d'abord : rien ne la rouvre pendant qu'elle part.
    etat.base
        .faire(move |connexion| gardees::retirer(connexion, id))
        .await?;
    etat.extensions.arreter(&id.to_string()).await;
    let (coffre, dossier) = (etat.coffre.clone(), etat.extensions.dossier(&id.to_string()));
    tokio::task::spawn_blocking(move || {
        match std::fs::remove_dir_all(&dossier) {
            Err(erreur) if erreur.kind() != std::io::ErrorKind::NotFound => {
                tracing::warn!("Dossier d'extension resté : {} ({erreur})", dossier.display());
            }
            Ok(()) | Err(_) => {}
        }
        coffre.effacer(NomDeCle::Extension(id))
    })
    .await
    .map_err(Probleme::interne)??;
    la_liste(&etat, &[]).await
}

/// Ce que le coffre garde pour l'extension `id`.
async fn secrets_de(etat: &Etat, id: Uuid) -> Result<Secrets, Erreur> {
    let coffre = etat.coffre.clone();
    let lus = tokio::task::spawn_blocking(move || coffre.lire(NomDeCle::Extension(id))).await;
    let Ok(Ok(lus)) = lus else {
        return Err(Erreur::PasLance("its keys cannot be read on this computer".into()));
    };
    let garde = lus.and_then(|garde| serde_json::from_str::<Value>(&garde).ok());
    Ok(garde.map_or_else(Secrets::default, |garde| Secrets::depuis(&garde)))
}

/// Sa configuration entière, ses clés relues du coffre.
async fn configuration(etat: &Etat, extension: &Extension) -> Result<Configuration, Erreur> {
    let secrets = secrets_de(etat, extension.id).await?;
    let configuration = Configuration::depuis(&extension.nom, &extension.configuration, secrets)
        .ok_or_else(|| Erreur::PasLance("its settings cannot be read".into()))?;
    // Les noms de ses clés font partie de ce qui a été accepté : une qui manque se dit, elle ne part pas sans.
    if configuration.empreinte() != empreinte_de(&extension.configuration) {
        return Err(Erreur::PasLance("one of its keys is missing".into()));
    }
    Ok(configuration)
}

/// Ce qui appelle une extension pour l'agent.
pub(crate) struct PontDuServeur {
    pub etat: Weak<Interieur>,
}

impl PontDuServeur {
    async fn faire(
        &self,
        nom: &str,
        outil: &Outil,
        arguments: &Value,
        annulation: &Annulation,
    ) -> Result<Fait, Erreur> {
        let etat = Etat::depuis(&self.etat).ok_or(Erreur::Interrompu)?;
        let gardees = etat.base.faire(|connexion| gardees::liste(connexion)).await;
        let gardees = gardees.map_err(|erreur| Erreur::PasLance(erreur.to_string()))?;
        // Éteinte ou changée depuis le début de la réponse, elle ne part plus.
        let extension = gardees
            .into_iter()
            .find(|une| une.nom == nom && sert(une))
            .ok_or_else(|| Erreur::PasLance("the user turned it off".into()))?;
        let configuration = configuration(&etat, &extension).await?;
        let id = extension.id.to_string();
        let connue = extension
            .ancienne
            .map(|ancienne| if ancienne { Connue::Ancienne } else { Connue::Moderne });
        let fait = etat
            .extensions
            .appeler(&id, &configuration, connue, outil, arguments, annulation)
            .await;
        let (resultat, siens, connue) = match fait {
            Ok(fait) => (Ok(fait.resultat), fait.outils, Some(fait.connue)),
            // Ce qu'elle est devenue : le modèle et le message suivant la liront telle qu'elle est.
            Err(erreur @ Erreur::OutilChange { .. }) => (Err(erreur), etat.extensions.outils(&id).await, None),
            Err(erreur) => return Err(erreur),
        };
        let nouveaux = siens.filter(|siens| *siens != outils(&extension));
        if nouveaux.is_some() || connue.is_some_and(|connue| extension.ancienne != Some(connue == Connue::Ancienne)) {
            let gardes = nouveaux
                .as_ref()
                .map(|siens| siens.iter().map(Outil::json).collect::<Vec<Value>>());
            let note = etat.base.faire(move |connexion| {
                gardees::changer(connexion, extension.id, |une| {
                    une.ancienne = connue.map_or(une.ancienne, |connue| Some(connue == Connue::Ancienne));
                    une.outils = gardes.unwrap_or_else(|| std::mem::take(&mut une.outils));
                })
            });
            if let Err(erreur) = note.await {
                tracing::warn!("Extension {id} : ses outils ne sont pas retenus ({erreur})");
            }
        }
        Ok(Fait {
            resultat,
            outils: nouveaux,
        })
    }
}

impl Pont for PontDuServeur {
    fn appeler<'a>(
        &'a self,
        extension: &'a str,
        outil: &'a Outil,
        arguments: &'a Value,
        annulation: &'a Annulation,
    ) -> BoxFuture<'a, Fait> {
        Box::pin(async move {
            let fait = self.faire(extension, outil, arguments, annulation).await;
            fait.unwrap_or_else(|erreur| Fait {
                resultat: Err(erreur),
                outils: None,
            })
        })
    }
}

#[cfg(test)]
mod essais {
    use std::sync::Arc;

    use axolithe_essais::faux_mcp::FauxMcp;
    use axolithe_extensions::configuration::lire;
    use axolithe_outils::{Accord, Boite, Contexte, Demande};
    use axolithe_store::projets::INBOX;
    use serde_json::json;
    use uuid::Uuid;

    use super::*;

    const UNE: &str = "aaaaaaaa-0000-4000-8000-000000000001";

    struct Oui;
    impl Accord for Oui {
        fn demander<'a>(&'a self, _: &'a Demande) -> BoxFuture<'a, bool> {
            Box::pin(async { true })
        }
    }

    async fn lancer(donnees: &axolithe_essais::Dossier, public: &axolithe_essais::Dossier) -> crate::Lance {
        std::fs::write(public.path().join("index.html"), "<!doctype html>").unwrap();
        let dossiers =
            axolithe_core::chemins::Dossiers::depuis(donnees.path().to_path_buf(), None, public.path().to_path_buf());
        let options = crate::Options {
            port: 0,
            dossiers,
            coffre: crate::ChoixCoffre::Memoire,
            controle: Default::default(),
        };
        crate::lancer(options).await.unwrap()
    }

    /// Installe le faux agenda de `faux`, sa clé au coffre, accepté et allumé.
    async fn installer(etat: &Etat, faux: &FauxMcp) -> Extension {
        let colle = json!({"mcpServers": {"agenda": {
            "url": faux.adresse, "headers": {"Authorization": "Bearer cle-d-essai"},
        }}});
        let configuration = lire(&colle.to_string()).unwrap().prises.remove(0);
        let id = Uuid::new_v4();
        let (outils, connue) = etat
            .extensions
            .essayer(&id.to_string(), &configuration, &Annulation::new())
            .await
            .unwrap();
        let secrets = configuration.secrets.json().to_string();
        etat.coffre.ecrire(NomDeCle::Extension(id), &secrets).unwrap();
        let extension = Extension {
            id,
            nom: configuration.nom.clone(),
            configuration: configuration.json(),
            acceptee: Some(configuration.empreinte()),
            allumee: true,
            outils: outils.iter().map(Outil::json).collect(),
            ancienne: Some(connue == Connue::Ancienne),
        };
        garder(etat, extension.clone()).await;
        extension
    }

    async fn garder(etat: &Etat, extension: Extension) {
        etat.base
            .faire(move |connexion| gardees::garder(connexion, extension))
            .await
            .unwrap();
    }

    async fn boite(etat: &Etat) -> Boite {
        crate::routes::tours::outils_d_agent::boite(etat, INBOX, UNE, &Arc::default())
            .await
            .unwrap()
            .unwrap()
    }

    async fn appeler(boite: &Boite, saisis: Value) -> String {
        let annulation = Annulation::new();
        let contexte = Contexte {
            accord: &Oui,
            annulation: &annulation,
            lanceur: None,
            messager: None,
            ecoute: None,
            temoin: None,
        };
        let sortie = boite.appeler("use_extension", &saisis.to_string(), &contexte).await;
        sortie.unwrap().rendu.en_texte()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn une_extension_sert_avec_sa_cle_tant_qu_elle_est_allumee_et_telle_qu_acceptee() {
        let [donnees, public] = [0; 2].map(|_| axolithe_essais::dossier().unwrap());
        let lance = lancer(&donnees, &public).await;
        let etat = &lance.etat;
        let sans = boite(etat).await;
        assert!(sans.extensions().is_empty() && sans.trouver("use_extension").is_none());

        let faux = FauxMcp::ouvrir("moderne cle").await.unwrap();
        let extension = installer(etat, &faux).await;
        // Rien n'en est écrit hors du coffre.
        let base = etat.base.faire(|connexion| gardees::liste(connexion)).await.unwrap();
        assert!(!format!("{base:?}").contains("cle-d-essai"));
        // Refermée, elle se rouvre au premier appel, avec sa clé.
        etat.extensions.arreter(&extension.id.to_string()).await;
        let avec = boite(etat).await;
        assert!(
            avec.extensions().contains("- agenda/list_events(from, to)"),
            "{}",
            avec.extensions()
        );
        let echo = || json!({"tool": "agenda/echo", "arguments": {"text": "là"}});
        assert_eq!(appeler(&avec, echo()).await, "là");

        // Éteinte pendant la réponse, elle ne part plus ; au message suivant, elle n'est plus dite.
        garder(
            etat,
            Extension {
                allumee: false,
                ..extension.clone()
            },
        )
        .await;
        assert!(appeler(&avec, echo()).await.contains("the user turned it off"));
        assert!(boite(etat).await.extensions().is_empty());
        // Une autre commande que celle qui a été acceptée ne sert pas non plus.
        let mut autre = extension.clone();
        autre.configuration["adresse"] = json!("http://127.0.0.1:9/mcp");
        garder(etat, autre).await;
        assert!(boite(etat).await.extensions().is_empty());
        // Sa clé effacée du coffre : elle ne part pas sans, et le dit.
        garder(etat, extension.clone()).await;
        etat.coffre.effacer(NomDeCle::Extension(extension.id)).unwrap();
        let dit = appeler(&boite(etat).await, echo()).await;
        assert!(dit.contains("one of its keys is missing"), "{dit}");
        let appels = faux.vues().iter().filter(|vue| *vue == "POST tools/call").count();
        assert_eq!((appels, faux.violations()), (1, Vec::new()));
        lance.etat.arret.annuler();
        lance.fini.await.unwrap();
    }

    /// Mise à jour depuis que l'utilisateur l'a installée : l'appel ne se fait pas, et le message suivant dit ce qu'elle est.
    #[tokio::test(flavor = "multi_thread")]
    async fn une_extension_qui_a_change_se_relit_avant_de_servir() {
        let [donnees, public] = [0; 2].map(|_| axolithe_essais::dossier().unwrap());
        let lance = lancer(&donnees, &public).await;
        let etat = &lance.etat;
        let faux = FauxMcp::ouvrir("moderne cle change").await.unwrap();
        let extension = installer(etat, &faux).await;
        etat.extensions.arreter(&extension.id.to_string()).await;
        let boite = boite(etat).await;
        let dates = json!({"tool": "agenda/list_events", "arguments": {"from": "1", "to": "2"}});
        assert!(
            appeler(&boite, dates)
                .await
                .contains("changed since you last saw it, and was not run")
        );
        let relu = appeler(&boite, json!({"tool": "agenda/list_events"})).await;
        assert!(relu.contains("agenda.example"), "{relu}");
        let gardee = etat
            .base
            .faire(|connexion| gardees::liste(connexion))
            .await
            .unwrap()
            .remove(0);
        assert_ne!(gardee.outils, extension.outils);
        assert!(!faux.vues().contains(&"POST tools/call".to_string()));
        lance.etat.arret.annuler();
        lance.fini.await.unwrap();
    }
}
