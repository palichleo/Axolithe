//! Une extension ouverte : son époque reconnue, ses outils lus, ses outils appelés. Le même client pour un programme et pour un
//! service.
//!
//! L'époque se reconnaît comme la spécification le dit (2026-07-28, « Backward Compatibility ») : on demande `server/discover` ; une
//! réponse, ou une erreur que seule la révision de 2026 définit, dit une moderne ; tout le reste, une ancienne, à qui l'on dit
//! `initialize`. Une ancienne peut aussi se taire, ou en mourir : elle est alors relancée, et saluée à l'ancienne.

use std::path::Path;
use std::time::Duration;

use axolithe_core::Annulation;
use axolithe_machine::programme;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde_json::{Value, json};

use crate::erreur::apporte_par;
use crate::message::{self, ANCIENNES, Epoque, MODERNE, MODERNES, VERSION_INCONNUE};
use crate::outils::{pour_un_entete, valeur_de};
use crate::reseau::{Convenu, Reseau};
use crate::tuyau::{Repondu, Temps, Tuyau};
use crate::{Configuration, Erreur, Lien, Outil, Resultat};

/// Les pages d'outils lues, et les outils gardés, au plus.
const PAGES_MAX: usize = 50;
const OUTILS_MAX: usize = 1_000;

/// Les temps donnés à une extension.
#[derive(Debug, Clone, Copy)]
pub struct Delais {
    /// Pour démarrer et se présenter. La première fois, `npx` la télécharge avant.
    pub ouverture: Duration,
    /// Sans réponse à la première question, on lui parle aussi à l'ancienne.
    pub sonde: Duration,
    /// Entre deux nouvelles d'un appel.
    pub silence: Duration,
    /// Pour un appel entier.
    pub appel: Duration,
    /// Pour finir, à la fermeture.
    pub fermeture: Duration,
}

impl Default for Delais {
    fn default() -> Self {
        Delais {
            ouverture: Duration::from_secs(60),
            sonde: Duration::from_secs(5),
            silence: Duration::from_secs(120),
            appel: Duration::from_secs(600),
            fermeture: Duration::from_secs(2),
        }
    }
}

/// Ce qu'une ouverture d'avant a appris de l'extension : elle se salue du premier coup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connue {
    Moderne,
    Ancienne,
}

enum Canal {
    Programme(Box<Tuyau>),
    Service(Reseau),
}

pub struct Client {
    canal: Canal,
    epoque: Epoque,
    delais: Delais,
    configuration: Configuration,
}

/// Ce que la réponse à `server/discover` apprend.
enum Sondee {
    Moderne,
    Ancienne,
    /// Aucune révision en commun.
    Etrangere(Vec<String>),
}

/// Ce que ces révisions, qu'elle dit parler, permettent.
fn choisir(offertes: &Value) -> Sondee {
    let offertes: Vec<String> = offertes
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|une| une.as_str().map(str::to_owned))
        .collect();
    if offertes.iter().any(|une| une == MODERNE) {
        Sondee::Moderne
    } else if offertes.iter().any(|une| ANCIENNES.contains(&une.as_str())) {
        Sondee::Ancienne
    } else {
        Sondee::Etrangere(offertes)
    }
}

fn comprendre(repondu: Repondu) -> Result<Sondee, Erreur> {
    match repondu {
        Ok(resultat) if resultat["supportedVersions"].is_array() => Ok(choisir(&resultat["supportedVersions"])),
        // Une ancienne qui répond à n'importe quoi.
        Ok(_) => Ok(Sondee::Ancienne),
        Err(refus) if refus.code == VERSION_INCONNUE => Ok(choisir(&refus.donnees["supported"])),
        Err(refus) if MODERNES.contains(&refus.code) => Err(refus.into()),
        Err(_) => Ok(Sondee::Ancienne),
    }
}

/// La révision d'une ancienne, d'après sa réponse à `initialize`.
fn convenue(repondu: Repondu) -> Result<String, Erreur> {
    let resultat = repondu.map_err(Erreur::from)?;
    let version = resultat["protocolVersion"].as_str().unwrap_or_default();
    if ANCIENNES.contains(&version) {
        return Ok(version.to_owned());
    }
    Err(Erreur::Version(vec![version.to_owned()]))
}

fn presentation() -> Value {
    json!({"protocolVersion": ANCIENNES[0], "capabilities": {}, "clientInfo": message::nous()})
}

