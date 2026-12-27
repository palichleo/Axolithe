//! Une fraction exacte : 0,1 + 0,2 y fait 0,3, et un centime ne s'y perd pas. Chaque opération rend `None` quand le résultat ne
//! tient plus dans 128 bits ; le calcul continue alors avec un nombre ordinaire (`nombre`).

use std::cmp::Ordering;

/// Toujours réduite, `bas` toujours positif.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fraction {
    haut: i128,
    bas: i128,
}

fn pgcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Dix puissance `n`, tant qu'il tient.
fn dix(n: u32) -> Option<i128> {
    10i128.checked_pow(n)
}

impl Fraction {
    pub const ZERO: Fraction = Fraction { haut: 0, bas: 1 };
    pub const UN: Fraction = Fraction { haut: 1, bas: 1 };

    pub fn new(haut: i128, bas: i128) -> Option<Fraction> {
        if bas == 0 {
            return None;
        }
        let commun = i128::try_from(pgcd(haut.unsigned_abs(), bas.unsigned_abs())).ok()?;
        let (haut, bas) = (haut / commun, bas / commun);
        if bas < 0 {
            Some(Fraction {
                haut: haut.checked_neg()?,
                bas: bas.checked_neg()?,
            })
        } else {
            Some(Fraction { haut, bas })
        }
    }

    pub const fn entier(n: i128) -> Fraction {
        Fraction { haut: n, bas: 1 }
    }

    pub fn haut(self) -> i128 {
        self.haut
    }

    pub fn bas(self) -> i128 {
        self.bas
    }

    /// `12`, `3.4`, `.5`, `1e9`, `8.314e-3` ; rien quand ce n'en est pas un, ou qu'il ne tient pas.
    pub fn lue(texte: &str) -> Option<Fraction> {
        let (mantisse, exposant) = match texte.split_once(['e', 'E']) {
            Some((mantisse, exposant)) => (mantisse, exposant.parse::<i32>().ok()?),
            None => (texte, 0),
        };
        let (entiers, decimales) = mantisse.split_once('.').unwrap_or((mantisse, ""));
        if entiers.is_empty() && decimales.is_empty()
            || !entiers.chars().chain(decimales.chars()).all(|c| c.is_ascii_digit())
        {
            return None;
        }
        // Les zéros de la fin ne pèsent rien : « 1.50 » est « 1.5 ».
        let decimales = decimales.trim_end_matches('0');
        let chiffres = format!("0{entiers}{decimales}").parse::<i128>().ok()?;
        let rang = exposant.checked_sub(i32::try_from(decimales.len()).ok()?)?;
        let echelle = dix(rang.unsigned_abs())?;
        if rang < 0 {
            Fraction::new(chiffres, echelle)
        } else {
            Fraction::new(chiffres.checked_mul(echelle)?, 1)
        }
    }

    pub fn plus(self, autre: Fraction) -> Option<Fraction> {
        // Les deux dénominateurs d'abord réduits entre eux : la somme de mille centimes ne grossit pas.
        let commun = i128::try_from(pgcd(self.bas.unsigned_abs(), autre.bas.unsigned_abs())).ok()?;
        let (a, b) = (autre.bas / commun, self.bas / commun);
        let haut = self.haut.checked_mul(a)?.checked_add(autre.haut.checked_mul(b)?)?;
        Fraction::new(haut, self.bas.checked_mul(a)?)
    }

    pub fn moins(self, autre: Fraction) -> Option<Fraction> {
        self.plus(autre.oppose()?)
    }

    pub fn oppose(self) -> Option<Fraction> {
        Some(Fraction {
            haut: self.haut.checked_neg()?,
            bas: self.bas,
        })
    }

    pub fn fois(self, autre: Fraction) -> Option<Fraction> {
        // En croix avant de multiplier : le produit ne déborde que s'il ne tient vraiment pas.
        let (a, b) = (
            Fraction::new(self.haut, autre.bas)?,
            Fraction::new(autre.haut, self.bas)?,
        );
        Some(Fraction {
            haut: a.haut.checked_mul(b.haut)?,
            bas: a.bas.checked_mul(b.bas)?,
        })
    }

    /// Rien aussi quand `autre` est nul : à l'appelant de le dire d'abord.
    pub fn sur(self, autre: Fraction) -> Option<Fraction> {
        self.fois(Fraction::new(autre.bas, autre.haut)?)
    }

    pub fn puissance(self, exposant: i32) -> Option<Fraction> {
        let n = exposant.unsigned_abs();
        let monte = Fraction {
            haut: self.haut.checked_pow(n)?,
            bas: self.bas.checked_pow(n)?,
        };
        if exposant < 0 {
            Fraction::UN.sur(monte)
        } else {
            Some(monte)
        }
    }

    /// Sa racine carrée, quand elle est exacte.
    pub fn racine(self) -> Option<Fraction> {
        let carre = |n: i128| {
            let racine = u128::try_from(n).ok()?.isqrt();
            i128::try_from(racine).ok().filter(|r| r.checked_mul(*r) == Some(n))
        };
        Some(Fraction {
            haut: carre(self.haut)?,
            bas: carre(self.bas)?,
        })
    }

