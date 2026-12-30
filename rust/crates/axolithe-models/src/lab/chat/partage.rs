//! Le partage des bits : le type de chaque tenseur, pour tenir dans un poids donné.
//!
//! Chaque tenseur a son échelle, du plus léger au plus fidèle, où ne restent que les types qui valent leur poids (chaque octet de
//! plus y rend moins que le précédent). Les marches de tous les tenseurs se montent dans l'ordre de ce qu'elles rendent par
//! octet, tant qu'il reste de la place. C'est le choix que fait `llama-quantize --target-size` avec les mêmes mesures : comparé
//! à lui dans les essais. Tout est trié une fois ; une taille de plus coûte un parcours.
//!
//! Une table qui attend sur le disque (`Tenseur::sur_disque`) ne prend rien à la carte : son type ne se choisit pas avec les autres, mais
//! d'après ce que perd déjà le reste de la version. Celle qui reste en mémoire vive monte avec les autres, tant que la carte n'est pas pleine :
//! aussi fidèle qu'eux, sans rien leur prendre. La tête qui devine les mots suivants n'y est pas non plus : sa place se garde à part
//! (`devineur`).
//!
//! Sans étude, rien ne dit quels tenseurs comptent : la même précision partout, la plus fine qui tienne.

use std::collections::BTreeMap;

use super::notes::{Arrondi, Mesures, Notes, Priorites};
use super::original::{Original, Sort, Tenseur};
use super::types::{PARTOUT, Type, du_nom, perte};

/// Le type d'un tenseur que l'étude n'a pas vu.
const PAR_DEFAUT: &str = "q8_0";
/// Ce que perd, au plus, une table qui attend sur le disque, à côté du reste de la version : moins ne se remarquerait plus, et chaque bit y
/// pèse des gigaoctets. (Celle de Qwen 4, le 29/12/2026 : 22 Go en 8 bits, 11 Go en 4, où elle faisait un sixième de tout l'écart mesuré.)
const A_COTE: f64 = 0.1;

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
    /// La carte porte ce tenseur.
    porte: bool,
    /// L'écart retiré par octet.
    rend: f64,
}

