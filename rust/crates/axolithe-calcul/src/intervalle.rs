//! Le nombre du second calcul : « entre tant et tant ». Chaque opération agrandit l'écart de ce qu'elle a pu perdre ; le vrai
//! résultat est toujours dedans. Il ne partage rien avec le premier : ni les fractions, ni les fonctions du système
//! (exponentielle, logarithme, sinus… sont refaites ici, les mêmes sous Windows, Linux et Mac).

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::fautes::Raison;
use crate::fraction::Fraction;
use crate::nombre::Nombre;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Intervalle {
    bas: f64,
    haut: f64,
}

pub type Rendu = Result<Intervalle, Raison>;

/// Ce que perdent nos séries, au plus, en proportion : bien plus que leur vraie erreur (quelques unités du dernier chiffre).
const SERIE: f64 = 1e-14;
/// Un écart de cet ordre n'est que du bruit : deux intervalles si étroits qui se touchent sont le même nombre.
const BRUIT: f64 = 1e-9;
/// Un entier jusque-là est un nombre ordinaire exact.
const ENTIER_MAX: i128 = 1 << 53;
/// Au-delà, retirer des tours entiers à un angle perd trop de chiffres.
const ANGLE_MAX: f64 = 1e5;

impl Intervalle {
    pub const ZERO: Intervalle = Intervalle { bas: 0.0, haut: 0.0 };
    pub const UN: Intervalle = Intervalle { bas: 1.0, haut: 1.0 };

    /// Agrandi d'un cran de chaque côté : l'arrondi de l'opération qui vient de se faire.
    fn dehors(bas: f64, haut: f64) -> Rendu {
        Intervalle::borne(bas.next_down(), haut.next_up())
    }

    /// De même, sauf entre deux entiers : leur somme et leur produit sont justes tant qu'ils sont petits.
    fn apres(self, autre: Intervalle, bas: f64, haut: f64) -> Rendu {
        let entier = |i: Intervalle| i.est_un_point() && i.bas.fract() == 0.0;
        if entier(self) && entier(autre) && bas == haut && bas.abs() < 9e15 {
            Intervalle::point(bas)
        } else {
            Intervalle::dehors(bas, haut)
        }
    }

    fn borne(bas: f64, haut: f64) -> Rendu {
        if bas.is_finite() && haut.is_finite() {
            Ok(Intervalle { bas, haut })
        } else {
            Err(Raison::TropGrand)
        }
    }

    pub fn point(valeur: f64) -> Rendu {
        Intervalle::borne(valeur, valeur)
    }

    /// Autour de `valeur`, à `ecart` près.
    pub fn autour(valeur: f64, ecart: f64) -> Rendu {
        Intervalle::dehors(valeur - ecart, valeur + ecart)
    }

    pub fn depuis(fraction: Fraction) -> Rendu {
        let (haut, bas) = (fraction.haut() as f64, fraction.bas() as f64);
        if fraction.haut().abs() <= ENTIER_MAX && fraction.est_entiere() {
            return Intervalle::point(haut);
        }
        let valeur = haut / bas;
        Intervalle::borne(valeur.next_down().next_down(), valeur.next_up().next_up())
    }

    /// Un nombre que le modèle a écrit.
    pub fn du_nombre(nombre: Nombre) -> Rendu {
        match nombre.exact() {
            Some(exact) => Intervalle::depuis(exact),
            None => Intervalle::autour(nombre.valeur(), nombre.valeur().abs() * f64::EPSILON),
        }
    }

    pub fn pi() -> Intervalle {
        Intervalle {
            bas: PI,
            haut: PI.next_up(),
        }
    }

    pub fn bas(self) -> f64 {
        self.bas
    }

    pub fn haut(self) -> f64 {
        self.haut
    }

    pub fn milieu(self) -> f64 {
        self.bas / 2.0 + self.haut / 2.0
    }

    pub fn largeur(self) -> f64 {
        self.haut - self.bas
    }

    pub fn contient(self, valeur: f64) -> bool {
        self.bas <= valeur && valeur <= self.haut
    }

    fn est_un_point(self) -> bool {
        self.bas == self.haut
    }

