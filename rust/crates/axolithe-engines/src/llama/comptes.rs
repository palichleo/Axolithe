//! La mémoire que le modèle demande à ses cartes, comptée par son moteur avant de l'ouvrir (`sonde.rs`) : à une place, puis à
//! quelques autres nombres de places quand il sait en tenir plusieurs (`places.rs`). Entre deux, seule la conversation s'allonge.
//!
//! `llama-fit-params` ne connaît pas la réserve commune (`--kv-unified`) : à plusieurs places, il compte des conversations
//! séparées. Leur mémoire est juste, pas ses tampons de calcul : 2 209 Mio au lieu des 1 784 d'une place, qui sont ceux que
//! le moteur prend vraiment (24/12, Qwen 4 à 524 288 jetons). Ils sont donc demandés à une place, pour le même contexte.

use std::path::Path;

use axolithe_core::{Code, Probleme};
use axolithe_models::besoin::Mesure;
use futures_util::future::join_all;

use super::choix::{AMesurer, Sondes};
use super::environnement::{self, Variables};
use super::places::{self, AU_PLUS};
use super::{Contexte, Moteur};

/// Les nombres de places comptés : les tampons de calcul montent avec la réserve, et ceux du plus grand seraient trop pour peu.
const JALONS: [u16; 2] = [4, AU_PLUS];

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Comptes {
    /// Rien : son moteur ne l'a pas compté.
    une: Option<Mesure>,
    /// Rien : une seule place. Son moteur ne sait pas en tenir plusieurs, ne l'a pas compté, ou y a échoué.
    plusieurs: Option<[Mesure; JALONS.len()]>,
    /// Ce que chaque place de plus prend, quelle que soit la longueur de sa conversation.
    pub par_place: f64,
}

impl Comptes {
    /// `modele` : ce qu'il y a à compter, à une place. Lancé sans ce qui devine ses mots, puis avec : `en_un`, il calcule alors en un seul
    /// exemplaire, et ses tampons sont demandés aussi ainsi ; sinon, rien n'y change.
    pub async fn demander(
        sondes: &dyn Sondes,
        modele: AMesurer<'_>,
        plusieurs: bool,
        en_un: bool,
        variables: &Variables,
    ) -> [Self; 2] {
        let mut voulues = vec![(modele.contexte, 1, false)];
        for places in JALONS.into_iter().filter(|_| plusieurs) {
            let total = places::total(modele.contexte, places);
            voulues.push((total, places, false));
            // Un grand contexte ne s'allonge pas : déjà demandé.
            if total != modele.contexte {
                voulues.push((total, 1, false));
            }
        }
        let a_une = voulues.iter().filter(|(_, places, _)| en_un && *places == 1);
        let a_une: Vec<_> = a_une.map(|(contexte, places, _)| (*contexte, *places, true)).collect();
        voulues.extend(a_une);
        let demandes: Vec<_> = voulues
            .iter()
            .map(|&(contexte, places, un_exemplaire)| AMesurer {
                contexte,
                places,
                un_exemplaire,
                ..modele
            })
            .collect();
        let dites = join_all(demandes.iter().map(|demande| sondes.mesure(demande, variables))).await;
        let pour = |contexte: u32, places: u16, un_exemplaire: bool| {
            let voulue = (contexte, places, un_exemplaire);
            dites[voulues.iter().position(|une| *une == voulue)?]
        };
        [false, en_un].map(|en_un| {
            let a_une = |contexte: u32| {
                let ordinaire = pour(contexte, 1, false)?;
                Some(pour(contexte, 1, en_un).unwrap_or(ordinaire))
            };
            // Avec tant de places, et le même contexte à une seule.
            let a = |places: u16| {
                let total = places::total(modele.contexte, places);
                pour(total, places, false).zip(a_une(total))
            };
            let comptees = JALONS.map(|places| {
                let (ensemble, seule) = a(places)?;
                Some(Mesure {
                    calcul: seule.calcul,
                    ..ensemble
                })
            });
            let une = a_une(modele.contexte);
            let (Some(_), [Some(quatre), Some(au_plus)]) = (une, comptees) else {
                return Comptes {
                    une,
                    ..Comptes::default()
                };
            };
            let par_place = a(AU_PLUS).map_or(0.0, |(ensemble, seule)| {
                (ensemble.contexte - seule.contexte).max(0.0) / f64::from(AU_PLUS - 1)
            });
            Comptes {
                une,
                plusieurs: Some([quatre, au_plus]),
                par_place,
            }
        })
    }

