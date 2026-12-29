//! Ce que donnent chaque taille de carte et chaque contexte : la page suit ses deux glissières sans rien redemander.

mod tableau;

use std::collections::{BTreeMap, HashMap};

use axolithe_core::{Code, Probleme};
use serde::{Deserialize, Serialize};

use self::tableau::Tableau;
use super::carnet::{DERNIER, Melange};
use super::devineur::Devineur;
use super::fiche::Surs;
use super::nommer::{Niveau, Nom, egale, nommer};
use super::notes::entieres::Lecture;
use super::notes::{Arrondi, Notes};
use super::partage::{Partage, Plan};
use super::types::Type;
use super::{Version, en_court};
use crate::faits::GenreDevineur;
use crate::origine::Signature;
use crate::placement::marge_de_carte;

const GO: u64 = 1 << 30;
/// Les tailles que la page fait choisir, en Go : les mêmes que pour une image.
const TAILLES: std::ops::RangeInclusive<u64> = 6..=48;
/// Où la courbe touche le bas : tant de tokens changés sur 100 pour un modèle étudié, tant perdu de chaque poids sinon.
const BAS_MESURE: f64 = 30.0;
const BAS_ESTIME: f64 = 0.33;
/// Deux sommes des mêmes nombres, dans un autre ordre, diffèrent d'un rien : l'une n'en est pas plus fidèle.
const PAREIL: f64 = 1.0 - 1e-9;

/// La place d'un contexte, comptée par le moteur, en octets : la conversation, et les tampons où la carte calcule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Compte {
    pub contexte: u32,
    pub octets: u64,
    pub calcul: u64,
    /// Ce qu'il faut de plus à sa tête pour deviner les mots suivants, quand il en a une ; ses poids n'y sont pas.
    pub tete: u64,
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
    /// De quoi deviner ses mots suivants ; et si sa place se garde sur la carte.
    pub devineur: Option<&'a Devineur>,
    pub devine: bool,
    /// Celles déjà faites de cet original.
    pub versions: &'a [Version],
    /// Ce qu'une étude en a appris, comment la version s'arrondira, et les mélanges connus pour lui.
    pub notes: Option<&'a Notes>,
    pub arrondi: Arrondi,
    pub connus: &'a BTreeMap<String, Melange>,
    /// La recette que la version suivrait d'un bout à l'autre ; rien : cet ordinateur ne le peut pas, ou personne ne l'a étudié.
    pub suivie: Option<&'a Signature>,
    /// Quand cet ordinateur ne le peut pas, ce qu'il faut en dire : qui l'écrira, et pourquoi.
    pub outil: Option<&'a str>,
}

/// Un contexte de la page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Contexte {
    pub tokens: u32,
    pub bytes: Option<u64>,
    /// Ce qu'y prend ce qui devine ses mots.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guess: Option<u64>,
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
    /// « Au moins tant de tokens sur 100 identiques » ; rien quand personne n'a comparé ses réponses.
    pub same: Option<u32>,
    /// Sur la courbe : 1 est l'original.
    pub height: f64,
    /// Les bits de chaque couche, en moyenne.
    pub bits: Vec<f64>,
    /// Sa version déjà faite.
    pub made: Option<String>,
    /// Le type de chaque case de `Dessin`, couche par couche : son rang dans `Grille::types`, un signe chacun ; « - » : une case vide.
    pub types: String,
    #[serde(skip)]
    plan: Vec<Option<&'static Type>>,
    /// Combien des mélanges connus (`Grille::known`) sont plus fidèles qu'elle ; son nom, et sa bulle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank: Option<usize>,
    /// Le plus fidèle des mélanges connus dont elle est aussi près de l'original, à la mesure près, en prenant moins à la carte que lui.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub equals: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// Ses tokens sûrs : prévus, ou comptés quand elle est faite.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub safe: Option<Surs>,
    /// Le temps de l'écrire, d'après la dernière fois ; et ce qui manque sur le disque (`Grille::completer`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
    pub short: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Taille {
    pub go: u64,
    /// De `bytes`, ce que la carte porte, et la table que le moteur lit sur le disque. (La tête qui devine n'est ni dans l'un ni dans l'autre.)
    pub card: u64,
    pub table: u64,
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
    /// Les octets de chaque partie dans l'original, et ses poids.
    pub cells: Vec<Vec<u64>>,
    pub weights: Vec<Vec<u64>>,
    /// Tant de tokens sur 100 changent quand elle seule passe au type le plus léger ; rien quand personne n'a comparé, ou d'une case que les
    /// textes n'ont pas traversée.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed: Option<Vec<Vec<Option<f64>>>>,
    /// La famille de textes à laquelle chaque partie sert surtout, et ce qui y changerait.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serves: Option<Vec<Vec<Option<Sert>>>>,
    pub rest: Reste,
}