    fn grandeur(self) -> f64 {
        self.bas.abs().max(self.haut.abs())
    }

    /// Si étroit que sa largeur n'est que du bruit de calcul.
    fn est_net(self) -> bool {
        self.largeur() <= BRUIT * self.grandeur().max(f64::MIN_POSITIVE)
    }

    pub fn touche(self, autre: Intervalle) -> bool {
        self.bas <= autre.haut && autre.bas <= self.haut
    }

    /// Le plus petit qui les contient tous les deux.
    pub fn avec(self, autre: Intervalle) -> Intervalle {
        Intervalle {
            bas: self.bas.min(autre.bas),
            haut: self.haut.max(autre.haut),
        }
    }

    pub fn plus(self, autre: Intervalle) -> Rendu {
        self.apres(autre, self.bas + autre.bas, self.haut + autre.haut)
    }

    pub fn moins(self, autre: Intervalle) -> Rendu {
        self.apres(autre, self.bas - autre.haut, self.haut - autre.bas)
    }

    pub fn oppose(self) -> Intervalle {
        Intervalle {
            bas: -self.haut,
            haut: -self.bas,
        }
    }

    pub fn fois(self, autre: Intervalle) -> Rendu {
        let coins = [
            self.bas * autre.bas,
            self.bas * autre.haut,
            self.haut * autre.bas,
            self.haut * autre.haut,
        ];
        let (bas, haut) = Intervalle::des_coins(coins)?;
        self.apres(autre, bas, haut)
    }

    pub fn sur(self, autre: Intervalle) -> Rendu {
        if autre == Intervalle::ZERO {
            return Err(Raison::DivisionParZero);
        }
        if autre.contient(0.0) {
            return Err(Raison::TropImprecis);
        }
        let coins = [
            self.bas / autre.bas,
            self.bas / autre.haut,
            self.haut / autre.bas,
            self.haut / autre.haut,
        ];
        let (bas, haut) = Intervalle::des_coins(coins)?;
        Intervalle::dehors(bas, haut)
    }

    fn des_coins(coins: [f64; 4]) -> Result<(f64, f64), Raison> {
        if coins.iter().any(|coin| coin.is_nan()) {
            return Err(Raison::TropGrand);
        }
        Ok((
            coins.into_iter().fold(f64::INFINITY, f64::min),
            coins.into_iter().fold(f64::NEG_INFINITY, f64::max),
        ))
    }

    pub fn absolu(self) -> Intervalle {
        if self.bas >= 0.0 {
            self
        } else if self.haut <= 0.0 {
            self.oppose()
        } else {
            Intervalle {
                bas: 0.0,
                haut: self.grandeur(),
            }
        }
    }

    pub fn min(self, autre: Intervalle) -> Intervalle {
        Intervalle {
            bas: self.bas.min(autre.bas),
            haut: self.haut.min(autre.haut),
        }
    }

    pub fn max(self, autre: Intervalle) -> Intervalle {
        Intervalle {
            bas: self.bas.max(autre.bas),
            haut: self.haut.max(autre.haut),
        }
    }

    pub fn racine(self) -> Rendu {
        if self.haut < 0.0 {
            return Err(Raison::RacineDUnNegatif);
        }
        // (Un cheveu sous zéro n'est qu'un arrondi : le premier calcul, exact, a déjà dit si c'en était un vrai.)
        let bas = self.bas.max(0.0).sqrt();
        Intervalle::borne(bas.next_down().max(0.0), self.haut.sqrt().next_up())
    }

    /// Une fonction qui monte, refaite ici : les deux bouts suffisent.
    fn monte(self, fonction: fn(f64) -> f64) -> Rendu {
        let (bas, haut) = (fonction(self.bas), fonction(self.haut));
        if bas.is_nan() || haut.is_nan() {
            return Err(Raison::TropImprecis);
        }
        Intervalle::dehors(bas - bas.abs() * SERIE, haut + haut.abs() * SERIE)
    }

    pub fn exponentielle(self) -> Rendu {
        self.monte(exponentielle)
    }