    /// Ce que le modèle demande avec tant de places.
    pub fn a(&self, places: u16) -> Option<Mesure> {
        let comptes = self
            .plusieurs
            .iter()
            .flat_map(|comptes| JALONS.into_iter().zip(comptes));
        let suivant = comptes.filter(|_| places > 1).find(|(jalon, _)| places <= *jalon);
        let Some((jalon, compte)) = suivant else {
            return self.une;
        };
        Some(self.une?.vers(*compte, f64::from(places - 1) / f64::from(jalon - 1)))
    }

    /// Les mêmes, avec `octets` de poids en plus que son moteur ne compte pas (lora.rs).
    fn alourdi(mut self, octets: f64) -> Self {
        let comptes = self.plusieurs.iter_mut().flatten();
        for mesure in self.une.iter_mut().chain(comptes) {
            mesure.poids += octets;
        }
        self
    }

    pub fn a_plusieurs(&self) -> bool {
        self.plusieurs.is_some()
    }

    /// Plusieurs places ne tiennent pas : ce démarrage n'en essaie plus.
    pub fn une_seule(&mut self) {
        self.plusieurs = None;
    }
}

impl Moteur {
    /// Fait compter ce modèle par son moteur, sur ses cartes, en ajustant ce qui est compté ; rien quand il n'en prend aucune. Sans ce qui
    /// devine ses mots, et avec (`Contexte::comptes`).
    pub(super) async fn faire_compter(&self, contexte: &Contexte) -> Result<[Comptes; 2], Probleme> {
        let cartes = contexte.cartes_a_compter();
        if cartes == 0 {
            return Ok(Default::default());
        }
        // (Celui que llama.cpp place lui-même garde ses calculs enchaînés : `Devineur::arguments`.)
        let en_un = cartes > 1 && contexte.devineur.is_some() && contexte.dense.is_none();
        let mut variables = contexte.variables.clone();
        environnement::poser(&mut variables, "LLAMA_ARG_FIT", "on");
        let sondes = &*self.options.sondes;
        // `llama-fit-params` ne charge pas les LoRA : leur poids s'ajoute à ce qu'il compte.
        let loras = self.verrou().loras.octets();
        tokio::select! {
            comptes = Comptes::demander(sondes, contexte.a_mesurer(), contexte.plusieurs_places, en_un, &variables) => {
                Ok(comptes.map(|comptes| comptes.alourdi(loras)))
            }
            () = contexte.arret.annulee() => Err(Probleme::new(Code::MoteurDemarrageInterrompu)),
        }
    }
}

impl Contexte {
    /// Ce que son moteur a compté, lancé avec ce qui devine ses mots ou sans.
    pub(super) fn comptes(&self, devine: bool) -> &Comptes {
        &self.comptes[usize::from(devine)]
    }

    /// Les cartes sur lesquelles son moteur le compte ; aucune : la dictée, la voix, le processeur seul.
    fn cartes_a_compter(&self) -> usize {
        if !self.lancement.chat || self.lancement.couches_gpu <= 0 {
            return 0;
        }
        self.peripheriques
            .as_ref()
            .filter(|p| !p.cpu)
            .map_or(1, |p| p.cards.len())
    }

    /// Ce modèle, à compter à une place.
    pub(super) fn a_mesurer(&self) -> AMesurer<'_> {
        AMesurer {
            moteur: Path::new(&self.lancement.moteur),
            modele: &self.modele,
            contexte: self.lancement.contexte,
            places: 1,
            seize: self.seize,
            remplacement: &self.remplacement,
            table: self
                .compte
                .as_ref()
                .is_some_and(|compte| compte.tenseurs.contains_key("per_layer_token_embd.weight")),
            cartes: self.cartes_a_compter(),
            un_exemplaire: false,
        }
    }
}

#[cfg(test)]
mod essais {
    use std::sync::{Arc, Mutex};

    use futures_util::future::BoxFuture;

    use super::super::sonde::{Aide, Ouverture};
    use super::*;

    /// Compte comme `llama-fit-params` : la conversation suit sa longueur, 63 par place de plus, et des tampons trop grands à
    /// plusieurs places, moitié moins en un seul exemplaire. Retient ce qui lui est demandé.
    #[derive(Default)]
    struct Compteur(Mutex<Vec<(u32, u16, bool)>>);

