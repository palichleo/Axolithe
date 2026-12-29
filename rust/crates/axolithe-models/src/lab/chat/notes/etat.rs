//! L'état que `llama-quantize --state-file` garde (`save_state`) : pour chaque tenseur, l'erreur que chaque type y fait. Avec un
//! essai de la sonde, elle devient ce que la réponse y perd.

use std::collections::HashMap;

use super::{Essai, Mesures};
use crate::fichiers::nom_du_type;

/// « DKL-V1 », la marque d'un état dont les erreurs attendent la sonde, et « BPW-V2 », celle de l'autre.
const MARQUES: [u64; 2] = [0x444B_4C2D_5631, 0x4250_572D_5632];
/// Un tenseur sans ses types : son nom vide, leur nombre, son choix, ses bornes, ses valeurs. Et un type : lui, ses bits, ses octets,
/// son erreur.
const TENSEUR: usize = 32;
const TYPE: usize = 24;

struct Lecture<'a>(&'a [u8]);

impl Lecture<'_> {
    fn prendre<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (siens, reste) = self.0.split_first_chunk::<N>()?;
        self.0 = reste;
        Some(*siens)
    }

    fn u64(&mut self) -> Option<u64> {
        self.prendre().map(u64::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.prendre().map(u32::from_le_bytes)
    }

    /// Un nombre d'éléments, qui tiennent dans ce qui reste : un fichier abîmé n'en annonce pas des milliards.
    fn nombre(&mut self, chacun: usize) -> Option<usize> {
        let nombre = usize::try_from(self.u64()?).ok()?;
        (nombre <= self.0.len() / chacun).then_some(nombre)
    }
}

/// Un tenseur, et l'erreur que chaque type y fait, sans unité.
type Erreurs = Vec<(String, Vec<(String, f64)>)>;

/// Rien s'il n'est pas de cette forme.
pub fn lire(octets: &[u8]) -> Option<Erreurs> {
    let mut lecture = Lecture(octets);
    if !MARQUES.contains(&lecture.u64()?) {
        return None;
    }
    lecture.u64()?;
    let mut tous = Vec::new();
    for _ in 0..lecture.nombre(TENSEUR)? {
        let longueur = lecture.u32()? as usize;
        let nom = String::from_utf8(lecture.0.get(..longueur)?.to_vec()).ok()?;
        lecture.0 = &lecture.0[longueur..];
        let types = lecture.nombre(TYPE)?;
        // Son choix, ses bornes, ses valeurs.
        lecture.prendre::<20>()?;
        let mut siens = Vec::new();
        for _ in 0..types {
            let genre = lecture.u32()?;
            // Ses bits, ses octets.
            lecture.prendre::<12>()?;
            siens.push((nom_du_type(genre), f64::from_bits(lecture.u64()?)));
        }
        tous.push((nom, siens));
    }
    lecture.0.is_empty().then_some(tous)
}

/// Ce que la réponse perd à chaque type : l'erreur d'un tenseur, ramenée à ce que la sonde a mesuré à l'un d'eux. Un tenseur
/// qu'elle n'a pas essayé n'y est pas.
pub fn mesures(erreurs: Erreurs, essais: &[Essai]) -> Mesures {
    let essais: HashMap<&str, &Essai> = essais.iter().map(|essai| (essai.tenseur.as_str(), essai)).collect();
    let siennes = erreurs.into_iter().filter_map(|(nom, erreurs)| {
        let essai = essais.get(nom.as_str())?;
        let (_, sienne) = erreurs
            .iter()
            .find(|(genre, _)| genre.eq_ignore_ascii_case(&essai.genre))?;
        let echelle = essai.ecart / sienne;
        (echelle.is_finite() && echelle > 0.0).then(|| {
            let siennes = erreurs.iter().map(|(genre, erreur)| (genre.clone(), erreur * echelle));
            (nom, siennes.collect())
        })
    });
    siennes.collect()
}
