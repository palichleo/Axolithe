//! D'où vient une donnée : elle a été dite dans la conversation, ou le modèle l'a écrite de mémoire. On ne le lui demande pas : on
//! cherche le nombre dans ce qui a été dit, en chiffres (« 220 000 € », « 3,4% », « 220k€ ») ou en lettres (« vingt-cinq ans »).
//!
//! Un petit nombre peut s'y trouver par hasard : « 6 » dans « 6 photos ». La feuille dit donc « non vérifié » quand elle ne trouve
//! rien, jamais « vérifié » quand elle trouve.

use std::collections::BTreeSet;

use crate::fautes::Cle;
use crate::feuille::Feuille;
use crate::fraction::Fraction;
use crate::ligne::{Cellules, Contenu};
use crate::nombre::Nombre;

/// Les nombres dits quelque part.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dits(Vec<Fraction>);

/// Un nombre dit dans une unité peut être écrit dans une autre (6 mètres, 600 cm) : des puissances de dix courantes.
const ECHELLES: [i32; 6] = [-6, -3, -2, 2, 3, 6];

impl Dits {
    pub fn dans<'t>(textes: impl IntoIterator<Item = &'t str>) -> Dits {
        let mut dits = Vec::new();
        for texte in textes {
            en_chiffres(texte, &mut dits);
            en_lettres(texte, &mut dits);
        }
        Dits(dits)
    }

    /// `n` a été dit, tel quel ou à une unité près. (À une unité près, seulement s'il a deux chiffres : « 3 » ne prouve pas 300.)
    fn contient(&self, n: Nombre) -> bool {
        let Some(n) = n.absolu().exact() else { return false };
        self.0.iter().any(|dit| {
            let precis = dit.haut() % 10 != 0 && dit.haut() > 10 || dit.bas() > 1;
            let ailleurs = |rang: &i32| Fraction::entier(10).puissance(*rang).and_then(|dix| dit.fois(dix)) == Some(n);
            *dit == n || precis && ECHELLES.iter().any(ailleurs)
        })
    }

    /// Les données d'une feuille que personne n'a dites.
    pub fn manquent(&self, feuille: &Feuille) -> BTreeSet<Cle> {
        let mut douteuses = BTreeSet::new();
        for ligne in feuille.lignes() {
            let connue = if let Contenu::Donnee { valeur, .. } = &ligne.contenu {
                self.contient(*valeur)
            } else if let Contenu::Colonne {
                cellules: Cellules::Valeurs(valeurs),
                ..
            } = &ligne.contenu
            {
                valeurs.iter().all(|(valeur, _)| self.contient(*valeur))
            } else {
                true
            };
            if !connue {
                douteuses.insert(ligne.cle.clone());
            }
        }
        douteuses
    }
}

fn en_chiffres(texte: &str, dits: &mut Vec<Fraction>) {
    let lettres: Vec<char> = texte.chars().collect();
    let voir = |rang: usize| lettres.get(rang).copied().unwrap_or(' ');
    let trois = |rang: usize| (0..3).all(|k| voir(rang + k).is_ascii_digit()) && !voir(rang + 3).is_ascii_digit();
    let mut ici = 0;
    while ici < lettres.len() {
        if !lettres[ici].is_ascii_digit() {
            ici += 1;
            continue;
        }
        let (mut dit, mut autre, mut virgule) = (String::new(), String::new(), false);
        loop {
            let c = voir(ici);
            if c.is_ascii_digit() {
                dit.push(c);
                autre.push(c);
            } else if (c.is_whitespace() || matches!(c, '\'' | '’')) && !virgule && trois(ici + 1) {
                // Une espace entre les milliers.
            } else if matches!(c, '.' | ',') && voir(ici + 1).is_ascii_digit() && !virgule {
                // « 220,000 » : l'un ou l'autre sens.
                virgule = true;
                dit.push('.');
                if !trois(ici + 1) {
                    autre.push('.');
                }
            } else {
                break;
            }
            ici += 1;
        }
        let mille = match (voir(ici), voir(ici + 1)) {
            ('k' | 'K', suite) if !suite.is_alphabetic() => 1000,
            ('M', '€' | '$' | ' ') => 1_000_000,
            _ => 1,
        };
        for nombre in [&dit, &autre].into_iter().filter_map(|dit| Fraction::lue(dit)) {
            dits.push(nombre);
            dits.extend(nombre.fois(Fraction::entier(mille)));
        }
    }
}

enum Mot {
    Petit(i128),
    Cent,
    Mille(i128),
    Et,
    Demi,
}

fn un_mot(mot: &str) -> Option<Mot> {
    const PETITS: [&str; 17] = [
        "zéro", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze",
        "treize", "quatorze", "quinze", "seize",
    ];
    const DIZAINES: [(&str, i128); 9] = [
        ("vingt", 20),
        ("vingts", 20),
        ("trente", 30),
        ("quarante", 40),
        ("cinquante", 50),
        ("soixante", 60),
        ("septante", 70),
        ("huitante", 80),
        ("nonante", 90),
    ];
    if let Some(n) = PETITS.iter().position(|petit| *petit == mot) {
        return i128::try_from(n).ok().map(Mot::Petit);
    }
    if let Some((_, n)) = DIZAINES.iter().find(|(dizaine, _)| *dizaine == mot) {
        return Some(Mot::Petit(*n));
    }
    Some(match mot {
        "une" => Mot::Petit(1),
        "cent" | "cents" => Mot::Cent,
        "mille" => Mot::Mille(1000),
        "million" | "millions" => Mot::Mille(1_000_000),
        "et" => Mot::Et,
        "demi" | "demie" => Mot::Demi,
        _ => return None,
    })
}

