//! L'étude d'un modèle par les cartes (`runner/factory/study.py`), en une fois : une version qui tient sur elles lit nos textes, et ce
//! qu'entend chaque matrice est noté ; l'original est jugé, sur une part de ses lignes ; chaque matrice est bougée d'un rien, et la
//! réponse comparée ; puis des versions entières sont lues d'un coup. Arrêtée, elle reprend où elle en était. Pour une autre version d'un
//! modèle déjà étudié, seule la lecture de nos textes se refait (`seulement`).

use std::collections::BTreeMap;

use axolithe_core::Probleme;
use axolithe_models::lab::chat::notes::entieres::{Entieres, a_lire};
use axolithe_models::lab::chat::notes::fabrique::Trouve;
use axolithe_models::lab::chat::notes::recette::recette;
use axolithe_models::lab::chat::notes::{Arrondi, Notes, Priorites, textes};
use axolithe_models::lab::chat::{Partage, Sort};
use futures_util::FutureExt;
use futures_util::future::BoxFuture;

use crate::llama::atelier::etude::{Banc, Etape, Pas, Suivi, Travail};
use crate::python::fabrique::{Etude, Fait, GARDE, Juges, Textes};

/// Ce que prend chacun de ses travaux, à côté des autres (mesuré le 29/12/2026 sur Qwen3.5-4B ; l'avancée se corrige à mesure).
const PARTS: [(Travail, f64); 4] = [
    (Travail::Texts, 0.45),
    (Travail::Weights, 0.1),
    (Travail::Parts, 0.3),
    (Travail::Sizes, 0.15),
];

pub struct Ecouter {
    /// Ce qu'entend chaque matrice, et rien d'autre.
    pub seulement: bool,
}

/// Où en est l'étude : le travail en cours, et combien de tenseurs il a faits.
#[derive(Default)]
struct Avancee {
    travail: Option<Travail>,
    faits: usize,
}

impl Avancee {
    /// Passe à ce travail s'il n'était pas commencé ; rend ce qui est à dire.
    fn passer(&mut self, travail: Travail) -> Option<Pas> {
        if self.travail == Some(travail) {
            return None;
        }
        (self.travail, self.faits) = (Some(travail), 0);
        let avant = PARTS.iter().take_while(|(autre, _)| *autre != travail);
        let debut = avant.map(|(_, part)| part).sum();
        let sienne = PARTS.iter().find(|(autre, _)| *autre == travail);
        Some(Pas::Passe(travail, debut, sienne.map_or(0.0, |(_, part)| *part)))
    }

    /// Ce que la page doit savoir de ce qui vient de se faire, sur `tous` tenseurs.
    fn suivre(&mut self, fait: Fait, tous: usize) -> Vec<Pas> {
        let (travail, dits, compte) = match fait {
            Fait::Lu(lus, morceaux) => (Travail::Texts, Vec::new(), (lus, morceaux)),
            // (Jugée, puis sondée : la partie se dit deux fois, la seconde avec ce que la réponse en sent.)
            Fait::Juge(nom, cloche) => {
                let cloche = cloche.map(|la_sienne| Pas::Cloche(nom.clone(), la_sienne));
                let dits = cloche.into_iter().chain([Pas::Lu(nom)]).collect();
                (Travail::Weights, dits, (0, tous))
            }
            Fait::Sonde(essai) => (Travail::Parts, vec![Pas::Essai(essai)], (0, tous)),
            Fait::Entieres(lus, morceaux) => (Travail::Sizes, Vec::new(), (lus, morceaux)),
            Fait::Ecrit(..)
            | Fait::Apprend(..)
            | Fait::Compare(_)
            | Fait::Compte(_)
            | Fait::Sans(_)
            | Fait::Refuse(_)
            | Fait::Manque(_) => return Vec::new(),
        };
        let mut pas: Vec<Pas> = self.passer(travail).into_iter().collect();
        self.faits += 1;
        let (faits, tous) = if matches!(travail, Travail::Texts | Travail::Sizes) {
            compte
        } else {
            (self.faits, tous.max(self.faits))
        };
        pas.push(Pas::Compte(faits, tous));
        pas.extend(dits);
        pas
    }
}

impl Etape for Ecouter {
    fn travail(&self) -> Travail {
        Travail::Texts
    }

    fn cartes(&self) -> bool {
        true
    }

    fn duree(&self) -> f64 {
        60.0
    }

