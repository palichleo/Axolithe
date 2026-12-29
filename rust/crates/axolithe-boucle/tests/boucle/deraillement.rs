//! Le moteur déraille pendant une réponse : un motif sans fin, ou un arrêt tout seul. Elle se refait une fois, sans rien garder de
//! ce qui était faux ; elle déraille encore, et l'utilisateur apprend ce qui s'est passé.

use super::*;

/// Ces morceaux, puis « / » sans fin là où `ecrire` le met, deux à la fois et comptés par le moteur : 1 200 jetons, trop peu
/// d'octets pour se voir autrement.
fn sans_fin(mut morceaux: Vec<Value>, ecrire: impl Fn(&str) -> Value) -> Ecrite {
    morceaux.extend((1..=600).map(|n| {
        let mut morceau = ecrire("//");
        morceau["timings"] = json!({ "predicted_n": 2 * n });
        morceau
    }));
    Ecrite::SansFin(morceaux)
}

fn dans_sa_reponse() -> Ecrite {
    let debut = vec![dit(json!({"reasoning_content": "Un phare."})).json(), texte("Voici : ")];
    sans_fin(debut, texte)
}

fn dans_un_appel() -> Ecrite {
    let appel = |appel: Value| json!({"choices": [{"index": 0, "delta": {"tool_calls": [appel]}}]});
    let debut =
        json!({"index": 0, "id": "call_fou", "function": {"name": "create_image", "arguments": "{\"prompt\": \""}});
    sans_fin(vec![texte("Je la prépare."), appel(debut)], |motif| {
        appel(json!({"index": 0, "function": {"arguments": motif}}))
    })
}

fn en_reflechissant() -> Ecrite {
    sans_fin(vec![], |motif| dit(json!({"reasoning_content": motif})).json())
}

fn bonne() -> Ecrite {
    Ecrite::Morceaux(vec![texte("Voici un phare."), fin("stop")])
}

fn recus(monde: &Monde) -> Vec<Value> {
    monde.modele.recus.lock().unwrap().clone()
}

fn videes(monde: &Monde) -> usize {
    monde.modele.videes.lock().unwrap().len()
}

/// La réponse du tour, telle qu'elle est gardée.
async fn gardee(monde: &Monde) -> Value {
    let (gardes, _) = messages(monde).await;
    assert_eq!(gardes.len(), 2, "{gardes:?}");
    gardes[1].clone()
}

/// Où qu'il se perde, la même demande repart une fois sa place vidée, et rien du motif n'est gardé.
#[tokio::test(flavor = "multi_thread")]
async fn un_motif_sans_fin_vide_la_place_et_la_reponse_se_refait() {
    for perdue in [dans_sa_reponse(), dans_un_appel(), en_reflechissant()] {
        let (monde, fini) = un_tour_qui_finit(json!(true), false, vec![perdue, bonne()]).await;
        assert_eq!(fini["etat"], "fini", "{fini}");
        let recus = recus(&monde);
        assert_eq!(recus.len(), 2);
        assert_eq!(recus[0], recus[1], "la même demande, réflexion comprise");
        assert_eq!(videes(&monde), 1);
        let gardee = gardee(&monde).await;
        assert_eq!(gardee["content"], "Voici un phare.");
        assert!(!gardee.to_string().contains("////"), "{gardee}");
    }
}

/// Perdu deux fois : ce qu'il a écrit reste, sans l'appel, et l'erreur dit ce qui s'est passé. La place est vidée encore, pour
/// « Régénérer ».
#[tokio::test(flavor = "multi_thread")]
async fn un_motif_sans_fin_qui_revient_se_dit() {
    for (perdue, debut) in [(dans_sa_reponse(), "Voici : ////"), (dans_un_appel(), "Je la prépare.")] {
        let (monde, fini) = un_tour_qui_finit(json!(true), false, vec![perdue; 3]).await;
        assert_eq!(fini["etat"], "echec", "{fini}");
        assert_eq!(fini["fin"]["code"], Code::BoucleMotifSansFin.cle(), "{fini}");
        assert_eq!((recus(&monde).len(), videes(&monde)), (2, 2));
        let gardee = gardee(&monde).await;
        assert!(gardee["content"].as_str().unwrap().starts_with(debut), "{gardee}");
        assert!(gardee.get("tool_calls").is_none(), "{gardee}");
    }
}

/// Perdu deux fois en réfléchissant : il lui reste à répondre sans réfléchir.
#[tokio::test(flavor = "multi_thread")]
async fn une_reflexion_perdue_deux_fois_repond_sans_reflechir() {
    let reponses = vec![en_reflechissant(), en_reflechissant(), bonne()];
    let (monde, fini) = un_tour_qui_finit(json!(true), false, reponses).await;
    assert_eq!(fini["etat"], "fini", "{fini}");
    let dites: Vec<_> = recus(&monde).iter().map(reflexion_de).collect();
    assert_eq!(dites, [(true, None), (true, None), (false, None)]);
    assert_eq!(videes(&monde), 2);
}

/// Un service en ligne est payant : rien ne lui est redemandé, et le modèle de cet ordinateur n'y est pour rien.
#[tokio::test(flavor = "multi_thread")]
async fn un_service_en_ligne_qui_se_perd_n_est_pas_redemande() {
    let (monde, fini) = un_tour_qui_finit(json!(true), true, vec![dans_sa_reponse(), bonne()]).await;
    assert_eq!(fini["fin"]["code"], Code::BoucleMotifSansFin.cle(), "{fini}");
    assert_eq!((recus(&monde).len(), videes(&monde)), (1, 0));
    assert_eq!(gardee(&monde).await["reasoning_content"], "Un phare.");
}

/// Le moteur s'arrête tout seul (`chutes` : comment, de la dernière à la première) : la réponse se refait une fois sur un moteur
/// rouvert tel quel, et autant de fois qu'il se rouvre allégé.
#[tokio::test(flavor = "multi_thread")]
async fn un_moteur_qui_s_arrete_refait_la_reponse_une_fois_de_plus_a_chaque_allegement() {
    use Chute::{Allegee, TelQuel};
    for (chutes, erreur) in [
        (vec![TelQuel], None),
        (vec![TelQuel, Allegee, Allegee], None),
        (vec![TelQuel, TelQuel], Some(Code::BoucleMoteurTombe)),
        // Pas tombé : sa connexion s'est coupée pour une autre raison.
        (vec![], Some(Code::BoucleConnexionCoupee)),
    ] {
        let coupees = chutes.len().max(1);
        let mut reponses = vec![Ecrite::Coupee(vec![texte("Je commence.")]); coupees];
        reponses.push(bonne());
        let monde = monde(reponses);
        *monde.modele.chutes.lock().unwrap() = chutes.clone();
        let vue = monde.boucle.commencer(nouveau("Un phare ?")).await.unwrap();
        let id = vue["id"].as_str().unwrap().to_string();
        let fini = attendre_la_vue(&monde.boucle, &id, "le tour fini", |vue| vue["fin"].is_object()).await;
        let attendu = match erreur {
            None => (coupees + 1, "Voici un phare."),
            Some(code) => {
                assert_eq!(fini["fin"]["code"], code.cle(), "{chutes:?} {fini}");
                (coupees, "Je commence.")
            }
        };
        assert_eq!(recus(&monde).len(), attendu.0, "{chutes:?}");
        assert_eq!(gardee(&monde).await["content"], attendu.1, "{chutes:?}");
    }
}
