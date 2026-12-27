//! La feuille de calcul (`worksheet`) : le modèle en écrit les lignes, `axolithe_calcul` les calcule et les contrôle, la page montre
//! ce qui en sort. L'utilisateur change ensuite n'importe quel nombre, sans le modèle (`changer`).
//!
//! L'outil ne garde ni ne montre rien lui-même : `Carnet`, donné de l'extérieur, le fait. Il ne touche ni au disque ni au réseau, et
//! ne demande aucun accord. Rien ne se montre à moitié : tant qu'une ligne est fausse, le modèle lit pourquoi, et les autres
//! attendent dans un brouillon, le temps de sa réponse.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub use axolithe_calcul::Place;
use axolithe_calcul::origine::Dits;
use axolithe_calcul::{Changement, Cle, Essai, Faute, Feuille, Raison, calculer, essayer, modele};
use axolithe_core::Probleme;
use futures_util::future::BoxFuture;
use serde_json::Value;

use crate::accord::Contexte;
use crate::outil::{Echec, Outil, Rendu, Spec, spec, texte};

pub mod vue;

/// Le nom de l'outil, tel que le modèle l'appelle.
pub const NOM: &str = "worksheet";
/// La feuille est-elle offerte aux modèles ? Elle s'allume avec sa mesure (de vrais modèles, dix demandes qui en veulent une et huit qui
/// n'en veulent pas). Éteinte, le moteur, les versions et la page restent prêts, et la page d'essai s'en sert.
pub const OFFERTE: bool = false;
/// Après tant de refus dans une même réponse, le modèle répond sans feuille : il tournerait en rond.
const REFUS_MAX: u8 = 5;
/// Le titre d'une feuille à qui le modèle n'en a pas donné.
const SANS_TITRE: &str = "Calcul";

/// La dernière version d'une feuille, telle que la conversation la garde.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tenue {
    pub titre: String,
    pub source: String,
    /// Celle que le modèle connaît, quand l'utilisateur l'a changée depuis sans le lui avoir dit.
    pub connue: Option<String>,
    /// Ses données que personne n'a données.
    pub douteuses: BTreeSet<Cle>,
}

/// Une version gardée : son numéro dans la conversation, et son rang parmi celles du même titre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gardee {
    pub numero: u32,
    pub version: u32,
}

/// Qui garde les feuilles d'une conversation.
pub trait Carnet: Send + Sync {
    /// La dernière version de la feuille `titre` ; sans titre, de celle qui a bougé en dernier.
    fn derniere<'a>(&'a self, titre: Option<&'a str>) -> BoxFuture<'a, Result<Option<Tenue>, Probleme>>;
    /// Garde une version, et la montre.
    fn garder(&self, titre: String, source: String, vue: Value) -> BoxFuture<'_, Result<Gardee, Probleme>>;
}

/// Ce qui attend d'un appel à l'autre, le temps d'une réponse.
#[derive(Debug, Default)]
struct Brouillon {
    source: String,
    /// Le modèle a lu comment écrire une feuille.
    guide: bool,
    /// Les refus d'affilée.
    refus: u8,
}

/// La feuille montrée, pour l'application ; le modèle n'en lit que le texte rendu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Montree {
    pub titre: String,
    pub gardee: Gardee,
}

pub struct Tableur {
    spec: Spec,
    carnet: Arc<dyn Carnet>,
    brouillon: Mutex<Brouillon>,
    /// Les nombres que la conversation contient, d'elle-même.
    dits: Mutex<Dits>,
}

fn lue(source: &str) -> Feuille {
    Feuille::default().avec(source).0
}

/// Les nombres que l'utilisateur a écrits, et ceux que l'agent a lus. Pas ceux que le modèle a dits de lui-même, ni ceux que cet
/// outil lui a rendus.
fn dits(messages: &[Value]) -> Dits {
    let mut siens = BTreeSet::new();
    let mut textes: Vec<&str> = Vec::new();
    for message in messages {
        match message["role"].as_str() {
            Some("assistant") => {
                let appels = message["tool_calls"].as_array().map(Vec::as_slice).unwrap_or_default();
                let de_la_feuille = appels.iter().filter(|appel| appel["function"]["name"] == NOM);
                siens.extend(de_la_feuille.filter_map(|appel| appel["id"].as_str()));
            }
            Some("user" | "tool") if !message["tool_call_id"].as_str().is_some_and(|id| siens.contains(id)) => {
                textes.extend(message["content"].as_str());
                let parties = message["content"].as_array().map(Vec::as_slice).unwrap_or_default();
                textes.extend(parties.iter().filter_map(|partie| partie["text"].as_str()));
            }
            _ => {}
        }
    }
    Dits::dans(textes)
}

