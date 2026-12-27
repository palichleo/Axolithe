//! Ce que donnent chaque taille de carte et chaque contexte : la page suit ses deux glissières sans rien redemander.

use std::collections::HashMap;

use axolithe_core::{Code, Probleme};
use serde::{Deserialize, Serialize};

use super::partage::{Partage, Plan};
use super::{Version, en_court};
use crate::placement::marge_de_carte;

const GO: u64 = 1 << 30;
/// Les tailles que la page fait choisir, en Go : les mêmes que pour une image.
const TAILLES: std::ops::RangeInclusive<u64> = 6..=48;
/// Où la courbe touche le bas : tant de tokens changés sur 100 pour un modèle étudié, tant perdu de chaque poids sinon.
const BAS_MESURE: f64 = 30.0;
const BAS_ESTIME: f64 = 0.33;

/// La place d'un contexte, comptée par le moteur, en octets : la conversation, et les tampons où la carte calcule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Compte {
    pub contexte: u32,
    pub octets: u64,
    pub calcul: u64,
}

/// Ce qu'il y a à prévoir.
pub struct Demande<'a> {
    /// Il sert tel quel : un modèle livré en dossier, jamais.
    pub sert: bool,
    /// La première carte ; rien : aucune connue.
    pub carte: Option<u64>,
    /// La taille choisie, en Go ; rien : « Automatique ».
    pub go: Option<u64>,
    pub contexte: u32,
    /// Le plus long contexte du modèle, et tous ceux que la page montre.
    pub max: u32,
    pub contextes: Vec<u32>,
    /// La place de chacun ; ceux que le moteur n'a pas comptés n'y sont pas.
    pub comptes: Vec<Compte>,
    /// Sa vision, qui s'ouvre avec lui sur la carte.
    pub projecteur: u64,
    /// Celles déjà faites de cet original.
    pub versions: &'a [Version],
}