impl Client {
    /// Ouvre l'extension : la lance (dans `dossier`, sauf si elle en dit un autre) ou la joint, et reconnaît son époque.
    pub async fn ouvrir(
        configuration: &Configuration,
        dossier: &Path,
        connue: Option<Connue>,
        delais: Delais,
        annulation: &Annulation,
    ) -> Result<Client, Erreur> {
        let ouverte = async {
            let (canal, epoque) = match &configuration.lien {
                Lien::Programme { .. } => {
                    Self::ouvrir_un_programme(configuration, dossier, connue, delais, annulation).await?
                }
                Lien::Service { .. } => {
                    let reseau = Reseau::new(configuration)?;
                    let epoque = saluer_un_service(&reseau, connue, delais, annulation).await?;
                    (Canal::Service(reseau), epoque)
                }
            };
            Ok(Client {
                canal,
                epoque,
                delais,
                configuration: configuration.clone(),
            })
        };
        let ouverte = tokio::time::timeout(delais.ouverture, ouverte).await;
        let ouverte = ouverte.unwrap_or(Err(Erreur::Muette(delais.ouverture)));
        ouverte.map_err(|erreur| erreur.nettoyee(&configuration.secrets).avant_tout_appel())
    }

    async fn ouvrir_un_programme(
        configuration: &Configuration,
        dossier: &Path,
        connue: Option<Connue>,
        delais: Delais,
        annulation: &Annulation,
    ) -> Result<(Canal, Epoque), Erreur> {
        let Lien::Programme {
            commande,
            dossier: sien,
            ..
        } = &configuration.lien
        else {
            return Err(Erreur::PasLance("not a program".into()));
        };
        let dossier = sien
            .as_ref()
            .map_or_else(|| dossier.to_path_buf(), |sien| dossier.join(sien));
        let absent = || Erreur::ProgrammeAbsent {
            programme: commande.clone(),
            avec: apporte_par(commande),
        };
        let programme = programme::trouver(commande, &dossier).ok_or_else(absent)?;
        let arguments = configuration.arguments()?;
        let lancer = || {
            Tuyau::lancer(
                programme.clone(),
                arguments.clone(),
                dossier.clone(),
                &configuration.secrets,
            )
        };
        let derniers_mots = |erreurs: String, code| derniers_mots(&configuration.secrets.masquer(&erreurs), code);
        let tuyau = lancer().await?;
        match saluer_un_programme(&tuyau, connue, delais, annulation).await {
            // Morte de notre question : une ancienne qui n'attendait que `initialize`.
            Err(Erreur::Arretee { .. }) if connue != Some(Connue::Ancienne) => {
                let morte = tuyau.derniers_mots().await;
                let tuyau = lancer().await?;
                match saluer_un_programme(&tuyau, Some(Connue::Ancienne), delais, annulation).await {
                    Ok(epoque) => Ok((Canal::Programme(Box::new(tuyau)), epoque)),
                    Err(Erreur::Arretee { code, .. }) => Err(derniers_mots(morte, code)),
                    Err(erreur) => Err(erreur),
                }
            }
            Err(Erreur::Arretee { code, .. }) => Err(derniers_mots(tuyau.derniers_mots().await, code)),
            Err(erreur) => Err(erreur),
            Ok(epoque) => Ok((Canal::Programme(Box::new(tuyau)), epoque)),
        }
    }

    pub fn est_vivante(&self) -> bool {
        match &self.canal {
            Canal::Programme(tuyau) => tuyau.est_vivante(),
            Canal::Service(_) => true,
        }
    }

    pub fn connue(&self) -> Connue {
        match self.epoque {
            Epoque::Moderne => Connue::Moderne,
            Epoque::Ancienne(_) => Connue::Ancienne,
        }
    }

    /// La fin de ce qu'elle a écrit sur ses erreurs, ses clés masquées.
    pub fn erreurs(&self) -> String {
        match &self.canal {
            Canal::Programme(tuyau) => self.configuration.secrets.masquer(&tuyau.erreurs()),
            Canal::Service(_) => String::new(),
        }
    }

    pub async fn fermer(&self) {
        match &self.canal {
            Canal::Programme(tuyau) => tuyau.fermer(self.delais.fermeture).await,
            Canal::Service(reseau) => reseau.fermer(self.delais.fermeture).await,
        }
    }

