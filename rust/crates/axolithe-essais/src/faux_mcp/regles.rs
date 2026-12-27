//! Ce que la spécification impose à un message du client, et ce que le serveur y répond, quel que soit le transport.

use std::collections::HashSet;

use serde_json::{Value, json};

use super::Caractere;
use super::outils::{self, Effet};

const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const CAPACITES: &str = "io.modelcontextprotocol/clientCapabilities";
const CLIENT: &str = "io.modelcontextprotocol/clientInfo";
/// Les demandes que l'ancien serveur bavard fait au client : une qu'il doit satisfaire, une dont il n'a pas la capacité.
pub(crate) const PING: &str = "s-ping";
pub(crate) const MODELE: &str = "s-modele";

/// Où en est la poignée de main d'un serveur ancien.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Etape {
    /// Rien d'ancien n'a commencé.
    Avant,
    /// `initialize` a eu sa réponse ; `notifications/initialized` n'est pas venu.
    Presentee,
    Prete,
}

/// Ce que le serveur fait d'un message.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Suite {
    /// Rien à répondre.
    Rien,
    /// Une réponse entière, et son statut HTTP.
    Repondre(Value, u16),
    /// `initialize` a réussi : sur HTTP, une session commence.
    Ouvrir(Value),
    /// Un outil : `id` de la demande, jeton d'avancement, si la réponse porte `resultType`, effet.
    Outil {
        id: Value,
        jeton: Option<Value>,
        moderne: bool,
        effet: Effet,
    },
    /// Cette demande n'est plus attendue.
    Annuler(Value),
    /// Meurt de ce qu'il a reçu.
    Mourir,
    /// Le client a fait ce que la spécification lui interdit.
    Faute(String),
}

pub(crate) struct Regles {
    pub caractere: Caractere,
    sur_http: bool,
    etape: Etape,
    /// Les demandes reçues, pas encore répondues.
    pub en_cours: HashSet<String>,
    listes: u32,
    /// Ce que le client a répondu aux demandes de l'ancien serveur.
    pub reponses: Vec<Value>,
}

/// Une réponse qui réussit ; `moderne` : avec ce que 2026-07-28 y exige.
pub(crate) fn reussite(id: &Value, mut resultat: Value, moderne: bool) -> Value {
    if moderne && let Some(objet) = resultat.as_object_mut() {
        if !objet.contains_key("resultType") {
            objet.insert("resultType".into(), json!("complete"));
        }
        objet.insert(
            "_meta".into(),
            json!({"io.modelcontextprotocol/serverInfo": {"name": "Faux agenda", "version": "1.0.0"}}),
        );
    }
    json!({"jsonrpc": "2.0", "id": id, "result": resultat})
}

pub(crate) fn erreur(id: &Value, code: i64, message: &str, donnees: Option<Value>) -> Value {
    let mut erreur = json!({"code": code, "message": message});
    if let Some(donnees) = donnees {
        erreur["data"] = donnees;
    }
    json!({"jsonrpc": "2.0", "id": id, "error": erreur})
}

impl Regles {
    pub fn new(caractere: Caractere, sur_http: bool) -> Self {
        Regles {
            caractere,
            sur_http,
            etape: Etape::Avant,
            en_cours: HashSet::new(),
            listes: 0,
            reponses: Vec::new(),
        }
    }

    /// La session est oubliée : la poignée de main est à refaire.
    pub fn oublier(&mut self) {
        self.etape = Etape::Avant;
        self.en_cours.clear();
    }

    pub fn est_prete(&self) -> bool {
        self.etape != Etape::Avant
    }

    /// Le message est-il de l'époque moderne ? Il porte alors sa version (« every request declares the protocol version »).
    pub fn est_moderne(message: &Value) -> bool {
        message["params"]["_meta"].get(VERSION).is_some()
    }

    pub fn recevoir(&mut self, message: &Value) -> Suite {
        let faute = |quoi: &str| Suite::Faute(format!("{quoi} : {message}"));
        if !message.is_object() {
            return faute("un message est un seul objet JSON-RPC, jamais un lot");
        }
        if message["jsonrpc"] != "2.0" {
            return faute("jsonrpc doit être « 2.0 »");
        }
        let id = message.get("id");
        match (message["method"].as_str(), id) {
            (Some(methode), Some(id)) => {
                if !(id.is_string() || id.is_i64() || id.is_u64()) {
                    return faute("l'identifiant d'une demande est un texte ou un entier");
                }
                if self.en_cours.contains(&id.to_string()) {
                    return faute("cet identifiant est déjà celui d'une demande en cours");
                }
                self.demande(methode, id, message)
            }
            (Some(methode), None) => self.avis(methode, message),
            (None, Some(id)) => self.reponse(id, message),
            (None, None) => faute("ni une demande, ni un avis, ni une réponse"),
        }
    }

