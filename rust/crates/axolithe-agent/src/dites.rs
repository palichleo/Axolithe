//! Ce qu'Axolithe dit au modèle à côté des mots de l'utilisateur (ses prises, son écran, ses dossiers, une copie de ce qui vient
//! d'être créé), gardé tel quel avec le message où il l'a lu. Au message suivant, seul ce qui a changé se dit : le début de la
//! demande reste le même, et le moteur n'a que la suite à lire.
//!
//! En mémoire vive, par conversation et par modèle (`compaction::suivi`) : ce que le moteur a lu ne vit pas plus longtemps. Après
//! un allègement, une fermeture ou un autre modèle, tout est relu de toute façon : le dernier message redit tout, une fois.

use serde_json::{Value, json};

use crate::compaction::estimation::{self, OCTETS_PAR_JETON};
use crate::compaction::rythme::empreinte;
use crate::valeur::{liste, role_est};

/// Une ligne à dire avec un message ; vide, il n'y a rien à dire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ligne {
    dit: String,
    /// Ce qui vaut jusqu'à la ligne suivante de la même sorte : comment dire qu'il n'y en a plus. Rien : pour ce message seul.
    plus_rien: Option<&'static str>,
    /// Dit à sa suite quand elle en remplace une : la liste d'avant est encore plus haut, et un modèle additionnait les deux.
    remplace: &'static str,
    /// Le message en parle : elle se redit près de lui, même inchangée.
    nommee: bool,
}

impl Ligne {
    pub fn de_ce_message(dit: String) -> Ligne {
        Ligne {
            dit,
            plus_rien: None,
            remplace: "",
            nommee: false,
        }
    }

    pub fn qui_dure(dit: String, plus_rien: &'static str) -> Ligne {
        Ligne {
            plus_rien: Some(plus_rien),
            ..Ligne::de_ce_message(dit)
        }
    }

    /// Une liste qui dure : `remplace`, ce qu'elle dit de celle d'avant ; `nommee`, le message parle de ce qu'elle liste.
    pub fn liste(dit: String, plus_rien: &'static str, remplace: &'static str, nommee: bool) -> Ligne {
        Ligne {
            remplace,
            nommee,
            ..Ligne::qui_dure(dit, plus_rien)
        }
    }
}

/// Ce qui a été dit avec un message.
#[derive(Debug, Clone, PartialEq)]
struct Note {
    /// Ce message, compté parmi ceux de l'utilisateur, et son empreinte : modifié, il n'a plus cette note.
    rang: usize,
    empreinte: u64,
    /// Les messages posés juste avant lui, et le texte posé à sa fin.
    avant: Vec<Value>,
    apres: String,
    /// Les lignes qui durent, par leur `plus_rien`.
    durent: Vec<(&'static str, String)>,
}

/// Ce qui a été dit dans une conversation, dans l'ordre.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dites {
    notes: Vec<Note>,
    /// Les résultats de création d'avant ce message sont partis sans ce qui ne servait qu'à y répondre.
    debut: Option<usize>,
    /// Les outils qu'un message a fait offrir.
    outils: Vec<&'static str>,
}

impl Dites {
    /// Ne garde que ce que `messages` porte encore, `ecrits` étant la place de ceux de l'utilisateur. Le dernier, si sa réponse
    /// n'a pas commencé, sera redit : « Régénérer » lui montre ce qui est vrai maintenant. Un modèle qui ne voit plus les images
    /// (`vision`) n'en relit aucune.
    pub fn garder(&mut self, messages: &[Value], ecrits: &[usize], vision: bool) {
        let image = |message: &Value| liste(Some(message), "content").iter().any(|p| p["type"] == "image_url");
        if !vision && self.notes.iter().any(|note| note.avant.iter().any(image)) {
            self.oublier();
        }
        let la = |note: &&Note| {
            ecrits
                .get(note.rang)
                .is_some_and(|ou| ou + 1 < messages.len() && empreinte(&messages[*ou]) == note.empreinte)
        };
        let gardees = self.notes.iter().take_while(la).count();
        self.notes.truncate(gardees);
        let dernier = messages
            .iter()
            .rposition(|message| role_est(message, "user"))
            .unwrap_or(0);
        self.debut = Some(self.debut.map_or(dernier, |debut| debut.min(dernier)));
    }

