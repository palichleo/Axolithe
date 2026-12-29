//! Des versions entières, lues d'un coup (`runner/factory/whole.py`) : les mélanges connus de l'outil du moteur, et quelques-unes des nôtres.
//!
//! Ajouté matrice par matrice, ce qu'une version perd partage bien les bits, mais ne le dit pas : ni le plancher d'un modèle qui choisit entre
//! ses experts, ni ce qu'un partage doit aux erreurs de ses notes. (Qwen 4, le 29/12/2026 : la somme disait 3 millièmes, il en a été mesuré
//! 34 ; lu d'un coup, le Q6_K de l'outil était annoncé à 34, et il en a été mesuré 33.) Ce qui s'affirme d'une version, son rang, son nom et
//! ses tokens, vient donc d'ici. La somme n'y sert plus qu'à la placer entre les deux nôtres qui l'entourent.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Arrondi, Ecarts, Notes, change};
use crate::lab::chat::carnet::Melange;
use crate::lab::chat::partage::Partage;
use crate::lab::chat::types_a_ecrire;

/// Combien des nôtres sont lues, de la plus légère à la plus fidèle : entre deux, l'écart suit la somme.
const DES_NOTRES: usize = 5;
/// Deux sommes plus proches que cela sont celles d'une même version : un nombre gardé puis relu en perd son dernier chiffre.
const LA_MEME: f64 = 1e-9;

/// Les types d'une version, tels que les cartes les prennent : de chaque tenseur, le sien, et ce qu'il reste de son erreur.
pub type Types = BTreeMap<String, (String, f64)>;

/// Une version lue, à côté du modèle dont elle vient : de combien ses réponses s'éloignent, sorte par sorte et morceau par morceau ; et, de tous
/// les tokens jugés, ceux dont le premier mot reste le même ; de ceux dont le modèle était sûr, ceux qui en changent.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Entiere {
    pub gaps: BTreeMap<String, Vec<f64>>,
    pub tokens: u64,
    pub same: u64,
    pub sure: u64,
    pub lost: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Entieres {
    /// Les mélanges connus, par leur nom.
    pub connues: BTreeMap<String, Entiere>,
    /// Les nôtres, de la plus fidèle à la plus légère : ce que la somme en dit, et ce qui a été lu.
    pub notres: Vec<(f64, Entiere)>,
}

/// Ce qui se dit d'une version entière.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lecture {
    /// De chaque sorte de texte, sa part, et l'écart de chacun de ses morceaux.
    sortes: BTreeMap<String, (f64, Vec<f64>)>,
    /// La part des tokens dont le premier mot reste le même ; et, de ceux dont le modèle était sûr, la part qui en change : rien d'une somme.
    pub memes: f64,
    pub perdus: Option<f64>,
    /// Plus légère que tout ce qui a été lu : elle en perd plus que `perdus`, personne ne sait combien.
    pub au_dela: bool,
}

fn moyenne(nombres: &[f64]) -> f64 {
    nombres.iter().sum::<f64>() / nombres.len().max(1) as f64
}

impl Lecture {
    fn d_une(lue: &Entiere, parts: &BTreeMap<String, f64>) -> Lecture {
        let toutes: f64 = lue.gaps.keys().filter_map(|sorte| parts.get(sorte)).sum();
        let sortes = lue.gaps.iter().map(|(sorte, ecarts)| {
            let part = parts.get(sorte).copied().unwrap_or_default() / toutes.max(f64::MIN_POSITIVE);
            (sorte.clone(), (part, ecarts.clone()))
        });
        Lecture {
            sortes: sortes.collect(),
            memes: lue.same as f64 / lue.tokens.max(1) as f64,
            perdus: (lue.sure > 0).then(|| lue.lost as f64 / lue.sure as f64),
            au_dela: false,
        }
    }

    /// Ce que dit la somme, quand aucune version n'a été lue d'un coup.
    pub fn de_la_somme(ecarts: &Ecarts) -> Lecture {
        Lecture {
            sortes: BTreeMap::from([(String::new(), (1.0, vec![ecarts.all]))]),
            memes: 1.0 - change(ecarts.all) / 100.0,
            perdus: None,
            au_dela: false,
        }
    }

    /// De combien ses réponses s'éloignent, chaque sorte de texte comptant pour sa part.
    pub fn ecart(&self) -> f64 {
        self.sortes.values().map(|(part, siens)| part * moyenne(siens)).sum()
    }

