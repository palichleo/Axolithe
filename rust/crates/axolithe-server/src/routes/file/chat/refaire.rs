//! La proposition d'une création de la file que le créateur ne connaît plus (Axolithe relancé) : ce qui est reproposé.

use axolithe_boucle::creations::Confiee;
use serde_json::{Value, json};

use super::{appel, id_d_appel, total_de};
use crate::routes::{a_reprendre, file::dit};

/// L'appel à proposer de nouveau quand le créateur ne connaît plus sa proposition, et ce que l'utilisateur avait changé sur
/// sa carte. La suivante d'une série la recommence avec celles qui restent : seule, elle ne savait plus qu'il en manquait.
pub(super) fn a_refaire(confiee: &Confiee, messages: &[Value]) -> (Value, Value) {
    let (courant, mut avant) = (appel(confiee), confiee.demande.clone());
    let rang = avant.pointer("/series/index").and_then(Value::as_u64).unwrap_or(1);
    if rang <= 1 {
        return (courant, avant);
    }
    avant["series"]["index"] = json!(1);
    let faites = confiee.contenus.len();
    let garde = a_reprendre::appel_dans(messages, &id_d_appel(confiee));
    let suite = garde.and_then(|(_, garde)| a_reprendre::avec_ce_qui_reste(&courant, &garde, faites));
    if let Some(suite) = suite {
        return (suite, avant);
    }
    // « × 3 » : la même, autant de fois qu'il en manque.
    let mut modifs = avant["modifs"].as_array().cloned().unwrap_or_default();
    for modif in modifs.iter_mut().filter_map(Value::as_object_mut) {
        modif.shift_remove("nombre");
    }
    modifs.retain(|modif| modif.as_object().is_some_and(|m| !m.is_empty()));
    modifs.push(json!({ "nombre": total_de(confiee).saturating_sub(faites).max(1) }));
    avant["modifs"] = json!(modifs);
    (courant, avant)
}

/// La proposition refaite prend la place de celle d'avant ; combien il s'en fait en tout reste ce que c'était.
pub(super) fn a_sa_place(confiee: &mut Confiee, refaite: Value) {
    confiee.total = total_de(confiee);
    confiee.accord.proposition = dit(&refaite, "requestId");
    confiee.accord.jeton = Some(dit(&refaite, "approvalToken"));
    let question = confiee.demande.get("question").cloned();
    confiee.demande = refaite;
    if let Some(question) = question {
        confiee.demande["question"] = question;
    }
}

/// Le monde factice des essais de la création (un faux moteur, les workflows livrés), pour aller d'un lancement à l'autre.
#[cfg(test)]
#[path = "../../../../../axolithe-create/tests/commun/mod.rs"]
mod monde_d_essai;

#[cfg(test)]
mod essais {
    use super::super::reprise_de;
    use super::*;

    const APPEL: &str = "call_essai000000000000000002";

    fn confiee(arguments: &Value, index: usize, total: usize, modifs: Value) -> Confiee {
        let appel = json!({ "id": APPEL, "type": "function",
            "function": { "name": "create_image", "arguments": arguments.to_string() } });
        Confiee {
            demande: json!({ "requestId": "p", "call": appel, "series": { "id": "s", "index": index, "total": total },
                "modifs": modifs }),
            contenus: vec!["une prise".into(); index - 1],
            ..Confiee::default()
        }
    }

    fn message(arguments: &Value) -> Vec<Value> {
        let appel = json!({ "id": APPEL, "type": "function",
            "function": { "name": "create_image", "arguments": arguments.to_string() } });
        vec![json!({ "role": "assistant", "content": "", "tool_calls": [appel] })]
    }

    /// La dernière image d'une série coupée : plus rien après elle, et le compte reste celui d'avant.
    #[test]
    fn la_derniere_image_d_une_serie_garde_le_compte() {
        let demandee = json!({ "prompt": "un", "series": ["deux", "trois"] });
        let mut derniere = confiee(&json!({ "prompt": "trois" }), 3, 3, json!([]));
        let (appel, _) = a_refaire(&derniere, &message(&demandee));
        assert_eq!(appel["function"]["arguments"], "{\"prompt\":\"trois\"}");
        a_sa_place(&mut derniere, json!({ "requestId": "q" }));
        assert_eq!(total_de(&derniere), 3);
    }