/// Les lignes, même quand un modèle les met en liste (`["a = 1", "b = 2"]`) ou chacune en objet (`{"name": "a", "value": 1}`).
fn lignes(texte: &str) -> String {
    let Some(Value::Array(toutes)) = texte
        .trim_start()
        .starts_with('[')
        .then(|| axolithe_core::json::lire(texte.as_bytes()).ok())
        .flatten()
    else {
        return texte.to_owned();
    };
    let une = |ligne: &Value| {
        if let Value::String(ligne) = ligne {
            return ligne.clone();
        }
        let champ = |cle: &str| match &ligne[cle] {
            Value::String(dit) => dit.clone(),
            Value::Number(nombre) => nombre.to_string(),
            Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => String::new(),
        };
        let valeur = [champ("value"), champ("formula")].concat();
        if champ("name") == "title" {
            return format!("title: {valeur}");
        }
        let (nom, unite, libelle, aide) = (champ("name"), champ("unit"), champ("label"), champ("help"));
        format!("{nom} [{unite}] = {valeur} | {libelle} | {aide}")
    };
    toutes.iter().map(une).collect::<Vec<_>>().join("\n")
}

impl Tableur {
    pub fn new(carnet: Arc<dyn Carnet>) -> Self {
        Self {
            spec: spec(
                NOM,
                modele::DESCRIPTION.into(),
                &[("lines", "string", modele::LIGNES, false)],
            ),
            carnet,
            brouillon: Mutex::default(),
            dits: Mutex::default(),
        }
    }

    fn brouillon(&self) -> MutexGuard<'_, Brouillon> {
        self.brouillon.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn derniere(&self, titre: Option<&str>) -> Result<Option<Tenue>, Echec> {
        let rate = |probleme: Probleme| Echec(format!("Unable to read the worksheet: {}", probleme.texte()));
        self.carnet.derniere(titre).await.map_err(rate)
    }

    /// Comment écrire, et la feuille telle qu'elle est.
    async fn guider(&self) -> Result<Rendu, Echec> {
        self.brouillon().guide = true;
        let mut dit = modele::GUIDE.to_owned();
        if let Some(tenue) = self.derniere(None).await? {
            dit.push_str(&format!("\n\nThe worksheet as it is now:\n{}", tenue.source));
        }
        Ok(Rendu::Texte(dit))
    }

    async fn ecrire(&self, lignes: &str) -> Result<Rendu, Echec> {
        let seule = lue(lignes);
        let titre = Some(seule.titre()).filter(|titre| !titre.is_empty());
        let tenue = self.derniere(titre).await?;
        let brouillon = lue(&self.brouillon().source);
        let suit = |autre: &Feuille| titre.is_none_or(|titre| autre.titre().is_empty() || autre.titre() == titre);
        let la = tenue.as_ref().map(|tenue| lue(&tenue.source));
        // Ce que l'utilisateur a changé pendant que le modèle écrivait : il ne le sait pas encore, et cela gagne.
        let changes = match (&la, tenue.as_ref().and_then(|tenue| tenue.connue.as_ref())) {
            (Some(la), Some(connue)) => la.changements(&lue(connue)),
            _ => Vec::new(),
        };
        let base = match &la {
            _ if !brouillon.est_vide() && suit(&brouillon) => {
                let siennes: Vec<&str> = changes.iter().map(|change| change.ligne.as_str()).collect();
                brouillon.avec(&siennes.join("\n")).0
            }
            Some(la) => la.clone(),
            None => Feuille::default(),
        };
        let dits = self.dits.lock().unwrap_or_else(PoisonError::into_inner).clone();
        // Ce qui n'a pas bougé garde son origine : l'utilisateur a pu le donner dans la feuille même.
        let deja_su = |feuille: &Feuille, cle: &Cle| match (&la, &tenue) {
            (Some(la), Some(tenue)) => feuille.a_le_meme_nombre(la, cle) && !tenue.douteuses.contains(cle),
            _ => false,
        };
        let origines = |feuille: &Feuille| {
            let mut douteuses = dits.manquent(feuille);
            douteuses.retain(|cle| !deja_su(feuille, cle));
            douteuses
        };
        // Tant que rien n'est montré, une feuille renvoyée entière prend la place de ses essais.
        let entiere = (titre.is_some() && tenue.is_none()).then(|| essayer(&Feuille::default(), lignes, origines));
        let essai = match entiere {
            Some(seule @ Essai::Montrable { .. }) => seule,
            _ => essayer(&base, lignes, origines),
        };
        let ecrasees: Vec<Faute> = changes.iter().filter_map(|change| change.ecrase_par(&seule)).collect();
        match essai {
            Essai::Montrable { feuille, calcul, sans } if ecrasees.is_empty() => {
                let titre = Some(calcul.titre.clone()).filter(|titre| !titre.is_empty());
                let titre = titre
                    .or(tenue.as_ref().map(|tenue| tenue.titre.clone()))
                    .unwrap_or_else(|| SANS_TITRE.into());
                let gardee = self
                    .carnet
                    .garder(titre.clone(), feuille.source(), vue::de(&calcul, &titre))
                    .await
                    .map_err(|probleme| Echec(format!("Unable to keep the worksheet: {}", probleme.texte())))?;
                self.repartir();
                let mut texte = modele::montree(&calcul, gardee.version, &sans);
                if !changes.is_empty() {
                    let dits: Vec<String> = changes.iter().map(Changement::au_modele).collect();
                    texte.push_str(&format!("\nThe user had just changed {}: it is kept.", dits.join(", ")));
                }
                let montree = Box::new(Montree { titre, gardee });
                Ok(Rendu::Feuille { texte, montree })
            }
            Essai::Montrable { feuille, .. } => Err(self.refuser(&feuille, &ecrasees, !base.est_vide())),
            Essai::Refuse { brouillon, mut fautes } => {
                fautes.extend(ecrasees);
                Err(self.refuser(&brouillon, &fautes, tenue.is_some()))
            }
        }
    }

