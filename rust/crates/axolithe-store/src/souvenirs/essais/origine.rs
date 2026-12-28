//! D’où vient un souvenir : une conversation qui s’efface n’y laisse pas ses mots, et il date de son message.

use super::*;

/// Un changement redit ce qui tenait encore : effacée pour de bon, la première conversation ne laisse pas ses mots dans le souvenir
/// qu'une autre a changé. Il revient à ce qu'il disait avant elle ; s'il n'existait pas, il part. Son message modifié, pareil.
#[test]
fn un_souvenir_change_ailleurs_ne_garde_rien_de_la_conversation_partie() {
    let partir: [fn(&Monde); 2] = [
        |monde| monde.jeter_et_effacer(B),
        |monde| {
            monde.ecrire(B, &[dit("autre chose"), repond("oui")]);
        },
    ];
    for part in partir {
        for d_abord in [None, Some("Habite à Brest.")] {
            let monde = Monde::new();
            monde.ecrire(C, &[dit("un"), repond("oui")]);
            let vieux = d_abord.map(|texte| monde.retenir(A, &[trouve(texte, Ou::Partout, None)]));
            let siens = [trouve("Est végane et habite à Lyon.", Ou::Partout, vieux.as_deref())];
            let sien = monde.retenir(B, &siens);
            let neuf = trouve("Est végane et habite à Nantes.", Ou::Partout, Some(&sien));
            monde.retenir(C, &[neuf]);
            monde.donner(A);
            part(&monde);
            assert_eq!(monde.en_service(), Vec::from_iter(d_abord));
            assert!(monde.donnes(A).iter().all(|un| !un.texte.contains("végane")));
            let reste = "SELECT COUNT(*) FROM souvenirs WHERE texte LIKE '%végane%'";
            let reste: i64 = monde.base.tenir().query_row(reste, [], |ligne| ligne.get(0)).unwrap();
            assert_eq!(reste, 0);
        }
    }
}

/// Oublié depuis, il ne revient pas en service sous ses mots d'avant.
#[test]
fn un_souvenir_oublie_le_reste_quand_la_conversation_du_changement_part() {
    let monde = Monde::new();
    let vieux = monde.retenir(A, &[trouve("Habite à Brest.", Ou::Partout, None)]);
    let neuf = monde.retenir(B, &[trouve("Habite à Lyon.", Ou::Partout, Some(&vieux))]);
    gestes::oublier(&mut monde.base.tenir(), &neuf).unwrap();
    monde.jeter_et_effacer(B);
    assert!(monde.en_service().is_empty());
    assert!(lire(&monde.base.tenir(), &vieux).unwrap().oublie);
}

/// Lu longtemps après, un souvenir date du message qui le disait : la page le dit, et les plus récents passent d'abord.
#[test]
fn un_souvenir_date_de_son_message() {
    let monde = Monde::new();
    inscrire(&monde.base.tenir(), A, 1, false, "").unwrap();
    let vieillir = "UPDATE a_retenir SET le = '2026-12-01T10:00:00.000Z'";
    monde.base.tenir().execute(vieillir, []).unwrap();
    let lu = monde.a_lire().unwrap();
    noter(
        &mut monde.base.tenir(),
        &lu,
        &[trouve("Habite à Nantes.", Ou::Partout, None)],
    )
    .unwrap();
    assert_eq!(liste(&monde.base.tenir()).unwrap()[0].le, "2026-12-01T10:00:00.000Z");
    monde.retenir(B, &[trouve("Aime le vert.", Ou::Partout, None)]);
    assert_eq!(monde.en_service(), ["Aime le vert.", "Habite à Nantes."]);
}
