//! Le contrôle demandé une fois à un modèle de cet ordinateur qui finit sa réponse après avoir changé un fichier sans rien
//! lancer depuis : un petit modèle dit « c'est fait » sans avoir essayé. Sa réponse est gardée telle quelle ; ce qu'il
//! fait ensuite sans rien essayer ne laisse rien. Les faits sont notés quand les appels se font, jamais relus dans la
//! conversation. Les sortes de fichiers qui ne se lancent pas s'apprennent (`sortes`).

mod sortes;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Conduite;
use crate::evenement::EvenementTour;
use crate::passage;
use axolithe_outils::{Rendu, Sortie, apercu, commande, plan, sous_agent};
use axolithe_store::etapes::Genre;
use sortes::{Fait, Sortes};

/// Ce qu'un tour sait pour ce contrôle ; gardé avec lui : une question, un arrêt du serveur ne l'oublient pas.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Controle {
    /// Les fichiers changés depuis le dernier essai.
    changes: Vec<String>,
    /// L'utilisateur a refusé une commande dans ce tour : on n'insiste pas.
    refuse: bool,
    /// Une fois par tour.
    demande: bool,
    /// La note du contrôle en cours : il n'a encore rien essayé, et rien n'en resterait.
    note: Option<String>,
    /// Les mots d'un passage du contrôle qui appelle un outil, tus tant qu'il n'a rien essayé.
    retenus: String,
}

impl Controle {
    pub(crate) fn est_vide(&self) -> bool {
        *self == Controle::default()
    }

    pub(super) fn en_cours(&self) -> bool {
        self.note.is_some()
    }

    /// Un appel fait ; `essaie` : une commande qui ne fait pas que lire. Rend les fichiers changés qu'une telle commande
    /// vient d'essayer.
    fn noter(&mut self, genre: Option<Genre>, sortie: &Sortie, refuse: bool, essaie: bool) -> Vec<String> {
        if refuse {
            self.refuse |= genre == Some(Genre::Commande);
            return Vec::new();
        }
        let outil = sortie.outil.as_str();
        let commande_faite = outil == commande::NOM && matches!(sortie.rendu, Rendu::Commande { .. });
        // Lire, chercher, rater, tenir son plan n'essaient rien ; une commande partie essaie dès qu'elle ne fait pas que lire.
        let rien = if commande_faite {
            !essaie
        } else {
            sortie.echoue || matches!(genre, Some(Genre::Lit | Genre::Cherche)) || outil == plan::NOM
        };
        if rien {
            return Vec::new();
        }
        self.lance();
        // Finie ou encore en marche, réussie ou non.
        if commande_faite {
            return std::mem::take(&mut self.changes);
        }
        if ["write", "edit"].contains(&outil) && matches!(sortie.rendu, Rendu::Ecriture { .. }) {
            // (Un rangement n'est pas un changement à essayer.)
            if !self.changes.contains(&sortie.detail) {
                self.changes.push(sortie.detail.clone());
            }
        } else if outil == apercu::NOM || outil == sous_agent::NOM {
            self.changes.clear();
        }
        Vec::new()
    }

    /// Il a lancé ou changé quelque chose : tout ce que fait le contrôle reste.
    pub(super) fn lance(&mut self) {
        self.note = None;
    }

    /// La note à dire au modèle, quand le contrôle est à demander ; il est alors demandé.
    fn demander(&mut self, sortes: &Sortes) -> Option<String> {
        if self.demande || self.refuse || !sortes.a_controler(&self.changes) {
            return None;
        }
        self.demande = true;
        self.note = Some(format!(
            "You changed {} and nothing has been run since. Check now that it works: run the project's own tests if it has some, otherwise run a short check of your own, and read what it shows. If there is nothing to run, answer with one word.",
            self.changes.join(", ")
        ));
        self.note.clone()
    }
}

impl Conduite {
    /// Le fait d'un appel, quand il vient d'être fait.
    pub(super) async fn noter_pour_le_controle(
        &self,
        genre: Option<Genre>,
        sortie: &Sortie,
        refuse: bool,
        essaie: bool,
    ) {
        let (mut essayes, mut mots) = (Vec::new(), String::new());
        self.changer(|d| {
            essayes = d.controle.noter(genre, sortie, refuse, essaie);
            if !d.controle.en_cours() {
                mots = std::mem::take(&mut d.controle.retenus);
            }
        });
        // Ce qu'il écrivait avant d'essayer se montre maintenant.
        if !mots.is_empty() {
            self.publier(EvenementTour::Texte { texte: mots });
        }
        sortes::apprendre(&self.services.base, essayes, Fait::SeLance).await;
    }

