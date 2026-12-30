//! La fiche d'une version écrite : de chaque partie, son type, ce qu'il y abîme et ce que chaque sorte de texte en sent ; de l'ensemble,
//! l'écart prévu et, quand l'original a pu répondre à côté d'elle, l'écart mesuré. La recette, le moteur et les textes y sont nommés : deux
//! études se comparent. Faite pour un programme : la page n'en montre rien.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use axolithe_core::Code;
use serde::{Deserialize, Serialize};

use super::carnet::ORDINAIRE;
use super::notes::entieres::Lecture;
use super::notes::fabrique::Trouve;
use super::notes::{Arrondi, Ecarts, Notes, textes};
use super::types::{Type, du_nom};
use crate::origine::Marque;

/// Ce que cette version d'Axolithe écrit dans une fiche.
const FORME: u32 = 1;

/// Une partie : un tenseur de la version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Partie {
    pub tenseur: String,
    pub genre: String,
    /// Les bits d'un poids, échelles comprises.
    pub bits: f64,
    /// L'énergie que ce type ajoute à ce qui sort de la matrice, pour un token ; rien quand les cartes ne l'ont pas jugé.
    pub erreur: Option<f64>,
    /// Ce que la réponse y perd, en divergence : en moyenne, et à chaque sorte de texte.
    pub perd: Option<f64>,
    pub sortes: BTreeMap<String, f64>,
}

/// Une sorte de texte, la version répondant à côté de l'original.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Mesure {
    pub ecart: f64,
    /// Les tokens comparés, et ceux que les deux mettent en tête.
    pub tokens: u64,
    pub identiques: u64,
    /// Ceux que l'original donnait à plus de neuf chances sur dix, et combien la version ne met plus en tête.
    pub surs: u64,
    pub perdus: u64,
}

pub type Mesures = BTreeMap<String, Mesure>;

/// Une version faite, face à son original.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Jugee {
    /// Ses réponses comparées aux siennes, comptées pour de vrai ; vide quand elles n'ont pas pu l'être.
    pub mesure: Mesures,
    /// De combien elle s'en est rapprochée en apprenant de lui : la part du chemin, de 0 à 1 ; rien quand elle n'a pas appris, et pourquoi,
    /// quand cela se sait.
    pub appris: Option<f64>,
    pub sans: Option<Sans>,
}

/// Pourquoi une version n'a pas appris de son original.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sans {
    /// La mémoire a manqué, même en laissant une part d'elle sur le disque.
    Memoire,
    /// Le disque n'a plus de quoi relire nos textes, quand il le faut.
    Disque,
    /// Son moteur calcule autrement que la fabrique ne sait le refaire.
    Moteur,
    /// L'utilisateur, ou Axolithe en se fermant, l'a arrêtée avant.
    Arretee,
    /// Elle répond déjà comme lui : elle n'y gagnerait presque rien, et personne ne le lui a demandé.
    Inutile,
    /// Autre chose : le journal le dit.
    Rate,
}

impl Sans {
    /// Ce qui l'en a empêchée, d'après ce que dit le programme. `arretee` : quelqu'un l'a demandé.
    pub fn apres(code: Code, arretee: bool) -> Sans {
        let un_de = |codes: &[Code]| codes.contains(&code);
        if arretee {
            Sans::Arretee
        } else if un_de(&[Code::LabLeconMemoire, Code::LabEtudeMemoire]) {
            Sans::Memoire
        } else if un_de(&[Code::LabEtudeDisque, Code::ConversionPlace]) {
            Sans::Disque
        } else {
            Sans::Rate
        }
    }
}

/// Combien, de mille tokens dont l'original était sûr, la version en garde ; dit comme la page l'écrit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Surs {
    #[serde(flatten)]
    pub gardes: Gardes,
    /// Comptés sur la version faite, pas prévus.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub counted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Gardes {
    About(u32),
    Over(u32),
    Under(u32),
}

/// Au-dessus, et en dessous, un nombre exact ne dirait rien de plus.
const PRESQUE_TOUS: u32 = 999;
const TROP_PEU: u32 = 980;

