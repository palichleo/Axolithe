use serde_json::json;

use super::*;
use crate::passages::demande::essais::Faux;

#[test]
fn chaque_motif_se_compile() {
    for motif in [reflexion(), etiquette(), autour()] {
        assert!(!motif.as_str().is_empty());
    }
}

#[test]
fn la_demande_ne_porte_que_le_dernier_echange() {
    let messages = demande(
        "  Range mes factures.  ",
        &("a".repeat(2000) + " Voulez-vous la liste ?"),
    )
    .unwrap();
    let messages = messages.as_array().unwrap();
    assert_eq!(messages.len(), 1);
    let echange = messages[0]["content"].as_str().unwrap();
    assert!(echange.contains("Range mes factures.\n"));
    assert!(
        echange.contains("Voulez-vous la liste ?"),
        "la fin de la réponse est gardée"
    );
    assert!(echange.len() < 1500 + 600 + CONSIGNE.len() + 100);
    assert_eq!(demande("", "oui"), None);
    assert_eq!(demande("oui", "  "), None);
}

#[test]
fn ce_qui_est_propose_et_ce_qui_ne_l_est_pas() {
    let dit = |reponse| lire(reponse, "Range les factures.");
    assert_eq!(dit("« Et celles de 2026 ? »"), Some("Et celles de 2026 ?".into()));
    assert_eq!(
        dit("<think>x</think>\n  Next message: Montre-moi le dossier  \n"),
        Some("Montre-moi le dossier".into())
    );
    for rien in [
        "-",
        " \n ",
        "<think>sans fin",
        "range les factures",
        "Oui.\nJe propose ceci.",
        "Je suis désolé, je ne peux pas",
        "Voici les options possibles :",
        "un deux trois quatre cinq six sept huit neuf dix onze douze treize",
    ] {
        assert_eq!(dit(rien), None, "{rien}");
    }
}

#[tokio::test]
async fn la_demande_part_sans_reflexion_et_se_lit() {
    let faux = Faux::disant(true, &["Ouvre le dossier"]);
    assert_eq!(
        proposer(&faux, "Range.", "C'est rangé.").await,
        Some("Ouvre le dossier".into())
    );
    let corps = faux.demandes()[0]["corps"].clone();
    assert_eq!(corps["chat_template_kwargs"], json!({ "enable_thinking": false }));
    assert_eq!(corps["max_tokens"], 40);
    assert_eq!(proposer(&faux, "", "x").await, None);
    assert_eq!(faux.demandes().len(), 1, "rien de demandé sans message");
}
