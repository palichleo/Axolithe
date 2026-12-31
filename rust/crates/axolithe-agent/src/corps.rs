//! Le corps envoyé au modèle de chat : la demande de la page vérifiée (`chatPayload`, `withoutImages` de
//! server.mjs), les outils et ce que le serveur ajoute aux messages (`includeTools`), puis la forme du service qui
//! répond (`localRequest` de lib/llm-profiles.mjs ; `remoteBody`, `lighterBody` de lib/chat-model.mjs).
//!
//! Tout se calcule des données reçues : la conversation, les prises et les références du projet, les workflows.
//! Rien ici ne lit le disque ni le réseau : l'appelant (la boucle de l'agent) les lit et les donne.

use serde_json::{Map, Value, json};

use crate::avis::{Avis, avis_a_poser, avis_demandes, outil_avis, prises_marquees, texte_des_avis};
use crate::catalogue::Catalogue;
use crate::compaction::estimation::OCTETS_PAR_JETON;
use crate::dites::{Dites, Ligne};
use crate::formulation::{
    Formulation, contexte_des_prises, dossiers_depuis, ecran, maquette_a_l_ecran, messages_capables, resultats_locaux,
};
use crate::images::images_demandees_dites;
use crate::listees::{LISTEES, a_nommer};
use crate::references::{ids_et_numeros, outil_references, texte_du_catalogue};
use crate::reflexion::Reflexion;
use crate::sorties::{outil_sortie, outil_sortie_capable};
use crate::valeur::{champ, ecrit_par_l_utilisateur, entier, liste, possede, role_est, texte, vaut, vrai};
use axolithe_core::blocs::Creation;
use axolithe_core::{Code, Probleme};
use axolithe_store::allege::RESUME_MAX;

/// Les lectures d'images qu'un message peut faire quand la fenêtre du modèle n'est pas connue (`READS_PER_TURN`).
/// Connue, la boucle donne le plafond selon la place (`PLAFOND_DES_LECTURES` dans la demande).
pub const LECTURES_PAR_TOUR: i64 = 8;
/// La clé de la demande qui porte le niveau de réflexion du tour, celui de ses passages muets compris.
pub const REFLEXION_DU_TOUR: &str = "reflexionDuTour";
/// La même dans le corps, jusqu'au modèle local (`corps_a_l_effort`), qui ne la reçoit pas.
pub(crate) const NIVEAU: &str = "thinking";
/// Les images d'un message, au plus.
pub const IMAGES_MAX: usize = 64;
/// La clé de la demande qui porte le plafond des lectures d'images du message, celles déjà faites comprises.
pub const PLAFOND_DES_LECTURES: &str = "resourcesMax";

/// La clé de la demande qui porte ce que l'interface montre avec le dernier message (`conduite::regard`), et celle des dossiers de
/// travail qui ont changé depuis leur liste (`dossiers_depuis`).
pub const MONTRE: &str = "shown";
pub const DOSSIERS: &str = "folders";
/// Ce que l'utilisateur a changé dans ses feuilles de calcul depuis que le modèle les a écrites.
pub const FEUILLES: &str = "worksheets";
/// La liste des skills que l'agent peut lire (`axolithe_outils::skills::liste`), dite une fois, puis seulement si elle change.
pub const SKILLS: &str = "skills";
/// Celle des extensions (`axolithe_outils::extensions::liste`), de même.
pub const EXTENSIONS: &str = "extensions";

/// Les jetons que cette demande prend dans la fenêtre du modèle, comptés comme pour l'alléger (`compaction::suivi`).
pub const PRIS: &str = "contextUsed";
/// Dit une fois : un modèle à qui l'on compte sa place se presserait, ou en parlerait.
const SANS_HATE: &str = "When your context is full, Axolithe condenses it and your work goes on: never rush because of it, nor mention it unasked.";

/// La clé de la demande qui porte la conversation entière, quand `messages` n'en a plus que le résumé et la suite.
pub const ENTIERE: &str = "entiere";

/// La conversation où l'application lit ce que l'utilisateur a écrit, joint et reçu. Jamais le résumé que le modèle relit à sa
/// place : il a l'air d'un message de l'utilisateur, et cite tous ceux d'avant.
pub fn conversation(demande: &Value) -> &[Value] {
    let cle = if possede(Some(demande), ENTIERE) {
        ENTIERE
    } else {
        "messages"
    };
    liste(Some(demande), cle)
}

