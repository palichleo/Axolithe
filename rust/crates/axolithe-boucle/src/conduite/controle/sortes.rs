//! Les sortes de fichiers où il n'y a rien à lancer, apprises de ce qui se fait, pour tous les modèles et toutes les
//! conversations : aucune liste écrite d'avance. Une sorte est l'extension d'un fichier, en minuscules ; ceux qui n'en ont pas
//! en font une seule, sans leur nom : rien d'une conversation supprimée ne reste ici. Un contrôle fini sans rien essayer
//! compte ; une commande faite après avoir changé un tel fichier remet le compte à zéro. Rien n'est donc acquis pour de bon.

use std::path::Path;

use serde_json::{Value, json};

use axolithe_store::Base;
use axolithe_store::reglages::{self, Cle};

/// Tant de contrôles de suite sans rien à lancer, et la sorte n'est plus contrôlée.
const RIEN_ASSEZ: u64 = 3;
/// Les sortes gardées, au plus ; la plus anciennement apprise s'oublie.
const SORTES_MAX: usize = 200;

/// Ce qu'un tour vient d'apprendre de ses fichiers changés.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fait {
    SeLance,
    RienALancer,
}

/// Les contrôles de suite sans rien à lancer, par sorte, la plus anciennement apprise d'abord. Une sorte absente se contrôle.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Sortes(Vec<(String, u64)>);

/// La sorte d'un fichier.
fn sorte(fichier: &str) -> String {
    let fichier = fichier.replace('\\', "/");
    let extension = Path::new(&fichier).extension().unwrap_or_default();
    extension.to_string_lossy().to_lowercase()
}

impl Sortes {
    /// Une valeur absente ou abîmée ne sait rien.
    fn depuis(valeur: Option<&Value>) -> Sortes {
        let lues = valeur.and_then(Value::as_array).into_iter().flatten();
        Sortes(
            lues.filter_map(|une| Some((une.get(0)?.as_str()?.to_string(), une.get(1)?.as_u64()?)))
                .collect(),
        )
    }

    fn valeur(&self) -> Value {
        json!(self.0)
    }

    fn rien_de_suite(&self, sorte: &str) -> u64 {
        let connue = self.0.iter().find(|(sienne, _)| sienne == sorte);
        connue.map_or(0, |(_, rien)| *rien)
    }

    /// Un contrôle vaut-il pour ces fichiers changés ? Oui dès que l'un d'eux est d'une sorte où il y a peut-être à lancer.
    pub(super) fn a_controler(&self, fichiers: &[String]) -> bool {
        fichiers
            .iter()
            .any(|fichier| self.rien_de_suite(&sorte(fichier)) < RIEN_ASSEZ)
    }

    fn apprendre(&mut self, fichiers: &[String], fait: Fait) {
        let mut sortes: Vec<String> = fichiers.iter().map(|fichier| sorte(fichier)).collect();
        sortes.sort();
        sortes.dedup();
        for sorte in sortes {
            let rien = self.rien_de_suite(&sorte).saturating_add(1);
            self.0.retain(|(sienne, _)| *sienne != sorte);
            if fait == Fait::RienALancer {
                self.0.push((sorte, rien));
            }
        }
        let trop = self.0.len().saturating_sub(SORTES_MAX);
        self.0.drain(..trop);
    }
}

/// Ce qui est su aujourd'hui.
pub(super) async fn lire(base: &Base) -> Sortes {
    let gardee = reglages::lire(base, Cle::Sortes).await.ok().flatten();
    Sortes::depuis(gardee.as_ref())
}

/// Apprend `fait` des sortes de `fichiers`. Raté, c'est dit au journal : le tour n'en dépend pas.
pub(super) async fn apprendre(base: &Base, fichiers: Vec<String>, fait: Fait) {
    if fichiers.is_empty() {
        return;
    }
    let ecrit = base
        .faire(move |connexion| {
            let gardee = reglages::lire_dans(connexion, Cle::Sortes).ok().flatten();
            let mut sortes = Sortes::depuis(gardee.as_ref());
            sortes.apprendre(&fichiers, fait);
            reglages::ecrire_dans(connexion, Cle::Sortes, Some(&sortes.valeur()))
        })
        .await;
    if let Err(probleme) = ecrit {
        tracing::warn!("Sortes de fichiers non gardées : {probleme}");
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn fichiers(noms: &[&str]) -> Vec<String> {
        noms.iter().map(|nom| nom.to_string()).collect()
    }

    #[test]
    fn une_sorte_est_l_extension_et_jamais_un_nom() {
        for (fichier, attendue) in [
            ("src/a.PY", "py"),
            (r"src\a.tar.gz", "gz"),
            ("outils/Lettre à Zoé", ""),
            (".env", ""),
        ] {
            assert_eq!(sorte(fichier), attendue, "{fichier}");
        }
    }

    #[test]
    fn trois_fois_rien_de_suite_et_elle_n_est_plus_controlee_jusqu_a_ce_qu_elle_se_lance() {
        let mut sortes = Sortes::default();
        let txt = fichiers(&["a.txt", "b.txt"]);
        for _ in 0..RIEN_ASSEZ {
            assert!(sortes.a_controler(&txt));
            sortes.apprendre(&txt, Fait::RienALancer);
        }
        // Deux fichiers d'une sorte comptent pour un contrôle.
        assert!(!sortes.a_controler(&txt));
        // Changée avec une sorte encore inconnue : demandé.
        assert!(sortes.a_controler(&fichiers(&["a.txt", "a.py"])));
        // Une commande faite après l'avoir changée : le compte repart de zéro.
        sortes.apprendre(&txt, Fait::SeLance);
        for _ in 1..RIEN_ASSEZ {
            sortes.apprendre(&txt, Fait::RienALancer);
            assert!(sortes.a_controler(&txt));
        }
        sortes.apprendre(&txt, Fait::RienALancer);
        assert!(!sortes.a_controler(&txt));
        assert!(!Sortes::default().a_controler(&[]));
    }

    #[test]
    fn la_plus_ancienne_s_oublie() {
        let mut sortes = Sortes::default();
        for n in 0..=SORTES_MAX {
            sortes.apprendre(&[format!("a.s{n}")], Fait::RienALancer);
        }
        assert_eq!(sortes.0.len(), SORTES_MAX);
        assert_eq!((sortes.rien_de_suite("s0"), sortes.rien_de_suite("s1")), (0, 1));
    }

    #[tokio::test]
    async fn gardees_elles_se_relisent_et_une_valeur_abimee_ne_sait_rien() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        let base = Base::ouvrir(&chemin).unwrap();
        for _ in 0..2 {
            apprendre(&base, fichiers(&["a.txt"]), Fait::RienALancer).await;
        }
        drop(base);
        let base = Base::ouvrir(&chemin).unwrap();
        assert_eq!(lire(&base).await.rien_de_suite("txt"), 2);
        for abimee in ["{pas du JSON", r#"{"autre":1}"#, r#"[1,["md"],[2,3]]"#] {
            base.faire(move |connexion| {
                connexion
                    .execute("UPDATE reglages SET json = ?1", [abimee])
                    .map_err(axolithe_core::Probleme::interne)
            })
            .await
            .unwrap();
            assert_eq!(lire(&base).await, Sortes::default(), "{abimee}");
            apprendre(&base, fichiers(&["a.txt"]), Fait::RienALancer).await;
            assert_eq!(lire(&base).await.rien_de_suite("txt"), 1, "{abimee}");
        }
    }
}