/// Un nombre qui se dit mot après mot.
#[derive(Default)]
struct Compte {
    /// Les milliers finis, puis ce qui se compte encore.
    total: i128,
    reste: i128,
    commence: bool,
}

impl Compte {
    fn finir(&mut self, dits: &mut Vec<Fraction>) {
        if self.commence {
            dits.push(Fraction::entier(self.total + self.reste));
        }
        *self = Compte::default();
    }

    /// « vingt trois », « soixante douze », « quatre vingt », « cent deux » continuent le même nombre ; « deux trois » en fait deux.
    fn petit(&mut self, n: i128, dits: &mut Vec<Fraction>) {
        let fin = self.reste % 100;
        if fin == 4 && n == 20 {
            self.reste += 76;
        } else if fin == 0
            || fin >= 20 && fin % 10 == 0 && n < 20
            || fin == 10 && (7..10).contains(&n)
            || fin == 70 && n < 10
        {
            self.reste += n;
        } else {
            self.finir(dits);
            self.reste = n;
        }
        self.commence = true;
    }
}

/// « vingt-cinq », « deux cent vingt mille », « trois et demi ».
fn en_lettres(texte: &str, dits: &mut Vec<Fraction>) {
    let bas = texte.to_lowercase();
    let mut compte = Compte::default();
    for mot in bas.split(|c: char| !c.is_alphabetic()).filter(|mot| !mot.is_empty()) {
        match un_mot(mot) {
            Some(Mot::Petit(n)) => compte.petit(n, dits),
            Some(Mot::Cent) => (compte.reste, compte.commence) = (compte.reste.max(1) * 100, true),
            Some(Mot::Mille(combien)) => {
                (compte.total, compte.reste) = (compte.total + compte.reste.max(1) * combien, 0);
                compte.commence = true;
            }
            // (« et » relie un nombre commencé : « vingt et un », « deux et demi ».)
            Some(Mot::Et) if compte.commence => {}
            Some(Mot::Demi) if compte.commence => {
                dits.extend(Fraction::new(2 * (compte.total + compte.reste) + 1, 2));
                compte.finir(dits);
            }
            Some(Mot::Et | Mot::Demi) | None => compte.finir(dits),
        }
    }
    compte.finir(dits);
}

#[cfg(test)]
mod essais {
    use super::*;

    fn dit(texte: &str, nombre: &str) -> bool {
        Dits::dans([texte]).contient(Nombre::lu(nombre).unwrap())
    }

    #[test]
    fn trouve_un_nombre_dit_en_chiffres() {
        for (texte, nombre) in [
            ("220 000 € sur 20 ans à 3,4 %", "220000"),
            ("220\u{202f}000 €", "220000"),
            ("à 3,4%", "3.4"),
            ("une poutre de 6m", "6"),
            ("12kN par mètre", "12"),
            ("un prêt de 220k€", "220000"),
            ("1,5M€", "1500000"),
            ("220,000", "220000"),
            ("2.5 fois", "2.5"),
            ("6,25 mètres", "625"),
            ("en 2027.", "2027"),
        ] {
            assert!(dit(texte, nombre), "{texte} : {nombre}");
        }
        for (texte, nombre) in [
            ("3 pièces", "300"),
            ("un IPE 300", "8356"),
            ("de 6 m", "60"),
            ("", "0"),
            ("12 kN", "1.2"),
        ] {
            assert!(!dit(texte, nombre), "{texte} : {nombre}");
        }
    }

    #[test]
    fn trouve_un_nombre_dit_en_lettres() {
        for (texte, nombre) in [
            ("sur vingt ans", "20"),
            ("vingt-cinq ans", "25"),
            ("vingt et un", "21"),
            ("soixante-douze", "72"),
            ("soixante-dix-sept", "77"),
            ("quatre-vingt-dix-neuf", "99"),
            ("quatre-vingts", "80"),
            ("deux cent vingt mille euros", "220000"),
            ("mille deux cents", "1200"),
            ("trois mètres et demi", "3"),
            ("deux et demi", "2.5"),
            ("un million", "1000000"),
            ("dix-huit", "18"),
        ] {
            assert!(dit(texte, nombre), "{texte} : {nombre}");
        }
        assert!(dit("entre deux et trois", "3"));
        assert!(!dit("deux trois", "23") && !dit("deux trois", "5"));
    }

    #[test]
    fn les_donnees_que_personne_n_a_dites() {
        let (feuille, _) = Feuille::default().avec(
            "q [kN/m] = 12\nL [m] = 6\nE [GPa] = 210\nI [cm4] = 8356\ntable B: a, b\nB.x [€] = 800, 350\nM = 2*q",
        );
        let dits = Dits::dans([
            "Ma poutre de garage est un IPE 300 de 6 m, avec 12 kN par mètre",
            "et 800 puis 350 euros",
        ]);
        let douteuses: Vec<String> = dits.manquent(&feuille).iter().map(Cle::to_string).collect();
        assert_eq!(douteuses, ["E", "I"]);
        assert_eq!(Dits::default().manquent(&feuille).len(), 5);
    }
}
