//! Les cas de la règle, inventés : aucun n'a été mesuré sur un vrai jeu.

use std::time::{Duration, Instant};

use super::*;

const GIO: u64 = 1024 * 1024 * 1024;

/// Un jeu qui tient 6 Go d'une carte où un modèle en tient 16, et où il n'en reste qu'un.
fn jeu() -> Programme {
    Programme {
        dessine: 80.0,
        autres: 4.0,
        decode: 0.0,
        tenu: 6 * GIO,
        libre: GIO,
        moteurs: vec![16 * GIO],
    }
}

#[test]
fn chaque_cas_a_sa_raison() {
    let cas = [
        ("un jeu, sans bord ou non", Vue::Programme(jeu()), Raison::Besoin),
        (
            "un jeu en fenêtre ; Blender, OBS ou un fond animé derrière",
            Vue::Personne,
            Raison::Personne,
        ),
        ("un jeu protégé", Vue::Illisible, Raison::Illisible),
        (
            "une vidéo en plein écran, dans son lecteur",
            Vue::Programme(Programme { decode: 3.0, ..jeu() }),
            Raison::Video,
        ),
        (
            "un navigateur en plein écran : un autre processus dessine pour lui",
            Vue::Programme(Programme { dessine: 0.0, ..jeu() }),
            Raison::NeDessinePas,
        ),
        (
            "Blender en plein écran qui attend, un calcul à côté",
            Vue::Programme(Programme {
                dessine: 2.0,
                autres: 97.0,
                ..jeu()
            }),
            Raison::PasLePremier,
        ),
        (
            "Blender en plein écran au travail : il a besoin de la carte",
            Vue::Programme(Programme { dessine: 95.0, ..jeu() }),
            Raison::Besoin,
        ),
        (
            "un jeu sur l'autre carte",
            Vue::Programme(Programme {
                moteurs: vec![0],
                ..jeu()
            }),
            Raison::RienARendre,
        ),
        (
            "un jeu sur l'autre carte, où le modèle a laissé quelques Mo",
            Vue::Programme(Programme {
                moteurs: vec![GIO / 100],
                ..jeu()
            }),
            Raison::RienARendre,
        ),
        (
            "un petit jeu à côté d'un petit modèle",
            Vue::Programme(Programme {
                tenu: GIO,
                libre: 3 * GIO,
                moteurs: vec![4 * GIO],
                ..jeu()
            }),
            Raison::AssezDePlace,
        ),
    ];
    for (quoi, vue, raison) in cas {
        let avis = juger(&vue);
        assert_eq!(avis.raison, raison, "{quoi}");
        assert_eq!(avis.rendre, raison == Raison::Besoin, "{quoi}");
    }
}

const PATIENCE: Duration = Duration::from_secs(20);

#[test]
fn un_instant_ne_change_pas_la_decision() {
    let (besoin, personne): (Avis, Avis) = (Raison::Besoin.into(), Raison::Personne.into());
    let debut = Instant::now();
    let mut suivi = Suivi::new(PATIENCE);
    let mut voir = |secondes: u64, vu: Avis| suivi.voir(vu, debut + Duration::from_secs(secondes)).rendre;
    // Le jeu commence, une cinématique l'interrompt : le compte repart.
    assert!(!voir(0, besoin));
    assert!(!voir(15, Raison::Video.into()));
    assert!(!voir(18, besoin));
    assert!(!voir(37, besoin));
    assert!(voir(38, besoin));
    // Un retour au bureau, puis la partie finie.
    assert!(voir(100, personne));
    assert!(voir(110, besoin));
    assert!(voir(120, personne));
    assert!(!voir(140, personne));
}

#[test]
fn rien_ne_bouge_les_regards_s_espacent() {
    let debut = Instant::now();
    let mut suivi = Suivi::new(PATIENCE);
    let mut voir = |vu: Raison| {
        suivi.voir(vu.into(), debut);
        suivi.attente()
    };
    let calmes: Vec<Duration> = (0..5).map(|_| voir(Raison::Personne)).collect();
    assert!(
        calmes.is_sorted() && calmes[0] < PATIENCE && calmes[4] == PATIENCE,
        "{calmes:?}"
    );
    // Quelque chose change : de près, jusqu'à ce que ce soit décidé.
    let pres = voir(Raison::Besoin);
    assert!(pres < calmes[0]);
    assert_eq!(voir(Raison::Besoin), pres);
}