    fn demande(&mut self, methode: &str, id: &Value, message: &Value) -> Suite {
        if Self::est_moderne(message) && self.caractere.moderne {
            return self.demande_moderne(methode, id, message);
        }
        if self.caractere.ancienne {
            return self.demande_ancienne(methode, id, message);
        }
        // Un serveur moderne seulement : la demande est mal faite ; à `initialize`, il nomme ses versions.
        if methode == "initialize" {
            let dit = format!("This server speaks {}.", self.caractere.modernes().join(", "));
            return Suite::Repondre(erreur(id, -32601, &dit, None), 400);
        }
        Suite::Faute(format!("une demande sans sa version ni ses capacités : {message}"))
    }

    fn demande_moderne(&mut self, methode: &str, id: &Value, message: &Value) -> Suite {
        let meta = &message["params"]["_meta"];
        let Some(version) = meta[VERSION].as_str() else {
            return Suite::Faute(format!("la version est un texte : {message}"));
        };
        if !meta[CAPACITES].is_object() {
            return Suite::Faute(format!("une demande dit les capacités du client : {message}"));
        }
        if !(meta[CLIENT]["name"].is_string() && meta[CLIENT]["version"].is_string()) {
            return Suite::Faute(format!("le client devrait se nommer : {message}"));
        }
        let connues = self.caractere.modernes();
        if !connues.contains(&version) {
            let mut toutes = connues;
            toutes.extend(self.caractere.anciennes());
            let donnees = json!({"supported": toutes, "requested": version});
            return Suite::Repondre(erreur(id, -32022, "Unsupported protocol version", Some(donnees)), 400);
        }
        let cachee = |mut resultat: Value| {
            resultat["ttlMs"] = json!(300_000);
            resultat["cacheScope"] = json!("private");
            Suite::Repondre(reussite(id, resultat, true), 200)
        };
        match methode {
            "server/discover" => {
                let mut toutes = connues;
                toutes.extend(self.caractere.anciennes());
                cachee(
                    json!({"supportedVersions": toutes, "capabilities": {"tools": {}}, "instructions": "Ask before deleting."}),
                )
            }
            "tools/list" => match self.page(message) {
                Ok(page) => cachee(page),
                Err(()) => Suite::Repondre(erreur(id, -32602, "Invalid cursor", None), 200),
            },
            "tools/call" => self.outil(id, message, true),
            _ => Suite::Repondre(erreur(id, -32601, "Method not found", None), 404),
        }
    }

    fn demande_ancienne(&mut self, methode: &str, id: &Value, message: &Value) -> Suite {
        if methode == "ping" {
            return Suite::Repondre(reussite(id, json!({}), false), 200);
        }
        if methode == "initialize" {
            return self.initialiser(id, message);
        }
        match self.etape {
            Etape::Avant if self.caractere.fragile => Suite::Mourir,
            Etape::Avant if self.caractere.muette => Suite::Rien,
            // Ce que répond le serveur de référence en TypeScript à une demande sans session.
            Etape::Avant if self.sur_http => Suite::Repondre(
                erreur(&Value::Null, -32000, "Bad Request: Server not initialized", None),
                400,
            ),
            Etape::Avant => Suite::Repondre(erreur(id, -32602, "Invalid request parameters", None), 200),
            Etape::Presentee => Suite::Faute(format!("une demande avant « notifications/initialized » : {message}")),
            Etape::Prete => match methode {
                "tools/list" => match self.page(message) {
                    Ok(page) => Suite::Repondre(reussite(id, page, false), 200),
                    Err(()) => Suite::Repondre(erreur(id, -32602, "Invalid cursor", None), 200),
                },
                "tools/call" => self.outil(id, message, false),
                _ => Suite::Repondre(erreur(id, -32601, "Method not found", None), 200),
            },
        }
    }

