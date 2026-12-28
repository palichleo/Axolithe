//! Ce que l'utilisateur colle pour ajouter une extension : le JSON que tous les agents lisent (`mcpServers`), un ou plusieurs
//! serveurs. Ce qui peut être secret (les valeurs de `env` et de `headers`, ce qui suit le `?` d'une adresse) en est séparé aussitôt
//! (`Secrets`) : le reste se garde et se montre, elles non. On ne devine pas lesquelles le sont vraiment.
//!
//! `${NOM}`, dans les arguments et les en-têtes, prend la valeur de `NOM` dans `env` : jamais dans l'environnement de l'ordinateur,
//! où une extension copiée d'un site irait prendre la clé d'un autre service.

use std::fmt;
use std::net::IpAddr;

use axolithe_net::toile::{ip_interdite, nom_local};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use url::{Host, Url};

use crate::Erreur;

/// La longueur du nom d'une extension, au plus.
const NOM_MAX: usize = 64;
/// Une valeur plus courte n'est pas masquée : « 1 » ou « true » se liraient partout en points.
const SECRET_MIN: usize = 6;

/// Par où passe une extension.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lien {
    /// Un programme de cet ordinateur.
    Programme {
        commande: String,
        arguments: Vec<String>,
        /// Le dossier où il tourne, quand la configuration le dit.
        dossier: Option<String>,
    },
    /// Un service, à cette adresse, dite sans ce qui suit son `?`.
    Service { adresse: String },
}

/// Ce qui ne se montre ni ne s'écrit jamais hors du coffre.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Secrets {
    /// Les variables d'environnement du programme.
    pub variables: Vec<(String, String)>,
    /// Les en-têtes du service.
    pub entetes: Vec<(String, String)>,
    /// Ce qui suit le `?` de son adresse.
    pub requete: Option<String>,
}

/// Leurs noms, jamais leurs valeurs : un journal peut l'écrire.
impl fmt::Debug for Secrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let noms = |paires: &[(String, String)]| paires.iter().map(|(nom, _)| nom.clone()).collect::<Vec<_>>();
        f.debug_struct("Secrets")
            .field("variables", &noms(&self.variables))
            .field("entetes", &noms(&self.entetes))
            .field("requete", &self.requete.is_some())
            .finish()
    }
}

impl Secrets {
    pub fn sont_vides(&self) -> bool {
        *self == Secrets::default()
    }

    /// Pour le coffre.
    pub fn json(&self) -> Value {
        let objet = |paires: &[(String, String)]| -> Map<String, Value> {
            paires
                .iter()
                .map(|(nom, valeur)| (nom.clone(), json!(valeur)))
                .collect()
        };
        json!({"env": objet(&self.variables), "headers": objet(&self.entetes), "query": self.requete})
    }

    pub fn depuis(gardes: &Value) -> Secrets {
        let paires = |objet: &Value| -> Vec<(String, String)> {
            let objet = objet.as_object().into_iter().flatten();
            objet
                .filter_map(|(nom, valeur)| Some((nom.clone(), valeur.as_str()?.to_owned())))
                .collect()
        };
        Secrets {
            variables: paires(&gardes["env"]),
            entetes: paires(&gardes["headers"]),
            requete: gardes["query"].as_str().map(str::to_owned),
        }
    }

    /// Les mêmes variables, aux mêmes valeurs, dans n'importe quel ordre.
    pub fn memes_variables(&self, autres: &Secrets) -> bool {
        let triees = |secrets: &Secrets| {
            let mut paires = secrets.variables.clone();
            paires.sort();
            paires
        };
        triees(self) == triees(autres)
    }