impl Surs {
    /// Elle les garde presque tous : apprendre de son original n'y changerait presque rien.
    pub fn presque_tous(&self) -> bool {
        matches!(self.gardes, Gardes::Over(_))
    }

    /// `perdus` : la part de ceux qui changent.
    fn de(perdus: f64, counted: bool) -> Surs {
        let gardes = match 1000.0 * (1.0 - perdus) {
            tous if tous > f64::from(PRESQUE_TOUS) => Gardes::Over(PRESQUE_TOUS),
            peu if peu < f64::from(TROP_PEU) => Gardes::Under(TROP_PEU),
            autant => Gardes::About(autant.round() as u32),
        };
        Surs { gardes, counted }
    }

    /// Ceux d'une version pas encore faite, d'après ce qui a été lu d'un coup ; rien d'une somme : elle ne les connaît pas. Plus légère que
    /// toutes celles qui ont été lues, elle en garde moins que la dernière.
    pub fn prevus(lecture: &Lecture) -> Option<Surs> {
        let prevus = Surs::de(lecture.perdus?, false);
        let gardes = match prevus.gardes {
            autant if !lecture.au_dela => autant,
            Gardes::About(autant) | Gardes::Under(autant) => Gardes::Under(autant),
            Gardes::Over(_) => return None,
        };
        Some(Surs { gardes, ..prevus })
    }

    /// Ceux d'une version comparée à son original ; rien si aucun texte ne l'a rendu sûr de lui.
    pub fn comptes(mesures: &Mesures) -> Option<Surs> {
        let (surs, perdus) = mesures
            .values()
            .fold((0, 0), |(surs, perdus), une| (surs + une.surs, perdus + une.perdus));
        (surs > 0).then(|| Surs::de(perdus.min(surs) as f64 / surs as f64, true))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fiche {
    pub forme: u32,
    pub version: PathBuf,
    pub octets: u64,
    pub go: u64,
    pub contexte: u32,
    pub recette: u32,
    pub moteur: String,
    /// L'empreinte des textes d'étude.
    pub textes: String,
    pub arrondi: Arrondi,
    /// Ce qu'elle devrait perdre, et ce que perdrait le mélange ordinaire (`carnet::ORDINAIRE`), pesés avec la même étude.
    pub prevu: Option<Ecarts>,
    pub ordinaire: Option<Ecarts>,
    /// Ce qu'elle perd, comparée à l'original sur des textes que l'étude n'a pas lus ; et ce qu'apprendre de lui y a gagné (`Jugee`).
    pub mesure: Mesures,
    #[serde(default)]
    pub appris: Option<f64>,
    #[serde(default)]
    pub sans: Option<Sans>,
    pub parties: Vec<Partie>,
}

/// Ce qui en est su au moment de l'écrire.
pub struct Ecrite<'a> {
    /// Où elle sera, et ce qu'elle pèse.
    pub version: &'a Path,
    pub octets: u64,
    pub marque: &'a Marque,
    pub moteur: &'a str,
    pub arrondi: Arrondi,
    pub types: &'a [(String, String)],
    pub notes: Option<&'a Notes>,
    pub trouve: Option<&'a Trouve>,
    pub ordinaire: &'a BTreeMap<String, String>,
}

impl Fiche {
    /// Elle vient d'apprendre, ou d'essayer : ce qu'elle y gagne s'ajoute à ce qu'elle savait. Quand elle n'a pas pu, ce qu'elle savait reste.
    pub fn apprend(&mut self, jugee: Jugee) {
        self.sans = jugee.sans;
        if let Some(gagne) = jugee.appris {
            let deja = self.appris.filter(|deja| *deja > 0.0);
            self.appris = Some(deja.map_or(gagne, |deja| 1.0 - (1.0 - deja) * (1.0 - gagne)));
        }
        if !jugee.mesure.is_empty() {
            self.mesure = jugee.mesure;
        }
    }