/// `kind` : une famille de la recette ; rien : elle sert un peu à tout.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sert {
    pub kind: Option<String>,
    pub changed: f64,
}

/// Un type employé ici ; `weighs` : les octets d'un poids.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Employe {
    pub name: &'static str,
    pub bits: u32,
    pub weighs: f64,
}

/// Un mélange de l'outil du moteur, et ce que pèserait ce modèle écrit ainsi.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Connu {
    pub name: String,
    pub bytes: u64,
    /// Ce que la carte en porterait.
    pub card: u64,
}

/// Les mélanges connus, du plus fidèle au moins fidèle pour ce modèle.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Connus {
    pub versions: Vec<Connu>,
}

/// Ce qui devine ses mots, et si sa place se garde.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Devine {
    pub kind: GenreDevineur,
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Grille {
    pub layers: Option<Dessin>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guess: Option<Devine>,
    pub contexts: Vec<Contexte>,
    pub types: Vec<Employe>,
    /// Rien tant qu'il n'a pas été étudié : leur ordre ne se sait pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub known: Option<Connus>,
    pub grid: Vec<Bloc>,
    /// Rien sans carte ni taille choisie.
    pub forecast: Option<Choisi>,
    /// Ce que la conversion écrirait, et le mélange connu que cela vaut.
    #[serde(skip)]
    pub plan: Option<Plan>,
    #[serde(skip)]
    pub vaut: Option<String>,
}

impl Grille {
    /// De chaque taille, d'après ce qu'elle pèse : le temps de l'écrire, et ce qui manque sur le disque.
    pub fn completer(&mut self, dire: impl Fn(u64) -> (Option<u64>, u64)) {
        for taille in self.grid.iter_mut().flat_map(|bloc| &mut bloc.sizes) {
            (taille.prevu.seconds, taille.prevu.short) = dire(taille.prevu.bytes);
        }
    }
}

/// La taille d'une carte telle que la page la dit : « 12 » pour une carte qui se vend 12 Go et en donne un peu moins.
fn en_go(octets: u64) -> u64 {
    octets.div_ceil(GO).max(1)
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
    /// Les mélanges connus, du plus fidèle au moins fidèle : ceux de la page, puis ceux qu'un nom de fichier peut dire. Et ce que la carte
    /// porterait de chacun.
    connus: Vec<(String, Lecture)>,
    tous: Vec<(String, Lecture)>,
    portes: BTreeMap<String, u64>,
}

