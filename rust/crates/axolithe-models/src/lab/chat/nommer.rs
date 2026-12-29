//! Où une version se range parmi les mélanges connus, comment elle s'appelle, et ce que sa bulle en dit. La règle tient ici : la prévision et
//! la page montrent ce qu'elle rend, tel quel.

use axolithe_core::{Code, Probleme};

use super::notes::entieres::Lecture;
use crate::origine::Signature;

/// Un écart prévu se trompe de cet ordre : plus près, deux versions se valent, et aucune n'est dite plus fidèle. Elle ne prend le nom d'un
/// mélange que si le sien est plus petit d'autant : le nom d'un fichier reste.
const MARGE: f64 = 0.1;

/// Où une version se range parmi les mélanges connus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Niveau<'a> {
    /// Elle vaut au moins celui-ci : le plus fidèle de ceux qu'elle vaut.
    Vaut(&'a str),
    /// Moins fidèle que tous.
    Moins,
    /// Personne ne l'a pesée, ou elle est trop près du dernier : il n'y a rien à en dire.
    Inconnu,
}

impl Niveau<'_> {
    /// `connus` : du plus fidèle au moins fidèle.
    pub fn de<'a>(sienne: &Lecture, connus: &'a [(String, Lecture)]) -> Niveau<'a> {
        let vaut = |(_, autre): &&(String, Lecture)| sienne.nettement_sous(autre, 1.0 - MARGE);
        match connus.iter().find(vaut) {
            Some((nom, _)) => Niveau::Vaut(nom),
            None if connus
                .last()
                .is_some_and(|(_, dernier)| sienne.ecart() > dernier.ecart()) =>
            {
                Niveau::Moins
            }
            None => Niveau::Inconnu,
        }
    }
}

/// À la mesure près, elle est aussi fidèle que cet autre.
pub fn egale(sienne: &Lecture, autre: &Lecture) -> bool {
    let (sien, autre) = (sienne.ecart(), autre.ecart());
    (sien - autre).abs() <= MARGE * autre
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nom {
    /// Une vingtaine de signes au plus.
    pub nom: String,
    /// Sa bulle, entière.
    pub bulle: String,
}

/// Le nom d'une version qui a suivi cette recette d'un bout à l'autre. (Une autre n'en a pas : la page dit « Votre version ».)
pub fn nommer(suivie: &Signature, niveau: Niveau<'_>) -> Nom {
    let recette = Probleme::new(Code::LabVersion).avec("recette", &suivie.nom);
    let vaut = match niveau {
        Niveau::Vaut(melange) => Some(Probleme::new(Code::LabVersionVaut).avec("melange", melange)),
        Niveau::Moins => Some(Probleme::new(Code::LabVersionMoins)),
        Niveau::Inconnu => None,
    };
    let phrases = [Some(recette), vaut].into_iter().flatten();
    Nom {
        nom: suivie.nom.clone(),
        bulle: phrases.map(|phrase| phrase.texte()).collect::<Vec<_>>().join(" "),
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::lab::chat::notes::Ecarts;

    #[test]
    fn une_version_ne_vaut_un_melange_que_nettement() {
        let ecart = |all: f64| {
            Lecture::de_la_somme(&Ecarts {
                all,
                ..Ecarts::default()
            })
        };
        let connus = [("Q8", 1.0), ("Q4", 10.0), ("Q3", 20.0)].map(|(nom, all)| (nom.to_string(), ecart(all)));
        let niveau = |all: f64| Niveau::de(&ecart(all), &connus);
        assert_eq!([niveau(0.9), niveau(8.9)], [Niveau::Vaut("Q8"), Niveau::Vaut("Q4")]);
        // Un écart prévu à cinq pour cent près ne prouve rien : elle vaut le suivant.
        assert_eq!([niveau(9.5), niveau(11.0)], [Niveau::Vaut("Q3"); 2]);
        assert_eq!([niveau(19.0), niveau(20.5)], [Niveau::Inconnu, Niveau::Moins]);
        assert_eq!(Niveau::de(&ecart(1.0), &[]), Niveau::Inconnu);
        assert_eq!(
            [9.5, 10.9, 8.9].map(|all| egale(&ecart(all), &connus[1].1)),
            [true, true, false]
        );
    }

    #[test]
    fn la_bulle_dit_la_recette_et_ce_que_la_version_vaut() {
        let suivie = Signature {
            nom: "NATTE".into(),
            numero: 3,
        };
        let dit = |niveau| nommer(&suivie, niveau);
        let Nom { nom, bulle } = dit(Niveau::Vaut("Q4_K_M"));
        assert_eq!(nom, "NATTE");
        assert!(
            bulle.contains("NATTE") && !bulle.contains('3') && bulle.contains("Q4_K_M"),
            "{bulle}"
        );
        assert!(bulle.starts_with(&dit(Niveau::Inconnu).bulle) && !dit(Niveau::Moins).bulle.contains("Q4"));
    }
}
