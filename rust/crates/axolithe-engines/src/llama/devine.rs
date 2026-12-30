//! « Deviner les mots suivants (MTP) : Automatique ». La tête MTP d'un modèle, ou le fichier DFLASH posé à côté de lui,
//! prend de la place sur la carte, lit plus lentement et écrit souvent plus vite.
//!
//! Un fichier DFLASH est là exprès : il sert dès le premier lancement, et se retire si les réponses de cet ordinateur
//! montrent qu'il fait perdre du temps ; il se réessaie plus tard (`retrait.rs`). Jamais un lancement sans lui pour le
//! savoir : il irait deux fois moins vite (mesuré les 24 et 25/12, sur une carte comme sur deux). Pour une tête MTP,
//! personne ne sait d'avance : Axolithe l'essaie un lancement sur deux, sans jamais en ajouter, et ne la garde que si ses
//! propres réponses le prouvent. Un modèle dont une part irait au processeur n'essaie ni l'un ni l'autre : cela se
//! sentirait (`Moteur::lancer`).
//!
//! Sur plusieurs cartes, un modèle qui devine calcule en un seul exemplaire (`devineur.rs`) : lire un long message peut y aller moins vite,
//! écrire va plus vite. Les deux façons sont jugées ainsi, d'après le temps entier de chaque réponse, sur cet ordinateur.

use super::constats::Constat;
use super::retrait::LENTEUR;

/// Avant de choisir : tant de réponses, venues d'au moins tant de lancements, avec elle et sans elle. La vitesse
/// change d'un texte à l'autre.
const REPONSES: usize = 30;
const LANCEMENTS: u32 = 2;
/// Assez pour arrêter un essai qui fait perdre beaucoup de temps, ou garder ce qui en fait gagner beaucoup. Huit réponses
/// se trompent de 6 % (mesuré le 22/12).
const SOUPCON: usize = 8;
const PERTE: f64 = 0.10;
const GAIN_NET: f64 = 0.20;
/// La part de temps qui compte : en dessous, sa place sur la carte vaut mieux qu'elle.
const GAIN: f64 = 0.05;
/// Elle a fait déborder la carte tant de fois de plus : elle n'y tient pas.
const DEBORDEMENTS: u32 = 2;
/// La part de ses mots qu'un fichier DFLASH doit deviner juste : en dessous, il coûte plus qu'il ne rapporte. En deviner sept
/// d'un coup prend de 1,2 à 1,4 fois le temps d'en écrire un (mesuré le 24/12) ; celui de Glimmer tombe juste une fois sur
/// quatre.
const JUSTES: f64 = 0.05;

/// Ce que les lancements précédents disent de cette façon d'écrire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Avis {
    /// Elle sert.
    Sert,
    /// Pas encore de quoi choisir ; vrai : ce lancement l'essaie.
    Essai(bool),
    /// Elle ne fait pas gagner de temps.
    Ralentit,
    /// Le moteur la refuse, ou tombe avec elle.
    Refuse,
    /// Elle fait déborder la carte.
    Deborde,
}

impl Avis {
    /// Ce lancement devine-t-il les mots suivants ?
    pub fn voulu(self) -> bool {
        matches!(self, Avis::Sert | Avis::Essai(true))
    }
}

/// D'après ce que les lancements précédents ont montré, `sans` cela et `avec`. `pose` : avec un fichier DFLASH.
pub fn avis(sans: &Constat, avec: &Constat, pose: bool) -> Avis {
    if avec.refuse() {
        return Avis::Refuse;
    }
    if avec.crans >= sans.crans + DEBORDEMENTS {
        return Avis::Deborde;
    }
    if avec.lenteur.restent(LENTEUR) > 0 {
        return Avis::Ralentit;
    }
    let rien = Constat::default();
    let avec = if avec.a_remesurer() { &rien } else { avec };
    let juger = |sert| if sert { Avis::Sert } else { Avis::Ralentit };
    let gain = gain(&sans.reponses, &avec.reponses);
    if sans.reponses.len().min(avec.reponses.len()) >= SOUPCON && (gain <= -PERTE || gain >= GAIN_NET) {
        return juger(gain > 0.0);
    }
    let connu = |constat: &Constat| constat.reponses.len() >= REPONSES && constat.lancements >= LANCEMENTS;
    match (connu(sans), connu(avec)) {
        (true, true) => juger(gain >= GAIN),
        _ if pose => juger(avec.reponses.len() < SOUPCON || avec.acceptes as f64 >= JUSTES * avec.proposes as f64),
        (false, false) => Avis::Essai(avec.lancements < sans.lancements),
        (sans_connu, _) => Avis::Essai(sans_connu),
    }
}