    /// Cette réponse sans appel, d'un modèle de cet ordinateur, demande-t-elle le contrôle ? Vrai : la note est prête pour
    /// le passage suivant.
    pub(super) async fn demander_le_controle(&mut self, sortie: &passage::Sortie) -> bool {
        let finie = !sortie.coupe && sortie.fin != "length" && !sortie.texte.trim().is_empty();
        let offerte = self.donnees().compteurs.outils
            && self
                .agent
                .as_ref()
                .is_some_and(|boite| boite.trouver(commande::NOM).is_some());
        // Ce que vous venez d'écrire passe avant : il aura sa propre réponse.
        if !finie || !offerte || self.famille.is_some() || self.un_message_attend().await {
            return false;
        }
        let sortes = sortes::lire(&self.services.base).await;
        let mut note = None;
        self.changer(|d| note = d.controle.demander(&sortes));
        note.map(|note| self.manques.dire(note)).is_some()
    }

    /// Le contrôle appelle un outil : ce qu'il a lu rejoint la conversation, jamais montré, et ses mots attendent qu'il
    /// essaie quelque chose.
    pub(super) fn garder_la_note(&mut self, mots: &str) {
        let Some(note) = self.donnees().controle.note else {
            return;
        };
        if !self.messages.iter().any(|message| est_la_note(message, &note)) {
            self.messages
                .push(serde_json::json!({"role": "user", "internal": true, "content": note}));
        }
        self.changer(|d| d.controle.retenus = mots.to_string());
    }

    /// Le contrôle n'a rien essayé : rien n'en reste dans la conversation gardée, ni ses appels ni ses étapes. La page garde
    /// ce qu'elle a montré : rien n'y bouge.
    pub(super) fn effacer_le_controle(&mut self) {
        let Some(note) = self.donnees().controle.note else {
            return;
        };
        if let Some(rang) = self.messages.iter().rposition(|message| est_la_note(message, &note)) {
            self.messages.truncate(rang);
        }
        self.carnet.passer(self.donnees().etapes.len());
        self.changer(|d| {
            d.controle.lance();
            d.controle.retenus.clear();
        });
    }

    /// Le contrôle a fini de lui-même sans rien essayer : les sortes de ses fichiers le comptent.
    pub(super) async fn rien_a_lancer(&self) {
        let controle = self.donnees().controle;
        if !controle.refuse {
            sortes::apprendre(&self.services.base, controle.changes, Fait::RienALancer).await;
        }
    }
}

fn est_la_note(message: &Value, note: &str) -> bool {
    message["internal"] == true && message["content"] == note
}

#[cfg(test)]
mod essais {
    use super::*;
    use axolithe_outils::FinDeCommande;

    fn fait(outil: &str, rendu: Rendu, echoue: bool) -> Sortie {
        Sortie {
            outil: outil.into(),
            detail: "a.txt".into(),
            rendu,
            echoue,
        }
    }

    /// Ce qui vaut un essai vide la liste ; un rangement, une écriture ratée ne la remplissent pas.
    #[test]
    fn les_faits_qui_changent_et_ceux_qui_essaient() {
        let ecriture = || Rendu::Ecriture {
            texte: String::new(),
            lignes: None,
        };
        let commande = |fin| Rendu::Commande {
            texte: String::new(),
            fin,
        };
        let mut controle = Controle::default();
        for (outil, echoue) in [("move", false), ("write", true)] {
            controle.noter(Some(Genre::Ecrit), &fait(outil, ecriture(), echoue), false, false);
        }
        assert!(controle.changes.is_empty());
        for essai in [
            fait("shell", commande(FinDeCommande::Continue(1)), false),
            fait("shell", commande(FinDeCommande::Code(Some(1))), true),
            fait(apercu::NOM, Rendu::Texte(String::new()), false),
            fait(sous_agent::NOM, Rendu::Texte(String::new()), false),
        ] {
            for _ in 0..2 {
                controle.noter(Some(Genre::Ecrit), &fait("edit", ecriture(), false), false, false);
            }
            assert_eq!(controle.changes, ["a.txt"]);
            controle.noter(None, &essai, false, essai.outil == "shell");
            assert!(controle.changes.is_empty(), "{essai:?}");
        }
    }
}
