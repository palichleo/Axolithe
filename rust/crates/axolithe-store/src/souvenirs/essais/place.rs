//! La place des souvenirs : ce que pèsent ceux qui valent ensemble.

use super::*;
use crate::souvenirs::rappels::le_plus_lourd;

/// Le plus lourd : partout, un projet et une seule de ses conversations ; une conversation à la corbeille n'en reçoit rien.
#[test]
fn le_plus_lourd_compte_ce_qui_vaut_ensemble() {
    let monde = Monde::new();
    let pese = |monde: &Monde| le_plus_lourd(&liste(&monde.base.tenir()).unwrap());
    let poids = |texte: &str| texte.len() + 3;
    assert_eq!(pese(&monde), 0);
    let (partout, projet) = ("Aime le vert.", "Le site vouvoie.");
    monde.retenir(A, &[trouve(partout, Ou::Partout, None)]);
    monde.retenir(A, &[trouve(projet, Ou::Projet, None)]);
    monde.retenir(A, &[trouve("Ici, en bref.", Ou::Conversation, None)]);
    assert_eq!(pese(&monde), poids(partout) + poids(projet) + poids("Ici, en bref."));
    // Hors du projet, une autre conversation : elle ne s'ajoute pas à celles d'A.
    let long = "Ici, tout au long, avec des exemples à chaque fois.";
    monde.retenir(B, &[trouve(long, Ou::Conversation, None)]);
    assert_eq!(
        pese(&monde),
        poids(partout) + poids(long).max(poids(projet) + poids("Ici, en bref."))
    );
    conversations::mettre_a_la_corbeille(&monde.base.tenir(), B, Raison::Utilisateur, "").unwrap();
    assert_eq!(pese(&monde), poids(partout) + poids(projet) + poids("Ici, en bref."));
}