    /// Le modèle a déjà lu un message d'avant celui-ci, et rien ne l'a fait tout relire depuis.
    pub fn suivie(&self) -> bool {
        !self.notes.is_empty()
    }

    /// Les résultats d'avant ce rang n'ont plus que l'essentiel (`formulation::resultats_locaux`).
    pub fn debut(&self) -> usize {
        self.debut.unwrap_or(0)
    }

    /// L'outil `nom` est-il offert, `maintenant` ou depuis un message d'avant ? Le retirer ferait tout relire une fois de plus.
    pub fn offre(&mut self, nom: &'static str, maintenant: bool) -> bool {
        let deja = self.outils.contains(&nom);
        self.outils.extend((maintenant && !deja).then_some(nom));
        maintenant || deja
    }

    /// Dit avec le dernier message de `ecrits` ce que `lignes` a de neuf, après `montre`, s'il n'a pas déjà sa note. `bloc` : ce qui
    /// entoure les lignes dans un message à part, juste avant lui ; rien : elles vont à sa fin.
    pub fn dire(
        &mut self,
        messages: &[Value],
        ecrits: &[usize],
        montre: Option<Value>,
        lignes: Vec<Ligne>,
        bloc: Option<&dyn Fn(&str) -> String>,
    ) {
        let Some((rang, ou)) = ecrits.iter().enumerate().next_back() else {
            return;
        };
        if self.notes.last().is_some_and(|note| note.rang == rang) {
            return;
        }
        let (mut dit, mut durent) = (Vec::new(), Vec::new());
        for ligne in lignes {
            let Some(plus_rien) = ligne.plus_rien else {
                dit.extend(Some(ligne.dit).filter(|dit| !dit.is_empty()));
                continue;
            };
            let mut dites = self.notes.iter().rev().flat_map(|note| &note.durent);
            let su = dites.find(|(sorte, _)| *sorte == plus_rien).map_or("", |(_, dit)| dit);
            let vide = ligne.dit.is_empty();
            if su != ligne.dit {
                let remplace = if su.is_empty() { "" } else { ligne.remplace };
                dit.push(if vide {
                    plus_rien.into()
                } else {
                    format!("{}{remplace}", ligne.dit)
                });
                durent.push((plus_rien, ligne.dit));
            } else if ligne.nommee && !vide {
                dit.push(ligne.dit);
            }
        }
        let mut avant: Vec<Value> = montre.into_iter().collect();
        let mut apres = String::new();
        match bloc {
            Some(bloc) if !dit.is_empty() => avant.push(json!({"role": "user", "content": bloc(&dit.join("\n"))})),
            Some(_) => {}
            None => apres = dit.concat(),
        }
        self.notes.push(Note {
            rang,
            empreinte: empreinte(&messages[*ou]),
            avant,
            apres,
            durent,
        });
    }

    /// Pose chaque note à sa place dans `messages`.
    pub fn poser(&self, messages: &mut Vec<Value>, ecrits: &[usize]) {
        for note in self.notes.iter().rev() {
            let Some(ou) = ecrits.get(note.rang).copied() else {
                continue;
            };
            if !note.apres.is_empty() {
                match &mut messages[ou]["content"] {
                    Value::String(texte) => texte.push_str(&note.apres),
                    Value::Array(parties) => {
                        let texte = note.apres.trim_start_matches(axolithe_store::js::espace);
                        parties.push(json!({"type": "text", "text": texte}));
                    }
                    Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => {}
                }
            }
            messages.splice(ou..ou, note.avant.iter().cloned());
        }
    }

    /// Ce que tout cela prend, en jetons estimés.
    pub fn poids(&self) -> u64 {
        let texte = |note: &Note| (note.apres.len() as u64).div_ceil(OCTETS_PAR_JETON);
        self.notes
            .iter()
            .map(|note| estimation::messages(&note.avant) + texte(note))
            .sum()
    }

    /// Le modèle va tout relire : tout repart à neuf. Vrai si la demande en devient plus petite.
    pub fn oublier(&mut self) -> bool {
        std::mem::take(self).poids() > 0
    }
}

#[cfg(test)]
mod essais;
