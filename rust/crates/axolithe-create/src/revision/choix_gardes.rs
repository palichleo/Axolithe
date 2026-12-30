//! Un autre modèle choisi sur la carte garde ce que l'utilisateur y avait réglé. Ce qu'il ne fait pas se dit : un choix
//! n'est jamais changé en silence.

use axolithe_agent::catalogue::Catalogue;
use axolithe_agent::valeur;
use axolithe_core::formats::{Taille, format_le_plus_proche, taille_la_plus_proche, tailles_pour};
use axolithe_models::noms;
use axolithe_models::workflows::Workflow;
use axolithe_models::workflows::travail::{Options, reglages_modifiables};
use serde_json::{Map, Value, json};

use crate::choix::tailles;
use crate::createur::Createur;
use crate::proposition::Proposition;

/// Les réglages qui veulent dire la même chose pour tous les modèles. Les autres (les étapes, le guidage) sont propres à
/// chacun : ils ne suivent pas, et cela se dit.
const COMMUNS: [&str; 5] = ["audio", "detail", "seconds", "scale", "texture"];
/// Ce qui suit autrement : la graine et la durée sont redonnées au nouveau modèle, la version aussi quand il l'a.
const REPRIS_A_PART: [&str; 3] = ["seed", "frames", "stage"];

/// Le travail d'un modèle avec les choix de l'utilisateur, ceux qu'il fait, et ce qui se dit des autres.
pub(super) struct Gardes {
    pub(super) travail: Value,
    pub(super) changes: Map<String, Value>,
    pub(super) notes: Vec<String>,
}