    impl Sondes for Compteur {
        fn ouvre<'a>(
            &'a self,
            _: &'a Path,
            _: &'a Path,
            _: Option<&'a str>,
            _: &'a Variables,
        ) -> BoxFuture<'a, Ouverture> {
            Box::pin(async { Ouverture::Inconnue })
        }

        fn appareils<'a>(&'a self, _: &'a Path, _: &'a Variables) -> BoxFuture<'a, Option<Vec<String>>> {
            Box::pin(async { None })
        }

        fn aide<'a>(&'a self, _: &'a Path, _: &'a Variables) -> BoxFuture<'a, Option<Arc<Aide>>> {
            Box::pin(async { None })
        }

        fn couches_sur_la_carte<'a>(&'a self, _: &'a AMesurer<'a>, _: &'a Variables) -> BoxFuture<'a, Option<i64>> {
            Box::pin(async { None })
        }

        fn mesure<'a>(&'a self, demande: &'a AMesurer<'a>, _: &'a Variables) -> BoxFuture<'a, Option<Mesure>> {
            let voulue = (demande.contexte, demande.places, demande.un_exemplaire);
            self.0.lock().unwrap().push(voulue);
            let (jetons, places) = (f64::from(demande.contexte), f64::from(demande.places));
            let part = if demande.un_exemplaire { 0.5 } else { 1.0 };
            Box::pin(async move {
                Some(Mesure {
                    poids: 20_163.0,
                    contexte: jetons / 1024.0 * 13.0 + 63.0 * places,
                    calcul: part * (1000.0 + jetons / 1024.0) + if places > 1.0 { 425.0 } else { 0.0 },
                })
            })
        }
    }

    /// Ses LoRA, que `llama-fit-params` ne charge pas : à une place comme à plusieurs.
    #[test]
    fn le_poids_des_lora_s_ajoute_a_ce_que_le_moteur_compte() {
        let mesure = Mesure {
            poids: 100.0,
            contexte: 10.0,
            calcul: 1.0,
        };
        let comptes = Comptes {
            une: Some(mesure),
            plusieurs: Some([mesure; JALONS.len()]),
            par_place: 0.0,
        };
        let alourdis = comptes.alourdi(5.0);
        for places in [1, AU_PLUS] {
            assert_eq!(alourdis.a(places), Some(Mesure { poids: 105.0, ..mesure }));
        }
    }

    #[tokio::test]
    async fn les_tampons_de_plusieurs_places_sont_ceux_d_une() {
        // Un grand contexte sert de réserve : sa demande à une place dit déjà ses tampons. Un plus petit s'allonge.
        let petit = vec![(131_072, 1), (180_224, 4), (180_224, 1), (294_912, 11), (294_912, 1)];
        for (contexte, demandes) in [
            (524_288, vec![(524_288, 1), (524_288, 4), (524_288, 11)]),
            (131_072, petit),
        ] {
            let compteur = Compteur::default();
            let modele = AMesurer {
                moteur: Path::new("llama-server"),
                modele: "modele.gguf",
                contexte,
                places: 1,
                seize: false,
                remplacement: "",
                table: false,
                cartes: 2,
                un_exemplaire: false,
            };
            // Avec ce qui devine ses mots, ses tampons sont aussi demandés en un seul exemplaire ; sa conversation est la même.
            let sans = demandes.iter().map(|&(contexte, places)| (contexte, places, false));
            let seules = demandes.iter().filter(|(_, places)| *places == 1);
            let seules = seules.map(|&(contexte, places)| (contexte, places, true));
            let demandes: Vec<_> = sans.chain(seules).collect();
            let comptes = Comptes::demander(&compteur, modele, true, true, &Variables::default()).await;
            assert_eq!(*compteur.0.lock().unwrap(), demandes);
            for (comptes, part) in comptes.iter().zip([1.0, 0.5]) {
                let compte = |places| comptes.a(places).unwrap();
                let kio = |jetons: u32| f64::from(jetons) / 1024.0;
                assert_eq!(compte(1).calcul, part * (1000.0 + kio(contexte)));
                for places in 2..=AU_PLUS {
                    let compte_a = places::total(contexte, if places <= 4 { 4 } else { 11 });
                    let calcul = part * (1000.0 + kio(compte_a));
                    assert_eq!(compte(places).calcul, calcul, "{contexte} à {places}");
                    let jetons = places::total(contexte, places);
                    let attendu = kio(jetons) * 13.0 + 63.0 * f64::from(places);
                    assert!(
                        (compte(places).contexte - attendu).abs() < 0.01,
                        "{contexte} à {places}"
                    );
                }
            }
            // Un moteur qui ne sait pas en tenir plusieurs, et rien qui devine : une seule demande.
            let seul = Compteur::default();
            let [sans, avec] = Comptes::demander(&seul, modele, false, false, &Variables::default()).await;
            assert_eq!(*seul.0.lock().unwrap(), [(contexte, 1, false)]);
            assert!(!sans.a_plusieurs() && sans.a(1) == avec.a(1));
        }
    }
}