    fn initialiser(&mut self, id: &Value, message: &Value) -> Suite {
        if self.etape != Etape::Avant {
            return Suite::Faute("« initialize » deux fois".into());
        }
        let parametres = &message["params"];
        let Some(voulue) = parametres["protocolVersion"].as_str() else {
            return Suite::Faute(format!("« initialize » sans version : {message}"));
        };
        if !parametres["capabilities"].is_object()
            || !parametres["clientInfo"]["name"].is_string()
            || !parametres["clientInfo"]["version"].is_string()
        {
            return Suite::Faute(format!("« initialize » sans capacités ou sans nom : {message}"));
        }
        let connues = self.caractere.anciennes();
        let version = if connues.contains(&voulue) { voulue } else { connues[0] };
        self.etape = Etape::Presentee;
        Suite::Ouvrir(reussite(
            id,
            json!({
                "protocolVersion": version,
                "capabilities": {"tools": {"listChanged": true}, "logging": {}},
                "serverInfo": {"name": "Faux agenda", "version": "1.0.0"},
            }),
            false,
        ))
    }

    /// Une page de la liste des outils.
    fn page(&mut self, message: &Value) -> Result<Value, ()> {
        let tous = outils::liste(self.caractere.change && self.listes > 0);
        let curseur = message["params"].get("cursor");
        if self.caractere.sans_fin {
            return Ok(json!({"tools": [tous[0]], "nextCursor": "encore"}));
        }
        if !self.caractere.pages {
            self.listes += 1;
            return if curseur.is_none() {
                Ok(json!({"tools": tous}))
            } else {
                Err(())
            };
        }
        // « an empty string is a valid cursor and thus MUST NOT be treated as the end of results »
        let page = match curseur.map(Value::as_str) {
            None => 0,
            Some(Some("")) => 1,
            Some(Some(texte)) => texte.strip_prefix('p').and_then(|n| n.parse().ok()).ok_or(())?,
            Some(None) => return Err(()),
        };
        let morceaux: Vec<&[Value]> = tous.chunks(3).collect();
        let mut rendue = json!({"tools": morceaux.get(page).ok_or(())?});
        if page + 1 < morceaux.len() {
            rendue["nextCursor"] = if page == 0 {
                json!("")
            } else {
                json!(format!("p{}", page + 1))
            };
        } else {
            self.listes += 1;
        }
        Ok(rendue)
    }

    fn outil(&mut self, id: &Value, message: &Value, moderne: bool) -> Suite {
        let parametres = &message["params"];
        let Some(nom) = parametres["name"].as_str() else {
            return Suite::Repondre(erreur(id, -32602, "Missing tool name", None), 200);
        };
        let arguments = parametres.get("arguments").cloned().unwrap_or_else(|| json!({}));
        if !arguments.is_object() {
            return Suite::Faute(format!("les arguments sont un objet : {message}"));
        }
        self.en_cours.insert(id.to_string());
        Suite::Outil {
            id: id.clone(),
            jeton: parametres["_meta"].get("progressToken").cloned(),
            moderne,
            effet: outils::appeler(nom, &arguments),
        }
    }

    fn avis(&mut self, methode: &str, message: &Value) -> Suite {
        match methode {
            "notifications/initialized" => {
                if self.etape != Etape::Presentee {
                    return Suite::Faute("« notifications/initialized » hors de sa place".into());
                }
                self.etape = Etape::Prete;
                Suite::Rien
            }
            // Moderne et sur HTTP, fermer le flux annule : « no notifications/cancelled message is expected ».
            "notifications/cancelled" if !(self.sur_http && self.etape == Etape::Avant) => {
                match message["params"].get("requestId") {
                    Some(id) => Suite::Annuler(id.clone()),
                    None => Suite::Faute(format!("une annulation dit laquelle : {message}")),
                }
            }
            _ => Suite::Faute(format!("un avis que le client n'a pas à envoyer : {message}")),
        }
    }

    fn reponse(&mut self, id: &Value, message: &Value) -> Suite {
        if self.etape == Etape::Avant {
            // « The client MUST NOT write JSON-RPC responses. »
            return Suite::Faute(format!("une réponse du client à un serveur moderne : {message}"));
        }
        if id != PING && id != MODELE {
            return Suite::Faute(format!("une réponse à une demande jamais faite : {message}"));
        }
        self.reponses.push(message.clone());
        Suite::Rien
    }
}