    /// Une feuille est montrée : rien n'attend plus.
    fn repartir(&self) {
        let mut garde = self.brouillon();
        garde.source.clear();
        garde.refus = 0;
    }

    fn refuser(&self, brouillon: &Feuille, fautes: &[Faute], deja: bool) -> Echec {
        let deja_lu = {
            let mut garde = self.brouillon();
            garde.refus += 1;
            if garde.refus >= REFUS_MAX {
                return Echec::new("This worksheet is still wrong after several tries. Answer without a worksheet.");
            }
            garde.source = brouillon.source();
            std::mem::replace(&mut garde.guide, true)
        };
        let mut dit = modele::refusee(fautes, deja);
        // Qui écrit sans avoir lu comment le lit avec le refus.
        if !deja_lu {
            dit.push_str(&format!("\n\n{}", modele::GUIDE));
        }
        Echec(dit)
    }
}

impl Outil for Tableur {
    fn spec(&self) -> &Spec {
        &self.spec
    }
    fn decrire(&self, arguments: &Value) -> String {
        lue(&lignes(&texte(arguments, "lines"))).titre().to_owned()
    }
    fn entendre(&self, messages: &[Value]) {
        *self.dits.lock().unwrap_or_else(PoisonError::into_inner) = dits(messages);
    }
    fn executer<'a>(&'a self, arguments: &'a Value, _: &'a Contexte<'a>) -> BoxFuture<'a, Result<Rendu, Echec>> {
        Box::pin(async move {
            let lignes = lignes(&texte(arguments, "lines"));
            if lignes.trim().is_empty() {
                self.guider().await
            } else {
                self.ecrire(&lignes).await
            }
        })
    }
}

/// Ce que l'utilisateur fait d'un nombre : il le tape, ou il le pousse d'autant de crans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Geste {
    Taper(String),
    Pousser(i64),
}

/// La feuille `source` avec ce nombre changé, et ce qu'elle montre ; ou pourquoi ce nombre est impossible. `douteuses` : ce que
/// personne n'avait donné jusque-là.
pub fn changer(
    source: &str,
    titre: &str,
    place: &Place,
    geste: &Geste,
    mut douteuses: BTreeSet<Cle>,
) -> Result<(String, Value), Raison> {
    let feuille = lue(source);
    let changee = match geste {
        Geste::Taper(texte) => feuille.changer(place, texte)?,
        Geste::Pousser(crans) => feuille.pousser(place, *crans)?,
    };
    // Celui qui le tape le donne.
    douteuses.remove(&place.cle());
    // (Une feuille gardée se comprend toujours : ses lignes ne changent que d'un nombre.)
    let vue = calculer(&changee, &douteuses).map_or(Value::Null, |calcul| vue::de(&calcul, titre));
    Ok((changee.source(), vue))
}

/// Ce que le modèle lit d'une feuille que l'utilisateur a changée depuis `avant` ; rien quand il n'y a rien à en dire. `revenue` :
/// la version à laquelle il est revenu, alors `avant`.
pub fn changee(titre: &str, version: u32, revenue: Option<u32>, avant: &str, apres: &str) -> Option<String> {
    let feuille = lue(apres);
    let changes = feuille.changements(&lue(avant));
    if changes.is_empty() && revenue.is_none() {
        return None;
    }
    let calcul = calculer(&feuille, &BTreeSet::new()).ok()?;
    Some(modele::changee(titre, version, revenue, &changes, &calcul))
}

#[cfg(test)]
mod essais;
