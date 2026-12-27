//! Des tours, des périodes, des radians. Tous sont des nombres purs : `P [kW] = C*N`, avec un couple en N·m et une vitesse en tr/min,
//! a donc une unité parfaite et un résultat 6,28 fois trop petit. Chaque grandeur garde ici ses tours, et chaque produit le π qu'on
//! y a écrit : un tour ne devient des radians, une puissance ou une vitesse que par 2π.

use crate::dimension::Dimension;

/// La masse et le temps, dans les grandeurs de base.
const MASSE: usize = 1;
const TEMPS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Angles {
    /// L'exposant de chacun dans l'unité : `tr/min`, `Hz`, `rad/s`.
    tours: i8,
    periodes: i8,
    radians: i8,
    /// π écrit dans le produit, et le nombre qui le multiplie : `2*pi*N`.
    pi: i8,
    nombre: f64,
}

pub const AUCUN: Angles = Angles {
    tours: 0,
    periodes: 0,
    radians: 0,
    pi: 0,
    nombre: 1.0,
};
pub const UN_TOUR: Angles = Angles { tours: 1, ..AUCUN };
pub const UNE_PERIODE: Angles = Angles { periodes: 1, ..AUCUN };
pub const UN_RADIAN: Angles = Angles { radians: 1, ..AUCUN };
pub const PI: Angles = Angles { pi: 1, ..AUCUN };

impl Angles {
    /// Un nombre écrit dans la formule.
    pub fn du_nombre(nombre: f64) -> Angles {
        Angles { nombre, ..AUCUN }
    }

    /// Ni tours, ni périodes, ni radians.
    pub fn sont_absents(self) -> bool {
        self.tours == 0 && self.periodes == 0 && self.radians == 0
    }

    pub fn ont_des_tours(self) -> bool {
        self.tours != 0
    }

    fn membre_a_membre(self, autre: Angles, signe: i8, nombre: f64) -> Angles {
        let ajoute = |a: i8, b: i8| a.saturating_add(b.saturating_mul(signe));
        Angles {
            tours: ajoute(self.tours, autre.tours),
            periodes: ajoute(self.periodes, autre.periodes),
            radians: ajoute(self.radians, autre.radians),
            pi: ajoute(self.pi, autre.pi),
            nombre,
        }
    }

    pub fn fois(self, autre: Angles) -> Angles {
        self.membre_a_membre(autre, 1, self.nombre * autre.nombre)
    }

    pub fn sur(self, autre: Angles) -> Angles {
        self.membre_a_membre(autre, -1, self.nombre / autre.nombre)
    }

    pub fn puissance(self, n: i32) -> Angles {
        let fois = |a: i8| i8::try_from(i32::from(a).saturating_mul(n)).unwrap_or(0);
        Angles {
            tours: fois(self.tours),
            periodes: fois(self.periodes),
            radians: fois(self.radians),
            pi: fois(self.pi),
            nombre: self.nombre.powi(n),
        }
    }

    /// Les tours qu'aucun 2π n'a changés en radians.
    fn nus(self) -> i8 {
        if self.tours == 0 { 0 } else { self.tours - self.pi }
    }

    /// Ce que sont deux choses que l'on ajoute ou compare ; rien quand l'une compte des tours et l'autre des radians.
    pub fn accord(self, autre: Angles) -> Option<Angles> {
        let contraires = |a: Angles, b: Angles| a.radians != 0 && b.nus() != 0;
        if contraires(self, autre) || contraires(autre, self) {
            return None;
        }
        Some(if self.tours != 0 || self.radians != 0 {
            self
        } else {
            autre
        })
    }

    /// Le résultat peut-il se dire dans une unité qui a ces angles-là, et cette nature ?
    pub fn convient(self, sortie: Angles, nature: Dimension) -> bool {
        // « ω [rad/s] = 2*pi*N », jamais « pi*N » : le 2 oublié avec le tour.
        let par_deux_pi = |tours: i8| self.pi == tours && self.nombre.abs() != 1.0;
        if sortie.radians != 0 {
            return self.des_radians(sortie.tours + sortie.periodes, par_deux_pi);
        }
        let reste = self.tours - sortie.tours;
        // Un nombre de tours, une fréquence, une période : un tour s'y compte comme un.
        if reste == 0 || nature.est_seulement(TEMPS) {
            true
        } else if nature.a(MASSE) {
            par_deux_pi(reste)
        } else {
            // « v = pi*D*N » : la circonférence a déjà son π.
            self.pi == reste
        }
    }

    fn des_radians(self, deja: i8, par_deux_pi: impl Fn(i8) -> bool) -> bool {
        let reste = self.tours + self.periodes - deja;
        reste == 0 || par_deux_pi(reste)
    }

    /// Peut-on en prendre le sinus ?
    pub fn est_un_angle(self) -> bool {
        self.des_radians(0, |tours| self.pi == tours)
    }

    /// Une fois le résultat posé sur sa ligne : ses tours, ou des radians si 2π les a changés. Son π est compté, il ne sert plus.
    pub fn posees(self) -> Angles {
        if self.tours != 0 && self.nus() == 0 {
            UN_RADIAN
        } else {
            Angles {
                pi: 0,
                nombre: 1.0,
                ..self
            }
        }
    }

    /// L'unité d'une vitesse de rotation que la ligne ne dit pas.
    pub fn par_seconde(self) -> &'static str {
        if self.radians != 0 || self.pi > 0 {
            "rad/s"
        } else if self.tours != 0 {
            "tr/s"
        } else {
            "Hz"
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    const FREQUENCE: Dimension = Dimension::physique([0, 0, -1, 0, 0, 0, 0]);
    const PUISSANCE: Dimension = Dimension::physique([2, 1, -3, 0, 0, 0, 0]);
    const VITESSE: Dimension = Dimension::physique([1, 0, -1, 0, 0, 0, 0]);

    #[test]
    fn un_tour_ne_devient_des_radians_que_par_deux_pi() {
        let deux_pi = Angles::du_nombre(2.0).fois(PI);
        let tourne = deux_pi.fois(UN_TOUR);
        assert!(tourne.convient(UN_RADIAN, FREQUENCE) && tourne.convient(AUCUN, PUISSANCE));
        assert!(!UN_TOUR.convient(UN_RADIAN, FREQUENCE) && !UN_TOUR.convient(AUCUN, PUISSANCE));
        assert!(!PI.fois(UN_TOUR).convient(UN_RADIAN, FREQUENCE), "le 2 oublié");
        assert_eq!(tourne.posees(), UN_RADIAN);
        // Un tour se compte aussi : des tours, une fréquence, une circonférence par tour.
        assert!(UN_TOUR.convient(UN_TOUR, FREQUENCE) && UN_TOUR.convient(AUCUN, FREQUENCE));
        assert!(UN_TOUR.convient(AUCUN, Dimension::AUCUNE));
        assert!(PI.fois(UN_TOUR).convient(AUCUN, VITESSE) && !UN_TOUR.convient(AUCUN, VITESSE));
        assert_eq!(UN_TOUR.accord(UN_RADIAN), None);
        assert_eq!(tourne.accord(UN_RADIAN), Some(tourne));
    }
}