/// Le plafond des lectures d'images du message, d'après la demande ; `LECTURES_PAR_TOUR` sans plafond donné.
pub fn plafond_des_lectures(demande: &Value) -> i64 {
    champ(Some(demande), PLAFOND_DES_LECTURES)
        .and_then(Value::as_i64)
        .unwrap_or(LECTURES_PAR_TOUR)
}
/// Un texte d'un message, au plus, en unités UTF-16.
const TEXTE_MAX: usize = 200_000;

/// `withoutImages` : pour un modèle distant qui ne voit pas les images, celles de la conversation dites en mots.
pub fn sans_images(entree: &Value) -> Value {
    let Some(messages) = champ(Some(entree), "messages").and_then(Value::as_array) else {
        return entree.clone();
    };
    let dite = json!({"type": "text", "text": "[Image jointe non montrée : ce modèle ne voit pas les images.]"});
    let image = |partie: &Value| vaut(Some(partie), "type", "image_url");
    let messages: Vec<Value> = messages
        .iter()
        .map(|message| match champ(Some(message), "content") {
            Some(Value::Array(parties)) if parties.iter().any(image) => {
                let mut nouveau = message.as_object().cloned().unwrap_or_default();
                let parties: Vec<Value> = parties
                    .iter()
                    .map(|p| if image(p) { dite.clone() } else { p.clone() })
                    .collect();
                nouveau.insert("content".into(), Value::Array(parties));
                Value::Object(nouveau)
            }
            _ => message.clone(),
        })
        .collect();
    let mut sortie = entree.as_object().cloned().unwrap_or_default();
    sortie.insert("messages".into(), Value::Array(messages));
    Value::Object(sortie)
}

