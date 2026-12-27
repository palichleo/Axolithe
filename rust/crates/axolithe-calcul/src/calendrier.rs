//! Les mots du calendrier dans une unité (`€/mois`, `ans`) : on les compte, on ne les convertit pas. « 800 €/mois plus 1 200 €/an »
//! a pourtant une unité parfaite et un résultat faux. Chaque grandeur garde donc ses mots, et une formule qui multiplie par 12
//! les change ; deux mots qui restent différents ne s'ajoutent pas.

/// Un rapport écrit à la main peut être rond : 30 jours par mois, 4,33 semaines, 360 jours par an.
const A_PEU_PRES: f64 = 0.02;
/// Les lectures gardées d'une même grandeur, au plus.
const LECTURES_MAX: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mot {
    Jour,
    Semaine,
    Mois,
    Trimestre,
    An,
}

impl Mot {
    const TOUS: [Mot; 5] = [Mot::Jour, Mot::Semaine, Mot::Mois, Mot::Trimestre, Mot::An];

    fn rang(self) -> usize {
        self as usize
    }

    fn jours(self) -> f64 {
        match self {
            Mot::Jour => 1.0,
            Mot::Semaine => 7.0,
            Mot::Mois => 365.25 / 12.0,
            Mot::Trimestre => 365.25 / 4.0,
            Mot::An => 365.25,
        }
    }

    /// Tel qu'il s'affiche : en français, comme il a été écrit.
    pub fn dit(self, ecrit: &str) -> &str {
        match ecrit {
            "d" | "day" => "j",
            "days" => "jours",
            "week" | "sem" => "semaine",
            "weeks" => "semaines",
            "month" | "months" => "mois",
            "quarter" => "trimestre",
            "quarters" => "trimestres",
            "yr" | "year" => "an",
            "years" => "ans",
            _ => ecrit,
        }
    }

    /// Tel que le modèle le lit.
    fn au_modele(self) -> &'static str {
        match self {
            Mot::Jour => "day",
            Mot::Semaine => "week",
            Mot::Mois => "month",
            Mot::Trimestre => "quarter",
            Mot::An => "year",
        }
    }
}

/// Les mots d'une grandeur, et leur exposant : `€/mois` a le mois à -1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Etiquette([i8; Mot::TOUS.len()]);

impl Etiquette {
    pub fn une(mot: Mot) -> Etiquette {
        let mut tous = Etiquette::default();
        tous.0[mot.rang()] = 1;
        tous
    }

    pub fn est_vide(self) -> bool {
        self == Etiquette::default()
    }

    pub fn fois(mut self, autre: Etiquette) -> Etiquette {
        for (ici, la) in self.0.iter_mut().zip(autre.0) {
            *ici = ici.saturating_add(la);
        }
        self
    }

    pub fn sur(self, autre: Etiquette) -> Etiquette {
        self.fois(autre.puissance(-1))
    }

    pub fn puissance(mut self, n: i32) -> Etiquette {
        let n = i8::try_from(n).unwrap_or(i8::MAX);
        for ici in &mut self.0 {
            *ici = ici.saturating_mul(n);
        }
        self
    }

    /// Deux mots différents qui n'ont pas été ramenés l'un à l'autre : `€/mois × ans`.
    fn est_melangee(self) -> bool {
        self.0.iter().filter(|exposant| **exposant != 0).count() > 1
    }

    /// « 11 kWh × 30 jours », en € par mois : ce que l'on compte dans une période. (« 3 ans », en € par mois : une erreur.)
    fn compte_dans(self, periode: Etiquette) -> bool {
        let Some(la) = Mot::TOUS
            .into_iter()
            .find(|mot| periode.puissance(-1) == Etiquette::une(*mot))
        else {
            return false;
        };
        Mot::TOUS.iter().zip(self.0).all(|(mot, exposant)| {
            let dedans = mot.jours() < la.jours();
            exposant == 0 || dedans && exposant > 0 || *mot == la && exposant == -1
        })
    }

    /// Dite au modèle : « per year », « month ».
    pub fn dite(self) -> String {
        let mut dit = Vec::new();
        for (mot, exposant) in Mot::TOUS.iter().zip(self.0) {
            if exposant > 0 {
                dit.push(format!("in {}s", mot.au_modele()));
            } else if exposant < 0 {
                dit.push(format!("per {}", mot.au_modele()));
            }
        }
        dit.join(" ")
    }
}

/// Les lectures possibles d'une grandeur : celle de ses unités d'abord, puis celles qu'un rapport écrit dans la formule permet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Comptes(Vec<Etiquette>);

impl From<Etiquette> for Comptes {
    fn from(etiquette: Etiquette) -> Self {
        Comptes(if etiquette.est_vide() {
            Vec::new()
        } else {
            vec![etiquette]
        })
    }
}

impl Comptes {
    /// (Vide : aucun mot du calendrier, le cas de presque toutes les grandeurs.)
    fn lectures(&self) -> Vec<Etiquette> {
        if self.0.is_empty() {
            vec![Etiquette::default()]
        } else {
            self.0.clone()
        }
    }

    fn depuis(lectures: impl IntoIterator<Item = Etiquette>) -> Comptes {
        let mut gardees: Vec<Etiquette> = Vec::new();
        for lecture in lectures {
            if !gardees.contains(&lecture) && gardees.len() < LECTURES_MAX {
                gardees.push(lecture);
            }
        }
        if gardees.iter().all(|lecture| lecture.est_vide()) {
            gardees.clear();
        }
        Comptes(gardees)
    }

    pub fn premiere(&self) -> Etiquette {
        self.0.first().copied().unwrap_or_default()
    }