    pub fn logarithme(self) -> Rendu {
        if self.haut <= 0.0 {
            return Err(Raison::LogarithmeDUnNegatif);
        }
        if self.bas <= 0.0 {
            return Err(Raison::TropImprecis);
        }
        self.monte(logarithme)
    }

    pub fn arc_tangente(self) -> Rendu {
        self.monte(arc_tangente)
    }

    pub fn arc_sinus(self) -> Rendu {
        if self.bas > 1.0 || self.haut < -1.0 {
            return Err(Raison::HorsDeUnAUn);
        }
        Intervalle {
            bas: self.bas.max(-1.0),
            haut: self.haut.min(1.0),
        }
        .monte(|x| {
            let reste = ((1.0 - x) * (1.0 + x)).sqrt();
            if reste == 0.0 {
                FRAC_PI_2.copysign(x)
            } else {
                arc_tangente(x / reste)
            }
        })
    }

    pub fn arc_cosinus(self) -> Rendu {
        let quart = Intervalle::pi().sur(Intervalle::point(2.0)?)?;
        quart.moins(self.arc_sinus()?)
    }

    pub fn sinus(self) -> Rendu {
        self.onde(0.0)
    }

    pub fn cosinus(self) -> Rendu {
        self.onde(FRAC_PI_2)
    }

    pub fn tangente(self) -> Rendu {
        self.sinus()?.sur(self.cosinus()?)
    }

    /// Le sinus de l'angle plus `avance` (un quart de tour : le cosinus).
    fn onde(self, avance: f64) -> Rendu {
        if self.grandeur() > ANGLE_MAX {
            return Err(Raison::TropImprecis);
        }
        let quarts = u8::from(avance != 0.0);
        let (a, b) = (sinus(self.bas, quarts), sinus(self.haut, quarts));
        // Un sommet ou un creux entre les deux bouts.
        let passe = |sommet: f64| {
            let tour = |x: f64| ((x + avance - sommet) / TAU).floor();
            tour(self.haut) > tour(self.bas)
        };
        let bas = if passe(-FRAC_PI_2) { -1.0 } else { a.min(b) };
        let haut = if passe(FRAC_PI_2) { 1.0 } else { a.max(b) };
        Intervalle::borne((bas - SERIE).max(-1.0), (haut + SERIE).min(1.0))
    }

    pub fn puissance(self, exposant: Intervalle) -> Rendu {
        let entier = exposant.bas;
        if exposant.est_un_point() && entier.fract() == 0.0 && entier.abs() <= 1e9 {
            let n = entier.abs() as u32;
            let monte = self.puissance_entiere(n)?;
            return if entier < 0.0 {
                Intervalle::UN.sur(monte)
            } else {
                Ok(monte)
            };
        }
        if self.haut < 0.0 {
            return Err(Raison::PuissanceDUnNegatif);
        }
        if self == Intervalle::ZERO && exposant.bas > 0.0 {
            return Ok(Intervalle::ZERO);
        }
        exposant.fois(self.logarithme()?)?.exponentielle()
    }

    fn puissance_entiere(self, n: u32) -> Rendu {
        if n == 0 {
            return Ok(Intervalle::UN);
        }
        // Une puissance paire ne regarde que la distance à zéro ; une impaire garde le signe.
        if n % 2 == 1 && self.bas < 0.0 {
            let bas = Intervalle::point(-self.bas)?.puissance_entiere(n)?.haut;
            let haut = if self.haut < 0.0 {
                -Intervalle::point(-self.haut)?.puissance_entiere(n)?.bas
            } else {
                Intervalle::point(self.haut)?.puissance_entiere(n)?.haut
            };
            return Intervalle::borne(-bas, haut);
        }
        let (mut base, mut reste, mut produit) = (self.absolu(), n, Intervalle::UN);
        loop {
            if reste % 2 == 1 {
                produit = produit.fois(base)?;
            }
            reste /= 2;
            if reste == 0 {
                return Intervalle::borne(produit.bas.max(0.0), produit.haut);
            }
            base = base.fois(base)?;
        }
    }

