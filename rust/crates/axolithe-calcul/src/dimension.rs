//! La nature d'une grandeur (une longueur, une force, des euros), sans sa taille : ce qui dit si deux nombres s'ajoutent.

use crate::fraction::Fraction;

/// Les grandeurs de base : mètre, kilogramme, seconde, ampère, kelvin, mole, candela, octet, puis une par monnaie (aucun taux de
/// change n'est connu : des euros ne s'ajoutent jamais à des dollars).
const BASES: [&str; 13] = ["m", "kg", "s", "A", "K", "mol", "cd", "B", "€", "$", "£", "CHF", "¥"];
/// Les exposants sont comptés en sixièmes : la racine et la racine cubique d'une grandeur en ont.
const PARTS: i128 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Dimension([i16; BASES.len()]);

pub const MONNAIES: usize = 8;

/// Les natures qui ont un nom, pour le dire au modèle : l'unité, puis le mot.
const NOMMEES: [([i16; 7], &str, &str); 22] = [
    ([1, 0, 0, 0, 0, 0, 0], "m", "a length"),
    ([2, 0, 0, 0, 0, 0, 0], "m2", "an area"),
    ([3, 0, 0, 0, 0, 0, 0], "m3", "a volume"),
    ([0, 1, 0, 0, 0, 0, 0], "kg", "a mass"),
    ([0, 0, 1, 0, 0, 0, 0], "s", "a time"),
    ([0, 0, -1, 0, 0, 0, 0], "Hz", "a frequency"),
    ([1, 0, -1, 0, 0, 0, 0], "m/s", "a speed"),
    ([1, 0, -2, 0, 0, 0, 0], "m/s2", "an acceleration"),
    ([3, 0, -1, 0, 0, 0, 0], "m3/s", "a flow"),
    ([-3, 1, 0, 0, 0, 0, 0], "kg/m3", "a density"),
    ([1, 1, -2, 0, 0, 0, 0], "N", "a force"),
    ([0, 1, -2, 0, 0, 0, 0], "N/m", "a force per length"),
    ([2, 1, -2, 0, 0, 0, 0], "J or N.m", "an energy or a moment"),
    ([-1, 1, -2, 0, 0, 0, 0], "Pa", "a pressure"),
    ([2, 1, -3, 0, 0, 0, 0], "W", "a power"),
    ([0, 0, 0, 1, 0, 0, 0], "A", "a current"),
    ([2, 1, -3, -1, 0, 0, 0], "V", "a voltage"),
    ([2, 1, -3, -2, 0, 0, 0], "ohm", "a resistance"),
    ([-2, -1, 4, 2, 0, 0, 0], "F", "a capacitance"),
    ([0, 0, 1, 1, 0, 0, 0], "C", "a charge"),
    ([0, 0, 0, 0, 1, 0, 0], "K", "a temperature"),
    ([0, 0, 0, 0, 0, 1, 0], "mol", "an amount"),
];

impl Dimension {
    pub const AUCUNE: Dimension = Dimension([0; BASES.len()]);

    /// Celle des sept grandeurs physiques.
    pub const fn physique(exposants: [i16; 7]) -> Dimension {
        let mut tous = [0; BASES.len()];
        let mut rang = 0;
        while rang < exposants.len() {
            let parts = PARTS as i16;
            tous[rang] = exposants[rang] * parts;
            rang += 1;
        }
        Dimension(tous)
    }

    /// Celle de la base de ce rang (`BASES`).
    pub const fn base(rang: usize) -> Dimension {
        let mut tous = [0; BASES.len()];
        let parts = PARTS as i16;
        tous[rang] = parts;
        Dimension(tous)
    }

    pub fn est_aucune(self) -> bool {
        self == Dimension::AUCUNE
    }

    /// De l'argent, et rien d'autre.
    pub fn est_de_l_argent(self) -> bool {
        (MONNAIES..BASES.len()).any(|rang| self == Dimension::base(rang))
    }

    /// Elle a la grandeur de base de ce rang.
    pub fn a(self, rang: usize) -> bool {
        self.0[rang] != 0
    }

    /// Elle n'a que celle-là, ou aucune.
    pub fn est_seulement(self, rang: usize) -> bool {
        self.0
            .iter()
            .enumerate()
            .all(|(ici, exposant)| ici == rang || *exposant == 0)
    }