/// Les jetons écrits par seconde, au dixième ; rien tant que trop peu de réponses le disent.
pub fn vitesse(reponses: &[[f64; 4]]) -> Option<f64> {
    let [_, ecriture] = couts(reponses);
    (reponses.len() >= SOUPCON && ecriture > 0.0).then(|| (10.0 / ecriture).round() / 10.0)
}

/// La part de temps gagnée avec elle sur une réponse ordinaire, lecture comprise ; négative : elle en fait perdre.
fn gain(sans: &[[f64; 4]], avec: &[[f64; 4]]) -> f64 {
    let (mut lus, mut ecrits) = (0.0, 0.0);
    for reponse in sans.iter().chain(avec) {
        lus += reponse[0];
        ecrits += reponse[2];
    }
    let temps = |reponses: &[[f64; 4]]| {
        let [lecture, ecriture] = couts(reponses);
        lus * lecture + ecrits * ecriture
    };
    let (sans, avec) = (temps(sans), temps(avec));
    if sans > 0.0 && avec > 0.0 {
        1.0 - avec / sans
    } else {
        0.0
    }
}

/// Les secondes que prend un jeton lu, puis un jeton écrit. La réponse la plus lente sur dix ne compte pas : un jeu ou
/// une création occupait la carte.
fn couts(reponses: &[[f64; 4]]) -> [f64; 2] {
    let mut gardees = reponses.to_vec();
    gardees.sort_by(|une, autre| (une[3] / une[2]).total_cmp(&(autre[3] / autre[2])));
    gardees.truncate(reponses.len() - reponses.len() / 10);
    [0, 2].map(|rang| {
        let somme = |rang: usize| gardees.iter().map(|reponse| reponse[rang]).sum::<f64>();
        if somme(rang) > 0.0 {
            somme(rang + 1) / somme(rang)
        } else {
            0.0
        }
    })
}

#[cfg(test)]
mod essais {
    use super::*;

    /// `nombre` réponses de 400 jetons à cette vitesse, chacune après 1 000 jetons lus à `lecture` par seconde.
    fn constat(lancements: u32, nombre: usize, lecture: f64, ecriture: f64) -> Constat {
        Constat {
            reponses: vec![[1000.0, 1000.0 / lecture, 400.0, 400.0 / ecriture]; nombre],
            lancements,
            ..Constat::default()
        }
    }

    fn voulu(sans: &Constat, avec: &Constat, pose: bool) -> bool {
        avis(sans, avec, pose).voulu()
    }

    /// Le moteur est tombé tant de fois avec elle.
    fn tombe(fois: u32) -> Constat {
        let mut constat = Constat::default();
        (0..fois).for_each(|_| constat.chute.retirer());
        constat
    }

    #[test]
    fn un_lancement_sur_deux_jusqu_a_la_preuve() {
        let rien = Constat::default();
        assert!(!voulu(&rien, &rien, false), "le premier lancement sert de mesure");
        let une = constat(1, 12, 1500.0, 100.0);
        assert!(voulu(&une, &rien, false));
        assert!(!voulu(&une, &constat(1, 12, 1500.0, 120.0), false));
        // Une seule longue séance ne prouve rien.
        let longue = constat(1, 40, 1500.0, 100.0);
        assert!(!voulu(&longue, &constat(1, 40, 1500.0, 120.0), false));
        let deux = constat(2, 40, 1500.0, 100.0);
        assert!(voulu(&deux, &constat(1, 40, 1500.0, 120.0), false));
        assert!(voulu(&deux, &constat(2, 40, 1500.0, 120.0), false));
    }

