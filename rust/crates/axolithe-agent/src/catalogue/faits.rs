//! Ce que l'application dit du modèle qu'elle a pris, sans qu'on le demande : un fait des fiches, jamais un conseil. Les phrases sont
//! celles de `notes/juridique/RAPPORT.md` (partie 7), mot pour mot ; la fiche en remplit les trous. Écrites par le modèle de chat,
//! elles deviendraient « je vous recommande ».

use axolithe_core::Code;
use axolithe_core::textes::texte as phrase;
use serde_json::Value;

use super::Catalogue;
use crate::usages::{Usage, usage_du_verbe};
use crate::valeur::{champ, dit, texte, vaut, vrai};

/// Les phrases qui parlent des modèles à conditions : une seule fois par conversation.
const FAITS: [Code; 4] = [
    Code::FaitSansLeSon,
    Code::FaitMieuxClasses,
    Code::AucunModeleLibre,
    Code::AucunModeleLibreUnSeul,
];

/// Une de ces phrases est déjà dans la conversation : ce qui suit son dernier trou s'y lit.
pub fn deja_dit(messages: &[Value]) -> bool {
    FAITS.iter().any(|code| {
        let entiere = phrase(*code, &[]);
        let fin = entiere
            .rsplit('}')
            .next()
            .unwrap_or_default()
            .trim_start_matches([' ', ',', '.'])
            .to_string();
        messages
            .iter()
            .any(|message| dit(champ(Some(message), "content")).contains(&fin))
    })
}

impl Catalogue<'_> {
    /// Les modèles à conditions qui le feraient et ne sont pas sur cet ordinateur.
    fn a_conditions(&self, nom: &str) -> Vec<&Value> {
        self.a_telecharger(nom)
            .into_iter()
            .filter(|w| {
                !self.candidat(w, None).proposable()
                    && vaut(champ(champ(self.famille(w), "model"), "license"), "kind", "conditions")
            })
            .collect()
    }

    /// Le nom de chaque modèle, ses variantes sous le sien ; une fiche qui emprunte le moteur d'une autre (`module`) est ce modèle.
    fn noms_de(&self, workflows: &[&Value]) -> Vec<&str> {
        let mut noms: Vec<&str> = Vec::new();
        for workflow in workflows {
            let fiche = self.famille(workflow);
            let prete = texte(fiche, "module").and_then(|module| self.familles.manifestes.get(module));
            let modele = champ(fiche, "model");
            let nom = texte(modele, "section")
                .or_else(|| texte(champ(prete.or(fiche), "model"), "name"))
                .unwrap_or_default();
            if !nom.is_empty() && !noms.contains(&nom) {
                noms.push(nom);
            }
        }
        noms
    }

    /// Aucun modèle libre ne le fait : `fait` va après « ne ». Rien quand aucun autre ne le fait non plus.
    pub(super) fn aucun_libre(&self, nom: &str, fait: &str) -> Option<String> {
        let autres = self.du_meilleur(self.a_conditions(nom), usage_du_verbe(nom));
        let noms = self.noms_de(&autres);
        let code = if noms.len() == 1 {
            Code::AucunModeleLibreUnSeul
        } else {
            Code::AucunModeleLibre
        };
        (!noms.is_empty()).then(|| phrase(code, &[("fait", fait.to_string()), ("noms", noms.join(", "))]))
    }

    /// Le fait à dire du modèle libre que la règle a pris.
    pub(super) fn fait_a_dire(&self, nom: &str, pris: &Value, usage: Option<&Usage>) -> Option<String> {
        if !self.candidat(pris, None).libre {
            return None;
        }
        let nomme = || ("nom", dit(champ(Some(pris), "name")));
        let muet = vaut(Some(pris), "mediaType", "video") && nom == "create_video" && !self.fait_le_son(pris);
        let fait_le_son = |w: &Value| self.fait_le_son(w);
        let ici_avec_le_son = |w: &Value| vrai(champ(Some(w), "ready")) && self.sert(w, nom) && self.fait_le_son(w);
        if muet && self.a_conditions(nom).into_iter().any(fait_le_son) && !self.workflows.iter().any(ici_avec_le_son) {
            return Some(phrase(Code::FaitSansLeSon, &[nomme()]));
        }
        // Un classement ne se dit qu'avec sa source et sa date.
        let usage = usage?;
        let sien = usage.rang(champ(self.famille(pris), "usages"))[0];
        let mieux = self.a_conditions(nom).into_iter().any(|w| {
            let dit = champ(champ(self.famille(w), "usages"), &usage.id);
            let sourcee = ["source", "date"]
                .iter()
                .all(|cle| texte(dit, cle).is_some_and(|t| !t.is_empty()));
            sourcee
                && champ(dit, "rang")
                    .and_then(Value::as_f64)
                    .is_some_and(|rang| rang > sien)
        });
        let genre = match texte(Some(pris), "mediaType") {
            Some("image") => "d’image",
            Some("video") => "de vidéo",
            Some("audio") => "de son",
            _ => "d’objet",
        };
        mieux.then(|| phrase(Code::FaitMieuxClasses, &[nomme(), ("genre", genre.to_string())]))
    }

    /// Pourquoi ce modèle et pas celui de d'habitude : il est le seul à prendre toute la demande.
    pub(super) fn seul_a_tout_prendre(pris: &Value, sujets: usize, secondes: Option<f64>, autre: &Demande) -> String {
        let nom = ("nom", dit(champ(Some(pris), "name")));
        if autre.laisse_un_sujet {
            return phrase(Code::PrisPourLesSujets, &[nom, ("sujets", sujets.to_string())]);
        }
        match secondes.filter(|_| autre.trop_court) {
            Some(secondes) => {
                let dite = crate::json::nombre_js(secondes).replacen('.', ",", 1);
                phrase(Code::PrisPourLaDuree, &[nom, ("secondes", dite)])
            }
            None => phrase(Code::PrisPourTout, &[nom]),
        }
    }
}

/// Ce que le modèle de d'habitude ne prenait pas.
pub(super) struct Demande {
    pub laisse_un_sujet: bool,
    pub trop_court: bool,
}