/// Les premiers octets d'un texte base64 (assez pour une signature).
fn debut_base64(texte: &str) -> Vec<u8> {
    let valeur = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some(u32::from(c - b'A')),
            b'a'..=b'z' => Some(u32::from(c - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(c - b'0') + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut octets = Vec::new();
    let (mut tampon, mut bits) = (0u32, 0u32);
    for c in texte.bytes().take(16) {
        let Some(v) = valeur(c) else { break };
        tampon = (tampon << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            octets.push(((tampon >> bits) & 0xFF) as u8);
        }
    }
    octets
}

/// Une image jointe vérifiée (`image_url` d'un message de l'utilisateur).
fn image_verifiee(partie: &Value) -> Result<Value, Probleme> {
    let adresse = texte(champ(Some(partie), "image_url"), "url");
    let Some(adresse) = adresse.filter(|a| image_locale(a)) else {
        return Err(Probleme::new(Code::AgentImagesLocalesSeulement));
    };
    let virgule = adresse.find(',').map_or(0, |v| v + 1);
    let donnees = &adresse[virgule..];
    let utiles = donnees.trim_end_matches('=').len();
    if utiles * 3 / 4 > 5 * 1024 * 1024 {
        return Err(Probleme::new(Code::AgentImageTropLourde));
    }
    let octets = debut_base64(donnees);
    let png = octets.len() >= 8 && octets[..8] == [137, 80, 78, 71, 13, 10, 26, 10];
    let jpeg = octets.len() >= 3 && octets[..3] == [255, 216, 255];
    if (!png && !jpeg)
        || (adresse.starts_with("data:image/png") && !png)
        || (adresse.starts_with("data:image/jpeg") && !jpeg)
    {
        return Err(Probleme::new(Code::AgentImageInvalide));
    }
    Ok(json!({"type": "image_url", "image_url": {"url": adresse}}))
}

/// Le numéro de référence d'une image que l'utilisateur a jointe (« #ref5 »), dit au modèle juste avant elle : celui
/// qu'il lit dans la saisie et sous son message, et que les outils de création prennent. Écrit ici seulement, d'après
/// l'image gardée : elle retirée de la conversation, il part avec elle. Rien quand il n'est pas connu.
fn numero_de_reference(message: &Value, partie: &Value) -> Option<String> {
    if !ecrit_par_l_utilisateur(message) {
        return None;
    }
    let garde = axolithe_store::messages::reference_d_image(partie.as_object()?);
    garde.get("ref").and_then(Value::as_str).map(str::to_string)
}

/// Les paramètres de chaque appel d'un message, en objet (`json::parametres`) ; ceux qui en sont un, tels quels.
fn parametres_en_objet(message: &mut Map<String, Value>) {
    let appels = message.get_mut("tool_calls").and_then(Value::as_array_mut);
    for appel in appels.into_iter().flatten() {
        if let Some(Value::String(ecrits)) = appel.pointer_mut("/function/arguments")
            && !ecrits.trim_start().starts_with('{')
        {
            *ecrits = crate::json::ecrire(&crate::json::parametres(ecrits));
        }
    }
}

/// `^data:image/(png|jpeg);base64,[A-Za-z0-9+/]+={0,2}$`.
fn image_locale(adresse: &str) -> bool {
    let reste = adresse
        .strip_prefix("data:image/png;base64,")
        .or_else(|| adresse.strip_prefix("data:image/jpeg;base64,"));
    let Some(reste) = reste else { return false };
    let sans = reste.trim_end_matches('=');
    let egaux = reste.len() - sans.len();
    !sans.is_empty()
        && egaux <= 2
        && sans
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'+' || c == b'/')
}

/// `chatPayload(input, vision, maxOutputTokens, countOnly)` : la demande de la page vérifiée, sous la forme que
/// llama.cpp lit. `max_sortie` : la plus longue réponse demandée (les réglages du modèle).
pub fn charge(entree: &Value, vision: bool, max_sortie: &Value, pour_compter: bool) -> Result<Value, Probleme> {
    let messages = champ(Some(entree), "messages").and_then(Value::as_array);
    let Some(messages) = messages.filter(|m| !m.is_empty() && m.len() <= axolithe_store::messages::MESSAGES_MAX) else {
        return Err(Probleme::new(Code::AgentConversationTaille));
    };
    let mut verifies = Vec::with_capacity(messages.len());
    for (rang, message) in messages.iter().enumerate() {
        let role = texte(Some(message), "role");
        let role_valide =
            matches!(role, Some("system" | "user" | "assistant" | "tool")) && !(role == Some("system") && rang != 0);
        let Some(objet) = message.as_object().filter(|_| role_valide) else {
            return Err(Probleme::new(Code::AgentRoleInvalide));
        };
        let contenu = match objet.get("content") {
            Some(Value::String(t)) => {
                // Le résumé du début est lu comme un message de l'utilisateur, et en recopie plusieurs.
                let au_plus = if role == Some("user") { RESUME_MAX } else { TEXTE_MAX };
                if axolithe_store::js::longueur(t) > au_plus {
                    return Err(Probleme::new(Code::AgentMessageTropLong));
                }
                Value::String(t.clone())
            }
            Some(Value::Array(parties))
                if !parties.is_empty() && parties.len() <= IMAGES_MAX + 1 && role == Some("user") =>
            {
                let mut images = 0;
                let mut gardees = Vec::with_capacity(parties.len());
                for partie in parties {
                    if vaut(Some(partie), "type", "text")
                        && let Some(t) =
                            texte(Some(partie), "text").filter(|t| axolithe_store::js::longueur(t) <= RESUME_MAX)
                    {
                        gardees.push(json!({"type": "text", "text": t}));
                        continue;
                    }
                    if !vaut(Some(partie), "type", "image_url") || !vision {
                        return Err(Probleme::new(Code::AgentImageSansVision));
                    }
                    images += 1;
                    if images > IMAGES_MAX {
                        return Err(Probleme::new(Code::AgentTropDImages));
                    }
                    let image = image_verifiee(partie)?;
                    if let Some(numero) = numero_de_reference(message, partie) {
                        gardees.push(json!({"type": "text", "text": numero}));
                    }
                    gardees.push(image);
                }
                Value::Array(gardees)
            }
            _ => return Err(Probleme::new(Code::AgentContenuInvalide)),
        };
        // Les notes qu'il a posées sur une maquette se lisent après ses mots, comme les siens.
        let contenu = match axolithe_store::annotations::texte(message) {
            Some(notes) => avec_les_notes(contenu, &notes),
            None => contenu,
        };
        let mut resultat = Map::new();
        resultat.insert("role".into(), json!(role));
        resultat.insert("content".into(), contenu);
        resultat.extend(axolithe_store::messages::champs_natifs(objet)?);
        parametres_en_objet(&mut resultat);
        if role == Some("assistant")
            && let Some(raison) = objet.get("reasoning_content").and_then(Value::as_str)
        {
            if axolithe_store::js::longueur(raison) > TEXTE_MAX {
                return Err(Probleme::new(Code::AgentRaisonnementTropLong));
            }
            resultat.insert("reasoning_content".into(), json!(raison));
        }
        verifies.push(Value::Object(resultat));
    }
    let mut ouverts: Vec<Value> = Vec::new();
    for message in &verifies {
        if let Some(appels) = message.get("tool_calls").and_then(Value::as_array) {
            if !ouverts.is_empty() {
                return Err(Probleme::new(Code::AgentResultatManquant));
            }
            ouverts.extend(
                appels
                    .iter()
                    .map(|appel| appel.get("id").cloned().unwrap_or(Value::Null)),
            );
        } else if role_est(message, "tool") {
            let id = message.get("tool_call_id").cloned().unwrap_or(Value::Null);
            let Some(rang) = ouverts.iter().position(|ouvert| *ouvert == id) else {
                return Err(Probleme::new(Code::AgentResultatSansAppel));
            };
            ouverts.remove(rang);
        } else if !ouverts.is_empty() {
            return Err(Probleme::new(Code::AgentResultatManquant));
        }
    }
    if !ouverts.is_empty() {
        return Err(Probleme::new(Code::AgentResultatManquant));
    }
    let dernier = verifies.last();
    let vide = dernier
        .and_then(|d| d.get("content"))
        .and_then(Value::as_str)
        .is_some_and(|t| axolithe_store::js::sans_espaces_autour(t).is_empty());
    if !pour_compter && (!dernier.is_some_and(|d| role_est(d, "user") || role_est(d, "tool")) || vide) {
        return Err(Probleme::new(Code::AgentEcrireUnMessage));
    }
    let reflexion = Reflexion::lue(champ(Some(entree), "thinking"));
    let mut corps = json!({
        "model": "local",
        "messages": axolithe_store::messages::appels_uniques(&verifies),
        "stream": true,
        "stream_options": {"include_usage": true},
        "temperature": 0.7,
        "top_p": 0.95,
        "top_k": 20,
        "max_tokens": max_sortie,
        "reasoning_format": "deepseek",
        "chat_template_kwargs": {"enable_thinking": reflexion.reflechit()},
    });
    // Low, Medium et un passage muet (0) : le budget de réflexion que llama.cpp tient. Instant et High : la requête
    // d'avant, telle quelle.
    if let Some(budget) = reflexion.budget(max_sortie.as_u64().unwrap_or(4096)) {
        corps["reasoning_budget_tokens"] = json!(budget);
    }
    if let Some(niveau) = champ(Some(entree), REFLEXION_DU_TOUR) {
        corps[NIVEAU] = niveau.clone();
    }
    // Ses vitesses dans chaque morceau (`timings`), pas seulement dans le dernier, et où il en est de sa lecture
    // (`prompt_progress`) : la page les montre pendant qu'il répond. Rien d'autre ne change à la requête ; un compte des
    // jetons ne les demande pas, un moteur qui ne les connaît pas les ignore.
    if !pour_compter {
        corps["timings_per_token"] = json!(true);
        corps["return_progress"] = json!(true);
    }
    Ok(corps)
}

/// Ce que `includeTools` lit du serveur, donné ici par l'appelant.
/// Les autres projets qui ont des prises de ces avis, par avis : `(nom, nombre)`.
pub type Ailleurs = Vec<(Avis, Vec<(String, usize)>)>;

pub struct Contexte<'a> {
    pub formulation: Formulation,
    /// Le modèle voit les images (`chat.vision`).
    pub vision: bool,
    /// La demande de la page (`body`).
    pub demande: &'a Value,
    /// Les références actives du projet, rangées (`resources.catalog`, après `prune`), avec `uses` et `usedAt`.
    pub references: &'a [axolithe_store::references::Article],
    /// Les créations de la conversation, la corbeille comprise (`gallery.list`), les plus récentes d'abord.
    pub creations: &'a [Value],
    /// Les prises du projet par leur numéro (`projectTakes`).
    pub prises: &'a [Value],
    /// Le nom du projet ('' : « Sans projet »).
    pub nom_du_projet: &'a str,
    /// Les autres projets qui ont des prises de ces avis (`markedElsewhere`).
    pub ailleurs: &'a dyn Fn(&[Avis]) -> Ailleurs,
    pub catalogue: Catalogue<'a>,
    pub creation: Creation,
    /// Elles partent sans rien demander (« Tout autoriser »).
    pub sans_accord: bool,
    /// Les outils déjà donnés dans ce tour, et le plus permis (`runtime.turns`, `maxIterations`).
    pub tours: i64,
    pub tours_max: i64,
    /// La table des modèles quand l'utilisateur a choisi quelque chose ou qu'un compte crée (`director.adapt`) ;
    /// rien : les outils restent tels quels.
    pub table: Option<&'a crate::directeur::Etat>,
    /// Ce qui a déjà été dit dans la conversation, à côté des mots de l'utilisateur.
    pub dites: &'a Dites,
    /// Ce que le modèle peut lire et écrire, en jetons ; rien : pas su.
    pub fenetre: Option<u64>,
}

