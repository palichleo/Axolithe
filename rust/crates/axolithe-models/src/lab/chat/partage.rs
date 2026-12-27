//! Le partage des bits : le type de chaque tenseur, pour tenir dans un poids donné.
//!
//! Chaque tenseur a son échelle, du plus léger au plus fidèle, où ne restent que les types qui valent leur poids (chaque octet de
//! plus y rend moins que le précédent). Les marches de tous les tenseurs se montent dans l'ordre de ce qu'elles rendent par
//! octet, tant qu'il reste de la place. C'est le choix que fait `llama-quantize --target-size` avec les mêmes mesures : comparé
//! à lui dans les essais. Tout est trié une fois ; une taille de plus coûte un parcours.
//!
//! Sans mesure, rien ne dit quels tenseurs comptent : la même précision partout, la plus fine qui tienne.

use std::collections::HashMap;

use super::original::{Original, Sort, Tenseur};
use super::types::{PARTOUT, Type, du_nom};

/// Ce que la réponse perd quand un seul tenseur est écrit à chaque type (en divergence : elles s'ajoutent), par son nom.
pub type Mesures = HashMap<String, Vec<(String, f64)>>;

/// Le type d'un tenseur que personne n'a mesuré quand les autres l'ont été.
const PAR_DEFAUT: &str = "q8_0";

#[derive(Debug, Clone, Copy)]
struct Echelon {
    genre: &'static Type,
    octets: u64,
    ecart: f64,
}

#[derive(Debug, Clone, Copy)]
struct Marche {
    tenseur: usize,
    vers: usize,
    prend: u64,
    /// L'écart retiré par octet.
    rend: f64,
}

#[derive(Debug, Clone)]
enum Facon {
    Mesuree {
        echelles: Vec<Vec<Echelon>>,
        marches: Vec<Marche>,
    },
    /// Une même précision partout : de la plus fine à la plus grossière, et ce qu'elle abîme.
    Partout(Vec<(Vec<&'static Type>, f64)>),
}

/// Ce qu'un partage a choisi.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// Un type par tenseur, dans l'ordre de l'original.
    pub types: Vec<&'static Type>,
    /// Le poids du fichier (ses tenseurs), et ce que la carte en porte.
    pub octets: u64,
    pub carte: u64,
    /// Mesuré : l'écart que la réponse prend. Sinon, la part que chaque poids perd.
    pub ecart: f64,
    pub tient: bool,
}

#[derive(Debug, Clone)]
pub struct Partage {
    original: Original,
    facon: Facon,
    /// Les types de départ : le plus léger de ce qui se choisit, et ce qui ne se choisit pas.
    bas: Vec<&'static Type>,
    /// La version plus légère la plus fidèle : 8 bits partout.
    huit: Plan,
}

/// Les échelons qui valent leur poids, du plus léger au plus fidèle.
fn echelle(tenseur: &Tenseur, mesures: &[(String, f64)]) -> Vec<Echelon> {
    let mut tous: Vec<Echelon> = mesures
        .iter()
        .filter(|(_, ecart)| ecart.is_finite())
        .filter_map(|(nom, ecart)| {
            let genre = du_nom(nom)?;
            Some(Echelon {
                genre,
                octets: genre.octets(tenseur.valeurs, tenseur.ligne)?,
                ecart: *ecart,
            })
        })
        .collect();
    tous.sort_by(|un, autre| un.octets.cmp(&autre.octets).then(un.ecart.total_cmp(&autre.ecart)));
    let rendu = |de: &Echelon, vers: &Echelon| (de.ecart - vers.ecart) / (vers.octets - de.octets) as f64;
    let mut gardes: Vec<Echelon> = Vec::new();
    for un in tous {
        if gardes
            .last()
            .is_some_and(|dernier| un.ecart >= dernier.ecart || un.octets == dernier.octets)
        {
            continue;
        }
        while let [.., avant, dernier] = gardes[..]
            && rendu(&dernier, &un) >= rendu(&avant, &dernier)
        {
            gardes.pop();
        }
        gardes.push(un);
    }
    gardes
}

/// Une même précision partout, ou ce que le moteur prend à sa place.
fn partout(original: &Original, nom: Option<&str>) -> Vec<&'static Type> {
    let seize = du_nom("bf16").unwrap_or_else(|| unreachable!("un type de la table"));
    let voulu = nom.and_then(du_nom);
    original
        .tenseurs
        .iter()
        .map(|un| {
            let sien = un.type_d_origine().unwrap_or(seize);
            match voulu {
                // (Ce qui ne se choisit pas garde le sien : son poids est déjà dit.)
                _ if un.sort != Sort::Libre => sien,
                Some(voulu) => voulu.pour(un.ligne).unwrap_or(sien),
                None if sien.bits > 16 => seize,
                None => sien,
            }
        })
        .collect()
}