    /// Fait une demande dans l'époque de l'extension. `suivie` : elle peut dire où elle en est.
    async fn demander(
        &self,
        methode: &str,
        mut parametres: Value,
        plus: &[(HeaderName, HeaderValue)],
        suivie: bool,
        temps: Temps,
        annulation: &Annulation,
    ) -> Result<Value, Erreur> {
        let id = match &self.canal {
            Canal::Programme(tuyau) => tuyau.numero(),
            Canal::Service(reseau) => reseau.numero(),
        };
        if suivie {
            parametres["_meta"]["progressToken"] = json!(id);
        }
        if self.epoque == Epoque::Moderne {
            parametres = message::a_la_moderne(parametres);
        }
        let demande = message::demande(id, methode, &parametres);
        let repondu = match &self.canal {
            Canal::Programme(tuyau) => tuyau.demander(id, &demande, true, temps, annulation).await?,
            Canal::Service(reseau) if self.epoque == Epoque::Moderne => {
                let mut entetes = entetes_modernes(methode);
                entetes.extend(plus.iter().cloned());
                reseau.demander(id, &demande, &entetes, temps, annulation).await?.0
            }
            Canal::Service(reseau) => {
                self.demander_a_une_session(reseau, id, &demande, temps, annulation)
                    .await?
            }
        };
        repondu.map_err(Erreur::from)
    }

    /// Chez une ancienne en ligne : une session qu'elle a oubliée (404) se rouvre, une fois ; la demande n'avait rien fait.
    async fn demander_a_une_session(
        &self,
        reseau: &Reseau,
        id: i64,
        demande: &Value,
        temps: Temps,
        annulation: &Annulation,
    ) -> Result<Repondu, Erreur> {
        for essai in 0..2 {
            let fait = reseau.demander(id, demande, &[], temps, annulation).await;
            match fait {
                Err(Erreur::Statut(404)) if essai == 0 && reseau.a_une_session() => {
                    initialiser_un_service(reseau, self.delais, annulation).await?;
                }
                Err(erreur @ (Erreur::Interrompu | Erreur::Delai(_))) => {
                    reseau.abandonner(id);
                    return Err(erreur);
                }
                autre => return autre.map(|(repondu, _)| repondu),
            }
        }
        Err(Erreur::Statut(404))
    }

    /// Les outils de l'extension, dans son ordre. Un outil mal décrit est écarté, dit au journal, et les autres restent.
    pub async fn lister(&self, annulation: &Annulation) -> Result<Vec<Outil>, Erreur> {
        let lus = self.lire_les_outils(annulation).await;
        lus.map_err(|erreur| erreur.nettoyee(&self.configuration.secrets))
    }

    async fn lire_les_outils(&self, annulation: &Annulation) -> Result<Vec<Outil>, Erreur> {
        let temps = Temps {
            silence: self.delais.ouverture,
            total: self.delais.ouverture,
        };
        let mut outils: Vec<Outil> = Vec::new();
        let mut curseur: Option<String> = None;
        for _ in 0..PAGES_MAX {
            let parametres = curseur
                .as_ref()
                .map_or_else(|| json!({}), |curseur| json!({"cursor": curseur}));
            let page = self
                .demander("tools/list", parametres, &[], false, temps, annulation)
                .await?;
            for dit in page["tools"].as_array().into_iter().flatten() {
                let lu = Outil::lire(dit).and_then(|outil| match &self.canal {
                    Canal::Service(_) if self.epoque == Epoque::Moderne => outil.entetes().map(|_| outil),
                    Canal::Service(_) | Canal::Programme(_) => Ok(outil),
                });
                match lu {
                    Ok(outil) if outils.iter().all(|autre| autre.nom != outil.nom) => outils.push(outil),
                    Ok(outil) => tracing::warn!("Extension {} : {} deux fois", self.configuration.nom, outil.nom),
                    Err(raison) => tracing::warn!("Extension {} : outil écarté, {raison}", self.configuration.nom),
                }
            }
            // Un curseur vide en est un ; le même deux fois ne mène nulle part.
            let suivant = page["nextCursor"].as_str().map(str::to_owned);
            if suivant.is_none() || suivant == curseur || outils.len() >= OUTILS_MAX {
                break;
            }
            curseur = suivant;
        }
        outils.truncate(OUTILS_MAX);
        Ok(outils)
    }