/// Ce que les outils qui partent d'une prise peuvent prendre de la fenêtre, tant que le projet n'en a aucune : un vingtième. Là, ils
/// y sont dès le départ, et la première création ne fait rien relire ; la conversation est allégée un vingtième plus tôt, au pire.
/// Dans une petite fenêtre, ils attendent la première prise, et tout est alors relu une fois.
const PART_AVANT_LA_PREMIERE: u64 = 20;

/// Ce que `includeTools` rend : les outils (vides : aucun), et ce qui aura été dit une fois la demande partie.
pub struct Outils {
    pub definitions: Vec<Value>,
    pub dites: Dites,
}

/// Les images que l'utilisateur a jointes, dans l'ordre où `{"image": n}` les désigne (`chatImageUrls`).
pub fn images_jointes(messages: &[Value]) -> usize {
    messages
        .iter()
        .filter(|m| ecrit_par_l_utilisateur(m))
        .flat_map(|m| {
            champ(Some(m), "content")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        })
        .filter(|partie| vaut(Some(partie), "type", "image_url"))
        .count()
}

fn entree_de_sortie(creation: &Value) -> Value {
    let sorties = liste(Some(creation), "outputs");
    let media = texte(Some(creation), "mediaType")
        .filter(|m| !m.is_empty())
        .unwrap_or("image");
    let parametres = champ(Some(creation), "parameters");
    let mut objet = Map::new();
    objet.insert("id".into(), champ(Some(creation), "id").cloned().unwrap_or(Value::Null));
    objet.insert("mediaType".into(), json!(media));
    objet.insert("count".into(), json!(sorties.len()));
    if let Some(workflow) = champ(Some(creation), "workflowId") {
        objet.insert("workflowId".into(), workflow.clone());
    }
    if let Some(prise) = sorties.first().and_then(|s| champ(Some(s), "take")) {
        objet.insert("take".into(), prise.clone());
    }
    objet.insert(
        "numbered".into(),
        json!(
            sorties
                .iter()
                .all(|s| vrai(champ(Some(s), "removed")) || entier(champ(Some(s), "take")).is_some())
        ),
    );
    objet.insert(
        "draft".into(),
        json!(
            texte(Some(creation), "mediaType") == Some("video")
                && vaut(parametres, "stage", "draft")
                && vrai(champ(parametres, "replay_args"))
        ),
    );
    Value::Object(objet)
}