    /// « × 3 » coupée à la deuxième : elle et la troisième, avec la graine qu'elle avait.
    #[test]
    fn la_meme_creation_coupee_se_refait_autant_de_fois_qu_il_en_manque() {
        let demandee = json!({ "prompt": "un", "seed": 42 });
        let deuxieme = confiee(&demandee, 2, 3, json!([{ "nombre": 3 }, { "seed": 43 }]));
        let (appel, avant) = a_refaire(&deuxieme, &message(&demandee));
        assert_eq!(appel, super::appel(&deuxieme));
        assert_eq!(avant["modifs"], json!([{ "seed": 43 }, { "nombre": 2 }]));
        // La première n'a pas changé : son appel dit déjà tout.
        let premiere = confiee(&demandee, 1, 3, json!([{ "nombre": 3 }]));
        assert_eq!(a_refaire(&premiere, &message(&demandee)).1, premiere.demande);
    }

    const CONVERSATION: &str = "22222222-2222-4222-8222-222222222222";

    async fn proposer_au_banc(banc: &monde_d_essai::Banc, appel: Value, refaite: bool) -> Value {
        let contexte = axolithe_create::demande::Contexte {
            conversation: CONVERSATION.into(),
            tour: uuid::Uuid::new_v4().to_string(),
            meme_appel: refaite,
            tel_quel: refaite,
            ..axolithe_create::demande::Contexte::default()
        };
        banc.createur.proposer(&[appel], contexte).await.unwrap()
    }

    async fn creer(banc: &monde_d_essai::Banc, vue: &Value) {
        let accord = axolithe_create::execution::Acceptation {
            id: dit(vue, "requestId"),
            permission: Some("once".into()),
            jeton: Some(dit(vue, "approvalToken")),
            studio: false,
            onglet: String::new(),
            bobine: None,
        };
        banc.createur.accepter(accord).await.unwrap();
        let fini = banc.fini().await;
        assert_eq!(fini["state"], "done", "{fini}");
    }

    /// (28/12) D'un bout à l'autre, avec un vrai créateur et un faux moteur : cinq images, Axolithe fermé avant que la
    /// deuxième soit faite, puis rouvert sur le même dossier. Les quatre qui manquaient se font, avec la taille choisie.
    #[tokio::test]
    async fn les_cinq_images_arrivent_apres_un_redemarrage() {
        let dossier = axolithe_essais::dossier().unwrap();
        let demandee = json!({ "prompt": "un", "series": ["deux", "trois", "quatre", "cinq"] });
        let messages = message(&demandee);
        let banc = monde_d_essai::banc_dans(dossier.path());
        let vue = proposer_au_banc(&banc, messages[0]["tool_calls"][0].clone(), false).await;
        let revision = json!({ "requestId": vue["requestId"], "approvalToken": vue["approvalToken"],
            "edits": { "width": 1344, "height": 768 } });
        let vue = banc.createur.reviser(&revision).await.unwrap();
        creer(&banc, &vue).await;
        let deuxieme = banc.createur.suivante(&dit(&vue["series"], "id")).await.unwrap();
        let mut confiee = Confiee {
            demande: deuxieme,
            contenus: vec!["la première".into()],
            ..Confiee::default()
        };
        drop(banc);

        let banc = monde_d_essai::banc_dans(dossier.path());
        let (appel, avant) = a_refaire(&confiee, &messages);
        let refaite = proposer_au_banc(&banc, appel, true).await;
        let (refaite, entiere) = banc.createur.reprendre_les_modifs(refaite, &avant).await;
        assert!(entiere);
        a_sa_place(&mut confiee, refaite);
        assert_eq!(
            reprise_de(&confiee, false).map(|reprise| (reprise.faites, reprise.total)),
            Some((1, 5))
        );
        let serie = dit(&confiee.demande["series"], "id");
        let mut vue = confiee.demande.clone();
        for rang in 2..=5 {
            creer(&banc, &vue).await;
            if rang < 5 {
                vue = banc.createur.suivante(&serie).await.unwrap();
            }
        }
        assert!(banc.createur.suivante(&serie).await.is_err(), "la série est finie");
        let recus = banc.moteur.recus();
        let prompts: Vec<_> = recus.iter().map(|r| r["parameters"]["prompt"].clone()).collect();
        assert_eq!(prompts, ["deux", "trois", "quatre", "cinq"]);
        assert!(recus.iter().all(|r| r["parameters"]["width"] == 1344), "{recus:?}");
    }
}