    /// À `chiffres` après la virgule. `large` : garde aussi le nombre d'avant l'arrondi, pour comparer deux routes dont une seule
    /// arrondit. Juste au milieu de deux arrondis, à un bruit de calcul près : le plus loin de zéro, la règle du premier.
    pub fn arrondi(self, chiffres: i32, large: bool) -> Rendu {
        let echelle = Intervalle::point(10.0)?.puissance(Intervalle::point(f64::from(chiffres))?)?;
        let monte = self.fois(echelle)?;
        let (mut bas, mut haut) = (monte.bas.round(), monte.haut.round());
        if bas != haut && monte.largeur() < 1e-6 {
            (bas, haut) = if monte.haut <= 0.0 { (bas, bas) } else { (haut, haut) };
        }
        let arrondi = Intervalle::borne(bas, haut)?.sur(echelle)?;
        Ok(if large { arrondi.avec(self) } else { arrondi })
    }

    pub fn plancher(self) -> Rendu {
        let proche = self.milieu().round();
        // (« 2,9999999999 » est un 3 que le calcul a perdu.)
        if self.est_net() && (self.milieu() - proche).abs() <= BRUIT * proche.abs().max(1.0) {
            return Intervalle::point(proche);
        }
        Intervalle::borne(self.bas.floor(), self.haut.floor())
    }

    /// Le plus petit des deux, quand c'est sûr ; ni l'un ni l'autre (`Some(Equal)`) quand ils sont nets et se touchent.
    pub fn compare(self, autre: Intervalle) -> Option<std::cmp::Ordering> {
        use std::cmp::Ordering;
        if self.haut < autre.bas {
            Some(Ordering::Less)
        } else if self.bas > autre.haut {
            Some(Ordering::Greater)
        } else if self.avec(autre).est_net() {
            Some(Ordering::Equal)
        } else {
            None
        }
    }

    /// L'entier qu'il est.
    pub fn en_entier(self) -> Option<i64> {
        let proche = self.milieu().round();
        let entier = proche as i64;
        (proche.abs() < 1e15 && self.largeur() < 1e-6 && (self.milieu() - proche).abs() < 1e-6).then_some(entier)
    }
}

// Logarithme de 2 en deux morceaux : le premier, court, se multiplie sans rien perdre.
const LN2_GROS: f64 = 6.931_471_803_691_238e-1;
const LN2_FIN: f64 = 1.908_214_929_270_587_7e-10;

/// Deux puissance `k`, exact ; hors de portée, zéro ou l'infini.
fn deux_puissance(k: i32) -> f64 {
    if k < -1022 {
        0.0
    } else if k > 1023 {
        f64::INFINITY
    } else {
        f64::from_bits(u64::from((k + 1023).unsigned_abs()) << 52)
    }
}

fn exponentielle(x: f64) -> f64 {
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -708.0 {
        return 0.0;
    }
    let k = (x / std::f64::consts::LN_2).round();
    let reste = (x - k * LN2_GROS) - k * LN2_FIN;
    let (mut terme, mut somme) = (1.0, 1.0);
    for n in 1..=16 {
        terme *= reste / f64::from(n);
        somme += terme;
    }
    let k = k as i32;
    // (Deux fois la moitié : 2^1023 fois 1,9 tient encore, 2^1024 non.)
    somme * deux_puissance(k - k / 2) * deux_puissance(k / 2)
}

fn logarithme(x: f64) -> f64 {
    if x < f64::MIN_POSITIVE {
        return f64::NAN;
    }
    // x = m × 2^e, m entre 0,707 et 1,414.
    let bits = x.to_bits();
    let mut e = (bits >> 52) as i32 - 1023;
    let mut m = f64::from_bits((bits & ((1 << 52) - 1)) | (1023 << 52));
    if m > std::f64::consts::SQRT_2 {
        (m, e) = (m / 2.0, e + 1);
    }
    let s = (m - 1.0) / (m + 1.0);
    let (carre, mut terme, mut somme) = (s * s, s, 0.0);
    for n in 0..14 {
        somme += terme / f64::from(2 * n + 1);
        terme *= carre;
    }
    let e = f64::from(e);
    e * LN2_GROS + (2.0 * somme + e * LN2_FIN)
}