/// Rien ne se crée ici et aucun compte en ligne ne le fait : le modèle n'a aucun outil pour créer, il dit pourquoi. La
/// même phrase à chaque demande, donc avec les consignes.
fn dire_que_rien_ne_se_cree(messages: &mut [Value], contexte: &Contexte<'_>) {
    let en_ligne = contexte
        .table
        .is_some_and(|etat| crate::directeur::cree_en_ligne(&etat.entrees));
    if contexte.creation == Creation::Offerte
        && !en_ligne
        && let Some(raison) = contexte.catalogue.impossible_ici()
        && let Some(systeme) = messages.first_mut().filter(|m| m["role"] == "system")
        && let Some(dites) = systeme["content"].as_str()
    {
        let phrase = crate::textes::consignes().rien_ici.replace("{raison}", raison);
        systeme["content"] = json!(format!("{dites}\n\n{phrase}"));
    }
}

/// Le contenu d'un message suivi de ses notes.
fn avec_les_notes(contenu: Value, notes: &str) -> Value {
    match contenu {
        Value::String(mots) if mots.trim().is_empty() => json!(notes),
        Value::String(mots) => json!(format!("{mots}\n\n{notes}")),
        Value::Array(mut parties) => {
            parties.push(json!({"type": "text", "text": notes}));
            Value::Array(parties)
        }
        autre @ (Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_)) => autre,
    }
}