    /// L'entier juste au-dessous.
    pub fn plancher(self) -> i128 {
        self.haut.div_euclid(self.bas)
    }

    /// À `chiffres` après la virgule (négatif : à la dizaine, à la centaine…), une moitié s'éloignant de zéro : 0,125 fait 0,13.
    pub fn arrondie(self, chiffres: i32) -> Option<Fraction> {
        let echelle = Fraction::entier(10).puissance(chiffres)?;
        let monte = self.fois(echelle)?;
        let moitie = Fraction { haut: 1, bas: 2 };
        let entier = if monte.haut < 0 {
            monte.oppose()?.plus(moitie)?.plancher().checked_neg()?
        } else {
            monte.plus(moitie)?.plancher()
        };
        Fraction::entier(entier).sur(echelle)
    }

    pub fn est_entiere(self) -> bool {
        self.bas == 1
    }

    pub fn est_nulle(self) -> bool {
        self.haut == 0
    }

    pub fn est_negative(self) -> bool {
        self.haut < 0
    }

    pub fn approchee(self) -> f64 {
        let (haut, bas) = (self.haut as f64, self.bas as f64);
        haut / bas
    }

    /// Le nombre de chiffres après la virgule de son écriture entière ; rien quand elle ne finit pas (1/3).
    pub fn decimales(self) -> Option<u32> {
        let (mut bas, mut deux, mut cinq) = (self.bas, 0, 0);
        while bas % 2 == 0 {
            (bas, deux) = (bas / 2, deux + 1);
        }
        while bas % 5 == 0 {
            (bas, cinq) = (bas / 5, cinq + 1);
        }
        (bas == 1).then_some(deux.max(cinq))
    }

    /// Le signe de la différence ; rien quand les produits ne tiennent pas.
    pub fn compare(self, autre: Fraction) -> Option<Ordering> {
        Some(self.moins(autre)?.haut.cmp(&0))
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn f(texte: &str) -> Fraction {
        Fraction::lue(texte).unwrap()
    }

    #[test]
    fn se_lit_comme_on_l_ecrit() {
        for (texte, haut, bas) in [
            ("12", 12, 1),
            ("3.4", 17, 5),
            (".5", 1, 2),
            ("1.50", 3, 2),
            ("1e9", 1_000_000_000, 1),
            ("8.314e-3", 4157, 500_000),
            ("0", 0, 1),
            ("0.000", 0, 1),
            ("6.02214076e23", 602_214_076_000_000_000_000_000, 1),
        ] {
            assert_eq!(f(texte), Fraction::new(haut, bas).unwrap(), "{texte}");
        }
        for texte in ["", ".", "e3", "1.2.3", "1e", "1e99", "-1", "abc", "1,5"] {
            assert_eq!(Fraction::lue(texte), None, "{texte}");
        }
    }

    #[test]
    fn compte_juste_la_ou_un_nombre_ordinaire_se_trompe() {
        assert_eq!(f("0.1").plus(f("0.2")), Some(f("0.3")));
        assert_eq!(
            f("0.75").plus(Fraction::new(5, 6).unwrap()).unwrap().moins(f("0.5")),
            Fraction::new(13, 12)
        );
        assert_eq!(f("64").fois(f("0.85")).unwrap().fois(f("1.15")), Some(f("62.56")));
        assert_eq!(f("2").puissance(-3), Fraction::new(1, 8));
        assert_eq!(f("29.16").plus(f("51.84")).unwrap().racine(), Some(f("9")));
        assert_eq!(f("2").racine(), None);
        assert_eq!(f("4").oppose().unwrap().racine(), None);
        assert_eq!(f("1").sur(Fraction::ZERO), None);
    }

    #[test]
    fn arrondit_une_moitie_loin_de_zero() {
        for (texte, chiffres, voulu) in [
            ("0.125", 2, "0.13"),
            ("1.005", 2, "1.01"),
            ("2.5", 0, "3"),
            ("1264.6354872", 2, "1264.64"),
            ("1250", -2, "1300"),
        ] {
            assert_eq!(f(texte).arrondie(chiffres), Some(f(voulu)), "{texte}");
            assert_eq!(
                f(texte).oppose().unwrap().arrondie(chiffres),
                f(voulu).oppose(),
                "-{texte}"
            );
        }
    }

    #[test]
    fn ne_deborde_jamais_en_silence() {
        let grand = f("1e38");
        assert_eq!(grand.fois(grand), None);
        assert_eq!(grand.plus(grand), None);
        assert_eq!(f("1.0028333333").puissance(240), None);
        // Mille centimes de plus ne la font pas grossir.
        let somme = (0..1000).try_fold(Fraction::ZERO, |somme, _| somme.plus(f("0.01")));
        assert_eq!(somme, Some(f("10")));
    }

    #[test]
    fn dit_quand_son_ecriture_finit() {
        assert_eq!(f("67.5").decimales(), Some(1));
        assert_eq!(f("5.99609375").decimales(), Some(8));
        assert_eq!(Fraction::new(1, 3).unwrap().decimales(), None);
        assert_eq!(f("20").decimales(), Some(0));
    }
}
