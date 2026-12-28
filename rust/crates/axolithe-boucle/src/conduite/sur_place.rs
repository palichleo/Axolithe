//! Un tour qui n'avance plus : la même demande au modèle, ou les mêmes appels et les mêmes résultats, encore et encore. Rien ne le
//! disait à l'utilisateur, et chaque réponse d'un service en ligne se paie. Une règle pour tous les cas, par ce qui part et ce qui
//! revient, à l'octet près : ni nom de modèle, ni mot, ni durée.
//!
//! - La même demande, exactement, ne part pas plus de `ENVOIS_MAX` fois de suite : le tour s'arrête et le dit.
//! - `SANS_NEUF_MAX` réponses de suite dont les appels et leurs résultats sont déjà dans ce tour : « Continuer ? », sans attendre la fin
//!   du bloc de réponses (`reponses`). Une réponse qui lit la sortie d'un programme encore en marche n'en est pas : la voir
//!   inchangée apprend quelque chose, et le compte repart.

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};

use serde_json::Value;

use super::Conduite;
use crate::repete;

/// Plus que toutes les reprises voulues d'une même demande : un appel illisible, ou un service qui refuse, se retente trois fois.
const ENVOIS_MAX: u32 = 5;
/// Le même appel est refusé à la troisième fois (`repete`) : au-delà, le modèle a eu de quoi changer, et la question vient bien avant
/// celle du bloc de réponses.
const SANS_NEUF_MAX: u32 = 8;

fn empreinte(valeur: &impl Hash) -> u64 {
    let mut hacheur = DefaultHasher::new();
    valeur.hash(&mut hacheur);
    hacheur.finish()
}

/// La dernière demande partie au modèle, et combien de fois de suite.
#[derive(Default)]
pub struct Envois {
    derniere: u64,
    fois: u32,
}

impl Envois {
    /// `charge` va partir. Faux : elle est déjà partie trop de fois, telle quelle.
    pub fn peut_partir(&mut self, charge: &Value) -> bool {
        let sienne = empreinte(&charge.to_string());
        self.fois = if self.fois > 0 && self.derniere == sienne {
            self.fois + 1
        } else {
            1
        };
        self.derniere = sienne;
        self.fois <= ENVOIS_MAX
    }
}

/// Ce que les réponses du tour ont déjà demandé et reçu.
#[derive(Default)]
pub(super) struct SurPlace {
    vus: HashSet<u64>,
    de_suite: u32,
}

impl SurPlace {
    /// Une réponse et ce que ses appels ont rendu, `neufs`, viennent de rejoindre la conversation. `suit` : ces arguments
    /// visent-ils la sortie d'un programme encore en marche ?
    pub(super) fn noter(&mut self, neufs: &[Value], suit: impl Fn(&str) -> bool) {
        // Un appel refusé n'a rien lu.
        let fait = |id: &Value| {
            let mut rendus = neufs.iter().filter(|message| message["tool_call_id"] == *id);
            rendus.any(|rendu| !rendu["content"].as_str().is_some_and(repete::est_un_refus))
        };
        let mut appels = neufs
            .iter()
            .flat_map(|message| message["tool_calls"].as_array().into_iter().flatten());
        if appels.any(|appel| fait(&appel["id"]) && appel["function"]["arguments"].as_str().is_some_and(&suit)) {
            self.repartir();
            return;
        }
        let mut dits: Vec<String> = Vec::new();
        for message in neufs {
            // Ses mots changent à chaque fois sans que rien n'avance.
            if message["role"] == "assistant" {
                let appels = message["tool_calls"].as_array().into_iter().flatten();
                dits.extend(appels.map(|appel| appel["function"].to_string()));
                continue;
            }
            // Le refus d'un appel répété compte les fois : c'est le même refus.
            dits.push(
                match message["content"].as_str().filter(|dit| repete::est_un_refus(dit)) {
                    Some(_) => String::new(),
                    None => message["content"].to_string(),
                },
            );
        }
        self.de_suite = if self.vus.insert(empreinte(&dits)) {
            0
        } else {
            self.de_suite + 1
        };
    }

    /// Il n'avance plus.
    pub(super) fn tourne(&self) -> bool {
        self.de_suite >= SANS_NEUF_MAX
    }

    /// L'utilisateur a écrit, ou a dit de continuer.
    pub(super) fn repartir(&mut self) {
        self.de_suite = 0;
    }
}

impl Conduite {
    /// La réponse qui commence au message `avant` est faite : qu'a-t-elle appris ?
    pub(super) fn noter_ce_qui_avance(&mut self, avant: usize) {
        let neufs = self.messages.get(avant..).unwrap_or_default();
        let boite = self.agent.as_deref();
        let suit = |arguments: &str| boite.is_some_and(|boite| boite.suit_un_programme(arguments));
        self.sur_place.noter(neufs, suit);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use serde_json::json;

    fn tour(appel: &str, resultat: &str) -> Vec<Value> {
        vec![
            json!({"role": "assistant", "content": resultat.len(), "tool_calls": [{"id": resultat, "function": {"name": "read", "arguments": appel}}]}),
            json!({"role": "tool", "tool_call_id": resultat, "content": resultat}),
        ]
    }

    #[test]
    fn un_resultat_neuf_ou_un_programme_en_marche_font_repartir_le_compte() {
        let marche = |arguments: &str| arguments == "journal";
        let mut sur_place = SurPlace::default();
        // Attendre puis regarder un programme en marche, rien de neuf : autant de fois qu'il faut.
        for rang in 0..40 {
            sur_place.noter(&tour(["attendre", "journal"][rang % 2], "rien"), marche);
            assert!(!sur_place.tourne(), "{rang}");
        }
        for _ in 0..SANS_NEUF_MAX {
            sur_place.noter(&tour("attendre", "rien"), marche);
        }
        assert!(sur_place.tourne());
        // Le même appel qui rend autre chose : quelque chose a changé.
        sur_place.noter(&tour("attendre", "trois lignes"), marche);
        assert!(!sur_place.tourne());
        // Refusé parce que répété, un appel n'a rien lu : il compte, même sur ce programme.
        let mut repete = repete::Repete::default();
        let refus = (0..3).find_map(|_| repete.compter("read", "journal")).unwrap();
        for _ in 0..=SANS_NEUF_MAX {
            sur_place.noter(&tour("journal", &refus), marche);
        }
        assert!(sur_place.tourne());
    }
}