    /// Appelle `outil`. L'accord de l'utilisateur est à qui l'appelle.
    pub async fn appeler(&self, outil: &Outil, arguments: &Value, annulation: &Annulation) -> Result<Resultat, Erreur> {
        let temps = Temps {
            silence: self.delais.silence,
            total: self.delais.appel,
        };
        let mut entetes = vec![(HeaderName::from_static("mcp-name"), en_tete(&outil.nom)?)];
        if matches!(self.canal, Canal::Service(_)) && self.epoque == Epoque::Moderne {
            for voulu in outil.entetes().map_err(Erreur::Illisible)? {
                if let Some(valeur) = valeur_de(arguments, &voulu.chemin) {
                    let nom = HeaderName::try_from(format!("mcp-param-{}", voulu.nom))
                        .map_err(|erreur| Erreur::Illisible(erreur.to_string()))?;
                    entetes.push((nom, en_tete(&valeur)?));
                }
            }
        }
        let parametres = json!({"name": outil.nom, "arguments": arguments});
        let resultat = self
            .demander("tools/call", parametres, &entetes, true, temps, annulation)
            .await;
        let secrets = &self.configuration.secrets;
        match resultat.and_then(Resultat::lire) {
            // L'outil dit pourquoi il a échoué, sa clé dedans parfois. Un résultat, lui, reste tel quel : un dossier ou une adresse
            // donnés en variables y ont leur place.
            Ok(echec) if echec.echec => Ok(Resultat {
                texte: secrets.masquer(&echec.texte),
                ..echec
            }),
            // Tombé en route, ou le relais devant lui s'est lassé : la demande lui était arrivée.
            Err(Erreur::Statut(statut @ 500..)) => Err(Erreur::Reseau {
                detail: format!("HTTP {statut}"),
                partie: true,
            }),
            Err(Erreur::Protocole { code, message, .. }) => Err(Erreur::Protocole {
                code,
                message,
                partie: !message::refusee_d_avance(code),
            }
            .nettoyee(secrets)),
            autre => autre.map_err(|erreur| erreur.nettoyee(secrets)),
        }
    }
}

fn en_tete(valeur: &str) -> Result<HeaderValue, Erreur> {
    HeaderValue::try_from(pour_un_entete(valeur)).map_err(|erreur| Erreur::Illisible(erreur.to_string()))
}

/// Les en-têtes de toute demande moderne sur HTTP.
fn entetes_modernes(methode: &str) -> Vec<(HeaderName, HeaderValue)> {
    let mut entetes = vec![(
        HeaderName::from_static("mcp-protocol-version"),
        HeaderValue::from_static(MODERNE),
    )];
    if let Ok(methode) = HeaderValue::try_from(methode) {
        entetes.push((HeaderName::from_static("mcp-method"), methode));
    }
    entetes
}

/// Pourquoi elle s'est arrêtée, d'après ce qu'elle a écrit en dernier : « AGENDA_TOKEN is required » aide, un code non.
fn derniers_mots(erreurs: &str, code: Option<i32>) -> Erreur {
    let derniere = erreurs.lines().rev().map(str::trim).find(|ligne| !ligne.is_empty());
    match derniere {
        Some(ligne) => Erreur::PasLance(format!("it stopped at once: {}", crate::outils::visible(ligne, 300))),
        None => Erreur::Arretee { code, partie: false },
    }
}

/// Reconnaît l'époque d'un programme.
async fn saluer_un_programme(
    tuyau: &Tuyau,
    connue: Option<Connue>,
    delais: Delais,
    annulation: &Annulation,
) -> Result<Epoque, Erreur> {
    let temps = Temps {
        silence: delais.ouverture,
        total: delais.ouverture,
    };
    let initialiser = || async {
        let id = tuyau.numero();
        let demande = message::demande(id, "initialize", &presentation());
        // « The initialize request MUST NOT be cancelled by clients. »
        let version = convenue(tuyau.demander(id, &demande, false, temps, annulation).await?)?;
        tuyau.dire(&message::avis("notifications/initialized", None));
        Ok(Epoque::Ancienne(version))
    };
    if connue == Some(Connue::Ancienne) {
        return initialiser().await;
    }
    let id = tuyau.numero();
    let demande = message::demande(id, "server/discover", &message::a_la_moderne(json!({})));
    // Annulée, une ancienne lirait un avis avant `initialize` : elle n'est pas dite.
    let sonde = tuyau.demander(id, &demande, false, temps, annulation);
    tokio::pin!(sonde);
    let repondu = tokio::select! {
        repondu = &mut sonde => Some(repondu?),
        () = tokio::time::sleep(delais.sonde) => None,
    };
    let sondee = match repondu {
        Some(repondu) => comprendre(repondu)?,
        // Silence : une ancienne qui attend `initialize`, ou une moderne qui démarre encore. On dit les deux ; elle lit dans l'ordre.
        None => {
            let ancienne = initialiser();
            tokio::pin!(ancienne);
            let mut sondee = None;
            loop {
                tokio::select! {
                    biased;
                    repondu = &mut sonde, if sondee.is_none() => sondee = Some(comprendre(repondu?)?),
                    // Une qui parle les deux a pris `initialize` pour elle : elle est ancienne désormais.
                    salut = &mut ancienne => match (salut, sondee) {
                        (Ok(epoque), _) => return Ok(epoque),
                        (Err(Erreur::Protocole { .. }), Some(vue)) => break vue,
                        (Err(Erreur::Protocole { .. }), None) => break comprendre((&mut sonde).await?)?,
                        (Err(erreur), _) => return Err(erreur),
                    },
                }
            }
        }
    };
    match sondee {
        Sondee::Moderne => Ok(Epoque::Moderne),
        Sondee::Ancienne => initialiser().await,
        Sondee::Etrangere(offertes) => Err(Erreur::Version(offertes)),
    }
}

