//! Ce que la page d'un LLM dit de ce qui devine ses mots suivants (la tête MTP, un devineur à part) : où il en est, et ce que
//! ce modèle écrit par seconde avec et sans lui, d'après ce que ses lancements ont noté (`constats.rs`). Rien n'est lancé.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use axolithe_models::faits::{Devineur, EtatDevineur};
use axolithe_models::gguf::morceaux;
use axolithe_models::reglages::{Mtp, Options};
use serde_json::{Value, json};

use super::constats::Constat;
use super::devine::{self, Avis};
use super::{Moteur, TOUTES_LES_COUCHES};
use crate::etat::EtatModele;

/// Les clés d'un lancement dans les constats : sans deviner les mots suivants, puis en les devinant. `dflash` : la clé du
/// devineur à part (`devineur::cle_dflash`) ; rien : la tête MTP du modèle.
pub(super) fn cles(placee: &str, fichiers: f64, moteur: &str, dflash: Option<&str>) -> (String, String) {
    let constat = |mtp| {
        let options = Options {
            mtp,
            ..Options::default()
        };
        json!([placee, fichiers, moteur, options]).to_string()
    };
    let avec = constat(Mtp::Always);
    let avec = match dflash {
        Some(dflash) => json!([avec, dflash]).to_string(),
        None => avec,
    };
    (constat(Mtp::Auto), avec)
}

/// Ce que la clé d'un constat dit d'un lancement.
struct Lue {
    placee: String,
    fichiers: f64,
    moteur: String,
    /// Il devinait : avec le fichier DFLASH de cette clé, ou avec la tête du modèle.
    devinait: Option<Option<String>>,
}

fn lire(cle: &str) -> Option<Lue> {
    let lue: Value = serde_json::from_str(cle).ok()?;
    match lue.as_array()?.as_slice() {
        [avec, dflash] => {
            let dflash = dflash.as_str().filter(|dflash| lire_dflash(dflash).is_some())?;
            Some(Lue {
                devinait: Some(Some(dflash.to_string())),
                ..lire(avec.as_str()?)?
            })
        }
        [placee, fichiers, moteur, options] => Some(Lue {
            placee: placee.as_str()?.to_string(),
            fichiers: fichiers.as_f64()?,
            moteur: moteur.as_str()?.to_string(),
            devinait: (options["mtp"] == json!(Mtp::Always)).then_some(None),
        }),
        _ => None,
    }
}

/// Le fichier DFLASH de cette clé, ses octets, et le moteur qui l'a eu.
fn lire_dflash(cle: &str) -> Option<(String, u64, String)> {
    let lue: Value = serde_json::from_str(cle).ok()?;
    match lue.as_array()?.as_slice() {
        [genre, fichier, octets, moteur] if genre == "dflash" => Some((
            fichier.as_str()?.to_string(),
            octets.as_u64()?,
            moteur.as_str()?.to_string(),
        )),
        _ => None,
    }
}

/// Le réglage du moment d'un LLM.
#[derive(Debug, Clone)]
pub struct Moment<'a> {
    pub modele: &'a str,
    pub projecteur: &'a str,
    pub contexte: u32,
    pub couches_gpu: i64,
    pub moteur: &'a str,
    pub mtp: Mtp,
    /// Ses cartes, telles que son lancement les recevrait (rien : aucune donnée) ; `None` : personne ne le sait.
    pub cartes: Option<Option<Vec<String>>>,
}

/// Ce qu'un réglage a montré, avec et sans.
#[derive(Default)]
struct Vu {
    /// La dernière fois, et la suivante à la même seconde passe après.
    vu: u64,
    moteur: String,
    /// C'est celui du moment.
    du_moment: bool,
    sans: Constat,
    avec: Constat,
}

impl Vu {
    fn dit_une_vitesse(&self) -> bool {
        [&self.sans, &self.avec]
            .iter()
            .any(|constat| devine::vitesse(&constat.reponses).is_some())
    }
}

/// Celui du moment, sinon le plus récent.
fn choisir<'a>(vus: impl Iterator<Item = &'a Vu>) -> Option<&'a Vu> {
    vus.max_by_key(|vu| (vu.du_moment, vu.vu))
}

fn octets(chemin: &Path) -> u64 {
    std::fs::metadata(chemin).map_or(0, |infos| infos.len())
}