// Un quart de tour en trois morceaux, les deux premiers courts : jusqu'à cent mille radians, rien ne se perd.
const QUART_GROS: f64 = 1.570_796_326_734_125_6;
const QUART_FIN: f64 = 6.077_100_506_303_966e-11;
const QUART_RESTE: f64 = 2.022_266_248_795_950_7e-21;

/// Le sinus de `x`, plus `quarts` quarts de tour.
fn sinus(x: f64, quarts: u8) -> f64 {
    let k = (x / FRAC_PI_2).round();
    let reste = ((x - k * QUART_GROS) - k * QUART_FIN) - k * QUART_RESTE;
    let quart = (k as i64 + i64::from(quarts)).rem_euclid(4);
    let carre = -reste * reste;
    let serie = |premier: f64, debut: u32| {
        let (mut terme, mut somme) = (premier, premier);
        for n in 0..10 {
            let rang = debut + 2 * n;
            terme *= carre / f64::from(rang * (rang + 1));
            somme += terme;
        }
        somme
    };
    let valeur = if quart % 2 == 0 { serie(reste, 2) } else { serie(1.0, 1) };
    if quart >= 2 { -valeur } else { valeur }
}

fn arc_tangente(x: f64) -> f64 {
    if x.abs() > 1.0 {
        return FRAC_PI_2.copysign(x) - arc_tangente(1.0 / x);
    }
    // Deux fois la moitié de l'angle : la série n'a plus que de petits nombres.
    let moitie = |x: f64| x / (1.0 + (1.0 + x * x).sqrt());
    let petit = moitie(moitie(x));
    let (carre, mut terme, mut somme) = (-petit * petit, petit, 0.0);
    for n in 0..14 {
        somme += terme / f64::from(2 * n + 1);
        terme *= carre;
    }
    4.0 * somme
}

#[cfg(test)]
mod essais {
    use super::*;

    fn i(bas: f64, haut: f64) -> Intervalle {
        Intervalle::borne(bas, haut).unwrap()
    }
    fn p(valeur: f64) -> Intervalle {
        Intervalle::point(valeur).unwrap()
    }

    /// Mille nombres tirés d'une suite toujours la même.
    fn mille(de: f64, a: f64) -> impl Iterator<Item = f64> {
        let mut graine = 42u64;
        (0..1000).map(move |_| {
            graine = graine
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            de + (a - de) * f64::from((graine >> 40) as u32) / f64::from(1u32 << 24)
        })
    }

    /// Le vrai résultat est dedans, et l'intervalle reste étroit : comparé aux fonctions du système.
    fn suit(nom: &str, de: f64, a: f64, notre: fn(Intervalle) -> Rendu, sienne: fn(f64) -> f64) {
        for x in mille(de, a) {
            let (rendu, voulu) = (notre(p(x)).unwrap(), sienne(x));
            // (Celles du système se trompent elles-mêmes d'un cran.)
            let marge = voulu.abs() * 1e-15 + 1e-300;
            assert!(
                rendu.bas - marge <= voulu && voulu <= rendu.haut + marge,
                "{nom}({x}) : {rendu:?}, {voulu}"
            );
            assert!(
                rendu.largeur() <= 5e-14 * voulu.abs().max(1.0),
                "{nom}({x}) trop large : {rendu:?}"
            );
        }
    }

    #[test]
    fn nos_fonctions_disent_comme_celles_du_systeme() {
        suit("exp", -700.0, 700.0, Intervalle::exponentielle, f64::exp);
        suit("exp", -1.0, 1.0, Intervalle::exponentielle, f64::exp);
        suit("ln", 1e-12, 5.0, Intervalle::logarithme, f64::ln);
        suit("ln", 1.0, 1e12, Intervalle::logarithme, f64::ln);
        suit("sin", -20.0, 20.0, Intervalle::sinus, f64::sin);
        suit("sin", -9e4, 9e4, Intervalle::sinus, f64::sin);
        suit("cos", -20.0, 20.0, Intervalle::cosinus, f64::cos);
        suit("atan", -50.0, 50.0, Intervalle::arc_tangente, f64::atan);
        suit("asin", -1.0, 1.0, Intervalle::arc_sinus, f64::asin);
        suit("acos", -1.0, 1.0, Intervalle::arc_cosinus, f64::acos);
        suit("racine", 0.0, 1e6, Intervalle::racine, f64::sqrt);
    }