impl Calcul<'_> {
    fn compte(&self, contexte: u32) -> Option<Compte> {
        self.demande.comptes.iter().find(|un| un.contexte == contexte).copied()
    }

    /// Ce qui devine ses mots garde sa place, quand on en veut.
    fn devine(&self, contexte: u32) -> u64 {
        let devineur = self.demande.devineur.filter(|_| self.demande.devine);
        devineur.map_or(0, |devineur| devineur.prend(contexte))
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
        let a_cote = self.demande.projecteur + self.devine(place.contexte) + marge;
        let pris = compte.map(|un| un.octets + un.calcul + a_cote);
        let libre = pris.map_or(0, |pris| place.memoire.saturating_sub(pris));
        let entier = self.entier.carte <= libre;
        let made = self.deja_faite(place);
        // Le partage d'une si grande place serait l'original tel quel : ce qui s'écrirait est la version plus légère la plus
        // fidèle.
        let plan = if entier {
            self.partage.huit().clone()
        } else {
            self.partage.pour(libre)
        };
        let lecture = self.lecture(&plan);
        let (change, bas) = match &lecture {
            Some(lecture) => (100.0 * (1.0 - lecture.memes), BAS_MESURE),
            None => (plan.ecart, BAS_ESTIME),
        };
        let a_ranger = lecture.as_ref().filter(|_| !self.connus.is_empty());
        let rang = |sienne: &Lecture| {
            let devant = |(_, autre): &&(String, Lecture)| autre.ecart() < sienne.ecart() * PAREIL;
            self.connus.iter().filter(devant).count()
        };
        let portes = self.partage.portes(&plan);
        let pareil = |sienne: &Lecture| {
            let plus_lourd = |nom: &String| self.portes.get(nom).is_some_and(|siens| *siens > portes);
            let vaut = |(nom, autre): &&(String, Lecture)| plus_lourd(nom) && egale(sienne, autre);
            Some(self.connus.iter().find(vaut)?.0.clone())
        };
        let nom = self.nom(made, a_ranger);
        let comptes = made.and_then(|version| version.surs);
        let prevu = Prevu {
            fits: plan.tient,
            already: entier && self.demande.sert,
            ram: if plan.tient { 0 } else { plan.carte - libre },
            bytes: plan.octets,
            basis: if self.partage.mesuree() { "measured" } else { "estimate" },
            same: self.partage.mesuree().then(|| (100.0 - change).floor().max(0.0) as u32),
            height: ((1.0 - change / bas).max(0.0) * 1000.0).round() / 1000.0,
            bits: self.tableau.bits(&plan),
            made: made.map(|version| version.chemin.to_string_lossy().into_owned()),
            plan: self.tableau.genres(&plan),
            rank: a_ranger.map(rang),
            equals: a_ranger.and_then(pareil),
            name: nom.as_ref().map(|nom| nom.nom.clone()),
            said: nom
                .map(|nom| nom.bulle)
                .or_else(|| self.demande.outil.map(str::to_string)),
            safe: comptes.or_else(|| Surs::prevus(lecture.as_ref()?)),
            ..Prevu::default()
        };
        (prevu, plan)
    }

    /// Sa version, déjà faite pour cette taille et ce contexte. Une version sans nom ne tient pas lieu de celle qui en aurait un.
    fn deja_faite(&self, place: &Place) -> Option<&Version> {
        let suivie = self.demande.suivie;
        let sienne = |version: &&Version| {
            let marque = &version.marque;
            (marque.go, marque.contexte, marque.etudiee) == (place.go, place.contexte, self.partage.etudiee())
                && marque.devine == self.demande.devine
                && (marque.recette.is_some() || suivie.is_none())
        };
        let siennes = self.demande.versions.iter().filter(sienne);
        siennes.max_by_key(|version| {
            let recette = version.marque.recette.as_ref();
            (recette.is_some(), recette == suivie)
        })
    }

    /// Son nom, et sa bulle.
    fn nom(&self, faite: Option<&Version>, lecture: Option<&Lecture>) -> Option<Nom> {
        match (
            faite.map(|version| version.marque.recette.as_ref()),
            self.demande.suivie,
        ) {
            // Déjà faite, elle garde le nom qu'elle porte ; ce que vaut celle d'une autre recette, personne ne l'a pesé.
            (Some(sienne), suivie) if sienne != suivie => Some(nommer(sienne?, Niveau::Inconnu)),
            (_, suivie) => Some(nommer(suivie?, Niveau::de(lecture?, &self.connus))),
        }
    }

    /// Ce qui se dit de la version de ce plan ; rien quand personne n'a comparé ses réponses.
    fn lecture(&self, plan: &Plan) -> Option<Lecture> {
        let siens = super::types_a_ecrire(self.partage.original(), plan);
        let types = siens.iter().map(|(nom, genre)| (&**nom, &**genre));
        self.demande.notes?.lecture(types, self.demande.arrondi)
    }

    /// Le plus fidèle des mélanges connus que vaudrait la version de ce plan.
    fn vaut(&self, plan: &Plan) -> Option<String> {
        match Niveau::de(&self.lecture(plan)?, &self.tous) {
            Niveau::Vaut(melange) => Some(melange.to_string()),
            Niveau::Moins | Niveau::Inconnu => None,
        }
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
            guess: self.demande.devineur.map(|devineur| devineur.prend(tokens)),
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

/// Les mélanges connus, du plus fidèle au moins fidèle, ce que pèserait chacun, et ce que la carte en porterait. Aucun quand l'étude ne sait
/// pas ce que l'un d'eux perd.
fn connus(partage: &Partage, demande: &Demande<'_>) -> Vec<(String, Lecture, (u64, u64))> {
    let peser = |(nom, melange): (&String, &Melange)| {
        let lecture = demande.notes?.lecture_connue(nom, melange)?;
        Some((nom.clone(), lecture, partage.pese(melange)))
    };
    let tous: Option<Vec<_>> = demande.connus.iter().map(peser).collect();
    let mut tous = tous.unwrap_or_default();
    tous.sort_by(|(_, une, _), (_, autre, _)| une.ecart().total_cmp(&autre.ecart()));
    tous
}

/// Le signe d'un rang : 0 à 9, puis a à z.
fn signe(rang: usize) -> char {
    u32::try_from(rang)
        .ok()
        .and_then(|rang| char::from_digit(rang, 36))
        .unwrap_or('-')
}

pub fn prevoir(partage: &Partage, demande: &Demande<'_>) -> Grille {
    let connus = connus(partage, demande);
    let lectures = connus.iter().map(|(nom, lecture, _)| (nom.clone(), lecture.clone()));
    let montre = |nom: &str| nom != DERNIER;
    let calcul = Calcul {
        partage,
        tableau: Tableau::new(partage),
        entier: partage.entier(),
        demande,
        connus: lectures.clone().filter(|(nom, _)| montre(nom)).collect(),
        tous: lectures.collect(),
        portes: connus
            .iter()
            .map(|(nom, _, (_, portes))| (nom.clone(), *portes))
            .collect(),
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
            .map(|go| {
                let (prevu, plan) = calcul.prevoir(&calcul.a(go, context));
                Taille {
                    go,
                    card: partage.portes(&plan),
                    table: partage.lus(&plan),
                    prevu,
                }
            })
            .collect(),
    });
    let mut grid: Vec<Bloc> = grid.collect();
    // Les types employés, du plus fin au plus léger ; chaque taille dit les siens par leur rang.
    let tailles = || grid.iter().flat_map(|bloc| &bloc.sizes);
    let mut employes: Vec<&'static Type> = tailles()
        .flat_map(|taille| taille.prevu.plan.iter().flatten().copied())
        .collect();
    employes.sort_by(|un, autre| {
        autre
            .bits_par_valeur()
            .total_cmp(&un.bits_par_valeur())
            .then(un.nom.cmp(autre.nom))
    });
    employes.dedup();
    let rangs: HashMap<&str, char> = employes
        .iter()
        .enumerate()
        .map(|(rang, un)| (un.nom, signe(rang)))
        .collect();
    let dire = |prevu: &mut Prevu| {
        let siens = std::mem::take(&mut prevu.plan);
        let signe = |un: &Option<&'static Type>| un.and_then(|un| rangs.get(un.nom)).copied().unwrap_or('-');
        prevu.types = siens.iter().map(signe).collect();
    };
    for taille in grid.iter_mut().flat_map(|bloc| &mut bloc.sizes) {
        dire(&mut taille.prevu);
    }
    let choisie = demande.go.or(demande.carte.map(en_go));
    let choisi = choisie.filter(|_| calcul.permis(demande.contexte)).map(|go| {
        let place = calcul.a(go, demande.contexte);
        let (mut prevu, plan) = calcul.prevoir(&place);
        dire(&mut prevu);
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
        vaut: plan.as_ref().and_then(|plan| calcul.vaut(plan)),
        layers: calcul.tableau.dessin(demande.notes),
        guess: demande.devineur.map(|devineur| Devine {
            kind: devineur.genre,
            on: demande.devine,
        }),
        types: employes
            .iter()
            .map(|un| Employe {
                name: un.nom,
                bits: un.bits,
                weighs: un.bits_par_valeur() / 8.0,
            })
            .collect(),
        known: (!connus.is_empty()).then(|| Connus {
            versions: connus
                .into_iter()
                .filter(|(nom, ..)| montre(nom))
                .map(|(name, _, (bytes, card))| Connu { name, bytes, card })
                .collect(),
        }),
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