/// `includeTools(payload, body)` : les messages tels que le modèle les lit et les outils offerts, écrits dans
/// `charge` (`messages`, `tools`, `tool_choice`, `parallel_tool_calls`).
pub fn avec_outils(charge: &mut Value, contexte: &Contexte<'_>) -> Outils {
    let capable = contexte.formulation == Formulation::Capable;
    let demande = contexte.demande;
    // Un sous-agent travaille avec les seuls outils de son genre : ni consignes de la création, ni références, ni
    // prises, ni ce qui est à l'écran.
    if champ(Some(demande), "sousAgent") == Some(&Value::Bool(true)) {
        return Outils {
            definitions: Vec::new(),
            dites: Dites::default(),
        };
    }
    let messages_page = conversation(demande);
    let citees = axolithe_store::references::cites::numeros_cites(messages_page);
    let mut messages: Vec<Value> = liste(Some(charge), "messages").to_vec();
    dire_que_rien_ne_se_cree(&mut messages, contexte);
    let demandes_de_la_page = liste(Some(demande), "messages").iter().enumerate();
    let ecrits: Vec<usize> = demandes_de_la_page
        .filter(|(rang, message)| *rang < messages.len() && ecrit_par_l_utilisateur(message))
        .map(|(rang, _)| rang)
        .collect();
    let mut dites = contexte.dites.clone();
    dites.garder(&messages, &ecrits, contexte.vision);
    messages = if capable {
        messages_capables(&messages, contexte.vision, contexte.creation)
    } else {
        resultats_locaux(&messages, dites.debut())
    };
    let catalogue = texte_du_catalogue(contexte.references, &citees, contexte.formulation);
    let demandes = avis_demandes(messages_page);
    let marquees = prises_marquees(contexte.prises, &demandes, if capable { 12 } else { LISTEES });
    let manquants: Vec<Avis> = marquees
        .iter()
        .filter(|section| section.total == 0 && demandes.contains(&section.avis))
        .map(|section| section.avis)
        .collect();
    let avis = if marquees.is_empty() {
        String::new()
    } else {
        texte_des_avis(
            &marquees,
            contexte.formulation,
            contexte.nom_du_projet,
            &(contexte.ailleurs)(&manquants),
        )
    };
    if !capable {
        messages = crate::prises::appels_par_numeros(&messages, contexte.prises, &ids_et_numeros(contexte.references));
    }
    // Ce qui change au fil de la conversation se dit ici, avec le dernier message : jamais dans les consignes ni dans les
    // outils, que le gabarit écrit au début (le moteur relirait tout).
    let montre = champ(Some(demande), "screen");
    let avant = champ(Some(demande), "lookedBefore");
    let maquette = maquette_a_l_ecran(montre, capable);
    let dossiers = dossiers_depuis(champ(Some(demande), DOSSIERS), capable);
    // (Dites comme leur outil les dit, en anglais pour les deux.)
    let feuilles = texte(Some(demande), FEUILLES).unwrap_or_default().to_owned();
    let skills = texte(Some(demande), SKILLS).unwrap_or_default().to_owned();
    let extensions = texte(Some(demande), EXTENSIONS).unwrap_or_default().to_owned();
    let place = place(demande, contexte.fenetre).filter(|_| dites.suivie());
    let sans_hate = place.is_some().then(|| SANS_HATE.to_owned());
    let mut lignes = if capable {
        let ajoute = |dit: String| match dit.as_str() {
            "" => dit,
            _ => format!("\n\n[Added by Axolithe. {dit}]"),
        };
        let prises = contexte_des_prises(contexte.creations, messages_page, montre, avant);
        vec![
            Ligne::de_ce_message(catalogue),
            Ligne::qui_dure(prises, "\n\n[Takes, added by Axolithe. None.]"),
            Ligne::qui_dure(
                ajoute(maquette),
                "\n\n[Added by Axolithe. No mockup on the user’s screen.]",
            ),
            Ligne::qui_dure(ajoute(dossiers), "\n\n[Added by Axolithe. Folders: as in the list.]"),
            Ligne::qui_dure(
                ajoute(feuilles),
                "\n\n[Added by Axolithe. Worksheets: as you last wrote them.]",
            ),
            Ligne::liste(
                ajoute(skills),
                "\n\n[Added by Axolithe. No skill any more.]",
                "\n[This list of skills replaces the earlier one.]",
                false,
            ),
            Ligne::liste(
                ajoute(extensions),
                "\n\n[Added by Axolithe. No extension any more.]",
                "\n[This list of extensions replaces the earlier one.]",
                false,
            ),
            Ligne::de_ce_message(avis),
        ]
    } else {
        let numeros_marques: Vec<i64> = marquees
            .iter()
            .flat_map(|section| section.prises.iter().filter_map(|p| entier(champ(Some(p), "take"))))
            .collect();
        let vues = [ecran(montre), ecran(avant)];
        let mut lignes = vec![Ligne::de_ce_message(catalogue)];
        lignes.extend(a_nommer(
            contexte.creations,
            contexte.prises,
            messages_page,
            vues,
            &numeros_marques,
        ));
        lignes.push(Ligne::qui_dure(maquette, "Maquette à l’écran : aucune."));
        lignes.push(Ligne::qui_dure(dossiers, "Dossiers de travail : ceux de la liste."));
        lignes.push(Ligne::qui_dure(feuilles, "Worksheets: as you last wrote them."));
        lignes.push(Ligne::liste(
            skills,
            "No skill any more.",
            "\nThis list of skills replaces the earlier one.",
            false,
        ));
        lignes.push(Ligne::liste(
            extensions,
            "No extension any more.",
            "\nThis list of extensions replaces the earlier one.",
            false,
        ));
        let mut du_message: Vec<String> = images_demandees_dites(messages_page).into_iter().collect();
        if !contexte.prises.is_empty() {
            du_message.extend(crate::remarques::plusieurs_nommees(messages_page));
            du_message.extend(avis_a_poser(messages_page));
        }
        du_message.extend(crate::prises::nommees_absentes(messages_page, contexte.prises));
        lignes.extend(du_message.into_iter().map(Ligne::de_ce_message));
        lignes
    };
    let ajoutee = |dit: String| {
        if capable {
            format!("\n\n[Added by Axolithe. {dit}]")
        } else {
            dit
        }
    };
    lignes.extend(place.map(ajoutee).map(Ligne::de_ce_message));
    lignes.extend(sans_hate.map(|dit| Ligne::qui_dure(ajoutee(dit), "")));
    // Le modèle local les lit juste avant les mots de l'utilisateur, qui finissent la demande : après eux, il y répond moins
    // bien (`juge/banc/regard.mjs`).
    let bloc = |lignes: &str| {
        format!("<axolithe_interface>\nAjouté par l’interface, pas par l’utilisateur.\n{lignes}\n</axolithe_interface>")
    };
    let bloc: Option<&dyn Fn(&str) -> String> = if capable { None } else { Some(&bloc) };
    let page = liste(Some(charge), "messages");
    dites.dire(page, &ecrits, champ(Some(demande), MONTRE).cloned(), lignes, bloc);
    dites.poser(&mut messages, &ecrits);
    let (mut definitions, offertes) = offerts(contexte, messages_page, false, &dites);
    // Sans rien pour créer, aucune première prise ne viendra d'ici : ce qui parle de prises n'a pas à être lu.
    if !capable && !definitions.is_empty() {
        let (tous, avec_tous) = offerts(contexte, messages_page, true, &dites);
        let en_plus = octets(&tous).saturating_sub(octets(&definitions)) / OCTETS_PAR_JETON;
        let place = contexte.fenetre.map_or(0, |fenetre| fenetre / PART_AVANT_LA_PREMIERE);
        (definitions, dites) = if en_plus <= place {
            (tous, avec_tous)
        } else {
            (definitions, offertes)
        };
    } else {
        dites = offertes;
    }
    if let Some(objet) = charge.as_object_mut() {
        objet.insert("messages".into(), Value::Array(messages));
        if !definitions.is_empty() {
            objet.insert("tools".into(), Value::Array(definitions.clone()));
            objet.insert("tool_choice".into(), json!("auto"));
            objet.insert("parallel_tool_calls".into(), json!(false));
        }
    }
    Outils { definitions, dites }
}