/// Le poids du fichier écrit à ces types, et ce que la carte en porte.
fn poids(original: &Original, types: &[&'static Type]) -> (u64, u64) {
    let (mut octets, mut carte) = (0, 0);
    for (un, genre) in original.tenseurs.iter().zip(types) {
        let siens = un.a(genre);
        octets += Tenseur::sur_le_disque(siens);
        carte += if un.sur_disque() { 0 } else { siens };
    }
    (octets, carte)
}

/// 8 bits partout, et ce que cela coûte.
fn en_huit(original: &Original, mesures: Option<&Mesures>) -> Plan {
    let types = partout(original, Some(PAR_DEFAUT));
    let (octets, carte) = poids(original, &types);
    let sien = |(un, genre): (&Tenseur, &&Type)| {
        let siennes = mesures?.get(&un.nom)?;
        let (_, ecart) = siennes.iter().find(|(nom, _)| nom.eq_ignore_ascii_case(genre.nom))?;
        Some(*ecart)
    };
    let ecart = match mesures {
        Some(_) => original.tenseurs.iter().zip(&types).filter_map(sien).sum(),
        None => PARTOUT[0].1,
    };
    Plan {
        types,
        octets,
        carte,
        ecart,
        tient: true,
    }
}

impl Partage {
    /// `mesures` : rien tant que le modèle n'a pas été étudié.
    pub fn new(original: Original, mesures: Option<&Mesures>) -> Partage {
        let huit = en_huit(&original, mesures);
        let Some(mesures) = mesures else {
            let precisions =
                std::iter::once((None, 0.0)).chain(PARTOUT.iter().map(|(nom, perte)| (Some(*nom), *perte)));
            let precisions: Vec<_> = precisions
                .map(|(nom, perte)| (partout(&original, nom), perte))
                .collect();
            return Partage {
                facon: Facon::Partout(precisions),
                bas: Vec::new(),
                huit,
                original,
            };
        };
        let mut bas = partout(&original, Some(PAR_DEFAUT));
        let mut echelles = vec![Vec::new(); original.tenseurs.len()];
        let mut marches = Vec::new();
        for (rang, un) in original.tenseurs.iter().enumerate() {
            // Ce qui attend sur le disque ne prend rien à la carte : rien à y gagner.
            let Some(siennes) = mesures
                .get(&un.nom)
                .filter(|_| un.sort == Sort::Libre && !un.sur_disque())
            else {
                continue;
            };
            let sienne = echelle(un, siennes);
            let Some(premier) = sienne.first() else { continue };
            bas[rang] = premier.genre;
            marches.extend(sienne.windows(2).enumerate().map(|(vers, deux)| {
                let prend = deux[1].octets - deux[0].octets;
                Marche {
                    tenseur: rang,
                    vers: vers + 1,
                    prend,
                    rend: (deux[0].ecart - deux[1].ecart) / prend as f64,
                }
            }));
            echelles[rang] = sienne;
        }
        // (Tri stable : à rendement égal, l'ordre du fichier.)
        marches.sort_by(|un, autre| autre.rend.total_cmp(&un.rend));
        Partage {
            original,
            facon: Facon::Mesuree { echelles, marches },
            bas,
            huit,
        }
    }

    /// Ce qui s'écrit d'un original qui tient déjà : 8 bits partout.
    pub fn huit(&self) -> &Plan {
        &self.huit
    }

    pub fn original(&self) -> &Original {
        &self.original
    }

    pub fn mesuree(&self) -> bool {
        matches!(self.facon, Facon::Mesuree { .. })
    }

    fn poids(&self, types: &[&'static Type]) -> (u64, u64) {
        poids(&self.original, types)
    }

    /// L'original tel quel.
    pub fn entier(&self) -> Plan {
        let sien = |un: &Tenseur| un.type_d_origine().or_else(|| du_nom("bf16"));
        let types: Vec<_> = self.original.tenseurs.iter().filter_map(sien).collect();
        let siens = |un: &&Tenseur| !un.sur_disque();
        let octets = self.original.octets();
        let carte = self.original.tenseurs.iter().filter(siens).map(|un| un.octets).sum();
        Plan {
            types,
            octets,
            carte,
            ecart: 0.0,
            tient: true,
        }
    }

    /// Le meilleur partage dont la carte porte au plus `place` octets ; le plus léger quand rien ne tient.
    pub fn pour(&self, place: u64) -> Plan {
        let faire = |types: Vec<&'static Type>, ecart: f64| {
            let (octets, carte) = self.poids(&types);
            Plan {
                types,
                octets,
                carte,
                ecart,
                tient: carte <= place,
            }
        };
        match &self.facon {
            Facon::Partout(precisions) => {
                let tient = |(types, _): &&(Vec<&'static Type>, f64)| self.poids(types).1 <= place;
                let choisi = precisions.iter().find(tient).or(precisions.last());
                let (types, perte) = choisi.cloned().unwrap_or_default();
                faire(types, perte)
            }
            Facon::Mesuree { echelles, marches } => {
                let mut rangs = vec![0; echelles.len()];
                let mut pris = self.poids(&self.bas).1;
                for marche in marches {
                    if rangs[marche.tenseur] + 1 == marche.vers && pris + marche.prend <= place {
                        rangs[marche.tenseur] = marche.vers;
                        pris += marche.prend;
                    }
                }
                let mut types = self.bas.clone();
                let mut ecart = 0.0;
                for ((echelle, rang), genre) in echelles.iter().zip(rangs).zip(&mut types) {
                    if let Some(echelon) = echelle.get(rang) {
                        *genre = echelon.genre;
                        ecart += echelon.ecart;
                    }
                }
                faire(types, ecart)
            }
        }
    }
}