/// Un contexte de la page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Contexte {
    pub tokens: u32,
    pub bytes: Option<u64>,
    pub available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// Ce que donnent une taille et un contexte.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Prevu {
    pub fits: bool,
    /// L'original y tient tel quel ; le reste dit la version en 8 bits qui s'écrirait quand même.
    pub already: bool,
    /// Ce qui déborderait, quand il n'y tient pas.
    pub ram: u64,
    pub bytes: u64,
    pub basis: &'static str,
    /// « Au moins tant de tokens sur 100 identiques » ; rien tant que le modèle n'a pas été étudié.
    pub same: Option<u32>,
    /// Sur la courbe : 1 est l'original.
    pub height: f64,
    /// Les bits de chaque couche, en moyenne.
    pub bits: Vec<f64>,
    /// Sa version déjà faite.
    pub made: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Taille {
    pub go: u64,
    #[serde(flatten)]
    pub prevu: Prevu,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bloc {
    pub context: u32,
    pub sizes: Vec<Taille>,
}

/// Quoi changer quand rien ne tient : une seule des deux.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Conseil {
    Context(u32),
    Go(u64),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choisi {
    pub card: u64,
    pub go: u64,
    pub context: u32,
    pub context_bytes: Option<u64>,
    /// Ce que le moteur prend pour calculer, et ce qu'Axolithe laisse libre.
    pub work_bytes: u64,
    pub keep: u64,
    #[serde(flatten)]
    pub prevu: Prevu,
    /// Les bits de chaque partie de chaque couche ; 0 : cette couche ne l'a pas.
    pub cells: Vec<Vec<u32>>,
    /// Les octets écrits quand chaque couche l'est en entier.
    pub written: Vec<u64>,
    pub advised: Option<Conseil>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Partie {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reste {
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Dessin {
    pub count: usize,
    pub parts: Vec<Partie>,
    /// Les octets de chaque partie dans l'original.
    pub cells: Vec<Vec<u64>>,
    pub rest: Reste,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Grille {
    pub layers: Option<Dessin>,
    pub contexts: Vec<Contexte>,
    pub grid: Vec<Bloc>,
    /// Rien sans carte ni taille choisie.
    pub forecast: Option<Choisi>,
    /// Ce que la conversion écrirait.
    #[serde(skip)]
    pub plan: Option<Plan>,
}

/// La taille d'une carte telle que la page la dit : « 12 » pour une carte qui se vend 12 Go et en donne un peu moins.
fn en_go(octets: u64) -> u64 {
    octets.div_ceil(GO).max(1)
}

/// Le tableau des parties, couche par couche : `lire` dit ce que vaut chacune.
struct Tableau<'a> {
    partage: &'a Partage,
    nombre: usize,
    parties: Vec<String>,
    /// La case de chaque tenseur : sa couche, et sa partie parmi celles qui s'arrondissent.
    cases: Vec<Option<(usize, Option<usize>)>>,
}

impl<'a> Tableau<'a> {
    fn new(partage: &'a Partage) -> Self {
        let couches = partage.original().couches();
        let rangs: HashMap<&str, usize> = couches
            .parties
            .iter()
            .enumerate()
            .map(|(rang, nom)| (nom.as_str(), rang))
            .collect();
        let cases = partage.original().tenseurs.iter().map(|un| {
            let (couche, partie) = couches.place(&un.nom)?;
            Some((couche, rangs.get(partie).copied()))
        });
        let cases = cases.collect();
        Tableau {
            partage,
            nombre: couches.nombre,
            parties: couches.parties,
            cases,
        }
    }

    fn remplir<T: Clone + Default>(&self, valeur: impl Fn(usize) -> T) -> Vec<Vec<T>> {
        let mut tableau = vec![vec![T::default(); self.parties.len()]; self.nombre];
        for (rang, case) in self.cases.iter().enumerate() {
            if let Some((couche, Some(partie))) = case {
                tableau[*couche][*partie] = valeur(rang);
            }
        }
        tableau
    }

    /// Les bits de chaque couche : ceux de ses parties qui s'arrondissent, chacune comptée pour ses poids.
    fn bits(&self, plan: &Plan) -> Vec<f64> {
        let mut couches = vec![(0u64, 0u64); self.nombre];
        let tenseurs = &self.partage.original().tenseurs;
        for ((un, genre), case) in tenseurs.iter().zip(&plan.types).zip(&self.cases) {
            if let Some((couche, Some(_))) = case {
                couches[*couche].0 += un.a(genre) * 8;
                couches[*couche].1 += un.valeurs;
            }
        }
        let moyenne = |(bits, valeurs): (u64, u64)| (bits as f64 / valeurs.max(1) as f64 * 10.0).round() / 10.0;
        couches.into_iter().map(moyenne).collect()
    }

    /// Où finit chaque couche dans le fichier écrit : le moteur (`llama-quantize`) y met d'abord ce qui n'est dans aucune, puis
    /// les couches dans leur ordre.
    fn ecrits(&self, plan: &Plan) -> Vec<u64> {
        let mut couches = vec![0u64; self.nombre];
        let mut fin = 0;
        let tenseurs = &self.partage.original().tenseurs;
        for ((un, genre), case) in tenseurs.iter().zip(&plan.types).zip(&self.cases) {
            match case {
                Some((couche, _)) => couches[*couche] += un.a(genre),
                None => fin += un.a(genre),
            }
        }
        for couche in &mut couches {
            fin += *couche;
            *couche = fin;
        }
        couches
    }

    fn dessin(&self) -> Option<Dessin> {
        let tenseurs = &self.partage.original().tenseurs;
        let reste = tenseurs.iter().zip(&self.cases).filter(|(_, case)| case.is_none());
        (self.nombre > 0 && !self.parties.is_empty()).then(|| Dessin {
            count: self.nombre,
            parts: self.parties.iter().cloned().map(|name| Partie { name }).collect(),
            cells: self.remplir(|rang| tenseurs[rang].octets),
            rest: Reste {
                bytes: reste.map(|(un, _)| un.octets).sum(),
            },
        })
    }
}

/// Une carte et un contexte, devenus de la place pour les poids.
struct Place {
    go: u64,
    memoire: u64,
    contexte: u32,
}

struct Calcul<'a> {
    partage: &'a Partage,
    tableau: Tableau<'a>,
    entier: Plan,
    demande: &'a Demande<'a>,
}

impl Calcul<'_> {
    fn compte(&self, contexte: u32) -> Option<Compte> {
        self.demande.comptes.iter().find(|un| un.contexte == contexte).copied()
    }

    fn memoire(&self, go: u64) -> u64 {
        match self.demande.carte {
            Some(carte) if en_go(carte) == go => carte,
            Some(_) | None => go * GO,
        }
    }

    fn a(&self, go: u64, contexte: u32) -> Place {
        Place {
            go,
            memoire: self.memoire(go),
            contexte,
        }
    }

    /// Ce que cette place donne, et le partage qui le donne. Un contexte que le moteur n'a pas compté ne tient nulle part.
    fn prevoir(&self, place: &Place) -> (Prevu, Plan) {
        let compte = self.compte(place.contexte);
        let marge = marge_de_carte(place.memoire as f64) as u64;
        let pris = compte.map(|un| un.octets + un.calcul + self.demande.projecteur + marge);
        let libre = pris.map_or(0, |pris| place.memoire.saturating_sub(pris));
        let entier = self.entier.carte <= libre;
        // Le partage d'une si grande place serait l'original tel quel : ce qui s'écrirait est la version plus légère la plus
        // fidèle.
        let plan = if entier {
            self.partage.huit().clone()
        } else {
            self.partage.pour(libre)
        };
        let (change, bas) = match self.partage.mesuree() {
            // Au plus tant de tokens changés sur 100 (inégalité de Pinsker).
            true => (100.0 * (plan.ecart.max(0.0) / 2.0).sqrt(), BAS_MESURE),
            false => (plan.ecart, BAS_ESTIME),
        };
        let made = self.demande.versions.iter().find(|version| {
            let sienne = &version.marque;
            (sienne.go, sienne.contexte, sienne.mesuree) == (place.go, place.contexte, self.partage.mesuree())
        });
        let made = made.map(|version| version.chemin.to_string_lossy().into_owned());
        let prevu = Prevu {
            fits: plan.tient,
            already: entier && self.demande.sert,
            ram: if plan.tient { 0 } else { plan.carte - libre },
            bytes: plan.octets,
            basis: if self.partage.mesuree() { "measured" } else { "estimate" },
            same: self.partage.mesuree().then(|| (100.0 - change).floor().max(0.0) as u32),
            height: ((1.0 - change / bas).max(0.0) * 1000.0).round() / 1000.0,
            bits: self.tableau.bits(&plan),
            made,
        };
        (prevu, plan)
    }

    fn permis(&self, contexte: u32) -> bool {
        contexte <= self.demande.max && self.compte(contexte).is_some()
    }

    fn contexte(&self, tokens: u32) -> Contexte {
        let trop = tokens > self.demande.max;
        let why = match (trop, self.compte(tokens)) {
            (true, _) => Some(Probleme::new(Code::LabContexteTropLong).avec("max", en_lettres(self.demande.max))),
            (false, None) => Some(Probleme::new(Code::LabContextePasCompte)),
            (false, Some(_)) => None,
        };
        Contexte {
            tokens,
            bytes: self.compte(tokens).filter(|_| !trop).map(|un| un.octets),
            available: why.is_none(),
            why: why.map(|why| why.texte()),
        }
    }

    /// Ce qui le ferait tenir. Sur sa carte, d'abord un contexte plus court ; à une taille choisie, d'abord une plus grande.
    fn conseil(&self, place: &Place, derniere: u64) -> Option<Conseil> {
        let tient = |go: u64, contexte: u32| self.prevoir(&self.a(go, contexte)).0.fits;
        let court = |go: u64| {
            let plus_courts = self.demande.contextes.iter().rev().copied();
            plus_courts
                .filter(|contexte| *contexte < place.contexte && self.permis(*contexte))
                .find(|contexte| tient(go, *contexte))
        };
        let grande = || (place.go + 1..=derniere).find(|go| tient(*go, place.contexte));
        let contexte = || court(place.go).map(Conseil::Context);
        match self.demande.go {
            None => contexte().or_else(|| grande().map(Conseil::Go)),
            Some(_) => grande().map(Conseil::Go).or_else(contexte),
        }
    }
}

/// « 256 K », « 1 M ».
fn en_lettres(contexte: u32) -> String {
    let court = en_court(contexte);
    let (nombre, unite) = court.split_at(court.len() - 1);
    format!("{nombre}\u{a0}{unite}")
}

pub fn prevoir(partage: &Partage, demande: &Demande<'_>) -> Grille {
    let calcul = Calcul {
        partage,
        tableau: Tableau::new(partage),
        entier: partage.entier(),
        demande,
    };
    // (La sienne y est toujours : plus petite que la première, ou plus grande que la dernière.)
    let premiere = demande.carte.map_or(*TAILLES.start(), en_go).min(*TAILLES.start());
    let derniere = demande.carte.map_or(0, en_go).max(*TAILLES.end());
    let permis = demande
        .contextes
        .iter()
        .copied()
        .filter(|contexte| calcul.permis(*contexte));
    let grid = permis.map(|context| Bloc {
        context,
        sizes: (premiere..=derniere)
            .map(|go| Taille {
                go,
                prevu: calcul.prevoir(&calcul.a(go, context)).0,
            })
            .collect(),
    });
    let grid = grid.collect();
    let choisie = demande.go.or(demande.carte.map(en_go));
    let choisi = choisie.filter(|_| calcul.permis(demande.contexte)).map(|go| {
        let place = calcul.a(go, demande.contexte);
        let (prevu, plan) = calcul.prevoir(&place);
        let compte = calcul.compte(place.contexte);
        let choisi = Choisi {
            card: place.memoire,
            go,
            context: place.contexte,
            context_bytes: compte.map(|un| un.octets),
            work_bytes: compte.map_or(0, |un| un.calcul),
            keep: marge_de_carte(place.memoire as f64) as u64,
            cells: calcul.tableau.remplir(|rang| plan.types[rang].bits),
            written: calcul.tableau.ecrits(&plan),
            advised: (!prevu.fits).then(|| calcul.conseil(&place, derniere)).flatten(),
            prevu,
        };
        (choisi, plan)
    });
    let (forecast, plan) = choisi.unzip();
    Grille {
        layers: calcul.tableau.dessin(),
        contexts: demande
            .contextes
            .iter()
            .map(|tokens| calcul.contexte(*tokens))
            .collect(),
        grid,
        forecast,
        plan,
    }
}
