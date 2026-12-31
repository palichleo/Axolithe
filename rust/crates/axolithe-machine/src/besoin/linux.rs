//! Linux : les programmes qui se déclarent des jeux à GameMode, et la carte NVIDIA vue par `nvidia-smi`. Il n'y a pas de
//! plein écran à lire : Wayland ne le dit à personne. Sans GameMode, ou sur une carte d'une autre marque, rien ne se lit.

use std::time::Duration;

use serde_json::Value;

use super::Siens;
use super::regle::{Programme, Vue};
use crate::commande::{Lire, nombre_js};

/// Une réponse plus longue que cela n'en est pas une.
const DELAI: Duration = Duration::from_secs(8);
const MIO: f64 = 1024.0 * 1024.0;

/// Un programme sur une carte, tel que `nvidia-smi pmon` le montre.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ligne {
    carte: u32,
    pid: u32,
    calcule: f64,
    decode: f64,
    tenu: f64,
}

pub(super) async fn regarder(lire: &Lire, siens: impl FnOnce() -> Siens) -> Vue {
    let mots = |mots: &str| mots.split(' ').map(String::from).collect::<Vec<_>>();
    // (`--auto-start=no` : demander à GameMode ne le démarre pas.)
    let jeux = lire(
        "busctl".into(),
        mots(
            "--user --auto-start=no --json=short call com.feralinteractive.GameMode \
              /com/feralinteractive/GameMode com.feralinteractive.GameMode ListGames",
        ),
        DELAI,
    )
    .await;
    let Some(jeux) = declares(&jeux) else {
        return Vue::Illisible;
    };
    if jeux.is_empty() {
        return Vue::Personne;
    }
    let programmes = lire("nvidia-smi".into(), mots("pmon -c 1 -s um"), DELAI).await;
    let cartes = lire(
        "nvidia-smi".into(),
        mots("--query-gpu=index,memory.free --format=csv,noheader,nounits"),
        DELAI,
    )
    .await;
    assembler(&jeux, &programmes, &cartes, &siens())
}

/// Les programmes déclarés : `{"type":"a(io)","data":[[[4242,"/com/…/4242"]]]}`.
fn declares(dit: &str) -> Option<Vec<u32>> {
    let dit: Value = serde_json::from_str(dit).ok()?;
    let jeux = dit.get("data")?.get(0)?.as_array()?;
    jeux.iter()
        .map(|jeu| jeu.get(0)?.as_u64().and_then(|pid| u32::try_from(pid).ok()))
        .collect()
}

/// Les lignes de `pmon`, ses colonnes trouvées par leur nom : elles changent d'un pilote à l'autre.
fn lignes(dit: &str) -> Option<Vec<Ligne>> {
    let entete: Vec<&str> = dit.lines().next()?.trim_start_matches('#').split_whitespace().collect();
    let place = |nom: &str| entete.iter().position(|colonne| *colonne == nom);
    let (carte, pid, calcule, decode, tenu) = (place("gpu")?, place("pid")?, place("sm")?, place("dec")?, place("fb")?);
    let lues = dit.lines().filter(|ligne| !ligne.starts_with('#')).filter_map(|ligne| {
        let mots: Vec<&str> = ligne.split_whitespace().collect();
        // « - » : rien pendant ce relevé.
        let nombre = |place: usize| mots.get(place).and_then(|mot| nombre_js(mot)).unwrap_or(0.0);
        Some(Ligne {
            carte: mots.get(carte)?.parse().ok()?,
            pid: mots.get(pid)?.parse().ok()?,
            calcule: nombre(calcule),
            decode: nombre(decode),
            tenu: nombre(tenu),
        })
    });
    Some(lues.collect())
}

