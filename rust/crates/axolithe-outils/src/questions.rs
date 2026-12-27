//! Les questions du modèle (`ask_user`) : une à quatre, chacune avec des réponses à cliquer, et la place pour écrire la
//! sienne. L'outil vérifie ce que le modèle demande, le confie à la boucle (`Accord::interroger`), qui le montre et attend,
//! et rend les réponses au modèle. Il ne touche ni au disque ni au Workspace.
//!
//! Ce que la page montre (`Questions::json`), ce qu'elle répond (`reponses`) et ce que la conversation garde (`rendu`) se
//! lisent ici, à un seul endroit : la bulle d'une conversation rouverte se redessine de ce que le modèle a lu.

use futures_util::future::BoxFuture;
use serde_json::{Map, Value, json};

use crate::accord::Contexte;
use crate::outil::{Echec, Outil, Rendu, Spec};

/// Son nom.
pub const NOM: &str = "ask_user";
/// Le modèle le reçoit-il ? Seulement une fois mesuré qu'il ne demande pas pour rien.
pub const OFFERTES: bool = false;
/// Ce que la page en reçoit (`kind`), à côté de `accord` et de `continuer`.
pub const GENRE: &str = "questions";
/// Les questions d'un appel, et les réponses de chacune.
const QUESTIONS_MAX: usize = 4;
const REPONSES_MIN: usize = 2;
const REPONSES_MAX: usize = 8;
/// Une question, une réponse, sa précision, au plus (en caractères) : elles se lisent d'un coup d'œil.
const QUESTION_MAX: usize = 300;
const REPONSE_MAX: usize = 120;
const PRECISION_MAX: usize = 200;
/// Ce que l'utilisateur écrit à la place, au plus : autant que la saisie en prend.
const ECRIT_MAX: usize = 100_000;

const DESCRIPTION: &str = "Ask the user one to four questions, each with answers to click, and wait for their reply. Use it only when the result depends on something that they alone know or decide and that your tools cannot tell you. Do not ask them to confirm what they just asked, nor about a detail you can choose yourself: choose it, and say so in your answer. They can always write an answer of their own: do not add an \"other\" answer.";

/// Une réponse à cliquer : quelques mots, et ce qu'elle entraîne.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choix {
    pub mot: String,
    pub precision: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub phrase: String,
    pub choix: Vec<Choix>,
    /// Plusieurs réponses à la fois.
    pub plusieurs: bool,
}

/// Les questions d'un appel, vérifiées.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Questions(pub Vec<Question>);