/// Reconnaît l'époque d'un service.
async fn saluer_un_service(
    reseau: &Reseau,
    connue: Option<Connue>,
    delais: Delais,
    annulation: &Annulation,
) -> Result<Epoque, Erreur> {
    if connue == Some(Connue::Ancienne) {
        return initialiser_un_service(reseau, delais, annulation).await;
    }
    let temps = Temps {
        silence: delais.ouverture,
        total: delais.ouverture,
    };
    let id = reseau.numero();
    let demande = message::demande(id, "server/discover", &message::a_la_moderne(json!({})));
    let methode = entetes_modernes("server/discover");
    let sondee = match reseau.demander(id, &demande, &methode, temps, annulation).await {
        Ok((repondu, _)) => comprendre(repondu)?,
        // Un refus sans rien de moderne dedans : une ancienne, ou pas une extension du tout.
        Err(Erreur::Statut(400..=499) | Erreur::Illisible(_)) => Sondee::Ancienne,
        Err(erreur) => return Err(erreur),
    };
    match sondee {
        Sondee::Moderne => Ok(Epoque::Moderne),
        Sondee::Ancienne => initialiser_un_service(reseau, delais, annulation).await,
        Sondee::Etrangere(offertes) => Err(Erreur::Version(offertes)),
    }
}

/// La poignée de main d'un service ancien : sa session, s'il en donne une, suit chaque demande.
async fn initialiser_un_service(reseau: &Reseau, delais: Delais, annulation: &Annulation) -> Result<Epoque, Erreur> {
    let temps = Temps {
        silence: delais.ouverture,
        total: delais.ouverture,
    };
    // « starts a new session by sending a new InitializeRequest without a session ID attached »
    reseau.convenir(Convenu::default());
    let id = reseau.numero();
    let demande = message::demande(id, "initialize", &presentation());
    let (repondu, entetes): (Repondu, HeaderMap) = reseau.demander(id, &demande, &[], temps, annulation).await?;
    let version = convenue(repondu)?;
    let mut session = entetes.get("mcp-session-id").cloned();
    if let Some(session) = &mut session {
        session.set_sensitive(true);
    }
    reseau.convenir(Convenu {
        session,
        version: HeaderValue::try_from(version.as_str()).ok(),
    });
    reseau.dire(&message::avis("notifications/initialized", None)).await?;
    Ok(Epoque::Ancienne(version))
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::message::Refus;

    #[test]
    fn l_epoque_se_reconnait_a_la_reponse_jamais_a_un_seul_code() {
        let refus = |code: i64, donnees: Value| {
            Err(Refus {
                code,
                message: "non".into(),
                donnees,
            })
        };
        assert!(matches!(
            comprendre(Ok(json!({"supportedVersions": [MODERNE]}))),
            Ok(Sondee::Moderne)
        ));
        assert!(matches!(
            comprendre(Ok(json!({"supportedVersions": ["2025-06-18"]}))),
            Ok(Sondee::Ancienne)
        ));
        assert!(matches!(
            comprendre(Ok(json!({"supportedVersions": ["2031-01-01"]}))),
            Ok(Sondee::Etrangere(_))
        ));
        assert!(matches!(comprendre(Ok(json!({}))), Ok(Sondee::Ancienne)));
        let offertes = json!({"supported": [MODERNE, "2025-11-25"]});
        assert!(matches!(comprendre(refus(-32022, offertes)), Ok(Sondee::Moderne)));
        assert!(matches!(
            comprendre(refus(-32021, Value::Null)),
            Err(Erreur::Protocole { .. })
        ));
        for code in [-32601, -32602, -32000, 0] {
            assert!(
                matches!(comprendre(refus(code, Value::Null)), Ok(Sondee::Ancienne)),
                "{code}"
            );
        }
    }
}
