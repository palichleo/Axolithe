//! Le modèle pose ses questions (`ask_user`) : le tour attend, ce qui est répondu est le résultat de l'appel, et rien d'autre ne se
//! fait d'ici là. Un sous-agent demande par la conversation principale, et Axolithe relancé pendant l'attente repose la même chose.

use super::*;
use axolithe_outils::questions::NOM;

const REPONSES: &str = r#"{"answers":[{"question":"Que faire des doublons ?","chosen":["Garder le plus récent"]},{"question":"Que ranger aussi ?","chosen":["Les contrats"],"written":"Et les devis."}]}"#;

fn demandees() -> Value {
    json!({"questions": [
        {"question": "Que faire des doublons ?", "options": [{"label": "Garder le plus récent", "description": "L’autre va à part"}, {"label": "Garder les deux"}]},
        {"question": "Que ranger aussi ?", "options": [{"label": "Les relevés"}, {"label": "Les contrats"}], "multiple": true},
    ]})
}

fn repondues() -> Value {
    json!([{"choix": [0]}, {"choix": [1], "ecrit": "Et les devis."}])
}

/// Un monde où le modèle peut demander.
fn monde_qui_demande(reponses: Vec<Vec<Value>>) -> Monde {
    let monde = monde(reponses);
    monde.modele.demande.store(true, std::sync::atomic::Ordering::SeqCst);
    monde
}

/// Le tour attend des réponses : sa vue, et l'identifiant de la demande.
pub(super) async fn attendre_les_questions(monde: &Monde, tour: &str) -> (Value, String) {
    let vue = attendre_l_etat(&monde.boucle, tour, "attente").await;
    assert_eq!(vue["attente"]["kind"], "questions", "{vue}");
    let id = vue["attente"]["id"].as_str().unwrap().to_string();
    (vue, id)
}

pub(super) async fn dire(monde: &Monde, tour: &str, id: &str, reponses: Value) -> Result<Value, Probleme> {
    let reponse = ReponseDuTour::Questions {
        id: id.to_string(),
        reponses,
    };
    monde.boucle.repondre(tour, reponse).await
}

fn demandes_au_modele(monde: &Monde) -> usize {
    monde.modele.recus.lock().unwrap().len()
}

#[tokio::test(flavor = "multi_thread")]
async fn le_tour_attend_vos_reponses_et_elles_sont_le_resultat_de_l_appel() {
    let monde = monde_qui_demande(puis_des_mots(&[(NOM, demandees())]));
    let tour = commencer(&monde, "Range mes factures.").await;
    let (vue, id) = attendre_les_questions(&monde, &tour).await;
    assert_eq!(
        vue["attente"],
        json!({"kind": "questions", "id": id, "questions": [
            {"phrase": "Que faire des doublons ?", "plusieurs": false, "choix": [
                {"mot": "Garder le plus récent", "precision": "L’autre va à part"}, {"mot": "Garder les deux", "precision": ""}]},
            {"phrase": "Que ranger aussi ?", "plusieurs": true, "choix": [
                {"mot": "Les relevés", "precision": ""}, {"mot": "Les contrats", "precision": ""}]},
        ]})
    );
    assert_eq!(vue["etape"]["genre"], "attend");
    // Une question sans réponse, l'accord d'une commande, une demande d'avant : rien ne part, elle attend encore.
    assert!(dire(&monde, &tour, &id, json!([{"choix": [0]}, {}])).await.is_err());
    assert!(repondre(&monde, &tour, &id, Choix::Autoriser).await.is_err());
    assert!(dire(&monde, &tour, "avant", repondues()).await.is_err());
    attendre_les_questions(&monde, &tour).await;
    assert_eq!(demandes_au_modele(&monde), 1);

    dire(&monde, &tour, &id, repondues()).await.unwrap();
    let fini = attendre_l_etat(&monde.boucle, &tour, "fini").await;
    assert_eq!(
        (&fini["texte"], &fini["attente"]),
        (&json!("C'est fait."), &Value::Null)
    );
    assert_eq!(resultats_relus(&monde, 1), [REPONSES]);
    // Gardé avec la conversation : la bulle de vos réponses s'y redessine.
    assert_eq!(resultats_gardes(&monde).await, [REPONSES]);
    assert_eq!(messages(&monde).await[1]["tool_calls"][0]["function"]["name"], NOM);
}