/// Un texte sur une seule ligne, sans espaces autour.
fn net(valeur: Option<&Value>) -> String {
    let texte = valeur.and_then(Value::as_str).unwrap_or_default();
    texte.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn pas_trop_long(ou: &str, texte: &str, max: usize) -> Result<(), Echec> {
    let longueur = texte.chars().count();
    if longueur > max {
        return Err(Echec(format!(
            "{ou} is too long ({longueur} characters, at most {max})"
        )));
    }
    Ok(())
}

/// Une réponse : `{label, description}`, ou ses mots seuls.
fn lire_un_choix(ou: &str, dit: &Value) -> Result<Choix, Echec> {
    let choix = Choix {
        mot: net(if dit.is_string() { Some(dit) } else { dit.get("label") }),
        precision: net(dit.get("description")),
    };
    if choix.mot.is_empty() {
        return Err(Echec(format!("{ou}.label must be a non-empty text")));
    }
    pas_trop_long(&format!("{ou}.label"), &choix.mot, REPONSE_MAX)?;
    pas_trop_long(&format!("{ou}.description"), &choix.precision, PRECISION_MAX)?;
    Ok(choix)
}

fn lire_une_question(ou: &str, dite: &Value) -> Result<Question, Echec> {
    let phrase = net(dite.get("question"));
    if phrase.is_empty() {
        return Err(Echec(format!("{ou}.question must be a non-empty text")));
    }
    pas_trop_long(&format!("{ou}.question"), &phrase, QUESTION_MAX)?;
    let offerts = dite.get("options").and_then(Value::as_array);
    let combien = offerts.map_or(0, Vec::len);
    if !(REPONSES_MIN..=REPONSES_MAX).contains(&combien) {
        return Err(Echec(format!(
            "{ou}.options must be a list of {REPONSES_MIN} to {REPONSES_MAX} answers, got {combien}"
        )));
    }
    let mut choix: Vec<Choix> = Vec::with_capacity(combien);
    for (rang, dit) in offerts.into_iter().flatten().enumerate() {
        let lu = lire_un_choix(&format!("{ou}.options[{rang}]"), dit)?;
        if choix.iter().any(|autre| autre.mot == lu.mot) {
            return Err(Echec(format!("{ou}.options has \"{}\" twice", lu.mot)));
        }
        choix.push(lu);
    }
    Ok(Question {
        phrase,
        choix,
        plusieurs: dite.get("multiple") == Some(&Value::Bool(true)),
    })
}

impl Questions {
    /// Ce que l'appel demande, ou ce qui ne va pas, à dire au modèle.
    pub fn lire(arguments: &Value) -> Result<Questions, Echec> {
        let dites = arguments["questions"]
            .as_array()
            .ok_or_else(|| Echec::new("\"questions\" must be an array of {question, options} items"))?;
        if !(1..=QUESTIONS_MAX).contains(&dites.len()) {
            return Err(Echec(format!(
                "ask one to {QUESTIONS_MAX} questions at once, got {}",
                dites.len()
            )));
        }
        let lues = dites.iter().enumerate();
        lues.map(|(rang, dite)| lire_une_question(&format!("questions[{rang}]"), dite))
            .collect::<Result<_, _>>()
            .map(Questions)
    }

    /// La demande telle que la page la montre ; `qui` : le sous-agent qui la fait.
    pub fn json(&self, id: &str, qui: Option<&str>) -> Value {
        let questions: Vec<Value> = self
            .0
            .iter()
            .map(|question| {
                let choix: Vec<Value> = question
                    .choix
                    .iter()
                    .map(|un| json!({"mot": un.mot, "precision": un.precision}))
                    .collect();
                json!({"phrase": question.phrase, "choix": choix, "plusieurs": question.plusieurs})
            })
            .collect();
        let mut demande = json!({"kind": GENRE, "id": id, "questions": questions});
        if let Some(qui) = qui {
            demande["qui"] = json!(qui);
        }
        demande
    }
}

/// Ce que l'utilisateur répond à `demande` (`Questions::json`), tel que le modèle le lira. `dites` : pour chaque question,
/// `{choix: [rangs], ecrit}`. Rien quand cela n'y répond pas : une question sans réponse, un rang qui n'existe pas,
/// plusieurs réponses là où une seule va.
pub fn reponses(demande: &Value, dites: &Value) -> Option<Value> {
    let questions = demande["questions"].as_array()?;
    let dites = dites.as_array().filter(|dites| dites.len() == questions.len())?;
    let lues = questions.iter().zip(dites).map(|(question, dite)| {
        let choix = question["choix"].as_array()?;
        let mut rangs = Vec::new();
        for rang in dite["choix"].as_array().into_iter().flatten() {
            rangs.push(usize::try_from(rang.as_u64()?).ok()?);
        }
        rangs.sort_unstable();
        rangs.dedup();
        let choisis: Vec<&Value> = rangs
            .iter()
            .map(|rang| choix.get(*rang).map(|un| &un["mot"]))
            .collect::<Option<_>>()?;
        let ecrit: String = dite["ecrit"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .chars()
            .take(ECRIT_MAX)
            .collect();
        let combien = choisis.len() + usize::from(!ecrit.is_empty());
        if combien == 0 || (combien > 1 && question["plusieurs"] != true) {
            return None;
        }
        let mut lue = Map::new();
        lue.insert("question".into(), question["phrase"].clone());
        if !choisis.is_empty() {
            lue.insert("chosen".into(), json!(choisis));
        }
        if !ecrit.is_empty() {
            lue.insert("written".into(), json!(ecrit));
        }
        Some(Value::Object(lue))
    });
    Some(json!({"answers": lues.collect::<Option<Vec<_>>>()?}))
}

/// Le résultat de l'appel, que le modèle lit et que la conversation garde.
pub fn rendu(reponses: &Value) -> String {
    axolithe_core::json::ecrire(reponses)
}

/// L'outil.
pub struct Demander {
    spec: Spec,
}

impl Demander {
    pub fn new() -> Self {
        Demander {
            spec: Spec {
                nom: NOM.into(),
                description: DESCRIPTION.into(),
                parametres: json!({
                    "additionalProperties": false,
                    "properties": {
                        "questions": {
                            "items": {
                                "additionalProperties": false,
                                "properties": {
                                    "multiple": {"description": "Several answers can be chosen", "type": "boolean"},
                                    "options": {
                                        "description": format!("The answers to click: three or four, {REPONSES_MAX} at most"),
                                        "items": {
                                            "additionalProperties": false,
                                            "properties": {
                                                "description": {"description": "What it leads to, if the label does not say it", "type": "string"},
                                                "label": {"description": "The answer, in a few words", "type": "string"},
                                            },
                                            "required": ["label"],
                                            "type": "object",
                                        },
                                        "maxItems": REPONSES_MAX,
                                        "minItems": REPONSES_MIN,
                                        "type": "array",
                                    },
                                    "question": {"description": "One short sentence, in the user's language", "type": "string"},
                                },
                                "required": ["question", "options"],
                                "type": "object",
                            },
                            "maxItems": QUESTIONS_MAX,
                            "minItems": 1,
                            "type": "array",
                        },
                    },
                    "required": ["questions"],
                    "type": "object",
                }),
            },
        }
    }
}

impl Default for Demander {
    fn default() -> Self {
        Self::new()
    }
}

impl Outil for Demander {
    fn spec(&self) -> &Spec {
        &self.spec
    }

    fn decrire(&self, arguments: &Value) -> String {
        Questions::lire(arguments)
            .ok()
            .and_then(|questions| questions.0.into_iter().next())
            .map(|premiere| premiere.phrase)
            .unwrap_or_default()
    }

    fn executer<'a>(&'a self, arguments: &'a Value, contexte: &'a Contexte<'a>) -> BoxFuture<'a, Result<Rendu, Echec>> {
        Box::pin(async move {
            let questions = Questions::lire(arguments)?;
            // Un arrêt pendant l'attente : l'appel est ensuite dit arrêté (`appel`).
            let dites = tokio::select! {
                biased;
                () = contexte.annulation.annulee() => None,
                dites = contexte.accord.interroger(&questions) => dites,
            };
            dites
                .map(|dites| Rendu::Texte(rendu(&dites)))
                .ok_or_else(|| Echec::new("the user cannot answer here. Decide yourself, and say what you chose."))
        })
    }
}

#[cfg(test)]
mod essais;
