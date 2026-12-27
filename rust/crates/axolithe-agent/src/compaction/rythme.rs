//! Le rythme de l'allègement, choisi d'après ce que fait le moteur de cette machine, mesuré à chaque passage.
//!
//! - Par lots (le défaut) : le moteur reprend son cache, le début de la demande n'est pas relu ; rien ne bouge tant
//!   que la demande tient sous le seuil, puisque toucher au début ferait tout relire.
//! - Continu : deux passages de suite où le moteur a presque tout relu alors qu'Axolithe n'avait fait qu'ajouter à la
//!   fin (certains modèles hybrides, certaines versions de llama.cpp) ; retoucher le début ne coûte alors rien de
//!   plus, et le niveau 1 (ce qui ne perd rien) est appliqué à chaque passage : un contexte plus court accélère
//!   chaque tour. Les autres niveaux ne changent pas.
//!
//! Seuls comptent les passages où le début est inchangé. Sans mesure (un service qui ne dit rien), par lots. Le
//! rythme revient par lots dès que le cache est repris.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use serde_json::{Value, json};

use crate::corps::NIVEAU;

/// Une part reprise du cache sous ce rapport de l'entrée (un dixième) : le moteur a presque tout relu. Une part relue au-dessus de ce
/// rapport de ce qu'il avait déjà lu : le journal dit pourquoi.
const RELU: u64 = 10;
/// Les passages de suite où tout est relu avant de passer au rythme continu.
const DE_SUITE: u32 = 2;
/// Ce qui précède la conversation dans les empreintes d'une demande, dans l'ordre.
const DEBUT: [&str; 3] = ["la réflexion demandée", "les outils", "les consignes"];

fn presque_tout_relu(entree: u64, repris: u64) -> bool {
    repris * RELU < entree
}

/// Le rythme d'une conversation pour un modèle.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rythme {
    relus_de_suite: u32,
    continu: bool,
}

impl Rythme {
    /// Un passage fait : `ajout_seul`, Axolithe n'a fait qu'ajouter à la fin de la demande d'avant ; `entree` et
    /// `repris`, ce que le moteur dit de sa lecture.
    pub fn passage(&mut self, ajout_seul: bool, entree: Option<u64>, repris: Option<u64>) {
        let (Some(entree), Some(repris)) = (entree, repris) else {
            return;
        };
        if !ajout_seul || entree == 0 {
            return;
        }
        if presque_tout_relu(entree, repris) {
            self.relus_de_suite += 1;
            self.continu |= self.relus_de_suite >= DE_SUITE;
        } else {
            self.relus_de_suite = 0;
            self.continu = false;
        }
    }

    /// Le niveau 1 est-il appliqué à chaque passage ?
    pub fn continu(&self) -> bool {
        self.continu
    }
}

pub(crate) fn empreinte(valeur: &Value) -> u64 {
    let mut hacheur = DefaultHasher::new();
    valeur.to_string().hash(&mut hacheur);
    hacheur.finish()
}

/// L'empreinte de chaque partie d'une demande, dans l'ordre : la réflexion demandée (certains gabarits l'écrivent au
/// début), ses définitions d'outils, puis chaque message, les consignes en tête (`DEBUT`).
pub fn empreintes(charge: &Value) -> Vec<u64> {
    let reglee = |cle| charge.get(cle).unwrap_or(&Value::Null);
    let reflexion = json!([reglee(NIVEAU), reglee("chat_template_kwargs")]);
    let mut toutes = vec![empreinte(&reflexion), empreinte(reglee("tools"))];
    toutes.extend(
        charge
            .get("messages")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(empreinte),
    );
    toutes
}

/// Les outils d'une demande, chacun par son nom et son empreinte.
pub fn outils(charge: &Value) -> Vec<(String, u64)> {
    let outils = charge.get("tools").and_then(Value::as_array).into_iter().flatten();
    let nom = |outil: &Value| outil["function"]["name"].as_str().unwrap_or_default().to_string();
    outils.map(|outil| (nom(outil), empreinte(outil))).collect()
}

/// Ce qui a changé de la liste d'outils d'`avant`, pour le journal : des noms, jamais ce qu'ils disent. Vide : rien.
pub fn outils_changes(avant: &[(String, u64)], apres: &[(String, u64)]) -> String {
    let nommes = |quoi: &str, ici: &[(String, u64)], change: &dyn Fn(&(String, u64)) -> bool| {
        let noms: Vec<&str> = ici.iter().filter(|o| change(o)).map(|(nom, _)| nom.as_str()).collect();
        (!noms.is_empty()).then(|| format!("{quoi} : {}", noms.join(", ")))
    };
    let dans = |liste: &[(String, u64)], nom: &str| liste.iter().find(|(sien, _)| sien == nom).map(|(_, e)| *e);
    let dits = [
        nommes("ajoutés", apres, &|(nom, _)| dans(avant, nom).is_none()),
        nommes("retirés", avant, &|(nom, _)| dans(apres, nom).is_none()),
        nommes("dits autrement", apres, &|(nom, e)| {
            dans(avant, nom).is_some_and(|a| a != *e)
        }),
    ];
    dits.into_iter().flatten().collect::<Vec<_>>().join(" ; ")
}

/// La demande `apres` ne fait-elle qu'ajouter à la fin de `avant` (le début inchangé, la réflexion demandée à part) ?
pub fn ajout_seul(avant: &[u64], apres: &[u64]) -> bool {
    !avant.is_empty() && apres.len() >= avant.len() && apres[1..avant.len()] == avant[1..]
}

/// Le moteur a presque tout relu d'une conversation qui continuait : ce qui a changé depuis la demande d'`avant`, pour le
/// journal. Des parties et un rang, jamais un mot de leur contenu.
pub fn cause_d_une_relecture(avant: &[u64], apres: &[u64], lus: Option<u64>, repris: Option<u64>) -> Option<String> {
    let lus = lus?;
    if avant.is_empty() || lus.saturating_sub(repris?) * RELU <= lus {
        return None;
    }
    let change = |rang: &usize| avant.get(*rang) != apres.get(*rang);
    let mut parties: Vec<String> = (0..DEBUT.len()).filter(change).map(|rang| DEBUT[rang].into()).collect();
    if let Some(rang) = (DEBUT.len()..avant.len()).find(change) {
        let messages = apres.len().saturating_sub(DEBUT.len());
        parties.push(format!(
            "la conversation dès le message {} sur {messages}",
            rang + 1 - DEBUT.len()
        ));
    }
    if parties.is_empty() {
        parties.push("rien".into());
    }
    Some(parties.join(", "))
}

#[cfg(test)]
mod essais;