    pub fn ecarts(&self) -> Ecarts {
        let sortes = self.sortes.iter().filter(|(sorte, _)| !sorte.is_empty());
        Ecarts {
            all: self.ecart(),
            kinds: sortes
                .map(|(sorte, (_, siens))| (sorte.clone(), moyenne(siens)))
                .collect(),
        }
    }

    /// Elle s'éloigne `fois` moins que l'autre, au moins, et ce n'est pas le hasard des morceaux : les deux ont lu les mêmes, et l'erreur de la
    /// comparaison y est comptée.
    pub fn nettement_sous(&self, autre: &Lecture, fois: f64) -> bool {
        let (mut avance, mut variance) = (0.0, 0.0);
        for (sorte, (part, siens)) in &self.sortes {
            let Some((_, autres)) = autre.sortes.get(sorte) else {
                return false;
            };
            let avances: Vec<f64> = siens
                .iter()
                .zip(autres)
                .map(|(sien, autre)| fois * autre - sien)
                .collect();
            let sienne = moyenne(&avances);
            avance += part * sienne;
            if avances.len() > 1 {
                let carres: f64 = avances.iter().map(|une| (une - sienne).powi(2)).sum();
                variance += part * part * carres / ((avances.len() - 1) * avances.len()) as f64;
            }
        }
        avance >= variance.sqrt()
    }

    /// Entre deux versions lues : à `part` du chemin de l'une à l'autre.
    fn entre(&self, autre: &Lecture, part: f64) -> Lecture {
        let droit = |de: f64, vers: f64| de + part * (vers - de);
        // (Un écart suit la perte, qui double ou se divise : une droite entre deux logarithmes.)
        let courbe = |de: f64, vers: f64| droit(de.max(f64::MIN_POSITIVE).ln(), vers.max(f64::MIN_POSITIVE).ln()).exp();
        let sortes = self.sortes.iter().filter_map(|(sorte, (sienne, siens))| {
            let (_, autres) = autre.sortes.get(sorte)?;
            let ecarts = siens.iter().zip(autres).map(|(de, vers)| courbe(*de, *vers));
            Some((sorte.clone(), (*sienne, ecarts.collect())))
        });
        Lecture {
            sortes: sortes.collect(),
            memes: droit(self.memes, autre.memes),
            perdus: self.perdus.zip(autre.perdus).map(|(de, vers)| droit(de, vers)),
            au_dela: false,
        }
    }
}

impl Notes {
    fn parts(&self) -> BTreeMap<String, f64> {
        self.sortes
            .iter()
            .map(|(nom, sorte)| (nom.clone(), sorte.part))
            .collect()
    }

    /// Un mélange connu, lu d'un coup.
    pub fn connue(&self, nom: &str) -> Option<Lecture> {
        Some(Lecture::d_une(self.entieres.connues.get(nom)?, &self.parts()))
    }

    /// Une des nôtres, dont la somme dit tant : entre les deux lues qui l'entourent. Au-delà de la plus légère, elle perd en proportion, et de
    /// ses tokens sûrs on sait seulement qu'elle en garde moins ; en deçà de la plus fidèle, autant qu'elle.
    pub fn notre(&self, somme: f64) -> Option<Lecture> {
        let (lues, parts) = (&self.entieres.notres, self.parts());
        let lecture = |rang: usize| Some(Lecture::d_une(&lues.get(rang)?.1, &parts));
        let suivante = lues.partition_point(|(sienne, _)| *sienne < somme);
        let Some(avant) = suivante.checked_sub(1) else {
            return lecture(0);
        };
        let de = lecture(avant)?;
        let Some((vers, _)) = lues.get(suivante) else {
            let fois = somme / lues[avant].0.max(f64::MIN_POSITIVE);
            if fois <= 1.0 + LA_MEME {
                return Some(de);
            }
            let sortes = de.sortes.into_iter();
            let sortes =
                sortes.map(|(sorte, (part, siens))| (sorte, (part, siens.iter().map(|un| un * fois).collect())));
            return Some(Lecture {
                sortes: sortes.collect(),
                // (Les tokens qui changent suivent la racine de l'écart : `change`.)
                memes: (1.0 - (1.0 - de.memes) * fois.sqrt()).max(0.0),
                au_dela: true,
                ..de
            });
        };
        let part = (somme / lues[avant].0).ln() / (vers / lues[avant].0).ln();
        Some(de.entre(&lecture(suivante)?, part))
    }
}

