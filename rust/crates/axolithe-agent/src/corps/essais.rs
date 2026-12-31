use serde_json::json;

use super::*;

#[test]
fn le_plafond_des_lectures_vient_de_la_demande_sinon_le_nombre_d_avant() {
    assert_eq!(plafond_des_lectures(&json!({})), LECTURES_PAR_TOUR);
    assert_eq!(plafond_des_lectures(&json!({PLAFOND_DES_LECTURES: 40})), 40);
    assert_eq!(plafond_des_lectures(&json!({PLAFOND_DES_LECTURES: 0})), 0);
}

/// Muse Glimmer refuse toute la demande quand les paramètres d'un seul appel ne sont pas un objet, et à chaque message ensuite.
#[test]
fn les_parametres_de_chaque_appel_partent_en_objet() {
    for (gardes, envoyes) in [
        (r#"{"b": 1, "a": 2}"#, r#"{"b": 1, "a": 2}"#),
        (r#""{\"path\":\"a.rs\"}""#, r#"{"path":"a.rs"}"#),
        ("null", "{}"),
        ("[1]", "{}"),
    ] {
        let appel = json!({"id": "a", "type": "function", "function": {"name": "read", "arguments": gardes}});
        let demande = json!({"messages": [
            {"role": "user", "content": "Lis."},
            {"role": "assistant", "content": "", "tool_calls": [appel]},
            {"role": "tool", "tool_call_id": "a", "content": "Error: path is required"},
        ]});
        let charge = charge(&demande, true, &json!(4096), false).expect("demande valable");
        let lus = &charge["messages"][1]["tool_calls"][0]["function"]["arguments"];
        assert_eq!(lus, envoyes, "{gardes}");
    }
}

/// Ce qu'il reste à lire est dit par le refus de la boucle, jamais par l'outil : ses mots changeraient à chaque lecture.
#[test]
fn les_outils_de_lecture_disent_les_memes_mots_quoi_qu_il_y_ait_a_lire() {
    let references = crate::references::outil_references(Formulation::Rails, true);
    assert_eq!(
        references["function"]["parameters"]["properties"]["refs"]["maxItems"],
        json!(8)
    );
    let vide = outil_sortie(&[]);
    assert_eq!(
        vide,
        outil_sortie(&[json!({"id": "a", "outputs": [{"take": 4}, {"take": 5}]})])
    );
    assert_eq!(vide["function"]["parameters"]["required"], json!(["takes"]));
}

#[test]
fn les_notes_d_une_maquette_se_lisent_apres_les_mots_de_l_utilisateur() {
    let notes = json!({"numero": 1, "version": 1, "nom": "a.html", "liste": [{"ligne": 2, "balise": "h1", "texte": "Un", "mots": "plus grand"}]});
    let image = "data:image/png;base64,iVBORw0KGgo=";
    let demande = json!({"messages": [
        {"role": "user", "content": "Voilà.", "notes": notes},
        {"role": "assistant", "content": "Fait."},
        {"role": "user", "content": "", "notes": notes},
        {"role": "assistant", "content": "Fait."},
        {"role": "user", "content": [{"type": "image_url", "image_url": {"url": image}}], "notes": notes},
    ]});
    let lue = charge(&demande, true, &json!(4096), false).expect("demande valable");
    let dites = "Notes the user left on a.html (version 1):\n1. line 2, <h1> \"Un\": plus grand";
    assert_eq!(lue["messages"][0]["content"], format!("Voilà.\n\n{dites}"));
    assert_eq!(lue["messages"][2]["content"], dites);
    assert_eq!(lue["messages"][4]["content"][1], json!({"type": "text", "text": dites}));
    // Le champ de la page n'est pas envoyé au modèle.
    assert!(lue["messages"][0].get("notes").is_none());
}
