//! Ce que prend chaque étape d’un démarrage du moteur, dit d’une ligne au journal : des noms d’étapes et des durées,
//! rien d’autre.

use std::time::{Duration, Instant};

use super::environnement::Environnement;

#[derive(Debug, Default)]
pub(super) struct Chrono {
    faites: Vec<(&'static str, Option<Duration>)>,
    en_cours: Option<(&'static str, Instant)>,
}

impl Chrono {
    /// L’étape `nom` commence, la précédente est finie.
    pub(super) fn entrer(&mut self, nom: &'static str) {
        self.finir();
        self.en_cours = Some((nom, Instant::now()));
    }

    pub(super) fn finir(&mut self) {
        if let Some((nom, depuis)) = self.en_cours.take() {
            self.faites.push((nom, Some(depuis.elapsed())));
        }
    }

    /// `nom` n’a pas eu lieu.
    pub(super) fn sauter(&mut self, nom: &'static str) {
        self.finir();
        self.faites.push((nom, None));
    }

    /// « Python 0,2 s, bibliothèques 61,0 s (pas finie) » : l’étape arrêtée en chemin se dit.
    pub(super) fn dire(&self) -> String {
        let secondes = |duree: Duration| format!("{:.1} s", duree.as_secs_f64()).replace('.', ",");
        let faites = self.faites.iter().map(|(nom, duree)| match duree {
            Some(duree) => format!("{nom} {}", secondes(*duree)),
            None => format!("{nom} sautée"),
        });
        let en_cours = self
            .en_cours
            .map(|(nom, depuis)| format!("{nom} {} (pas finie)", secondes(depuis.elapsed())));
        faites.chain(en_cours).collect::<Vec<_>>().join(", ")
    }
}

/// Ce qu'a pris un démarrage, dit au journal d'une ligne quand il finit, réussi, raté ou abandonné.
pub(super) struct Releve {
    depart: Instant,
    /// Avant la préparation : la carte lue, puis le tour attendu.
    avant: Chrono,
    /// La préparation de l'environnement, à côté (son Python à lui : aucune).
    pub(super) preparation: Option<Environnement>,
    pub(super) chrono: Chrono,
    pub(super) reussi: bool,
}

impl Releve {
    /// Demandé à `depart`, la carte lue au bout de `lu`, et son tour venu à l'instant.
    pub(super) fn new(depart: Instant, lu: Duration) -> Self {
        let attente = depart.elapsed().saturating_sub(lu);
        Releve {
            depart,
            avant: Chrono {
                faites: vec![("lecture de la carte", Some(lu)), ("attente", Some(attente))],
                en_cours: None,
            },
            preparation: None,
            chrono: Chrono::default(),
            reussi: false,
        }
    }
}

impl Drop for Releve {
    fn drop(&mut self) {
        let preparation = self.preparation.as_ref().map(Environnement::temps).unwrap_or_default();
        let etapes: Vec<String> = [self.avant.dire(), preparation, self.chrono.dire()]
            .into_iter()
            .filter(|dit| !dit.is_empty())
            .collect();
        tracing::info!(
            "démarrage du moteur des créations {} en {} ms : {}",
            if self.reussi { "fini" } else { "arrêté avant la fin" },
            self.depart.elapsed().as_millis(),
            etapes.join(", ")
        );
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn chaque_etape_se_dit_la_sautee_et_la_pas_finie_aussi() {
        let mut chrono = Chrono::default();
        chrono.entrer("Python");
        chrono.sauter("vérification");
        chrono.entrer("lancement");
        assert_eq!(
            chrono.dire(),
            "Python 0,0 s, vérification sautée, lancement 0,0 s (pas finie)"
        );
        chrono.finir();
        assert_eq!(chrono.dire(), "Python 0,0 s, vérification sautée, lancement 0,0 s");
    }
}