    /// `texte`, chaque valeur secrète remplacée par des points : une extension redit parfois sa clé dans ses erreurs.
    pub fn masquer(&self, texte: &str) -> String {
        let valeurs = self.variables.iter().chain(&self.entetes).flat_map(|(_, valeur)| {
            // « Bearer abc » : la clé seule aussi.
            let cle = valeur.rsplit(' ').next().unwrap_or_default();
            [valeur.as_str(), cle]
        });
        let requete = self.requete.iter().flat_map(|requete| {
            let parties = requete
                .split('&')
                .map(|un| un.split_once('=').map_or(un, |(_, valeur)| valeur));
            std::iter::once(requete.as_str()).chain(parties)
        });
        let mut toutes: Vec<&str> = valeurs
            .chain(requete)
            .filter(|valeur| valeur.len() >= SECRET_MIN)
            .collect();
        // Les plus longues d'abord : une clé contenue dans une autre n'en laisse pas un bout.
        toutes.sort_by_key(|valeur| std::cmp::Reverse(valeur.len()));
        toutes
            .iter()
            .fold(texte.to_owned(), |texte, valeur| texte.replace(valeur, "•••"))
    }
}

/// Une extension telle que l'utilisateur l'a donnée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Configuration {
    pub nom: String,
    pub lien: Lien,
    pub secrets: Secrets,
}

/// Pourquoi une configuration collée n'est pas prise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refus {
    /// Pas du JSON ; où il s'arrête de se lire.
    PasDuJson(String),
    /// Aucun serveur dedans.
    Rien,
    /// Ni commande ni adresse.
    SansLien,
    Nom,
    /// Ni https, ni http vers cet ordinateur ou la maison ; ou des identifiants dedans.
    Adresse,
    /// Une valeur de `env`, de `headers` ou de `args` qui n'est pas un texte.
    Valeur(String),
}

/// Ce qui a été lu : les extensions prises, et celles qui ne le sont pas, par leur nom.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lues {
    pub prises: Vec<Configuration>,
    pub refusees: Vec<(String, Refus)>,
}

/// Lit ce que l'utilisateur a collé : `{"mcpServers": {…}}`, `{"servers": {…}}`, la liste seule, ou un morceau copié sans ses
/// accolades.
pub fn lire(colle: &str) -> Result<Lues, Refus> {
    let colle = colle.trim().trim_start_matches('\u{feff}').trim_end_matches(',');
    let lu: Value = serde_json::from_str(colle).or_else(|erreur| {
        serde_json::from_str(&format!("{{{colle}}}")).map_err(|_| Refus::PasDuJson(erreur.to_string()))
    })?;
    let liste = ["mcpServers", "servers"].iter().find_map(|cle| lu[*cle].as_object());
    let serveurs = liste
        .or(lu.as_object())
        .filter(|serveurs| !serveurs.is_empty())
        .ok_or(Refus::Rien)?;
    // Un serveur seul, sans son nom.
    if liste.is_none()
        && ["command", "url"]
            .iter()
            .any(|cle| serveurs.get(*cle).is_some_and(Value::is_string))
    {
        return Err(Refus::Nom);
    }
    let mut lues = Lues::default();
    for (nom, serveur) in serveurs {
        match une(nom, serveur) {
            Ok(prise) if lues.prises.iter().any(|autre| plat(&autre.nom) == plat(&prise.nom)) => {
                lues.refusees.push((nom.clone(), Refus::Nom));
            }
            Ok(prise) => lues.prises.push(prise),
            Err(refus) => lues.refusees.push((nom.clone(), refus)),
        }
    }
    Ok(lues)
}

/// `nom` sans ce qui varie d'une écriture à l'autre : la casse, les tirets, les espaces, et ce qui sépare l'extension de l'outil. Deux
/// extensions dont il est le même se confondraient : ce que l'une rend passerait pour rendu par l'autre.
pub fn plat(nom: &str) -> String {
    let nom = nom.chars().filter(|c| c.is_alphanumeric());
    nom.flat_map(char::to_lowercase).collect()
}

