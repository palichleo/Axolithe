use super::*;
use crate::feuille::Feuille;
use crate::sens::comprendre;

/// Des formules tirées au hasard, toujours la même suite.
struct Hasard(u64);

impl Hasard {
    fn tirer(&mut self, combien: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % combien
    }

    fn formule(&mut self, profonde: u32) -> String {
        const FONCTIONS: [&str; 12] = [
            "sqrt", "abs", "exp", "ln", "log10", "sin", "cos", "tan", "asin", "atan", "floor", "ceil",
        ];
        if profonde == 0 || self.tirer(5) == 0 {
            return match self.tirer(8) {
                0..=4 => ["a", "b", "c", "d", "pi"][usize::try_from(self.tirer(5)).unwrap()].to_owned(),
                _ => format!("{}.{}", self.tirer(20), self.tirer(100)),
            };
        }
        let mut une = || self.formule(profonde - 1);
        let (a, b) = (une(), une());
        match self.tirer(13) {
            0 | 1 => format!("({a} + {b})"),
            2 | 3 => format!("({a} - {b})"),
            4 | 5 => format!("{a}*{b}"),
            6 | 7 => format!("({a})/({b})"),
            8 => format!("({a})^{}", self.tirer(6)),
            9 => format!("round({a}, {})", self.tirer(4)),
            10 => format!("if({a} > {b}, {a}, {b} + 1)"),
            _ => format!("{}({a})", FONCTIONS[usize::try_from(self.tirer(12)).unwrap()]),
        }
    }
}

/// Le vrai résultat est dans l'intervalle du second calcul : sur des milliers de formules, le premier n'en sort jamais.
#[test]
fn les_deux_calculs_ne_se_contredisent_jamais() {
    let mut hasard = Hasard(311);
    let (mut justes, mut flous, mut sans) = (0, 0, 0);
    for _ in 0..4000 {
        let formule = hasard.formule(4);
        let (feuille, fautes) =
            Feuille::default().avec(&format!("a = 2.5\nb = -0.3\nc = 17\nd = 1200.75\nx = {formule}"));
        assert!(fautes.is_empty(), "{formule} : {fautes:?}");
        // (Une conversion soupçonnée, un exposant trop grand… : refusée avant tout calcul.)
        let Ok(sens) = comprendre(&feuille) else { continue };
        let (premier, second) = (Premier::calculer(&sens), Second::calculer(&sens, false));
        match (premier.nom("x"), second.nom("x")) {
            (Ok(un), Some(autre)) => {
                let marge = 1e-9 * un.valeur().abs().max(1e-6);
                let dedans = autre.bas() - marge <= un.valeur() && un.valeur() <= autre.haut() + marge;
                assert!(dedans, "{formule} : {} hors de {autre:?}", un.valeur());
                if compte_juste(un, Some(autre), &Unite::aucune()) {
                    justes += 1
                } else {
                    flous += 1
                }
            }
            // Le second doute d'un résultat que le premier donne : le signe le dira.
            (Ok(_), None) => flous += 1,
            (Err(_), _) => sans += 1,
        }
    }
    assert!(
        justes > 2000 && flous < justes / 10,
        "{justes} justes, {flous} flous, {sans} sans résultat"
    );
}

#[test]
fn un_ecart_entre_les_deux_calculs_se_voit() {
    let unite = Unite::aucune();
    let nombre = Nombre::ordinaire(14.425).unwrap();
    let autour = |valeur: f64, ecart: f64| Some(Intervalle::autour(valeur, ecart).unwrap());
    assert!(compte_juste(nombre, autour(14.425, 1e-9), &unite));
    assert!(!compte_juste(nombre, autour(14.43, 1e-9), &unite), "un autre nombre");
    assert!(
        !compte_juste(nombre, autour(14.425, 0.1), &unite),
        "trop flou pour le dernier chiffre montré"
    );
    assert!(!compte_juste(nombre, None, &unite));
}