    #[test]
    fn un_sommet_entre_les_deux_bouts_compte() {
        let sommet = i(1.0, 2.0).sinus().unwrap();
        assert!(sommet.haut == 1.0 && sommet.bas > 0.84 && sommet.bas < 0.8415);
        assert_eq!(i(0.0, 7.0).sinus().unwrap(), i(-1.0, 1.0));
        let tour = i(-0.1, 0.1).cosinus().unwrap();
        assert!(tour.haut == 1.0 && tour.bas > 0.99);
    }

    #[test]
    fn puissances_et_signes() {
        assert!(i(-3.0, 2.0).puissance(p(2.0)).unwrap().contient(0.0));
        assert!(i(-3.0, 2.0).puissance(p(2.0)).unwrap().bas >= 0.0);
        let cube = i(-3.0, 2.0).puissance(p(3.0)).unwrap();
        assert!(cube.contient(-27.0) && cube.contient(8.0) && cube.largeur() < 35.1);
        let moins = i(-3.0, -2.0).puissance(p(3.0)).unwrap();
        assert!(moins.contient(-27.0) && moins.contient(-8.0) && moins.largeur() < 19.1);
        let long = p(17.0)
            .sur(p(6000.0))
            .unwrap()
            .plus(Intervalle::UN)
            .unwrap()
            .puissance(p(-240.0))
            .unwrap();
        assert!(
            long.contient(0.507_104_347_763_637_2) && long.largeur() < 1e-12,
            "{long:?}"
        );
        assert!(p(2.0).puissance(p(0.5)).unwrap().contient(std::f64::consts::SQRT_2));
        assert_eq!(p(-2.0).puissance(p(0.5)), Err(Raison::PuissanceDUnNegatif));
        assert_eq!(p(0.0).puissance(p(0.5)), Ok(Intervalle::ZERO));
    }

    #[test]
    fn diviser_autour_de_zero_n_est_jamais_sur() {
        assert_eq!(p(1.0).sur(Intervalle::ZERO), Err(Raison::DivisionParZero));
        assert_eq!(p(1.0).sur(i(-1.0, 1.0)), Err(Raison::TropImprecis));
        assert_eq!(p(1e300).fois(p(1e300)), Err(Raison::TropGrand));
    }

    #[test]
    fn arrondit_et_garde_ce_qu_il_y_avait_avant() {
        let loyer = i(1264.6351, 1264.636);
        assert!(loyer.arrondi(2, false).unwrap().contient(1264.64));
        assert!(!loyer.arrondi(2, false).unwrap().contient(1264.6355));
        assert!(loyer.arrondi(2, true).unwrap().contient(1264.6354));
        // Au milieu, au bruit près : loin de zéro, comme le premier calcul.
        let milieu = Intervalle::autour(0.125, 1e-15).unwrap();
        assert!(milieu.arrondi(2, false).unwrap().contient(0.13));
        assert!(milieu.oppose().arrondi(2, false).unwrap().contient(-0.13));
        // Un vrai doute reste un doute.
        assert!(i(0.12, 0.13).arrondi(1, false).unwrap().largeur() < 0.01);
        assert!(i(0.1, 0.2).arrondi(1, false).unwrap().largeur() > 0.09);
    }

    #[test]
    fn ne_compare_que_ce_qui_est_sur() {
        use std::cmp::Ordering;
        assert_eq!(i(1.0, 2.0).compare(i(3.0, 4.0)), Some(Ordering::Less));
        assert_eq!(
            p(3.0).compare(Intervalle::autour(3.0, 1e-13).unwrap()),
            Some(Ordering::Equal)
        );
        assert_eq!(i(1.0, 3.0).compare(i(2.0, 4.0)), None);
        assert_eq!(Intervalle::autour(240.0, 1e-12).unwrap().en_entier(), Some(240));
        assert_eq!(p(3.5).en_entier(), None);
        assert_eq!(Intervalle::autour(3.0, 1e-13).unwrap().plancher(), Ok(p(3.0)));
    }
}