/// Ce que le modèle a écrit après sa question ne connaît pas la réponse : rien n'en est fait, il le lit et le refait s'il le veut.
#[tokio::test(flavor = "multi_thread")]
async fn ce_qui_suit_la_question_dans_la_reponse_ne_se_fait_pas() {
    let ecrire = |chemin: &str| ("write", json!({"path": chemin, "content": "x"}));
    let monde = monde_qui_demande(puis_des_mots(&[
        ecrire("avant.txt"),
        (NOM, demandees()),
        ecrire("apres.txt"),
    ]));
    let tour = commencer(&monde, "Range mes factures.").await;
    let (_, id) = attendre_les_questions(&monde, &tour).await;
    assert!(monde.workspace.path().join("avant.txt").exists());
    dire(&monde, &tour, &id, repondues()).await.unwrap();
    attendre_l_etat(&monde.boucle, &tour, "fini").await;
    assert!(!monde.workspace.path().join("apres.txt").exists());
    assert_eq!(resultats_relus(&monde, 1).len(), 2);
    let relu = monde.modele.recus.lock().unwrap()[1]["messages"].to_string();
    assert!(relu.contains("were not run: write"), "{relu}");
}

#[tokio::test(flavor = "multi_thread")]
async fn arreter_pendant_les_questions_finit_le_tour_sans_redemander_le_modele() {
    let monde = monde_qui_demande(puis_des_mots(&[(NOM, demandees())]));
    let tour = commencer(&monde, "Range mes factures.").await;
    attendre_les_questions(&monde, &tour).await;
    monde.boucle.arreter(&tour).await.unwrap();
    let fin = attendre_l_etat(&monde.boucle, &tour, "interrompu").await;
    assert_eq!((&fin["attente"], &fin["fin"]["erreur"]), (&Value::Null, &Value::Null));
    assert_eq!(demandes_au_modele(&monde), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn apres_une_relance_les_memes_questions_attendent_et_ce_qui_etait_fait_ne_se_refait_pas() {
    let ajouter = ("shell", json!({"command": COMPTEE}));
    let mut monde = monde_qui_demande(puis_des_mots(&[ajouter, (NOM, demandees())]));
    regler(&monde, "tout-autoriser").await;
    let tour = commencer(&monde, "Range mes factures.").await;
    let (avant, id) = attendre_les_questions(&monde, &tour).await;
    let _ancienne = relancer(&mut monde).await;
    let (vue, la_meme) = attendre_les_questions(&monde, &tour).await;
    assert_eq!((&vue["attente"], &la_meme), (&avant["attente"], &id));
    assert_eq!((demandes_au_modele(&monde), lancements(&monde)), (1, 1));
    dire(&monde, &tour, &id, repondues()).await.unwrap();
    let fini = attendre_l_etat(&monde.boucle, &tour, "fini").await;
    assert_eq!(fini["texte"], "C'est fait.");
    assert_eq!((demandes_au_modele(&monde), lancements(&monde)), (2, 1));
    let relus = resultats_relus(&monde, 1);
    assert_eq!((relus.len(), relus[1].as_str()), (2, REPONSES));
}

/// Un sous-agent demande : la conversation principale le montre avec son nom, et lui seul lit la réponse.
#[tokio::test(flavor = "multi_thread")]
async fn les_questions_d_un_sous_agent_passent_par_la_conversation_principale() {
    let deleguer = json!({"description": "Trier les factures", "prompt": "Trie.", "subagent_type": "general"});
    let monde = monde_qui_demande(vec![
        vec![appels(&[("task", deleguer)]), fin("tool_calls")],
        vec![appels(&[(NOM, demandees())]), fin("tool_calls")],
        vec![texte("Triées."), fin("stop")],
        vec![texte("C'est fait."), fin("stop")],
    ]);
    let tour = commencer(&monde, "Délègue.").await;
    let (vue, id) = attendre_les_questions(&monde, &tour).await;
    assert_eq!(vue["attente"]["qui"], "Trier les factures");
    assert_eq!(vue["etape"]["appel"], "call_0", "sa ligne dit qu'il vous attend");
    dire(&monde, &tour, &id, repondues()).await.unwrap();
    attendre_l_etat(&monde.boucle, &tour, "fini").await;
    assert_eq!(resultats_relus(&monde, 2), [REPONSES]);
    let gardes = resultats_gardes(&monde).await;
    assert!(gardes.len() == 1 && gardes[0].contains("Triées."), "{gardes:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn sans_l_outil_rien_de_ce_qui_part_au_modele_n_en_parle() {
    let monde = monde(vec![vec![texte("Bonjour."), fin("stop")]]);
    un_tour(&monde, "Salut.").await;
    let recu = monde.modele.recus.lock().unwrap()[0].to_string();
    assert!(!recu.contains(NOM), "{recu}");
}