/// Le nom d'une extension tel que le modèle l'écrira : sans blanc ni « / », qui le sépare de l'outil.
fn nom_propre(nom: &str) -> Result<String, Refus> {
    let nom = nom
        .split(|c: char| c.is_whitespace() || c == '/' || c == '\\')
        .filter(|mot| !mot.is_empty());
    let nom = nom.collect::<Vec<_>>().join("-");
    let bon = !plat(&nom).is_empty() && nom.chars().count() <= NOM_MAX && crate::outils::visible(&nom, NOM_MAX) == nom;
    if bon { Ok(nom) } else { Err(Refus::Nom) }
}

fn paires(serveur: &Value, cle: &str) -> Result<Vec<(String, String)>, Refus> {
    let objet = serveur[cle].as_object().into_iter().flatten();
    objet
        .map(|(nom, valeur)| match valeur {
            Value::String(texte) => Ok((nom.clone(), texte.clone())),
            Value::Bool(_) | Value::Number(_) => Ok((nom.clone(), valeur.to_string())),
            Value::Null | Value::Array(_) | Value::Object(_) => Err(Refus::Valeur(format!("{cle}.{nom}"))),
        })
        .collect()
}

fn une(nom: &str, serveur: &Value) -> Result<Configuration, Refus> {
    let nom = nom_propre(nom)?;
    let texte = |cle: &str| serveur[cle].as_str().map(str::trim).filter(|texte| !texte.is_empty());
    if let Some(commande) = texte("command") {
        let arguments = serveur["args"].as_array().into_iter().flatten().map(|un| match un {
            Value::String(texte) => Ok(texte.clone()),
            Value::Bool(_) | Value::Number(_) => Ok(un.to_string()),
            Value::Null | Value::Array(_) | Value::Object(_) => Err(Refus::Valeur("args".into())),
        });
        return Ok(Configuration {
            nom,
            lien: Lien::Programme {
                commande: commande.to_owned(),
                arguments: arguments.collect::<Result<_, _>>()?,
                dossier: texte("cwd").map(str::to_owned),
            },
            secrets: Secrets {
                variables: paires(serveur, "env")?,
                ..Secrets::default()
            },
        });
    }
    let adresse = texte("url").or(texte("serverUrl")).ok_or(Refus::SansLien)?;
    let mut adresse = Url::parse(adresse).map_err(|_| Refus::Adresse)?;
    let permise = match adresse.scheme() {
        "https" => true,
        // En clair, la clé se lirait en chemin : seulement sans quitter la maison.
        "http" => est_proche(&adresse),
        _ => false,
    };
    if !permise || adresse.host().is_none() || !adresse.username().is_empty() || adresse.password().is_some() {
        return Err(Refus::Adresse);
    }
    let requete = adresse.query().filter(|requete| !requete.is_empty()).map(str::to_owned);
    adresse.set_query(None);
    adresse.set_fragment(None);
    Ok(Configuration {
        nom,
        lien: Lien::Service {
            adresse: adresse.into(),
        },
        secrets: Secrets {
            variables: paires(serveur, "env")?,
            entetes: paires(serveur, "headers")?,
            requete,
        },
    })
}

/// L'adresse est-elle celle de cet ordinateur ou de la maison ?
pub(crate) fn est_proche(adresse: &Url) -> bool {
    match adresse.host() {
        Some(Host::Ipv4(ip)) => ip_interdite(IpAddr::V4(ip)),
        Some(Host::Ipv6(ip)) => ip_interdite(IpAddr::V6(ip)),
        Some(Host::Domain(nom)) => nom_local(&nom.trim_end_matches('.').to_lowercase()),
        None => false,
    }
}

/// `texte`, chacun de ses `${NOM}` et `${NOM:-défaut}` remplacé par ce que `valeur(nom, défaut)` en rend.
pub fn remplacer(texte: &str, valeur: impl Fn(&str, Option<&str>) -> Result<String, Erreur>) -> Result<String, Erreur> {
    let mut rempli = String::new();
    let mut reste = texte;
    while let Some(debut) = reste.find("${") {
        let Some(fin) = reste[debut..].find('}') else { break };
        let dedans = &reste[debut + 2..debut + fin];
        let (nom, defaut) = dedans
            .split_once(":-")
            .map_or((dedans, None), |(nom, defaut)| (nom, Some(defaut)));
        rempli.push_str(&reste[..debut]);
        rempli.push_str(&valeur(nom.strip_prefix("env:").unwrap_or(nom), defaut)?);
        reste = &reste[debut + fin + 1..];
    }
    rempli.push_str(reste);
    Ok(rempli)
}

