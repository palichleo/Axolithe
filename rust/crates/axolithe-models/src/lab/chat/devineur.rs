//! Ce qui devinera les mots suivants d'une version : le devineur posé à part de son modèle (un fichier DFLASH, une tête MTP), sinon la tête
//! que ce modèle porte. C'est l'ordre du lancement (`faits::devineur`), et un seul sert. Sa place se lit dans ses fichiers, contexte par
//! contexte ; sans lui, elle va aux poids de la version.

use std::collections::BTreeMap;
use std::path::Path;

use super::carnet::Etude;
use crate::faits::GenreDevineur;
use crate::gguf::dflash;
use crate::gguf::nature::fiche;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Devineur {
    pub genre: GenreDevineur,
    /// Ce qu'il prend à la carte avec chaque contexte, ses poids compris, en octets.
    places: BTreeMap<u32, u64>,
}

impl Devineur {
    /// `a_part` : le fichier posé à part, s'il y en a un. Rien : ce modèle n'a pas de quoi deviner.
    pub fn de(etude: &Etude, a_part: Option<&Path>) -> Option<Devineur> {
        a_part
            .and_then(|fichier| Devineur::a_part(etude, fichier))
            .or_else(|| Devineur::sa_tete(etude))
    }

    /// Rien d'un fichier qui n'est pas entier : le moteur ne l'ouvrirait pas.
    fn a_part(etude: &Etude, fichier: &Path) -> Option<Devineur> {
        let place = |contexte: u32| Some((contexte, dflash::octets(fichier, contexte, 1)? as u64));
        let places: Option<BTreeMap<_, _>> = etude.comptes.iter().map(|compte| place(compte.contexte)).collect();
        let genre = if fiche(fichier).tete {
            GenreDevineur::Mtp
        } else {
            GenreDevineur::Dflash
        };
        Some(Devineur { genre, places: places? })
    }

    fn sa_tete(etude: &Etude) -> Option<Devineur> {
        let poids = etude.original.tete()?;
        let places = etude
            .comptes
            .iter()
            .map(|compte| (compte.contexte, poids + compte.tete));
        Some(Devineur {
            genre: GenreDevineur::Mtp,
            places: places.collect(),
        })
    }

    pub fn prend(&self, contexte: u32) -> u64 {
        self.places.get(&contexte).copied().unwrap_or_default()
    }
}
