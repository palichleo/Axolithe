//! Un message lu en retard, après ce qui a été dit depuis.

use super::*;

/// Un message lu en retard ne remplace pas ce qui a été dit depuis, et ne le contredit pas à côté ; ce qui était plus vieux que lui
/// change comme toujours.
#[tokio::test]
async fn un_message_lu_en_retard_ne_defait_pas_ce_qui_a_ete_dit_depuis() {
    let reponses = la_premiere_devient("Habite à Nantes.");
    let neuf = |ou: &str| keep(&[("j'habite à Nantes", "Habite à Nantes.", ou)]);
    for (le, ou, attendu) in [
        (
            "2026-12-01",
            "everywhere",
            vec![("Habite à Nantes.", Ou::Partout, true)],
        ),
        ("2026-12-20", "everywhere", vec![]),
    ] {
        let mut lu = a_lire(dit("Au fait, j'habite à Nantes."), &[("Habite à Brest.", Ou::Partout)]);
        lu.le = "2026-12-10".into();
        lu.gardes[0].le = le.into();
        assert_eq!(court(&avec(&lu, &suite(&neuf(ou), &reponses)).await), attendu, "{le}");
    }
    // Dit depuis pour une seule conversation, il ne vaut que là.
    let mut lu = a_lire(
        dit("Au fait, j'habite à Nantes."),
        &[("Habite à Brest.", Ou::Conversation)],
    );
    lu.gardes[0].le = "2026-12-20".into();
    let trouves = avec(&lu, &suite(&neuf("everywhere"), &reponses)).await;
    assert_eq!(court(&trouves), [("Habite à Nantes.", Ou::Partout, false)]);
}