    #[test]
    fn un_fichier_dflash_sert_des_le_premier_lancement() {
        let rien = Constat::default();
        assert!(voulu(&rien, &rien, true));
        // Rien à quoi le comparer : il reste, à chaque lancement.
        let avec = |vitesse: f64| constat(3, 40, 1300.0, vitesse);
        assert!(voulu(&rien, &avec(75.0), true));
        // Le modèle a déjà servi sans lui : le plus rapide des deux.
        let sans = constat(2, 40, 1300.0, 42.0);
        assert!(voulu(&sans, &avec(75.0), true) && !voulu(&sans, &avec(36.0), true));
        // Il devine presque toujours à côté : cela se sait sans rien à quoi le comparer, après quelques réponses.
        let devine = |reponses: usize, acceptes: u64| Constat {
            acceptes,
            proposes: 1000,
            ..constat(1, reponses, 1300.0, 40.0)
        };
        assert!(voulu(&rien, &devine(8, 150), true) && !voulu(&rien, &devine(8, 20), true));
        assert!(voulu(&rien, &devine(7, 20), true));
        // Il fait tomber le moteur.
        assert!(!voulu(&rien, &tombe(1), true));
    }

    #[test]
    fn elle_n_est_gardee_que_si_elle_fait_gagner_du_temps() {
        let sans = constat(2, 40, 1500.0, 100.0);
        for (lecture, ecriture, attendu) in [
            (1500.0, 110.0, true),
            (1500.0, 103.0, false),
            (1500.0, 60.0, false),
            // Elle écrit plus vite, mais lit trop lentement.
            (700.0, 115.0, false),
        ] {
            let avec = constat(2, 40, lecture, ecriture);
            assert_eq!(voulu(&sans, &avec, false), attendu, "{lecture} {ecriture}");
        }
        // Gardée, puis devenue plus lente : elle se retire.
        assert!(!voulu(&sans, &constat(9, 40, 1500.0, 98.0), false));
    }

    #[test]
    fn un_essai_qui_fait_perdre_du_temps_s_arrete_vite() {
        let sans = constat(1, 12, 500.0, 40.0);
        let deux = constat(2, 24, 500.0, 40.0);
        assert!(!voulu(&deux, &constat(1, 8, 500.0, 25.0), false));
        // Trop peu de réponses, ou une perte trop petite pour le dire déjà : l'essai continue.
        assert!(voulu(&deux, &constat(1, 8, 500.0, 37.0), false));
        assert!(voulu(&deux, &constat(1, 4, 500.0, 25.0), false));
        // Le moteur est tombé avec elle : pas à l'ouverture d'après. La carte a débordé : une fois passe, deux non.
        assert!(voulu(&sans, &tombe(0), false) && !voulu(&sans, &tombe(1), false));
        let deborde = |crans| Constat {
            crans,
            ..Constat::default()
        };
        assert!(voulu(&sans, &deborde(1), false) && !voulu(&sans, &deborde(2), false));
    }

    #[test]
    fn un_gain_net_se_garde_apres_huit_reponses() {
        let sans = constat(1, 8, 1300.0, 42.0);
        assert!(voulu(&sans, &constat(1, 8, 1300.0, 75.0), false));
        // Trop peu de réponses, ou un gain trop petit pour le dire déjà : un lancement sur deux.
        assert!(!voulu(&sans, &constat(1, 7, 1300.0, 75.0), false));
        assert!(!voulu(&sans, &constat(1, 8, 1300.0, 48.0), false));
        // Gardé, puis devenu plus lent : il se retire.
        assert!(!voulu(&sans, &constat(5, 40, 1300.0, 36.0), false));
    }

    #[test]
    fn une_vitesse_ne_se_dit_qu_apres_assez_de_reponses() {
        let de = |nombre| vitesse(&constat(1, nombre, 1300.0, 84.04).reponses);
        assert_eq!((de(0), de(SOUPCON - 1), de(SOUPCON)), (None, None, Some(84.0)));
        // Un jeu occupait la carte pendant une réponse sur dix.
        let mut reponses = constat(1, 10, 1300.0, 36.0).reponses;
        reponses[3][3] *= 20.0;
        assert_eq!(vitesse(&reponses), Some(36.0));
    }

    #[test]
    fn une_reponse_ralentie_par_un_jeu_ne_compte_pas() {
        let sans = constat(2, 30, 1500.0, 100.0);
        let mut avec = constat(2, 30, 1500.0, 112.0);
        avec.reponses[4] = [1000.0, 10.0, 400.0, 100.0];
        assert!(voulu(&sans, &avec, false));
    }
}