fn parametres(travail: &Value) -> Map<String, Value> {
    travail
        .get("parameters")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// Une valeur comme la carte l'écrit.
fn dite(valeur: &Value) -> String {
    match valeur {
        Value::Bool(true) => "oui".into(),
        Value::Bool(false) => "non".into(),
        Value::String(texte) => noms::nom_du_choix(texte).unwrap_or(texte).to_string(),
        Value::Null | Value::Number(_) | Value::Array(_) | Value::Object(_) => {
            valeur::dit(Some(valeur)).replacen('.', ",", 1)
        }
    }
}

impl Createur {
    /// Le travail de `workflow` avec ce que l'utilisateur avait changé sur la carte (`changes`) ; `voulue` : la taille qu'il
    /// avait choisie.
    pub(super) async fn avec_les_choix_gardes(
        &self,
        workflow: &Workflow,
        arguments: &Value,
        options: &Options,
        travail: Value,
        changes: &Map<String, Value>,
        voulue: Option<Taille>,
    ) -> Gardes {
        let nom = workflow.nom();
        let familles = self.monde().familles();
        let fiche = familles.manifestes.get(workflow.pipeline());
        let mut gardes = Gardes {
            travail,
            changes: Map::new(),
            notes: Vec::new(),
        };
        if let Some(voulue) = voulue {
            self.garder_la_taille(workflow, arguments, options, &mut gardes, voulue)
                .await;
        }
        for (cle, valeur) in changes {
            if matches!(cle.as_str(), "width" | "height") || REPRIS_A_PART.contains(&cle.as_str()) {
                continue;
            }
            let sienne = parametres(&gardes.travail).get(cle).cloned();
            if sienne.as_ref() == Some(valeur) {
                continue;
            }
            if sienne.is_some()
                && COMMUNS.contains(&cle.as_str())
                && self
                    .essayer(workflow, arguments, options, &mut gardes, &[(cle, valeur.clone())])
                    .await
            {
                continue;
            }
            if cle == "scale" {
                let facteur = sienne.or_else(|| self.facteur_fixe(workflow));
                if let Some(facteur) = facteur.filter(|facteur| facteur.as_f64() != valeur.as_f64()) {
                    gardes.notes.push(format!(
                        "Agrandissement : × {} → × {}, ce que fait {nom}.",
                        dite(valeur),
                        dite(&facteur)
                    ));
                }
                continue;
            }
            // Sans le son, avec un modèle qui n'en fait pas : c'est ce qui était voulu.
            if cle == "audio" && sienne.is_none() && *valeur == json!(false) {
                continue;
            }
            gardes.notes.push(format!(
                "{} : {} n’est pas repris, {nom} a son propre réglage.",
                noms::nom_dans(fiche.and_then(|f| f.get("parameters")?.get(cle)?.as_object()), cle),
                dite(valeur)
            ));
        }
        gardes
    }

    /// La taille choisie, sinon la plus proche du même format que ce modèle sait faire, et cela se dit.
    async fn garder_la_taille(
        &self,
        workflow: &Workflow,
        arguments: &Value,
        options: &Options,
        gardes: &mut Gardes,
        voulue: Taille,
    ) {
        let faite = |gardes: &Gardes| {
            let siens = parametres(&gardes.travail);
            let cote = |cle: &str| valeur::entier(siens.get(cle));
            Some(Taille {
                largeur: cote("width")?,
                hauteur: cote("height")?,
            })
        };
        let cotes = |taille: Taille| [("width", json!(taille.largeur)), ("height", json!(taille.hauteur))];
        if faite(gardes) == Some(voulue) || self.essayer(workflow, arguments, options, gardes, &cotes(voulue)).await {
            return;
        }
        let nom = workflow.nom();
        let siens = parametres(&gardes.travail);
        let reglages =
            reglages_modifiables(workflow, &siens, false, None, &self.monde().familles()).unwrap_or_default();
        let borne = |cle: &str| {
            reglages
                .iter()
                .find(|r| r.get("key").and_then(Value::as_str) == Some(cle) && !r.contains_key("locked"))
                .cloned()
                .map(Value::Object)
        };
        if let (Some(largeur), Some(hauteur)) = (borne("width"), borne("height"))
            && let Some(format) = format_le_plus_proche(voulue.largeur as f64, voulue.hauteur as f64)
        {
            let familles = self.monde().familles();
            let a_lui = familles
                .manifestes
                .get(workflow.pipeline())
                .and_then(|m| m.get("sizes"));
            let possibles = tailles_pour(format, Some(&largeur), Some(&hauteur), a_lui);
            if let Some(proche) = taille_la_plus_proche(&possibles, (voulue.largeur * voulue.hauteur) as f64)
                && faite(gardes) != Some(proche)
            {
                self.essayer(workflow, arguments, options, gardes, &cotes(proche)).await;
            }
        }
        gardes.notes.push(match faite(gardes) {
            Some(faite) => format!(
                "Taille : {} → {}, la plus proche que {nom} permet.",
                tailles::mot(voulue),
                tailles::mot(faite)
            ),
            None => format!(
                "Taille : {} n’est pas reprise, {nom} choisit la sienne.",
                tailles::mot(voulue)
            ),
        });
    }

    /// Le même travail avec ces réglages de plus ; faux : le modèle ne les prend pas, rien n'a changé.
    async fn essayer(
        &self,
        workflow: &Workflow,
        arguments: &Value,
        options: &Options,
        gardes: &mut Gardes,
        plus: &[(&str, Value)],
    ) -> bool {
        let mut changes = gardes.changes.clone();
        for (cle, valeur) in plus {
            changes.insert((*cle).to_string(), valeur.clone());
        }
        let options = Options {
            changes: changes.clone(),
            ..options.clone()
        };
        match self
            .monde()
            .preparer(workflow.clone(), arguments.clone(), options)
            .await
        {
            Ok(travail) => {
                (gardes.travail, gardes.changes) = (travail, changes);
                true
            }
            Err(_) => false,
        }
    }

    /// De combien un modèle agrandit, quand cela ne se règle pas.
    fn facteur_fixe(&self, workflow: &Workflow) -> Option<Value> {
        let familles = self.monde().familles();
        let catalogue = Catalogue {
            workflows: &[],
            familles: &familles,
        };
        catalogue
            .agrandissement(&workflow.clone().en_valeur())
            .map(|facteur| json!(facteur))
    }

    /// Les LoRA d'une proposition dont le modèle change (`(LoRA, gardés pour lui, introuvables)`) : ceux que l'utilisateur a
    /// choisis suivent dans la même famille ; ailleurs ils ne vont pas, et cela se dit. Sinon, ceux gardés pour le nouveau.
    pub(super) async fn loras_de_l_autre_modele(
        &self,
        proposition: &Proposition,
        avant: &Workflow,
        choisi: &Workflow,
        suite: bool,
        notes: &mut Vec<String>,
    ) -> Result<(Vec<Value>, bool, Vec<Value>), axolithe_core::Probleme> {
        let familles = self.monde().familles();
        let prend = crate::styles::prend_les_styles(&familles, choisi.pipeline());
        let change = |cle: &str| proposition.modifs.iter().any(|modif| modif.get(cle).is_some());
        let siens = !proposition.styles_gardes && (!proposition.styles.is_empty() || change("styles"));
        if change("loras") && proposition.arguments.contains_key("loras") {
            notes.push(format!(
                "LoRA de {} : vos réglages ne sont pas repris, {} a les siens.",
                avant.nom(),
                choisi.nom()
            ));
        }
        if siens && prend && avant.pipeline() == choisi.pipeline() {
            return Ok((proposition.styles.clone(), false, Vec::new()));
        }
        if siens && !proposition.styles.is_empty() {
            notes.push(crate::styles::note_des_styles_laisses(avant.nom(), &proposition.styles));
        }
        if !(proposition.gardes && !suite && prend) {
            return Ok((Vec::new(), false, Vec::new()));
        }
        let (styles, manquants) = self.styles_gardes(choisi.id()).await?;
        let gardes = !styles.is_empty();
        Ok((styles, gardes, manquants))
    }
}