fn assembler(jeux: &[u32], programmes: &str, cartes: &str, siens: &Siens) -> Vue {
    let Some(lignes) = lignes(programmes) else {
        return Vue::Illisible;
    };
    let des_jeux = lignes.iter().filter(|ligne| jeux.contains(&ligne.pid));
    let Some(jeu) = des_jeux.max_by(|a, b| a.calcule.total_cmp(&b.calcule)) else {
        return Vue::Illisible;
    };
    let libre = cartes.lines().find_map(|ligne| {
        let (carte, libre) = ligne.split_once(',')?;
        (carte.trim().parse() == Ok(jeu.carte)).then(|| nombre_js(libre))?
    });
    let Some(libre) = libre else {
        return Vue::Illisible;
    };
    let voisins = || {
        lignes
            .iter()
            .filter(|ligne| ligne.carte == jeu.carte && ligne.pid != jeu.pid)
    };
    let octets = |mio: f64| (mio * MIO) as u64;
    Vue::Programme(Programme {
        dessine: jeu.calcule,
        autres: voisins()
            .filter(|ligne| !siens.tous.contains(&ligne.pid))
            .map(|ligne| ligne.calcule)
            .sum(),
        decode: jeu.decode,
        tenu: octets(jeu.tenu),
        libre: octets(libre),
        moteurs: siens
            .moteurs
            .iter()
            .map(|moteur| {
                let siennes = voisins().filter(|ligne| moteur.contains(&ligne.pid));
                octets(siennes.map(|ligne| ligne.tenu).sum())
            })
            .collect(),
    })
}

#[cfg(test)]
mod essais {
    use super::super::{Raison, juger};
    use super::*;

    const PMON: &str = "\
# gpu         pid   type     sm    mem    enc    dec    jpg    ofa     fb   ccpm    command
# Idx           #    C/G      %      %      %      %      %      %     MB     MB    name
    0       4242     G       81     30      -      -      -      -   6000      0    jeu
    0        900     G        2      1      -      -      -      -    300      0    Xorg
    0       7000     C        -      -      -      -      -      -  14000      0    llama-server
    1       7001     C       99      -      -      -      -      -   9000      0    llama-server
";
    const CARTES: &str = "0, 1500\n1, 2000\n";

    fn siens() -> Siens {
        Siens {
            tous: vec![7000, 7001],
            moteurs: vec![vec![7000], vec![7001]],
        }
    }

    #[test]
    fn un_jeu_declare_est_lu_sur_sa_carte() {
        let vue = assembler(&[4242], PMON, CARTES, &siens());
        let Vue::Programme(lu) = &vue else { panic!("{vue:?}") };
        assert_eq!((lu.dessine, lu.autres, lu.decode), (81.0, 2.0, 0.0));
        assert_eq!(
            [lu.tenu, lu.libre, lu.moteurs[0], lu.moteurs[1]].map(|o| o >> 20),
            [6000, 1500, 14_000, 0]
        );
        // Celui de l'autre carte reste.
        assert_eq!(lu.a_rendre().collect::<Vec<_>>(), [0]);
        assert_eq!(juger(&vue).raison, Raison::Besoin);
        // Un pilote d'une autre version range ses colonnes autrement.
        let autrement = "# pid gpu fb dec sm\n4242 1 100 7 50\n";
        let Vue::Programme(lu) = assembler(&[4242], autrement, CARTES, &siens()) else {
            panic!()
        };
        assert_eq!((lu.dessine, lu.decode, lu.libre >> 20), (50.0, 7.0, 2000));
    }

    #[test]
    fn ce_qui_ne_se_lit_pas_se_dit() {
        assert_eq!(
            declares(r#"{"type":"a(io)","data":[[[4242,"/a/4242"],[5,"/a/5"]]]}"#),
            Some(vec![4242, 5])
        );
        assert_eq!(declares(r#"{"type":"a(io)","data":[[]]}"#), Some(vec![]));
        assert_eq!(declares(""), None);
        for (jeux, programmes, cartes) in [(4242, "", CARTES), (4242, PMON, ""), (1, PMON, CARTES)] {
            assert_eq!(assembler(&[jeux], programmes, cartes, &siens()), Vue::Illisible);
        }
    }

    #[tokio::test]
    async fn sans_jeu_declare_la_carte_n_est_pas_lue() {
        let lire: Lire = std::sync::Arc::new(|programme, _, _| {
            assert_eq!(programme, "busctl");
            Box::pin(async { r#"{"type":"a(io)","data":[[]]}"#.to_string() })
        });
        assert_eq!(
            regarder(&lire, || panic!("personne ne le demande")).await,
            Vue::Personne
        );
    }
}