impl Moteur {
    /// Dit où en est ce `devineur`, et ses vitesses. Rien n'est dit d'un modèle dont le fichier a changé depuis.
    pub fn juger(&self, moment: &Moment<'_>, devineur: &mut Devineur) {
        let (ouvert, en_cours) = {
            let interieur = self.verrou();
            let la = matches!(interieur.etat, EtatModele::Loading | EtatModele::Ready);
            let sien = interieur
                .du_chat
                .as_ref()
                .is_some_and(|(modele, _)| la && modele == moment.modele);
            (
                interieur.pose.as_ref().filter(|_| sien).map(|pose| pose.cle.clone()),
                sien.then(|| interieur.constat.cle.clone()),
            )
        };
        let siens: u64 = morceaux(Path::new(moment.modele))
            .iter()
            .map(|morceau| octets(morceau))
            .sum();
        let siens = siens + octets(Path::new(moment.projecteur));
        let du_moment = |placee: &str, lue: &[Value], moteur: &str| match &ouvert {
            Some(ouvert) => placee == ouvert,
            None => {
                lue[2] == moment.contexte
                    && lue[3] == moment.couches_gpu
                    && moteur == moment.moteur
                    && moment.cartes.as_ref().is_none_or(|cartes| lue[4] == json!(cartes))
            }
        };
        // La tête du modèle n'a pas de fichier à part ; les autres sont reconnus à leur fichier et à sa taille.
        let le_sien = |pose: Option<&str>| match pose {
            Some(cle) => lire_dflash(cle)
                .is_some_and(|(fichier, taille, _)| fichier == devineur.path && taille == octets(Path::new(&fichier))),
            None => devineur.path.is_empty(),
        };
        let mut vus: BTreeMap<(String, String), Vu> = BTreeMap::new();
        let mut refuses: BTreeSet<String> = BTreeSet::new();
        for (cle, vu, constat) in self.options.constats.toutes() {
            if let Some((_, _, moteur)) = lire_dflash(&cle).filter(|_| le_sien(Some(&cle))) {
                if constat.refuse() || constat.inconnu {
                    refuses.insert(moteur);
                }
                continue;
            }
            let Some(lue) = lire(&cle) else { continue };
            let placee: Value = serde_json::from_str(&lue.placee).unwrap_or_default();
            let Some(place) = placee.as_array().filter(|place| place.len() == 5) else {
                continue;
            };
            if place[0] != moment.modele || place[1] != moment.projecteur || lue.fichiers != siens as f64 {
                continue;
            }
            if lue.devinait.as_ref().is_some_and(|dflash| !le_sien(dflash.as_deref())) {
                continue;
            }
            let entree = vus.entry((lue.placee.clone(), lue.moteur.clone())).or_default();
            entree.vu = entree.vu.max(vu);
            entree.du_moment = du_moment(&lue.placee, place, &lue.moteur);
            entree.moteur = lue.moteur;
            if lue.devinait.is_some() {
                entree.avec = constat;
            } else {
                entree.sans = constat;
            }
        }
        if let Some(vu) = choisir(vus.values().filter(|vu| vu.dit_une_vitesse())) {
            devineur.with = devine::vitesse(&vu.avec.reponses);
            devineur.without = devine::vitesse(&vu.sans.reponses);
        }
        let rien = Vu {
            moteur: moment.moteur.to_string(),
            ..Vu::default()
        };
        let vu = choisir(vus.values()).unwrap_or(&rien);
        let sert = en_cours
            .as_deref()
            .and_then(lire)
            .is_some_and(|lue| lue.devinait.is_some());
        devineur.auto |= self.options.mtp_essaye;
        devineur.state = self.etat_du_devineur(moment, devineur, vu, refuses.contains(&vu.moteur), sert);
    }

    fn etat_du_devineur(
        &self,
        moment: &Moment<'_>,
        devineur: &Devineur,
        vu: &Vu,
        refuse: bool,
        sert: bool,
    ) -> EtatDevineur {
        let automatique = moment.mtp == Mtp::Auto;
        let pose = !devineur.path.is_empty();
        if moment.mtp == Mtp::Never {
            return EtatDevineur::Off;
        }
        if devineur.state == EtatDevineur::Missing {
            return EtatDevineur::Missing;
        }
        if sert {
            return EtatDevineur::Used;
        }
        if automatique && !devineur.auto {
            return EtatDevineur::Paused;
        }
        if refuse {
            return EtatDevineur::Refused;
        }
        // Des couches choisies à la main ne lui laissent pas sa place ; au processeur, il ne se mesure pas.
        let a_la_main = automatique && moment.couches_gpu != TOUTES_LES_COUCHES;
        if a_la_main || moment.couches_gpu == 0 {
            return EtatDevineur::NoRoom;
        }
        if vu.avec.sans_place {
            return if vu.avec.non_mesure {
                EtatDevineur::Unmeasured
            } else {
                EtatDevineur::NoRoom
            };
        }
        let deja = if vu.avec.lancements > 0 {
            EtatDevineur::Used
        } else {
            EtatDevineur::Untried
        };
        if !automatique {
            return deja;
        }
        match devine::avis(&vu.sans, &vu.avec, pose) {
            Avis::Refuse => EtatDevineur::Refused,
            Avis::Deborde => EtatDevineur::NoRoom,
            Avis::Ralentit => EtatDevineur::Slower,
            Avis::Sert => deja,
            Avis::Essai(_) => EtatDevineur::Untried,
        }
    }
}

#[cfg(test)]
mod essais;