    fn faire<'a>(&'a self, banc: &'a Banc<'_>, suivi: &'a Suivi<'_>) -> BoxFuture<'a, Result<(), Probleme>> {
        async move {
            let fabrique = banc
                .fabrique
                .ok_or_else(|| banc.rate("aucune carte pour cette étude"))?;
            let chantier = banc.chantier;
            let texts = Textes::poser(&chantier.textes(), textes::sortes()).await?;
            // L'original répond aussi aux textes qui jugeront ses versions, quand c'est bien lui qui est ouvert.
            let judged = match !self.seulement && super::se_lit(banc.original, banc.moyens) {
                true => Some(Juges {
                    texts: Textes::poser(&chantier.textes().with_file_name("juges.txt"), textes::juges()).await?,
                    answers: chantier.reponses(),
                }),
                false => None,
            };
            let (model, porte) = super::lecteur(banc);
            let a_choisir = || banc.original.tenseurs.iter().filter(|un| un.sort == Sort::Libre);
            let mut etude = Etude {
                engine: banc.atelier.dossier(),
                model,
                card: banc.moyens.une_seule(porte),
                texts,
                judged,
                length: recette().morceau,
                unsettled: recette().premiers,
                tensors: a_choisir().map(|un| un.nom.clone()).collect(),
                apart: a_choisir()
                    .filter(|un| un.sur_disque())
                    .map(|un| un.nom.clone())
                    .collect(),
                versions: BTreeMap::new(),
                cleaned: recette().nettoyage,
                heard: chantier.entendu(),
                notes: chantier.importance(),
                found: chantier.trouve(),
                lessons: chantier.lecons(),
                only_heard: self.seulement,
                spared: GARDE,
            };
            let tous = a_choisir().count();
            let mut avancee = Avancee::default();
            let mut dire = |fait: Fait| avancee.suivre(fait, tous).into_iter().for_each(suivi.dire);
            let apprendre = async || {
                let lignes = tokio::fs::read_to_string(chantier.trouve()).await;
                Ok::<_, Probleme>(Trouve::lire(&lignes.map_err(Probleme::interne)?))
            };
            fabrique
                .etudier((&etude, &chantier.demande()), suivi.annulation, &mut dire)
                .await?;
            if self.seulement {
                return Ok(());
            }
            // Le prix de chaque matrice est su : des versions entières se partagent d'après lui, et se lisent.
            let trouve = apprendre().await?;
            let notes = trouve.notes(recette());
            let partage = Partage::en_gardant(
                banc.original.clone(),
                Some(&notes),
                (&Priorites::default(), Arrondi::Fin),
            );
            let (versions, sommes) = a_lire(&partage, banc.connus, &notes);
            let mut lues = trouve.entieres;
            if versions.keys().any(|nom| !lues.contains_key(nom)) {
                etude.versions = versions;
                fabrique
                    .etudier((&etude, &chantier.demande()), suivi.annulation, &mut dire)
                    .await?;
                lues = apprendre().await?.entieres;
            }
            *banc.appris() = Notes {
                entieres: Entieres::new(lues, &sommes),
                ..notes
            };
            Ok(())
        }
        .boxed()
    }
}

#[cfg(test)]
mod essais {
    use axolithe_models::lab::chat::notes::cloches::Cloche;

    use super::*;

    #[test]
    fn l_avancee_passe_d_un_travail_a_l_autre() {
        let mut avancee = Avancee::default();
        let juge = |nom: &str| Fait::Juge(nom.into(), None);
        assert_eq!(
            avancee.suivre(Fait::Lu(1, 97), 2),
            [Pas::Passe(Travail::Texts, 0.0, 0.45), Pas::Compte(1, 97)]
        );
        assert_eq!(avancee.suivre(Fait::Lu(97, 97), 2), [Pas::Compte(97, 97)]);
        assert_eq!(
            avancee.suivre(juge("a"), 2),
            [
                Pas::Passe(Travail::Weights, 0.45, 0.1),
                Pas::Compte(1, 2),
                Pas::Lu("a".into())
            ]
        );
        let cloche = Cloche::de(0.1, &[1.0, 2.0, 1.0]).unwrap();
        let avec = Fait::Juge("b".into(), Some(cloche.clone()));
        assert_eq!(
            avancee.suivre(avec, 2),
            [Pas::Compte(2, 2), Pas::Cloche("b".into(), cloche), Pas::Lu("b".into())]
        );
        // Des versions entières ont lu tant de morceaux : comme nos textes, ils se comptent.
        let lus = avancee.suivre(Fait::Entieres(4, 20), 2);
        assert!(
            matches!(lus[0], Pas::Passe(Travail::Sizes, ..)) && lus[1] == Pas::Compte(4, 20),
            "{lus:?}"
        );
        assert!((PARTS.iter().map(|(_, part)| part).sum::<f64>() - 1.0).abs() < 1e-9);
    }
}
