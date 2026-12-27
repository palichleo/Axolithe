//! Le nombre du premier calcul : exact tant que c'est possible (`fraction`), ordinaire sinon. C'est lui qui s'affiche.

use std::cmp::Ordering;

use crate::fautes::Raison;
use crate::fraction::Fraction;

/// En dessous de cet écart relatif, deux nombres ordinaires sont le même.
const PAREILS: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nombre {
    exact: Option<Fraction>,
    approche: f64,
}

pub type Rendu = Result<Nombre, Raison>;

impl From<Fraction> for Nombre {
    fn from(fraction: Fraction) -> Self {
        Nombre {
            exact: Some(fraction),
            approche: fraction.approchee(),
        }
    }
}

impl Nombre {
    pub fn entier(n: i64) -> Nombre {
        Fraction::entier(i128::from(n)).into()
    }

    /// Un nombre ordinaire ; refusé s'il ne veut rien dire, ou s'il est trop grand.
    pub fn ordinaire(valeur: f64) -> Rendu {
        if valeur.is_finite() {
            Ok(Nombre {
                exact: None,
                approche: valeur,
            })
        } else {
            Err(Raison::TropGrand)
        }
    }

    /// `12`, `3.4`, `1e9` ; celui qui ne tient pas en fraction (la constante de Planck, 6,62607015e-34) reste un nombre ordinaire.
    pub fn lu(texte: &str) -> Option<Nombre> {
        if let Some(exact) = Fraction::lue(texte) {
            return Some(exact.into());
        }
        let bien_ecrit = texte.starts_with(|c: char| c.is_ascii_digit() || c == '.')
            && texte
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '-'));
        let valeur = texte
            .parse::<f64>()
            .ok()
            .filter(|valeur| bien_ecrit && *valeur != 0.0)?;
        Nombre::ordinaire(valeur).ok()
    }

    pub fn exact(self) -> Option<Fraction> {
        self.exact
    }

    pub fn valeur(self) -> f64 {
        self.approche
    }

    fn deux(
        self,
        autre: Nombre,
        exact: fn(Fraction, Fraction) -> Option<Fraction>,
        sinon: fn(f64, f64) -> f64,
    ) -> Rendu {
        match (self.exact, autre.exact) {
            (Some(a), Some(b)) => exact(a, b).map(Nombre::from),
            _ => None,
        }
        .map_or_else(|| Nombre::ordinaire(sinon(self.approche, autre.approche)), Ok)
    }

    pub fn plus(self, autre: Nombre) -> Rendu {
        self.deux(autre, Fraction::plus, |a, b| a + b)
    }

    pub fn moins(self, autre: Nombre) -> Rendu {
        self.deux(autre, Fraction::moins, |a, b| a - b)
    }

    pub fn fois(self, autre: Nombre) -> Rendu {
        self.deux(autre, Fraction::fois, |a, b| a * b)
    }

    pub fn sur(self, autre: Nombre) -> Rendu {
        if autre.est_nul() {
            return Err(Raison::DivisionParZero);
        }
        self.deux(autre, Fraction::sur, |a, b| a / b)
    }

    pub fn oppose(self) -> Nombre {
        Nombre {
            exact: self.exact.and_then(Fraction::oppose),
            approche: -self.approche,
        }
    }

    pub fn puissance(self, exposant: Nombre) -> Rendu {
        if self.est_nul() && exposant.approche < 0.0 {
            return Err(Raison::DivisionParZero);
        }
        if self.approche < 0.0 && exposant.en_entier().is_none() {
            return Err(Raison::PuissanceDUnNegatif);
        }
        let exact = self
            .exact
            .zip(exposant.en_entier().and_then(|n| i32::try_from(n).ok()))
            .and_then(|(base, n)| base.puissance(n));
        match exact {
            Some(exact) => Ok(exact.into()),
            // Une moitié est une racine : elle peut être exacte.
            None if exposant.exact == Fraction::new(1, 2) => self.racine(),
            None => Nombre::ordinaire(self.approche.powf(exposant.approche)),
        }
    }

    pub fn racine(self) -> Rendu {
        if self.approche < 0.0 {
            return Err(Raison::RacineDUnNegatif);
        }
        match self.exact.and_then(Fraction::racine) {
            Some(exacte) => Ok(exacte.into()),
            None => Nombre::ordinaire(self.approche.sqrt()),
        }
    }

    pub fn absolu(self) -> Nombre {
        if self.approche < 0.0 { self.oppose() } else { self }
    }

    /// À `chiffres` après la virgule ; le résultat est exact.
    pub fn arrondi(self, chiffres: i32) -> Rendu {
        if let Some(arrondie) = self.exact.and_then(|exact| exact.arrondie(chiffres)) {
            return Ok(arrondie.into());
        }
        let echelle = 10f64.powi(chiffres);
        let entier = (self.approche * echelle).round();
        // Au-delà, un nombre ordinaire n'a déjà plus de chiffres après la virgule.
        if entier.abs() < 9e15 {
            let entier = Fraction::entier(entier as i128);
            if let Some(arrondi) = Fraction::entier(10)
                .puissance(chiffres)
                .and_then(|echelle| entier.sur(echelle))
            {
                return Ok(arrondi.into());
            }
        }
        Nombre::ordinaire(self.approche)
    }

    pub fn plancher(self) -> Rendu {
        match self.exact {
            Some(exact) => Ok(Fraction::entier(exact.plancher()).into()),
            None => match self.en_entier() {
                Some(entier) => Ok(Nombre::entier(entier)),
                None => Nombre::ordinaire(self.approche.floor())?.arrondi(0),
            },
        }
    }

    pub fn est_negatif(self) -> bool {
        self.approche < 0.0
    }

    pub fn est_nul(self) -> bool {
        self.exact.map_or(self.approche == 0.0, Fraction::est_nulle)
    }

    /// L'entier qu'il est, à la précision d'un nombre ordinaire près.
    pub fn en_entier(self) -> Option<i64> {
        if let Some(exact) = self.exact {
            return exact.est_entiere().then(|| i64::try_from(exact.haut()).ok()).flatten();
        }
        let proche = self.approche.round();
        let entier = proche as i64;
        (proche.abs() < 1e15 && (self.approche - proche).abs() <= PAREILS * proche.abs().max(1.0)).then_some(entier)
    }

    /// Le même nombre, l'un ou l'autre fût-il ordinaire.
    pub fn compare(self, autre: Nombre) -> Ordering {
        if let Some(exact) = self.exact.zip(autre.exact).and_then(|(a, b)| a.compare(b)) {
            return exact;
        }
        let (a, b) = (self.approche, autre.approche);
        if (a - b).abs() <= PAREILS * a.abs().max(b.abs()) {
            Ordering::Equal
        } else {
            a.total_cmp(&b)
        }
    }

    /// Une fonction du système (exponentielle, sinus…) : son dernier chiffre peut changer d'un système à l'autre.
    pub fn par(self, fonction: fn(f64) -> f64) -> Rendu {
        Nombre::ordinaire(fonction(self.approche))
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn n(texte: &str) -> Nombre {
        Fraction::lue(texte).unwrap().into()
    }

    #[test]
    fn reste_exact_tant_qu_il_peut_puis_continue() {
        let tiers = n("1").sur(n("3")).unwrap();
        assert_eq!(tiers.plus(tiers).unwrap().plus(tiers).unwrap(), n("1"));
        // (1 + 17/6000)^-240 ne tient pas en fraction : il continue en nombre ordinaire, sans se perdre.
        let t = n("3.4").sur(n("1200")).unwrap();
        let long = n("1").plus(t).unwrap().puissance(n("240").oppose()).unwrap();
        assert_eq!(long.exact(), None);
        assert!((long.valeur() - 0.507_104_347).abs() < 1e-8);
        // Arrondi au centime, il redevient exact.
        let mois = n("220000").fois(t).unwrap().sur(n("1").moins(long).unwrap()).unwrap();
        assert_eq!(mois.arrondi(2).unwrap(), n("1264.64"));
    }

    #[test]
    fn garde_un_nombre_trop_fin_pour_une_fraction() {
        assert_eq!(Nombre::lu("3.4").unwrap().exact(), Fraction::lue("3.4"));
        let planck = Nombre::lu("6.62607015e-34").unwrap();
        assert_eq!((planck.exact(), planck.valeur()), (None, 6.626_070_15e-34));
        for texte in ["1e999", "", "abc", "inf", "nan", "-1e-40", "1.2.3"] {
            assert_eq!(Nombre::lu(texte), None, "{texte}");
        }
    }

    #[test]
    fn refuse_ce_qui_ne_veut_rien_dire() {
        assert_eq!(n("1").sur(n("0")), Err(Raison::DivisionParZero));
        assert_eq!(n("0").puissance(n("1").oppose()), Err(Raison::DivisionParZero));
        assert_eq!(n("2").oppose().racine(), Err(Raison::RacineDUnNegatif));
        assert_eq!(n("2").oppose().puissance(n("0.5")), Err(Raison::PuissanceDUnNegatif));
        assert_eq!(n("10").puissance(n("400")), Err(Raison::TropGrand));
        assert_eq!(n("2").oppose().puissance(n("3")).unwrap(), n("8").oppose());
    }

    #[test]
    fn reconnait_un_entier_et_deux_nombres_pareils() {
        let presque = Nombre::ordinaire(0.1 * 3.0 * 10.0).unwrap();
        assert_eq!(presque.en_entier(), Some(3));
        assert_eq!(presque.compare(n("3")), Ordering::Equal);
        assert_eq!(n("3.5").en_entier(), None);
        assert_eq!(n("3.5").plancher().unwrap(), n("3"));
        assert_eq!(n("3.5").oppose().plancher().unwrap(), n("4").oppose());
        assert_eq!(n("3").compare(n("4")), Ordering::Less);
    }
}