/// Celles à lire, une fois su ce que coûte chaque matrice : les mélanges connus, tels que l'outil les écrit ; et des nôtres, telles que les
/// cartes les écriraient, par leur rang. Avec elles, ce que la somme dit de chacune des nôtres.
pub fn a_lire(
    partage: &Partage,
    connus: &BTreeMap<String, Melange>,
    notes: &Notes,
) -> (BTreeMap<String, Types>, Vec<f64>) {
    let types = |siens: &[(String, String)], arrondi: Arrondi| -> Types {
        let mesures = siens.iter().filter(|(nom, _)| notes.mesures.contains_key(nom));
        let types =
            mesures.map(|(nom, genre)| (nom.clone(), (genre.to_ascii_lowercase(), notes.reste(genre, arrondi))));
        types.collect()
    };
    let melanges = connus.iter().map(|(nom, melange)| {
        let siens: Vec<_> = melange.clone().into_iter().collect();
        (nom.clone(), types(&siens, Arrondi::Simple))
    });
    let mut versions: BTreeMap<String, Types> = melanges.collect();
    let mut sommes = Vec::new();
    for (rang, plan) in partage.quelques_unes(DES_NOTRES).iter().enumerate() {
        let siens = types_a_ecrire(partage.original(), plan);
        let paires = siens.iter().map(|(nom, genre)| (&**nom, &**genre));
        sommes.push(notes.ecarts(paires, Arrondi::Fin).map_or(0.0, |ecarts| ecarts.all));
        versions.insert(rang.to_string(), types(&siens, Arrondi::Fin));
    }
    (versions, sommes)
}