    pub fn fois(&self, autre: &Comptes) -> Comptes {
        if self.0.is_empty() {
            return autre.clone();
        }
        let autres = autre.lectures();
        Comptes::depuis(
            self.0
                .iter()
                .flat_map(|ici| autres.iter().map(|la| ici.fois(*la)))
                .collect::<Vec<_>>(),
        )
    }

    pub fn puissance(&self, n: i32) -> Comptes {
        Comptes::depuis(self.0.iter().map(|lecture| lecture.puissance(n)))
    }

    /// Multipliée par `k`, un nombre écrit dans la formule : 12 change des ans en mois, 1/12 des € par an en € par mois.
    pub fn par(&self, k: f64) -> Comptes {
        let mut lectures = self.0.clone();
        for lecture in &self.0 {
            for de in Mot::TOUS {
                let exposant = lecture.0[de.rang()];
                if exposant == 0 {
                    continue;
                }
                for vers in Mot::TOUS {
                    let rapport = (de.jours() / vers.jours()).powf(f64::from(exposant));
                    if vers != de && (k / rapport - 1.0).abs() <= A_PEU_PRES {
                        let mut changee = *lecture;
                        changee.0[de.rang()] = 0;
                        changee.0[vers.rang()] = changee.0[vers.rang()].saturating_add(exposant);
                        lectures.push(changee);
                    }
                }
            }
        }
        Comptes::depuis(lectures)
    }

    /// Ce que sont deux grandeurs que l'on ajoute ou compare ; rien quand leurs mots restent différents.
    pub fn accord(&self, autre: &Comptes) -> Option<Comptes> {
        let sans_mot = |comptes: &Comptes| comptes.lectures().iter().any(|lecture| lecture.est_vide());
        if sans_mot(self) {
            return Some(autre.clone());
        }
        if sans_mot(autre) {
            return Some(self.clone());
        }
        let communes: Vec<Etiquette> = self
            .0
            .iter()
            .copied()
            .filter(|lecture| autre.0.contains(lecture))
            .collect();
        if communes.is_empty() {
            // Un seul mot des deux côtés : rien n'est mélangé, il manque seulement quelque part (« € versés chaque mois »).
            return (self.seul_mot().is_some() && self.seul_mot() == autre.seul_mot()).then(|| self.clone());
        }
        Some(Comptes::depuis(communes))
    }

    /// Le mot dont parlent toutes ses lectures, s'il n'y en a qu'un.
    fn seul_mot(&self) -> Option<usize> {
        let mut mots = self.0.iter().flat_map(|lecture| {
            lecture
                .0
                .iter()
                .enumerate()
                .filter(|(_, exposant)| **exposant != 0)
                .map(|(mot, _)| mot)
        });
        let premier = mots.next()?;
        mots.all(|mot| mot == premier).then_some(premier)
    }

    /// Le résultat peut-il porter les mots de cette unité ?
    pub fn convient(&self, voulue: Etiquette) -> bool {
        let lectures = self.lectures();
        if voulue.est_vide() {
            !lectures.iter().all(|lecture| lecture.est_melangee())
        } else {
            lectures.iter().any(|lecture| lecture.est_vide() || *lecture == voulue)
                || self.seul_mot().is_some() && self.seul_mot() == Comptes::from(voulue).seul_mot()
                || lectures.iter().any(|lecture| lecture.compte_dans(voulue))
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn par_an() -> Comptes {
        Etiquette::une(Mot::An).puissance(-1).into()
    }
    fn par_mois() -> Comptes {
        Etiquette::une(Mot::Mois).puissance(-1).into()
    }

    #[test]
    fn des_euros_par_an_ne_s_ajoutent_a_des_euros_par_mois_qu_une_fois_ramenes() {
        assert_eq!(par_mois().accord(&par_an()), None);
        assert_eq!(par_mois().accord(&par_an().par(1.0 / 12.0)), Some(par_mois()));
        assert_eq!(par_an().accord(&par_mois().par(12.0)), Some(par_an()));
        // Sans mot du calendrier, rien à redire.
        assert_eq!(par_mois().accord(&Comptes::default()), Some(par_mois()));
    }

    #[test]
    fn douze_fois_des_ans_font_des_mois() {
        let ans = Comptes::from(Etiquette::une(Mot::An));
        let mois = Etiquette::une(Mot::Mois);
        assert!(!ans.convient(mois));
        assert!(ans.par(12.0).convient(mois));
        assert!(ans.par(52.0).convient(Etiquette::une(Mot::Semaine)));
        assert!(ans.par(365.0).convient(Etiquette::une(Mot::Jour)));
        assert!(!ans.par(10.0).convient(mois));
        // Un rapport rond passe ; quatre semaines par mois en oublient une par trimestre.
        let en_mois = Comptes::from(mois);
        assert!(en_mois.par(4.33).convient(Etiquette::une(Mot::Semaine)));
        assert!(en_mois.par(30.0).convient(Etiquette::une(Mot::Jour)));
        assert!(!en_mois.par(4.0).convient(Etiquette::une(Mot::Semaine)));
    }

    #[test]
    fn deux_mots_melanges_ne_font_pas_un_total() {
        let ans = Comptes::from(Etiquette::une(Mot::An));
        let total = par_mois().fois(&ans);
        assert!(!total.convient(Etiquette::default()), "€/mois × ans");
        assert!(total.par(12.0).convient(Etiquette::default()), "€/mois × ans × 12");
        assert!(par_an().fois(&ans).convient(Etiquette::default()), "€/an × ans");
        assert!(par_mois().convient(Etiquette::default()), "un seul mot peut se taire");
        assert_eq!(Etiquette::une(Mot::An).puissance(-1).dite(), "per year");
    }
}
