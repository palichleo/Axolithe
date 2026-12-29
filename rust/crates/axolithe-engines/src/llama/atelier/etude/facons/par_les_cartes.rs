//! La plus rapide, et aussi sûre : tout se fait sur les cartes NVIDIA. L'original lit nos textes quand il est un fichier du moteur et
//! qu'elles le portent ; sinon une version légère, écrite en une minute, les lit à sa place. Chaque tenseur est bougé sur ce lecteur. Un modèle plus gros que cette machine est ainsi étudié comme un petit : il
//! suffit qu'une version de lui tienne ici.

use std::collections::BTreeMap;

use axolithe_models::lab::chat::disques::EnPassant;
use axolithe_models::lab::chat::moyens::Moyens;
use axolithe_models::lab::chat::notes::recette::recette;
use axolithe_models::lab::chat::notes::textes;
use axolithe_models::lab::chat::{Original, Plan, Sort};

use crate::llama::atelier::etude::etapes::{Alleger, Ecouter, se_lit, version_legere};
use crate::llama::atelier::etude::{Etape, Facon};

pub struct ParLesCartes;

/// Ce que la sonde garde sur la carte pour comparer deux réponses (`runner/factory/probing.py`, `Probing.needs`) : trois nombres de 32 bits
/// par mot du vocabulaire, à chaque token d'un morceau.
fn a_cote(original: &Original) -> u64 {
    let table = original.tenseurs.iter().find(|un| un.nom == "token_embd.weight");
    let mots = table.map_or(0, |table| table.valeurs / table.ligne.max(1));
    3 * 4 * recette().morceau as u64 * mots
}

/// Ce que pèsera, au plus, ce qu'entendent ses matrices (`runner/factory/heard.py`), en nombres de 16 bits : comment les colonnes de
/// chacune vont ensemble, une moitié et un seizième de leur carré ; et, d'une couche d'experts, ce qu'elle lit de chaque token.
fn a_entendre(original: &Original) -> u64 {
    let couches = original.couches();
    let (mut octets, mut experts) = (0, BTreeMap::<_, u64>::new());
    for un in original
        .tenseurs
        .iter()
        .filter(|un| un.sort == Sort::Libre && !un.sur_disque())
    {
        if un.tranches > 1 {
            let lue = experts
                .entry(couches.place(&un.nom).map(|(couche, _)| couche))
                .or_default();
            *lue = un.ligne.max(*lue);
        } else {
            octets += un.ligne * un.ligne * 9 / 8;
        }
    }
    octets + 2 * textes::tokens_au_plus() * experts.values().sum::<u64>()
}

impl Facon for ParLesCartes {
    fn mesuree(&self) -> bool {
        true
    }

    fn convient(&self, original: &Original, moyens: &Moyens) -> bool {
        moyens.fabrique && version_legere(original, &self.moyens(original, moyens)).tient
    }

    fn moyens(&self, original: &Original, moyens: &Moyens) -> Moyens {
        Moyens {
            travail: moyens.travail + a_cote(original),
            ..moyens.clone()
        }
    }

    fn d_un_fichier(&self) -> bool {
        false
    }

    fn passe(&self, original: &Original, moyens: &Moyens, fichier: bool) -> EnPassant {
        let moyens = self.moyens(original, moyens);
        let Plan { octets, .. } = version_legere(original, &moyens);
        EnPassant {
            lecteur: if fichier && se_lit(original, &moyens) {
                0
            } else {
                octets
            },
            entendu: a_entendre(original),
        }
    }

    fn etapes(&self, relire: bool) -> Vec<Box<dyn Etape>> {
        let ecouter = Ecouter { seulement: relire };
        vec![Box::new(Alleger { par_les_cartes: true }), Box::new(ecouter)]
    }
}