    fn membre_a_membre(self, autre: Dimension, faire: fn(i16, i16) -> i16) -> Dimension {
        let mut tous = self.0;
        for (ici, la) in tous.iter_mut().zip(autre.0) {
            *ici = faire(*ici, la);
        }
        Dimension(tous)
    }

    pub fn fois(self, autre: Dimension) -> Dimension {
        self.membre_a_membre(autre, i16::saturating_add)
    }

    pub fn sur(self, autre: Dimension) -> Dimension {
        self.membre_a_membre(autre, i16::saturating_sub)
    }

    /// Rien quand l'exposant ne tombe pas juste (un mètre puissance 0,3).
    pub fn puissance(self, exposant: Fraction) -> Option<Dimension> {
        let mut tous = self.0;
        for ici in &mut tous {
            let voulu = exposant.fois(Fraction::entier(i128::from(*ici)))?;
            *ici = voulu
                .est_entiere()
                .then(|| i16::try_from(voulu.haut()).ok())
                .flatten()?;
        }
        Some(Dimension(tous))
    }

    /// Ses exposants, écrits `kg.m/s2`.
    fn ecrite(self) -> String {
        let (mut dessus, mut dessous) = (Vec::new(), Vec::new());
        for (base, &parts) in BASES.iter().zip(&self.0) {
            let exposant = Fraction::new(i128::from(parts.abs()), PARTS).unwrap_or(Fraction::ZERO);
            let dit = match (exposant.haut(), exposant.bas()) {
                (0, _) => continue,
                (1, 1) => (*base).to_owned(),
                (haut, 1) => format!("{base}{haut}"),
                (haut, bas) => format!("{base}^({haut}/{bas})"),
            };
            if parts > 0 { dessus.push(dit) } else { dessous.push(dit) }
        }
        let haut = if dessus.is_empty() {
            "1".into()
        } else {
            dessus.join(".")
        };
        match dessous.len() {
            0 => haut,
            1 => format!("{haut}/{}", dessous[0]),
            _ => format!("{haut}/({})", dessous.join(".")),
        }
    }

    /// Son unité la plus simple : `N`, `m/s2`.
    pub fn unite(self) -> String {
        self.nommee()
            .map_or_else(|| self.ecrite(), |(unite, _)| unite.to_owned())
    }

    fn nommee(self) -> Option<(&'static str, &'static str)> {
        NOMMEES
            .iter()
            .find(|(exposants, _, _)| Dimension::physique(*exposants) == self)
            .map(|(_, unite, mot)| (*unite, *mot))
    }

    /// Dite au modèle : « a force (N) », « a plain number ».
    pub fn dite(self) -> String {
        if self.est_aucune() {
            return "a plain number".into();
        }
        match self.nommee() {
            Some((unite, mot)) => format!("{mot} ({unite})"),
            None => format!("in {}", self.ecrite()),
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    const FORCE: Dimension = Dimension::physique([1, 1, -2, 0, 0, 0, 0]);
    const LONGUEUR: Dimension = Dimension::physique([1, 0, 0, 0, 0, 0, 0]);

    #[test]
    fn se_combine_et_se_dit() {
        assert_eq!(FORCE.fois(LONGUEUR).dite(), "an energy or a moment (J or N.m)");
        assert_eq!(FORCE.dite(), "a force (N)");
        assert_eq!(FORCE.sur(FORCE).dite(), "a plain number");
        assert_eq!(FORCE.fois(FORCE).dite(), "in m2.kg2/s4");
        assert_eq!(Dimension::base(MONNAIES).sur(LONGUEUR.fois(LONGUEUR)).unite(), "€/m2");
        assert!(Dimension::base(MONNAIES + 1).est_de_l_argent());
        assert!(!LONGUEUR.est_de_l_argent());
    }

    #[test]
    fn une_racine_tombe_juste_ou_se_refuse() {
        let moitie = Fraction::new(1, 2).unwrap();
        assert_eq!(LONGUEUR.fois(LONGUEUR).puissance(moitie), Some(LONGUEUR));
        assert_eq!(LONGUEUR.puissance(moitie).unwrap().unite(), "m^(1/2)");
        assert_eq!(LONGUEUR.puissance(Fraction::lue("0.3").unwrap()), None);
    }
}
