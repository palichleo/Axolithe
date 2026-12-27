//! Ce que la conversion d'un fichier donnerait sur sa carte, ou à une taille choisie.

use serde::Serialize;

use super::{Couches, Fiche, Methode};
use crate::conversion::place_voulue;
use crate::placement::marge_de_carte;

const GO: u64 = 1 << 30;
/// Les tailles que la page fait choisir, en Go : de la plus petite carte utile à la plus grande courante.
const TAILLES: std::ops::RangeInclusive<u64> = 6..=48;
/// La note de l'INT8 : « Comme l'original ». Deux calculs d'un même original en 16 bits s'écartent déjà autant.
const COMME_L_ORIGINAL: u8 = 3;

/// La mémoire qu'une création prend à côté de son modèle, en octets (`memory` de la famille, d'après le moteur) : pour la
/// plus grande que ses workflows font, et pour la plus petite, en dessous de laquelle le moteur refuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Travail {
    pub grand: u64,
    pub petit: u64,
}

/// Ce que donne une taille.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Place {
    /// Il tourne : en entier sur la carte, ou une part en mémoire vive. Rien : Axolithe ne sait pas le faire
    /// tourner, ou sa famille ne dit pas ce qu'elle fait d'un modèle qui n'y tient pas en entier.
    pub fits: Option<bool>,
    /// Cette part, en octets : 0 quand il tient en entier.
    pub ram: u64,
    /// L'original y tient déjà en entier et sert tel quel.
    pub already: bool,
    /// Combien de couches restent sur la carte, dans l'ordre de `Couches::order`.
    pub layers: Option<usize>,
    /// De 0 (trop petit) à 3 (« Comme l'original »).
    pub quality: u8,
    /// La version déjà faite pour cette taille : son fichier.
    pub made: Option<String>,
}

/// Une taille de la glissière, en Go.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Taille {
    pub go: u64,
    #[serde(flatten)]
    pub place: Place,
}

/// La place du disque qu'une conversion demande, et celle qui reste.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Disque {
    pub needed: u64,
    pub free: u64,
    pub enough: bool,
}

/// Ce que donnerait la conversion pour la mémoire visée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Prevision {
    pub method: Methode,
    /// Le poids final, et le plus gros fichier à charger.
    pub bytes: u64,
    pub loaded: u64,
    /// La mémoire visée, et ce qui y est gardé libre.
    pub card: Option<u64>,
    pub keep: u64,
    /// Rien sans carte connue.
    #[serde(flatten)]
    pub place: Option<Place>,
    /// Quand il n'y tourne pas : la plus petite carte où il tourne, en Go.
    pub advised: Option<u64>,
    /// D'après la dernière conversion réussie ici ; rien avant la première.
    pub seconds: Option<u64>,
    pub disk: Option<Disque>,
    /// La même chose à chaque taille : la page suit la glissière sans rien redemander.
    pub sizes: Vec<Taille>,
}

/// Ce que donne une carte dont `libre` octets sont pour lui : rien d'un fichier qui ne se convertit pas.
fn placer(fiche: &Fiche, couches: Option<&Couches>, libre: u64) -> Option<Place> {
    let charge = fiche.loaded_bytes?;
    if !fiche.runs {
        return Some(Place {
            quality: COMME_L_ORIGINAL,
            made: fiche.converted.clone(),
            ..Place::default()
        });
    }
    let travail = fiche.travail.map_or(0, |travail| travail.grand);
    let entier = charge.saturating_add(travail) <= libre;
    // Un modèle de création se fait aussi quand une part attend en mémoire vive (`runner/models/pool.py`).
    let fits = match fiche.travail {
        _ if entier => Some(true),
        travail => travail.map(|travail| travail.petit <= libre),
    };
    let ram = match (fits, entier) {
        (Some(true), false) => charge.saturating_add(travail).saturating_sub(libre).min(charge),
        _ => 0,
    };
    Some(Place {
        fits,
        ram,
        already: fiche.sert && fiche.original.saturating_add(travail) <= libre,
        layers: couches.filter(|_| fits == Some(true)).map(|couches| match ram {
            0 => couches.count,
            _ => couches.sur_la_carte(libre.saturating_sub(travail)),
        }),
        quality: if fits == Some(false) { 0 } else { COMME_L_ORIGINAL },
        made: fiche.converted.clone(),
    })
}

/// La prévision de `fiche` pour `carte` octets de mémoire (rien : pas de carte connue), `garde` laissés libres (rien : la
/// marge habituelle d'une carte), à `vitesse` octets par seconde ; `disque` : la place libre, et ce qu'un téléchargement doit
/// encore écrire. Rien d'un fichier qui ne se convertit pas.
pub fn prevoir(
    fiche: &Fiche,
    couches: Option<&Couches>,
    carte: Option<u64>,
    garde: Option<u64>,
    vitesse: Option<f64>,
    disque: Option<(u64, u64)>,
) -> Option<Prevision> {
    let (method, bytes, loaded) = (fiche.method?, fiche.converted_bytes?, fiche.loaded_bytes?);
    let marge = |carte: u64| garde.unwrap_or_else(|| marge_de_carte(carte as f64) as u64);
    let sur = |carte: u64| placer(fiche, couches, carte.saturating_sub(marge(carte)));
    let place = carte.and_then(sur);
    // La plus petite carte, en Go entiers, où il tourne avec sa place gardée : jamais plus que le double de tout.
    let plafond = fiche.travail.map_or(0, |travail| travail.grand) + loaded + garde.unwrap_or_default();
    let advised = place.as_ref().filter(|place| place.fits == Some(false)).and_then(|_| {
        (1..=2 * plafond.div_ceil(GO) + 1).find(|go| sur(*go * GO).is_some_and(|place| place.fits == Some(true)))
    });
    let derniere = carte.map_or(0, |carte| carte.div_ceil(GO)).max(*TAILLES.end());
    Some(Prevision {
        method,
        bytes,
        loaded,
        card: carte,
        keep: carte.map_or(garde.unwrap_or_default(), marge),
        place,
        advised,
        seconds: vitesse.map(|vitesse| (bytes as f64 / vitesse).ceil() as u64),
        disk: disque.map(|(free, reserve)| {
            let needed = place_voulue(bytes, reserve);
            Disque {
                needed,
                free,
                enough: free >= needed,
            }
        }),
        sizes: (*TAILLES.start()..=derniere)
            .filter_map(|go| {
                Some(Taille {
                    go,
                    place: sur(go * GO)?,
                })
            })
            .collect(),
    })
}