#[derive(Debug, Clone)]
enum Facon {
    Etudiee {
        echelles: Vec<Vec<Echelon>>,
        marches: Vec<Marche>,
        /// Celles qui attendent sur le disque : leur rang, et leur échelle.
        tables: Vec<(usize, Vec<Echelon>)>,
        /// Ses prix sont des divergences.
        mesuree: bool,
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

/// Ce qu'un tenseur perd à ce type.
fn perd(mesures: &[(String, f64)], genre: &Type) -> Option<f64> {
    let sienne = mesures.iter().find(|(nom, _)| nom.eq_ignore_ascii_case(genre.nom))?;
    Some(sienne.1)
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

/// L'échelon d'une table qui attend sur le disque, quand le reste de la version perd tant : le plus léger qui y ajoute peu, ou le plus
/// fidèle. (Quel que soit le disque : une version ne devient pas moins fidèle parce qu'il est plein, sa place se demande.)
fn table(echelle: &[Echelon], reste: f64) -> Option<&Echelon> {
    let assez = echelle.iter().find(|un| un.ecart <= A_COTE * reste);
    assez.or(echelle.last())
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
                _ if un.sort == Sort::Devine => un.devine().unwrap_or(sien),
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
        carte += if un.sur_la_carte() { siens } else { 0 };
    }
    (octets, carte)
}

/// Les bits d'une valeur, en moyenne, dans ce qui se choisit.
fn bits_moyens(original: &Original, types: &[&'static Type]) -> f64 {
    let siens = original
        .tenseurs
        .iter()
        .zip(types)
        .filter(|(un, _)| un.sort == Sort::Libre);
    let (octets, valeurs) = siens.fold((0, 0), |(octets, valeurs), (un, genre)| {
        (octets + un.a(genre), valeurs + un.valeurs)
    });
    octets as f64 * 8.0 / valeurs.max(1) as f64
}

/// 8 bits partout, et ce que cela coûte.
fn en_huit(original: &Original, mesures: Option<&Mesures>) -> Plan {
    let types = partout(original, Some(PAR_DEFAUT));
    let (octets, carte) = poids(original, &types);
    let sien = |(un, genre): (&Tenseur, &&'static Type)| perd(mesures?.get(&un.nom)?, genre);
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
    /// `notes` : rien tant que le modèle n'a pas été étudié.
    pub fn new(original: Original, notes: Option<&Notes>) -> Partage {
        Partage::en_gardant(original, notes, (&Priorites::default(), Arrondi::Simple))
    }

    /// Le même, chaque sorte de texte comptant pour ce que l'utilisateur en veut garder, quand la version s'arrondira ainsi.
    pub fn en_gardant(
        original: Original,
        notes: Option<&Notes>,
        (priorites, arrondi): (&Priorites, Arrondi),
    ) -> Partage {
        let mesuree = notes.is_some_and(|notes| notes.mesuree);
        let mesures = notes.map(|notes| notes.prix(priorites, arrondi));
        let mesures = mesures.as_deref();
        let huit = en_huit(&original, mesures.filter(|_| mesuree));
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
        let mut tables = Vec::new();
        for (rang, un) in original.tenseurs.iter().enumerate() {
            let Some(siennes) = mesures.get(&un.nom).filter(|_| un.sort == Sort::Libre) else {
                continue;
            };
            let sienne = echelle(un, siennes);
            if un.sur_disque() {
                // (Sans mesure, ses prix ne se comparent pas à une perte : elle garde le type par défaut.)
                tables.extend(mesuree.then_some((rang, sienne)));
                continue;
            }
            let Some(premier) = sienne.first() else { continue };
            bas[rang] = premier.genre;
            marches.extend(sienne.windows(2).enumerate().map(|(vers, deux)| {
                let prend = deux[1].octets - deux[0].octets;
                Marche {
                    tenseur: rang,
                    vers: vers + 1,
                    prend,
                    porte: un.sur_la_carte(),
                    rend: (deux[0].ecart - deux[1].ecart) / prend as f64,
                }
            }));
            echelles[rang] = sienne;
        }
        // (Tri stable : à rendement égal, l'ordre du fichier.)
        marches.sort_by(|un, autre| autre.rend.total_cmp(&un.rend));
        Partage {
            original,
            facon: Facon::Etudiee {
                echelles,
                marches,
                tables,
                mesuree,
            },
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

    /// Le modèle a été étudié : chaque tenseur a son type.
    pub fn etudiee(&self) -> bool {
        matches!(self.facon, Facon::Etudiee { .. })
    }

    /// Et ses réponses ont été comparées à celles de l'original.
    pub fn mesuree(&self) -> bool {
        matches!(self.facon, Facon::Etudiee { mesuree: true, .. })
    }

    fn poids(&self, types: &[&'static Type]) -> (u64, u64) {
        poids(&self.original, types)
    }

    /// Tant de ses versions, de la plus légère à 8 bits partout : chacune perd autant de fois moins que la précédente. (À pas égaux de poids,
    /// les plus lourdes se vaudraient toutes, et les petites cartes n'en auraient aucune près d'elles.)
    pub fn quelques_unes(&self, nombre: usize) -> Vec<Plan> {
        let (legere, fidele) = (self.pour(0), &self.huit);
        if nombre < 2 || fidele.ecart <= 0.0 || legere.ecart <= fidele.ecart {
            return vec![legere];
        }
        let fois = (fidele.ecart / legere.ecart).powf(1.0 / (nombre - 1) as f64);
        let entre = |rang: usize| {
            let voulu = legere.ecart * fois.powi(rang as i32);
            // La plus petite place dont le partage ne perd pas plus.
            let (mut trop_peu, mut assez) = (legere.carte, fidele.carte);
            while assez - trop_peu > 1 {
                let milieu = trop_peu + (assez - trop_peu) / 2;
                if self.pour(milieu).ecart > voulu {
                    trop_peu = milieu;
                } else {
                    assez = milieu;
                }
            }
            self.pour(assez)
        };
        let milieux: Vec<Plan> = (1..nombre - 1).map(entre).collect();
        std::iter::once(legere.clone())
            .chain(milieux)
            .chain([fidele.clone()])
            .collect()
    }

    /// Ce que pèserait le fichier écrit dans ce mélange, et ce que la carte en porterait ; un tenseur qui n'y est pas garde son type.
    pub fn pese(&self, melange: &BTreeMap<String, String>) -> (u64, u64) {
        let sien = |un: &Tenseur| {
            let genre = melange
                .get(&un.nom)
                .and_then(|genre| du_nom(genre))
                .or_else(|| un.type_d_origine());
            let pese = genre.and_then(|genre| genre.octets(un.valeurs, un.ligne));
            pese.unwrap_or(un.octets)
        };
        self.au_total(sien)
    }

    /// Ce que la carte porte du fichier de ce partage : tout, sauf les tables qui n'y sont pas et la tête qui devine.
    pub fn portes(&self, plan: &Plan) -> u64 {
        let mut genres = plan.types.iter();
        self.au_total(|un| genres.next().map_or(0, |genre| un.a(genre))).1
    }

    /// Ce que le moteur en lit sur le disque, au fil des mots.
    pub fn lus(&self, plan: &Plan) -> u64 {
        let tables = self.original.tenseurs.iter().zip(&plan.types);
        let tables = tables.filter(|(un, _)| un.sur_disque());
        tables.map(|(un, genre)| un.a(genre)).sum()
    }

    /// Chaque tenseur comme il est dans un fichier, son remplissage compris : tous, et ceux que la carte porte.
    fn au_total(&self, mut octets: impl FnMut(&Tenseur) -> u64) -> (u64, u64) {
        self.original.tenseurs.iter().fold((0, 0), |(tous, portes), un| {
            let siens = Tenseur::sur_le_disque(octets(un));
            (tous + siens, portes + if un.sur_la_carte() { siens } else { 0 })
        })
    }

    /// L'original tel quel.
    pub fn entier(&self) -> Plan {
        let sien = |un: &Tenseur| un.type_d_origine().or_else(|| du_nom("bf16"));
        let types: Vec<_> = self.original.tenseurs.iter().filter_map(sien).collect();
        let siens = |un: &&Tenseur| un.sur_la_carte();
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
            Facon::Etudiee {
                echelles,
                marches,
                tables,
                mesuree,
            } => {
                let mut rangs = vec![0; echelles.len()];
                let mut pris = self.poids(&self.bas).1;
                let mut pleine = false;
                for marche in marches {
                    if rangs[marche.tenseur] + 1 != marche.vers {
                        continue;
                    }
                    let prend = if marche.porte { marche.prend } else { 0 };
                    // (Hors de la carte, elle s'arrête où la carte refuse sa première marche.)
                    if pris + prend > place || (pleine && !marche.porte) {
                        pleine = true;
                        continue;
                    }
                    rangs[marche.tenseur] = marche.vers;
                    pris += prend;
                }
                let mut types = self.bas.clone();
                let mut ecart = 0.0;
                for ((echelle, rang), genre) in echelles.iter().zip(rangs).zip(&mut types) {
                    if let Some(echelon) = echelle.get(rang) {
                        *genre = echelon.genre;
                        ecart += echelon.ecart;
                    }
                }
                let reste = ecart;
                for (rang, echelle) in tables {
                    if let Some(echelon) = table(echelle, reste) {
                        types[*rang] = echelon.genre;
                        ecart += echelon.ecart;
                    }
                }
                if !mesuree {
                    ecart = perte(bits_moyens(&self.original, &types));
                }
                faire(types, ecart)
            }
        }
    }
}