impl Entieres {
    /// Ce qui a été lu des versions d'`a_lire`.
    pub fn new(mut lues: BTreeMap<String, Entiere>, sommes: &[f64]) -> Entieres {
        let notres = sommes.iter().enumerate();
        let mut notres: Vec<(f64, Entiere)> = notres
            .filter_map(|(rang, somme)| Some((*somme, lues.remove(&rang.to_string())?)))
            .filter(|(somme, _)| *somme > 0.0)
            .collect();
        notres.sort_by(|(une, _), (autre, _)| une.total_cmp(autre));
        notres.dedup_by(|(une, _), (autre, _)| une == autre);
        // Une plus légère n'est jamais plus fidèle : ce ne serait que le hasard des morceaux.
        for rang in 1..notres.len() {
            let fidele = notres[rang - 1].1.clone();
            let legere = &mut notres[rang].1;
            let ecart = |lue: &Entiere| lue.gaps.values().map(|siens| moyenne(siens)).sum::<f64>();
            if ecart(legere) < ecart(&fidele) {
                legere.gaps = fidele.gaps;
            }
            legere.same = legere.same.min(fidele.same);
            legere.lost = legere.lost.max(fidele.lost);
        }
        // (Le plancher, ce que perd presque rien, n'est pas une version.)
        lues.remove("");
        Entieres { connues: lues, notres }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::lab::chat::notes::Sorte;

    /// Quatre morceaux de deux sortes, autour de cet écart.
    fn lue(ecart: f64, bruit: [f64; 4]) -> Entiere {
        let siens = |de: usize| bruit[de..de + 2].iter().map(|sien| ecart * sien).collect();
        Entiere {
            gaps: BTreeMap::from([("fr".to_string(), siens(0)), ("code".to_string(), siens(2))]),
            tokens: 1000,
            same: (1000.0 * (1.0 - ecart)) as u64,
            sure: 500,
            lost: (100.0 * ecart) as u64,
        }
    }

    fn notes(connues: &[(&str, Entiere)], notres: &[(f64, Entiere)]) -> Notes {
        let sorte = |part: f64| Sorte {
            part,
            ..Sorte::default()
        };
        Notes {
            sortes: BTreeMap::from([("fr".to_string(), sorte(0.75)), ("code".to_string(), sorte(0.25))]),
            entieres: Entieres {
                connues: connues
                    .iter()
                    .map(|(nom, lue)| ((*nom).to_string(), lue.clone()))
                    .collect(),
                notres: notres.to_vec(),
            },
            ..Notes::default()
        }
    }

    #[test]
    fn une_des_notres_se_lit_entre_les_deux_qui_l_entourent() {
        let unie = [1.0; 4];
        let notes = notes(&[], &[(1.0, lue(0.02, unie)), (100.0, lue(0.08, unie))]);
        let ecart = |somme: f64| notes.notre(somme).unwrap().ecart();
        assert!((ecart(1.0) - 0.02).abs() < 1e-9 && (ecart(100.0) - 0.08).abs() < 1e-9);
        // À mi-chemin des deux sommes, en fois : deux fois l'une, la moitié de l'autre.
        let milieu = notes.notre(10.0).unwrap();
        assert!((milieu.ecart() - 0.04).abs() < 1e-9 && (milieu.memes - 0.95).abs() < 1e-9);
        assert!((milieu.perdus.unwrap() - 0.01).abs() < 1e-9);
        // Un partage plus fidèle que tous garde le plancher de celui-là ; plus léger que tous, il perd en proportion.
        assert!((ecart(0.01) - 0.02).abs() < 1e-9 && (ecart(200.0) - 0.16).abs() < 1e-9);
        assert_eq!(Notes::default().notre(1.0), None);
    }

    /// Plus légère que tout ce qui a été lu : son écart s'en déduit ; de ses tokens, on sait seulement qu'elle en garde moins.
    #[test]
    fn au_dela_de_la_plus_legere_les_tokens_ne_se_disent_qu_au_plus() {
        use crate::lab::chat::fiche::{Gardes, Surs};
        // (Deux tokens sûrs perdus sur cinq cents : quatre sur mille.)
        let notes = notes(&[], &[(1.0, lue(0.01, [1.0; 4])), (100.0, lue(0.02, [1.0; 4]))]);
        let gardes = |somme: f64| {
            let lecture = notes.notre(somme).unwrap();
            (Surs::prevus(&lecture).unwrap().gardes, lecture.memes)
        };
        assert_eq!(gardes(100.0), (Gardes::About(996), 0.98));
        // (La même, relue d'un fichier.)
        assert_eq!(gardes(100.0 * (1.0 + 1e-15)), (Gardes::About(996), 0.98));
        let (dits, memes) = gardes(400.0);
        assert_eq!(dits, Gardes::Under(996));
        // Quatre fois plus loin : deux fois plus de tokens changent.
        assert!((memes - 0.96).abs() < 1e-9, "{memes}");
    }

    #[test]
    fn deux_versions_se_comparent_morceau_par_morceau() {
        // Des morceaux très inégaux : les deux versions s'y éloignent ensemble, la comparaison reste nette.
        let inegaux = [0.2, 1.8, 0.5, 1.5];
        let notes = notes(
            &[
                ("loin", lue(0.1, inegaux)),
                ("pres", lue(0.05, inegaux)),
                ("brouillee", lue(0.1, [1.8, 0.2, 1.5, 0.5])),
            ],
            &[],
        );
        let lecture = |nom: &str| notes.connue(nom).unwrap();
        assert!(lecture("pres").nettement_sous(&lecture("loin"), 0.9));
        assert!(!lecture("pres").nettement_sous(&lecture("loin"), 0.4));
        // Aussi loin en moyenne, mais jamais sur les mêmes morceaux : rien n'est net.
        assert!(!lecture("pres").nettement_sous(&lecture("brouillee"), 0.9));
        assert!((lecture("loin").ecart() - lecture("brouillee").ecart()).abs() < 1e-9);
        assert_eq!(lecture("pres").ecarts().kinds.len(), 2);
        // La somme, quand rien n'a été lu : un seul nombre, sans hasard.
        let somme = |all: f64| {
            Lecture::de_la_somme(&Ecarts {
                all,
                ..Ecarts::default()
            })
        };
        assert!(somme(0.89).nettement_sous(&somme(1.0), 0.9) && !somme(0.91).nettement_sous(&somme(1.0), 0.9));
        assert!((somme(0.02).memes - 0.9).abs() < 1e-9 && somme(0.02).perdus.is_none());
    }

    #[test]
    fn ce_qui_est_lu_se_range_par_ce_que_dit_la_somme() {
        let lues = [
            ("", 0.01),
            ("0", 0.19),
            ("1", 0.1),
            ("2", 0.1),
            ("3", 0.2),
            ("Q4_K_M", 0.3),
        ];
        let lues = lues.map(|(nom, ecart)| (nom.to_string(), lue(ecart, [1.0; 4])));
        let entieres = Entieres::new(lues.into(), &[30.0, 3.0, 3.0, 9.0]);
        assert_eq!(entieres.connues.keys().collect::<Vec<_>>(), ["Q4_K_M"]);
        // De la plus fidèle à la plus légère ; celle-ci, lue un rien plus fidèle que la précédente, ne l'est pas.
        let lues: Vec<(f64, f64)> = entieres
            .notres
            .iter()
            .map(|(somme, lue)| (*somme, lue.gaps["fr"][0]))
            .collect();
        assert_eq!(lues, [(3.0, 0.1), (9.0, 0.2), (30.0, 0.2)]);
    }
}