/// L'empreinte d'une configuration gardée (`Configuration::json`).
pub fn empreinte_de(gardee: &Value) -> String {
    hex::encode(Sha256::digest(gardee.to_string()))
}

impl Configuration {
    /// Ce qui s'en garde et s'en montre : tout, sauf les valeurs secrètes, dont il ne reste que les noms.
    pub fn json(&self) -> Value {
        let noms = |paires: &[(String, String)]| paires.iter().map(|(nom, _)| nom.clone()).collect::<Vec<_>>();
        let secrets = &self.secrets;
        match &self.lien {
            Lien::Programme {
                commande,
                arguments,
                dossier,
            } => {
                json!({"commande": commande, "arguments": arguments, "dossier": dossier, "variables": noms(&secrets.variables)})
            }
            Lien::Service { adresse } => json!({
                "adresse": adresse, "requete": secrets.requete.is_some(), "entetes": noms(&secrets.entetes),
                "variables": noms(&secrets.variables),
            }),
        }
    }

    /// Relue d'après ce qui a été gardé et ce que le coffre rend ; rien si ce n'en est pas une.
    pub fn depuis(nom: &str, gardee: &Value, secrets: Secrets) -> Option<Configuration> {
        let lien = match (gardee["commande"].as_str(), gardee["adresse"].as_str()) {
            (Some(commande), _) => Lien::Programme {
                commande: commande.to_owned(),
                arguments: gardee["arguments"]
                    .as_array()?
                    .iter()
                    .map(|un| un.as_str().map(str::to_owned))
                    .collect::<Option<_>>()?,
                dossier: gardee["dossier"].as_str().map(str::to_owned),
            },
            (None, Some(adresse)) => Lien::Service {
                adresse: adresse.to_owned(),
            },
            (None, None) => return None,
        };
        Some(Configuration {
            nom: nom.to_owned(),
            lien,
            secrets,
        })
    }

    /// L'empreinte de ce qui sera lancé ou joint : l'utilisateur a accepté celle-là. Aucune valeur n'y entre, seulement les noms : ce
    /// qui est gardé à côté ne dit rien d'une clé. Une valeur changée se compare au coffre (`Secrets::memes_variables`).
    pub fn empreinte(&self) -> String {
        empreinte_de(&self.json())
    }

    /// `texte`, ses `${NOM}` remplacés.
    fn remplir(&self, texte: &str) -> Result<String, Erreur> {
        remplacer(texte, |nom, defaut| {
            let sienne = self.secrets.variables.iter().find(|(sien, _)| sien == nom);
            let valeur = sienne.map(|(_, valeur)| valeur.as_str()).or(defaut);
            valeur
                .map(str::to_owned)
                .ok_or_else(|| Erreur::ValeurManque(nom.to_owned()))
        })
    }

    /// Les arguments du programme, remplis.
    pub(crate) fn arguments(&self) -> Result<Vec<String>, Erreur> {
        match &self.lien {
            Lien::Programme { arguments, .. } => arguments.iter().map(|un| self.remplir(un)).collect(),
            Lien::Service { .. } => Ok(Vec::new()),
        }
    }

    /// Les en-têtes du service, remplis.
    pub(crate) fn entetes(&self) -> Result<Vec<(String, String)>, Erreur> {
        let entetes = self.secrets.entetes.iter();
        entetes
            .map(|(nom, valeur)| Ok((nom.clone(), self.remplir(valeur)?)))
            .collect()
    }
}

#[cfg(test)]
mod essais;
