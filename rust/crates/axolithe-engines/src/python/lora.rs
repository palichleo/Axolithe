//! Un LoRA publié pour un LLM, préparé en GGUF par le convertisseur de llama.cpp (runner/lora_to_gguf.py) : une commande à part,
//! au processeur, la carte laissée à qui la tient, le réseau fermé.

use std::ffi::{OsStr, OsString};

use axolithe_core::{Annulation, Code, Probleme};
use axolithe_models::loras_llm::description::Descriptions;
use axolithe_models::loras_llm::{Base, Chantier, Livre};
use serde_json::Value;

use super::service::MoteurPython;

/// Ce qu'il en est, quand rien n'a raté.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prepare {
    /// Le GGUF est dans son chantier.
    Ecrit,
    /// Aucun de ces dossiers ne décrit le modèle choisi.
    SansDescription,
    /// Il est fait pour cette autre architecture.
    PourUnAutre(String),
    /// Il corrige cette partie, que llama.cpp laisserait telle quelle.
    APart(String),
}

impl MoteurPython {
    /// Écrit dans son `chantier` le GGUF de `livre`, pour le modèle que `base` décrit.
    pub async fn preparer_un_lora(
        &self,
        livre: &Livre,
        chantier: &Chantier,
        base: &Base,
        descriptions: &Descriptions,
        annulation: Annulation,
    ) -> Result<Prepare, Probleme> {
        let (reglages, modele) = (livre.reglages(), base.dite().to_string());
        let mut arguments: Vec<OsString> = [&livre.poids, &reglages, &chantier.passage]
            .into_iter()
            .map(OsString::from)
            .collect();
        for (option, valeur) in [
            ("--model", &modele),
            ("--print", &chantier.preuve),
            ("--source", &chantier.source),
        ] {
            arguments.extend([option.into(), valeur.into()]);
        }
        for (option, dossiers) in [("--own", &descriptions.siennes), ("--base", &descriptions.autres)] {
            for dossier in dossiers {
                arguments.extend([option.into(), dossier.into()]);
            }
        }
        let dits: Vec<&OsStr> = arguments.iter().map(OsString::as_os_str).collect();
        let rate = |dit: &str| {
            Probleme::new(Code::LlmLoraPasPrepare)
                .avec("nom", &livre.nom)
                .avec("dit", dit.trim_end_matches('.'))
        };
        let sortie = self
            .a_part("runner.lora_to_gguf", &dits, Code::LlmLoraSansMoteur, annulation)
            .await
            .map_err(|probleme| {
                if probleme.code != Code::PythonDit {
                    return probleme;
                }
                // (Coupé avant sa phrase, il laisse une trace de Python : sa dernière ligne dit ce qui manque.)
                let dit = probleme.texte();
                rate(dit.lines().last().unwrap_or_default()).cause(dit)
            })?;
        let dit: Value =
            serde_json::from_str(sortie.sortie.lines().last().unwrap_or_default()).map_err(Probleme::interne)?;
        let mot = |cle: &str| dit.get(cle).and_then(Value::as_str).map(str::to_string);
        Ok(match (mot("other"), mot("left"), mot("base")) {
            (Some(autre), ..) => Prepare::PourUnAutre(autre),
            (_, Some(partie), _) => Prepare::APart(partie),
            (.., Some(_)) => Prepare::Ecrit,
            (.., None) => Prepare::SansDescription,
        })
    }
}