/// Où le modèle en est de sa fenêtre, dit avec chaque message ; jamais avec le premier qu'il lit, dont le compte
/// n'est qu'une estimation.
fn place(demande: &Value, fenetre: Option<u64>) -> Option<String> {
    let pris = champ(Some(demande), PRIS)?.as_u64()?;
    Some(format!(
        "Context: {}k of {}k tokens used.",
        pris / 1000,
        fenetre? / 1000
    ))
}

fn octets(definitions: &[Value]) -> u64 {
    definitions.iter().map(|outil| outil.to_string().len() as u64).sum()
}

/// Les outils de la création offerts à cette demande. `tout` : ceux qui partent d'une prise aussi, même quand le projet n'en a encore
/// aucune. Et ce qui en a été dit.
fn offerts(contexte: &Contexte<'_>, messages_page: &[Value], tout: bool, dites: &Dites) -> (Vec<Value>, Dites) {
    let mut dites = dites.clone();
    let capable = contexte.formulation == Formulation::Capable;
    let demande = contexte.demande;
    let mut definitions: Vec<Value> = Vec::new();
    let outils_permis = champ(Some(demande), "tools") != Some(&Value::Bool(false));
    if contexte.creation == Creation::Offerte && outils_permis && contexte.tours < contexte.tours_max {
        let disponibles = json!({
            "tout": tout,
            "images": images_jointes(messages_page),
            "resources": crate::references::montres(contexte.references).iter().map(|item| {
                let mut objet = Map::new();
                for cle in ["id", "type", "reference"] {
                    if let Some(v) = champ(Some(item), cle) { objet.insert(cle.into(), v.clone()); }
                }
                Value::Object(objet)
            }).collect::<Vec<_>>(),
            "takes": contexte.prises.iter().map(|p| json!({"take": champ(Some(p), "take"), "mediaType": champ(Some(p), "mediaType")})).collect::<Vec<_>>(),
            "outputs": contexte.creations.iter().filter(|c| vaut(Some(c), "provider", "native")).map(entree_de_sortie).collect::<Vec<_>>(),
        });
        let mut faites = contexte.catalogue.definitions(Some(&disponibles), contexte.formulation);
        if let Some(etat) = contexte.table {
            crate::directeur::adapter(
                &mut faites.outils,
                &mut faites.clips,
                &etat.entrees,
                &etat.defauts,
                Some(&disponibles),
                capable,
            );
        }
        if contexte.sans_accord && !capable {
            crate::catalogue::sans_accord(&mut faites.outils);
        }
        let video = faites
            .outils
            .iter()
            .any(|outil| outil["function"]["name"] == "create_video");
        definitions.extend(faites.outils);
        if video {
            definitions.push(crate::film::outil_film(capable, faites.clips.as_ref()));
        }
        // Un modèle local les a dès que le projet a quelque chose, comme les autres outils qui en parlent.
        let toujours = !capable && !crate::catalogue::rien_encore(&disponibles);
        let mut offre = |nom, maintenant| dites.offre(nom, toujours || maintenant);
        definitions.extend(crate::remarques::outils_des_prises(messages_page, capable, &mut offre));
        definitions.extend(outil_avis(messages_page, capable, &mut offre));
    }
    // Au plafond des lectures, l'appel est refusé (`passage::interpreter`) et l'outil reste : retiré, tout ce qui le suit dans la
    // demande, la conversation entière, serait relu, et payé chez un service.
    let lectures_permises = champ(Some(demande), "resources") != Some(&Value::Bool(false));
    let a_regarder = capable
        || tout
        || !contexte.prises.is_empty()
        || !contexte.creations.is_empty()
        || !contexte.references.is_empty();
    if lectures_permises && a_regarder {
        definitions.push(outil_references(contexte.formulation, contexte.vision));
        if contexte.vision {
            definitions.push(if capable {
                outil_sortie_capable()
            } else {
                outil_sortie(contexte.creations)
            });
        }
    }
    (definitions, dites)
}

