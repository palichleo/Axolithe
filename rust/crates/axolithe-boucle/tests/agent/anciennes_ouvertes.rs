//! `recall` qui ouvre une longue conversation.

use super::*;

/// Une longue conversation s'ouvre à l'endroit du passage trouvé, pas à son début et à sa fin.
#[tokio::test(flavor = "multi_thread")]
async fn ouvrir_un_passage_au_milieu_le_montre() {
    let reponses = vec![
        vec![
            appels(&[("recall", json!({"words": ["zirconium"]}))]),
            fin("tool_calls"),
        ],
        vec![appels(&[("recall", json!({"open": 31}))]), fin("tool_calls")],
        vec![texte("Voilà."), fin("stop")],
    ];
    let monde = monde_avec(reponses, Vec::new(), Arc::new(SansCreations), false);
    let echanges = (0..60).flat_map(|n| {
        let dit = match n {
            30 => format!("Le métal est le zirconium. {} CIBLE", "détail ".repeat(60)),
            _ => format!("Question {n} {}", "bla ".repeat(300)),
        };
        let repond = format!("Réponse {n} {}", "mot ".repeat(400));
        [
            json!({"role": "user", "content": dit}),
            json!({"role": "assistant", "content": repond}),
        ]
    });
    deposer(&monde, LOGO, echanges.collect()).await;
    un_tour(&monde, "Quel était ce métal ?").await;
    let lus = resultats_relus(&monde, 2);
    assert!(lus[0].starts_with("[31] ") && !lus[0].contains("CIBLE"), "{}", lus[0]);
    assert!(lus[1].contains("CIBLE") && lus[1].contains("Réponse 30 "), "{}", lus[1]);
    assert!(lus[1].contains(" earlier messages not shown]") && lus[1].contains(" later messages not shown]"));
}