    pub fn de(ecrite: &Ecrite<'_>) -> Fiche {
        let Ecrite {
            marque,
            arrondi,
            types,
            notes,
            trouve,
            ordinaire,
            ..
        } = *ecrite;
        let seule = |nom: &str, genre: &str| notes?.ecarts([(nom, genre)], arrondi);
        let partie = |(tenseur, genre): &(String, String)| {
            let connu = notes.is_some_and(|notes| notes.mesures.contains_key(tenseur));
            let perd = seule(tenseur, genre).filter(|_| connu);
            Partie {
                bits: du_nom(genre).map_or(0.0, Type::bits_par_valeur),
                erreur: trouve.and_then(|trouve| trouve.energie(tenseur, genre)),
                perd: perd.as_ref().map(|perd| perd.all),
                sortes: perd.map(|perd| perd.kinds).unwrap_or_default(),
                tenseur: tenseur.clone(),
                genre: genre.clone(),
            }
        };
        let siens = types.iter().map(|(nom, genre)| (&**nom, &**genre));
        let prevu = notes.and_then(|notes| notes.lecture(siens, arrondi));
        let autre = notes.filter(|_| !ordinaire.is_empty());
        let autre = autre.and_then(|notes| notes.lecture_connue(ORDINAIRE, ordinaire));
        Fiche {
            forme: FORME,
            version: ecrite.version.to_path_buf(),
            octets: ecrite.octets,
            go: marque.go,
            contexte: marque.contexte,
            recette: notes.map_or(0, |notes| notes.recette),
            moteur: ecrite.moteur.to_string(),
            textes: textes::empreinte(),
            arrondi,
            prevu: prevu.map(|lecture| lecture.ecarts()),
            ordinaire: autre.map(|lecture| lecture.ecarts()),
            mesure: Mesures::new(),
            appris: None,
            sans: None,
            parties: types.iter().map(partie).collect(),
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn ce_qu_elle_apprend_s_ajoute_a_ce_qu_elle_savait() {
        let mut fiche = Fiche::de(&Ecrite {
            version: Path::new("v.gguf"),
            octets: 1,
            marque: &Marque {
                original: String::new(),
                go: 24,
                contexte: 32_768,
                etudiee: true,
                devine: true,
                autres: None,
                recette: None,
            },
            moteur: "",
            arrondi: Arrondi::Fin,
            types: &[],
            notes: None,
            trouve: None,
            ordinaire: &BTreeMap::new(),
        });
        let mesure: Mesures = [("fr".to_string(), Mesure::default())].into();
        let mut apprend = |appris, sans, mesure: &Mesures| {
            fiche.apprend(Jugee {
                appris,
                sans,
                mesure: mesure.clone(),
            });
            (fiche.appris, fiche.sans, fiche.mesure.len())
        };
        let vide = Mesures::new();
        assert_eq!(
            apprend(None, Some(Sans::Memoire), &mesure),
            (None, Some(Sans::Memoire), 1)
        );
        assert_eq!(apprend(Some(0.5), None, &mesure), (Some(0.5), None, 1));
        // Encore : la moitié de ce qui restait. Ratée, elle garde ce qu'elle savait.
        assert_eq!(apprend(Some(0.5), None, &vide), (Some(0.75), None, 1));
        assert_eq!(
            apprend(None, Some(Sans::Rate), &vide),
            (Some(0.75), Some(Sans::Rate), 1)
        );
    }

    #[test]
    fn les_tokens_surs_se_disent_sur_mille() {
        let dits = |surs: u64, perdus: u64| {
            let une = Mesure {
                surs,
                perdus,
                ..Mesure::default()
            };
            let comptes = Surs::comptes(&[("fr".to_string(), une.clone()), ("code".to_string(), une)].into());
            serde_json::to_value(comptes).unwrap()
        };
        assert_eq!(dits(5_000, 40), serde_json::json!({ "about": 992, "counted": true }));
        assert_eq!(dits(5_000, 2), serde_json::json!({ "over": 999, "counted": true }));
        assert_eq!(dits(5_000, 200), serde_json::json!({ "under": 980, "counted": true }));
        assert_eq!(dits(0, 0), serde_json::Value::Null);
        // Pas encore faite, elle ne dit pas « comptés ».
        assert_eq!(
            serde_json::to_value(Surs::de(0.008, false)).unwrap(),
            serde_json::json!({ "about": 992 })
        );
    }
}