/// Le corps tel que le modèle local le reçoit (`localRequest` du profil de son architecture, lib/llm-profiles.mjs), avec le
/// tirage que l'utilisateur lui a `choisi`.
pub fn corps_local(
    architecture: Option<axolithe_models::profils::Architecture>,
    choisi: axolithe_models::reglages::Tirage,
    charge: &Value,
) -> Value {
    axolithe_models::profils::requete_locale(architecture, choisi, charge)
}

/// Le même, pour le modèle ouvert : `effort`, ce que son gabarit écoute de la réflexion quand ce n'est pas
/// `enable_thinking`. Sans lui, c'est `corps_local`, à l'octet près.
pub fn corps_a_l_effort(
    architecture: Option<axolithe_models::profils::Architecture>,
    effort: Option<&axolithe_models::effort::Effort>,
    choisi: axolithe_models::reglages::Tirage,
    charge: &Value,
) -> Value {
    let mut corps = match effort {
        Some(effort) => axolithe_models::profils::requete_au_tirage(architecture, &effort.tirage, choisi, charge),
        None => corps_local(architecture, choisi, charge),
    };
    let niveau = corps.as_object_mut().and_then(|objet| objet.shift_remove(NIVEAU));
    if let Some(effort) = effort {
        crate::reflexion::dire_l_effort(&mut corps, effort, niveau.map(|niveau| Reflexion::lue(Some(&niveau))));
    }
    corps
}

#[cfg(test)]
mod essais;
