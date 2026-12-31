//! Avec quoi une création se fait, quand personne ne l'a dit : une seule règle, pour le chat, le Studio, la Bobine et « Qui fait
//! quoi ? ». Aucun modèle n'y est nommé ; ce qui les départage est dans leur fiche (`usages`, `model.license.kind`).
//!
//! 1. celui que l'utilisateur nomme, puis celui qu'il a choisi pour cet usage, quand il est là ;
//! 2. un modèle qui est là, ou libre : un absent dont la licence a des conditions ne passe qu'après tous les autres ;
//! 3. une suite reste au modèle qui a fait la vidéo ;
//! 4. celui qui prend toute la demande ;
//! 5. celui qui est déjà là ;
//! 6. le meilleur rang pour cet usage.

use std::cmp::Ordering;

use serde_json::{Value, json};

use crate::usages::Usage;
use crate::valeur::{champ, contient, texte, vaut, vrai};

/// Où est un modèle : absent, là sans que son moteur soit prêt, ou prêt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    Absent,
    SansMoteur,
    Pret,
}

/// Ce qui départage un modèle des autres pour une demande.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidat {
    pub nomme: bool,
    /// Choisi par l'utilisateur pour cet usage (`choix`).
    pub prefere: bool,
    pub place: Place,
    pub libre: bool,
    /// Il a fait la prise que la demande continue : 2 le même workflow, 1 la même famille.
    pub suite: i64,
    /// Il prend toute la demande.
    pub entier: bool,
    /// Combien des entrées données il prend.
    pub prises: usize,
    /// Les entrées gardent le rôle où elles ont été données.
    pub telles: bool,
    pub rang: [f64; 2],
    /// Les entrées qu'il pourrait prendre et que la demande ne donne pas.
    pub vides: usize,
    /// Livré avec Axolithe, pas fait par l'utilisateur.
    pub livre: bool,
}

impl Candidat {
    /// `workflow`, avec la `fiche` de sa famille ; sans usage, les rangs ne comptent pas.
    pub fn nouveau(workflow: &Value, fiche: Option<&Value>, usage: Option<&Usage>) -> Candidat {
        Candidat::lu(workflow, Some(&dit_par_la_fiche(fiche)), usage)
    }

    /// Une entrée de la table des modèles (`table::entrees_locales`), qui porte ce que sa fiche dit (`rule`).
    pub fn de_l_entree(entree: &Value, usage: Option<&Usage>) -> Candidat {
        Candidat::lu(entree, champ(Some(entree), "rule"), usage)
    }

    /// Un modèle de la Bobine (`Catalogue::modeles_video`), pour un usage du verbe de cet usage.
    pub fn d_une_famille(modele: &Value, usage: &Usage) -> Candidat {
        let sien = champ(Some(modele), &usage.verb).filter(|v| v.is_object() && !vrai(champ(Some(v), "unavailable")));
        let la = json!({ "ready": sien.is_some_and(|v| !vrai(champ(Some(v), "missing"))) });
        Candidat::lu(&la, champ(Some(modele), "rule"), Some(usage))
    }

    /// `modele` : ce qui dit s'il est là (`ready`) ; `dit` : ce que la règle lit de sa fiche (`dit_par_la_fiche`).
    pub fn lu(modele: &Value, dit: Option<&Value>, usage: Option<&Usage>) -> Candidat {
        let usages = champ(dit, "usages");
        let place = if champ(Some(modele), "ready") != Some(&Value::Bool(false)) {
            Place::Pret
        } else if vaut(Some(modele), "unavailableKind", "engine") || vrai(champ(dit, "engine")) {
            Place::SansMoteur
        } else {
            Place::Absent
        };
        Candidat {
            nomme: false,
            prefere: usage.is_some_and(|usage| contient(champ(dit, "preferred"), &usage.id)),
            place,
            libre: champ(dit, "open") == Some(&Value::Bool(true)),
            suite: 0,
            entier: true,
            prises: 0,
            telles: true,
            rang: usage.map_or([f64::NEG_INFINITY; 2], |usage| usage.rang(usages)),
            vides: 0,
            livre: champ(Some(modele), "builtin") == Some(&Value::Bool(true)),
        }
    }

    /// Ses fichiers sont sur cet ordinateur.
    pub fn la(&self) -> bool {
        self.place > Place::Absent
    }

    /// Axolithe le prend de lui-même : il est là, ou il est libre.
    pub fn proposable(&self) -> bool {
        self.la() || self.libre
    }

    fn cle(&self) -> [f64; 12] {
        let oui = |vrai: bool| f64::from(u8::from(vrai));
        [
            oui(self.nomme),
            oui(self.prefere && self.la()),
            oui(self.proposable()),
            if self.la() { self.suite as f64 } else { 0.0 },
            oui(self.entier),
            f64::from(self.place as u8),
            self.prises as f64,
            oui(self.telles),
            self.rang[0],
            self.rang[1],
            -(self.vides as f64),
            oui(self.livre),
        ]
    }

    /// `Less` : celui-ci passe devant.
    pub fn comparer(&self, autre: &Candidat) -> Ordering {
        self.cle()
            .iter()
            .zip(autre.cle())
            .map(|(a, b)| b.total_cmp(a))
            .find(|ordre| ordre.is_ne())
            .unwrap_or(Ordering::Equal)
    }
}

/// Ce que la règle lit d'une fiche : ses usages, et si sa licence est libre (`open`, ou `open_except_arms` : libre, sauf pour l'armée
/// et les armes ; `conditions` ne l'est pas). Une fiche qui ne dit pas la sienne n'est pas dite
/// libre : elle ne se propose pas d'elle-même au téléchargement.
pub fn dit_par_la_fiche(fiche: Option<&Value>) -> Value {
    let licence = champ(champ(fiche, "model"), "license");
    json!({
        "open": matches!(texte(licence, "kind"), Some("open" | "open_except_arms")),
        "license": licence,
        "usages": champ(fiche, "usages"),
    })
}
