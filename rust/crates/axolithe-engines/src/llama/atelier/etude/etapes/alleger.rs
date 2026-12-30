//! Une version du modèle assez légère pour s'ouvrir ici : la même précision partout, la plus fine qui tienne. Elle ne sert qu'à lire
//! nos textes, et part avec le chantier. Les cartes l'écrivent en une minute, l'outil du moteur en dix.

use std::path::PathBuf;

use axolithe_core::Probleme;
use axolithe_models::lab::chat::moyens::Moyens;
use axolithe_models::lab::chat::types::perte;
use axolithe_models::lab::chat::{Original, Partage, Plan, ensemble, types_a_ecrire};
use futures_util::FutureExt;
use futures_util::future::BoxFuture;

use crate::llama::atelier::etude::{Banc, Etape, Pas, Suivi, Travail};
use crate::llama::atelier::{AEcrire, Ecrivain};
use crate::outils::{en_regardant, part_ecrite};

/// Les bits d'une version légère qui étudie déjà aussi bien qu'une plus fidèle : elle se lit alors sur une seule carte, et non sur deux qui
/// se passent le relais. (Qwen 4, une RTX 3090 et une 4070 SUPER, le 29/12/2026 : en 4 bits sur la première, 7 min 36 s d'étude, et la
/// version faite d'après elle est à 58 millièmes de l'original ; en 6 bits sur les deux, 11 min 45 s, et 65.)
const ASSEZ: f64 = 4.5;

pub struct Alleger {
    pub par_les_cartes: bool,
}

/// Celle que cette machine ouvrira. Pour les cartes, quand il y tient, c'est l'original lui-même : ses réponses sont alors les vraies.
pub fn version_legere(original: &Original, moyens: &Moyens) -> Plan {
    let partage = Partage::new(original.clone(), None);
    if moyens.fabrique && se_lit(original, moyens) {
        return partage.entier();
    }
    let sur_une_seule = partage.pour(moyens.place_sur_une_seule());
    let plan = if sur_une_seule.tient && sur_une_seule.ecart <= perte(ASSEZ) {
        sur_une_seule
    } else {
        partage.pour(moyens.place())
    };
    // (En 16 bits, rien n'aurait été gagné.)
    if plan.octets < original.octets() {
        plan
    } else {
        partage.huit().clone()
    }
}

/// L'original tient ici dans ses 16 bits : il lit nos textes lui-même, ou sa copie quand il est livré en dossier.
pub fn se_lit(original: &Original, moyens: &Moyens) -> bool {
    let siens = original.tenseurs.iter().filter(|un| un.sur_la_carte());
    siens.map(|un| un.octets).sum::<u64>() <= moyens.place()
}

/// Ce qui lit nos textes sur les cartes, et ce qu'elles en portent.
pub fn lecteur(banc: &Banc<'_>) -> (PathBuf, u64) {
    if banc.modele.is_file() && se_lit(banc.original, banc.moyens) {
        let siens = banc.original.tenseurs.iter().filter(|un| un.sur_la_carte());
        return (banc.modele.to_path_buf(), siens.map(|un| un.octets).sum());
    }
    (banc.chantier.legere(), version_legere(banc.original, banc.moyens).carte)
}

impl Etape for Alleger {
    fn travail(&self) -> Travail {
        Travail::Light
    }

    fn cartes(&self) -> bool {
        self.par_les_cartes
    }

    fn duree(&self) -> f64 {
        if self.par_les_cartes { 15.0 } else { 35.0 }
    }

    /// Pour l'outil du moteur, elle ne sert qu'à dire l'importance. Les cartes, elles, s'en servent jusqu'au bout de l'étude : quand ce n'est pas
    /// l'original qui lit, elle doit être là, entière.
    fn faite(&self, banc: &Banc<'_>) -> bool {
        match self.par_les_cartes {
            true => lecteur(banc).0 == banc.modele || banc.chantier.legere_entiere(),
            false => banc.chantier.importance().is_file(),
        }
    }

    fn faire<'a>(&'a self, banc: &'a Banc<'_>, suivi: &'a Suivi<'_>) -> BoxFuture<'a, Result<(), Probleme>> {
        async move {
            let plan = version_legere(banc.original, banc.moyens);
            let sortie = banc.chantier.legere();
            let ecrivain: &dyn Ecrivain = match banc.fabrique.filter(|_| self.par_les_cartes) {
                Some(fabrique) => fabrique,
                None => banc.atelier,
            };
            let demande = AEcrire {
                original: banc.modele,
                tenseurs: banc.original,
                sortie: &sortie,
                types: types_a_ecrire(banc.original, &plan),
                marques: Vec::new(),
                ensemble: ensemble(banc.original, &plan, None),
                importance: None,
                entendu: None,
                lecon: None,
                comparaison: None,
                liste: &banc.chantier.types(),
            };
            let regarder = || (suivi.dire)(Pas::Part(part_ecrite(&sortie, plan.octets)));
            let ecrite = ecrivain.ecrire(&demande, suivi.annulation, &|_| ());
            let ecrite = en_regardant(ecrite, regarder).await.map(|_| ());
            ecrite.map_err(|probleme| match banc.fabrique.filter(|_| self.par_les_cartes) {
                _ if suivi.annulation.est_annulee() => probleme,
                Some(fabrique) => fabrique.dit_de_l_etude(probleme),
                None => banc.rate(&probleme.to_string()),
            })
        }
        .boxed()
    }
}
