//! Le contrôle demandé à un modèle de cet ordinateur qui répond après avoir changé un fichier sans rien lancer depuis
//! (`conduite::controle`).

use super::*;

const NOTE: &str = "You changed a.txt and nothing has been run since. Check now that it works: run the project's own tests if it has some, otherwise run a short check of your own, and read what it shows. If there is nothing to run, answer with one word.";

fn outil(nom: &str, arguments: Value) -> Vec<Value> {
    vec![appels(&[(nom, arguments)]), fin("tool_calls")]
}

fn ecrit() -> Vec<Value> {
    outil("write", json!({"path": "a.txt", "content": "1"}))
}

fn lance() -> Vec<Value> {
    outil("shell", json!({"command": COMPTEE}))
}

fn dit_et_finit(mots: &str) -> Vec<Value> {
    vec![texte(mots), fin("stop")]
}

/// Ici, le contrôle se joue : sa réponse est dans la liste.
fn monde_du_controle(reponses: Vec<Vec<Value>>) -> Monde {
    let monde = monde(reponses);
    monde
        .modele
        .controle_joue
        .store(true, std::sync::atomic::Ordering::Relaxed);
    monde
}

async fn monde_libre(reponses: Vec<Vec<Value>>) -> Monde {
    let monde = monde_du_controle(reponses);
    regler(&monde, "tout-autoriser").await;
    monde
}

async fn joue(monde: &Monde) -> Value {
    let tour = commencer(monde, "Écris a.txt.").await;
    attendre_l_etat(&monde.boucle, &tour, "fini").await
}

/// Ce qu'Axolithe a dit au modèle dans sa demande `rang`, à la fin de la conversation.
fn note_lue(monde: &Monde, rang: usize) -> bool {
    let recus = monde.modele.recus.lock().unwrap();
    let messages = recus[rang]["messages"].as_array().unwrap();
    messages.last().unwrap()["content"] == NOTE
}

fn demandes(monde: &Monde) -> usize {
    monde.modele.recus.lock().unwrap().len()
}

fn notes(monde: &Monde) -> usize {
    let recus = monde.modele.recus.lock().unwrap();
    recus
        .iter()
        .filter(|demande| demande.to_string().contains("nothing has been run since"))
        .count()
}

/// Ce que la conversation garde d'Axolithe : les mots de chacun de ses messages.
async fn gardes(monde: &Monde) -> Vec<String> {
    messages(monde)
        .await
        .iter()
        .filter(|message| message["role"] == "assistant")
        .map(|message| message["content"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn ecrit_sans_essayer_il_lui_est_demande_une_fois_de_controler() {
    let monde = monde_libre(vec![
        ecrit(),
        dit_et_finit("C'est fait."),
        lance(),
        dit_et_finit("Vérifié."),
    ])
    .await;
    let fini = joue(&monde).await;
    // Demandée une fois ; la demande qui suit l’appel la relit avec la conversation.
    assert_eq!((demandes(&monde), notes(&monde)), (4, 2));
    assert!(note_lue(&monde, 2));
    assert_eq!(fini["texte"], "Vérifié.");
    assert_eq!(gardes(&monde).await, ["", "C'est fait.", "", "Vérifié."]);
    // La note est gardée juste avant l'appel, cachée : la demande suivante prolonge celle du contrôle.
    let gardes = messages(&monde).await;
    let rang = gardes.iter().position(|m| m["content"] == NOTE).unwrap();
    assert_eq!(
        (&gardes[rang]["role"], &gardes[rang]["internal"]),
        (&json!("user"), &json!(true))
    );
    assert_eq!(gardes[rang - 1]["content"], "C'est fait.");
    assert_eq!(gardes[rang + 1]["tool_calls"][0]["function"]["name"], "shell");
    let recus = monde.modele.recus.lock().unwrap().clone();
    let lus = |rang: usize| recus[rang]["messages"].as_array().unwrap().clone();
    assert!(lus(3).starts_with(&lus(2)), "{:?}", lus(3));
}

/// Rien n'est gardé de la note d'un contrôle resté sans appel.
async fn sans_note(monde: &Monde) -> bool {
    !Value::Array(messages(monde).await)
        .to_string()
        .contains("nothing has been run since")
}

#[tokio::test(flavor = "multi_thread")]
async fn sans_rien_lancer_ce_qu_il_ecrit_ensuite_est_tu() {
    let pense = json!({"choices": [{"index": 0, "delta": {"reasoning_content": "Rien à lancer."}}]});
    let monde = monde_libre(vec![
        ecrit(),
        dit_et_finit("C'est fait."),
        vec![pense, texte("Non."), fin("stop")],
    ])
    .await;
    let fini = joue(&monde).await;
    assert_eq!((demandes(&monde), notes(&monde)), (3, 1));
    assert_eq!((&fini["texte"], fini["raisonnement"].as_str()), (&json!(""), Some("")));
    assert_eq!(gardes(&monde).await, ["", "C'est fait."]);
    assert!(!incomplete(&monde).await);
    assert!(sans_note(&monde).await);
    let dits = dit_sur_le_fil(&monde).await;
    assert!(dits.iter().any(|dit| dit["quoi"] == "silence"));
    // Ses mots ne sont jamais partis à la page.
    assert!(dits.iter().all(|dit| !dit.to_string().contains("Non.")));
}

#[tokio::test(flavor = "multi_thread")]
async fn essaye_de_lui_meme_ou_sans_changement_rien_n_est_demande() {
    for reponses in [
        vec![ecrit(), lance(), dit_et_finit("Essayé.")],
        vec![outil("read", json!({"path": "absent.txt"})), dit_et_finit("Lu.")],
        vec![dit_et_finit("Bonjour.")],
    ] {
        let combien = reponses.len();
        let monde = monde_libre(reponses).await;
        joue(&monde).await;
        assert_eq!((demandes(&monde), notes(&monde)), (combien, 0));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn une_commande_refusee_on_n_insiste_pas() {
    let monde = monde_du_controle(vec![ecrit(), lance(), dit_et_finit("Tant pis.")]);
    regler(&monde, "toujours-demander").await;
    let tour = commencer(&monde, "Écris a.txt.").await;
    let mut repondue = Value::Null;
    for choix in [Choix::Autoriser, Choix::Refuser] {
        let id = attendre_la_vue(&monde.boucle, &tour, "la demande suivante", |vue| {
            !vue["attente"]["id"].is_null() && vue["attente"]["id"] != repondue
        })
        .await["attente"]["id"]
            .clone();
        repondre(&monde, &tour, id.as_str().unwrap(), choix).await.unwrap();
        repondue = id;
    }
    attendre_l_etat(&monde.boucle, &tour, "fini").await;
    assert_eq!((demandes(&monde), notes(&monde)), (3, 0));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_un_modele_en_ligne_rien_n_est_demande() {
    let monde = monde_libre(vec![ecrit(), dit_et_finit("C'est fait.")]).await;
    monde.modele.en_ligne.store(true, std::sync::atomic::Ordering::Relaxed);
    joue(&monde).await;
    assert_eq!((demandes(&monde), notes(&monde)), (2, 0));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_un_sous_agent_rien_n_est_demande_et_son_rapport_vaut_un_essai() {
    let monde = monde_libre(vec![
        ecrit(),
        task("general", "Écris b.txt."),
        outil("write", json!({"path": "b.txt", "content": "1"})),
        dit_et_finit("b.txt est écrit."),
        dit_et_finit("C'est fait."),
    ])
    .await;
    joue(&monde).await;
    assert_eq!((demandes(&monde), notes(&monde)), (5, 0));
}

/// Écrit, répond, puis le contrôle s'arrête à sa porte, sa réflexion commencée.
async fn en_plein_controle() -> (Monde, String) {
    let pense = json!({"choices": [{"index": 0, "delta": {"reasoning_content": "Voyons."}}]});
    let monde = monde_libre(vec![
        ecrit(),
        dit_et_finit("C'est fait."),
        vec![pense, attendre(), texte("Non."), fin("stop")],
        dit_et_finit("Voici."),
    ])
    .await;
    let tour = commencer(&monde, "Écris a.txt.").await;
    attendre_la_demande(&monde, 2).await;
    attendre_la_vue(&monde.boucle, &tour, "sa réflexion", |vue| {
        vue["raisonnement"] == "Voyons."
    })
    .await;
    (monde, tour)
}

#[tokio::test(flavor = "multi_thread")]
async fn arrete_pendant_le_controle_la_reponse_finit_entiere() {
    let (monde, tour) = en_plein_controle().await;
    monde.boucle.arreter(&tour).await.unwrap();
    let fini = attendre_l_etat(&monde.boucle, &tour, "fini").await;
    assert_eq!(fini["fin"]["complet"], true, "{fini}");
    assert_eq!(gardes(&monde).await, ["", "C'est fait."]);
    assert!(!incomplete(&monde).await);
    assert!(sans_note(&monde).await);
    let dits = dit_sur_le_fil(&monde).await;
    assert!(dits.iter().any(|dit| dit["quoi"] == "silence"));
}

#[tokio::test(flavor = "multi_thread")]
async fn axolithe_ferme_pendant_le_controle_la_premiere_reponse_reste() {
    let (mut monde, tour) = en_plein_controle().await;
    // La ligne du tour garde ce qui est reçu toutes les deux secondes : la réflexion du contrôle y est.
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let _ancienne = relancer(&mut monde).await;
    attendre_l_etat(&monde.boucle, &tour, "interrompu").await;
    assert_eq!(gardes(&monde).await, ["", "C'est fait."]);
    assert!(sans_note(&monde).await);
}

/// « Régénérer » après un contrôle qui a lancé quelque chose : tout l'échange part, sa note avec.
#[tokio::test(flavor = "multi_thread")]
async fn regenerer_retire_aussi_la_note() {
    let monde = monde_libre(vec![
        ecrit(),
        dit_et_finit("C'est fait."),
        lance(),
        dit_et_finit("Vérifié."),
        dit_et_finit("Une autre."),
    ])
    .await;
    joue(&monde).await;
    let refaire = Nouveau {
        regenerer: true,
        ..nouveau("Écris a.txt.")
    };
    let tour = monde.boucle.commencer(refaire).await.unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    attendre_l_etat(&monde.boucle, &tour, "fini").await;
    assert_eq!(gardes(&monde).await, ["Une autre."]);
    assert!(sans_note(&monde).await);
    let relu = monde.modele.recus.lock().unwrap()[4].to_string();
    assert!(!relu.contains("nothing has been run since") && !relu.contains("Vérifié."));
}

#[tokio::test(flavor = "multi_thread")]
async fn un_message_ecrit_pendant_le_controle_a_sa_reponse() {
    let (monde, _) = en_plein_controle().await;
    monde.boucle.commencer(nouveau("Et b ?")).await.unwrap();
    monde.modele.porte.notify_one();
    attendre_que("la réponse au message", async || {
        let gardes = gardes(&monde).await;
        (gardes.last().is_some_and(|mots| mots == "Voici."))
            .then_some(())
            .ok_or_else(|| gardes.join(" / "))
    })
    .await;
    assert_eq!(gardes(&monde).await, ["", "C'est fait.", "Voici."]);
}

fn lit() -> Vec<Value> {
    outil("read", json!({"path": "a.txt"}))
}

/// Les genres des étapes gardées avec la conversation.
async fn etapes_gardees(monde: &Monde) -> Vec<Value> {
    messages(monde)
        .await
        .iter()
        .flat_map(|message| message["etapes"].as_array().cloned().unwrap_or_default())
        .map(|etape| etape["genre"].clone())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn lu_et_cherche_sans_rien_essayer_rien_ne_reste_du_controle() {
    let cherche = vec![
        texte("Je cherche les essais."),
        appels(&[
            ("glob", json!({"pattern": "*test*"})),
            ("shell", json!({"command": "cat a.txt"})),
        ]),
        fin("tool_calls"),
    ];
    let monde = monde_libre(vec![
        ecrit(),
        dit_et_finit("C'est fait."),
        lit(),
        cherche,
        dit_et_finit("Rien."),
    ])
    .await;
    let fini = joue(&monde).await;
    assert_eq!((demandes(&monde), fini["texte"].as_str()), (5, Some("")));
    assert_eq!(gardes(&monde).await, ["", "C'est fait."]);
    let gardee = messages(&monde).await;
    assert!(sans_note(&monde).await);
    assert_eq!(gardee.iter().filter(|m| m["role"] == "tool").count(), 1);
    assert_eq!(gardee.last().unwrap()["content"], "C'est fait.");
    assert_eq!(etapes_gardees(&monde).await, ["ecrit"]);
    // La page garde ce qu'elle a montré : ses étapes ne bougent pas, et son temps les compte.
    let montrees: Vec<&Value> = fini["etapes"].as_array().unwrap().iter().map(|e| &e["genre"]).collect();
    assert_eq!(montrees, ["ecrit", "lit", "cherche", "commande"]);
    assert!(gardee.last().unwrap()["bilan"]["ms"].is_u64(), "{gardee:?}");
    let dits = dit_sur_le_fil(&monde).await;
    assert!(
        dits.iter()
            .all(|dit| !dit.to_string().contains("Je cherche") && !dit.to_string().contains("Rien."))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn ce_qu_il_essaie_apres_avoir_lu_reste_avec_ce_qu_il_a_lu() {
    let annonce = vec![
        texte("Je cherche."),
        appels(&[("read", json!({"path": "a.txt"}))]),
        fin("tool_calls"),
    ];
    let essaie = vec![
        texte("Je lance."),
        appels(&[("shell", json!({"command": COMPTEE}))]),
        fin("tool_calls"),
    ];
    let monde = monde_libre(vec![
        ecrit(),
        dit_et_finit("C'est fait."),
        annonce,
        essaie,
        dit_et_finit("Vérifié."),
    ])
    .await;
    joue(&monde).await;
    assert_eq!(
        gardes(&monde).await,
        ["", "C'est fait.", "Je cherche.", "Je lance.", "Vérifié."]
    );
    assert!(!sans_note(&monde).await);
    assert_eq!(etapes_gardees(&monde).await, ["ecrit", "lit", "commande"]);
    // Les mots d'avant l'essai se montrent quand il est fait.
    let dits = dit_sur_le_fil(&monde).await;
    assert!(
        dits.iter()
            .any(|dit| dit["quoi"] == "texte" && dit["texte"] == "Je lance.")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn un_message_ecrit_pendant_ses_lectures_abandonne_le_controle_et_les_efface() {
    let lit_tard = vec![
        attendre(),
        appels(&[("read", json!({"path": "a.txt"}))]),
        fin("tool_calls"),
    ];
    let monde = monde_libre(vec![
        ecrit(),
        dit_et_finit("C'est fait."),
        lit_tard,
        dit_et_finit("Voici."),
    ])
    .await;
    commencer(&monde, "Écris a.txt.").await;
    attendre_la_demande(&monde, 2).await;
    monde.boucle.commencer(nouveau("Et b ?")).await.unwrap();
    monde.modele.porte.notify_one();
    attendre_que("la réponse au message", async || {
        let gardes = gardes(&monde).await;
        (gardes.last().is_some_and(|mots| mots == "Voici."))
            .then_some(())
            .ok_or_else(|| gardes.join(" / "))
    })
    .await;
    assert_eq!(gardes(&monde).await, ["", "C'est fait.", "Voici."]);
    assert!(sans_note(&monde).await);
    assert_eq!(etapes_gardees(&monde).await, ["ecrit"]);
}

/// Un tour : il écrit `fichier`, répond, puis ce qui suit.
fn tour_qui_ecrit(fichier: &str, suite: &[Vec<Value>]) -> Vec<Vec<Value>> {
    let ecrit = outil("write", json!({"path": fichier, "content": "1"}));
    [vec![ecrit, dit_et_finit("C'est fait.")], suite.to_vec()].concat()
}

#[tokio::test(flavor = "multi_thread")]
async fn les_sortes_s_apprennent_d_un_tour_a_l_autre() {
    let rien = [dit_et_finit("Non.")];
    let monde = monde_libre(
        [
            tour_qui_ecrit("a.txt", &rien),
            tour_qui_ecrit("b.txt", &rien),
            tour_qui_ecrit("c.txt", &rien),
            // Trois fois rien de suite : plus demandé ; une autre sorte l'est toujours.
            tour_qui_ecrit("d.txt", &[]),
            tour_qui_ecrit("a.py", &rien),
            // Une commande faite après l'avoir changée, sans qu'on la demande : demandé de nouveau.
            vec![
                outil("write", json!({"path": "e.txt", "content": "1"})),
                lance(),
                dit_et_finit("Lancé."),
            ],
            tour_qui_ecrit("f.txt", &rien),
        ]
        .concat(),
    )
    .await;
    let mut demandees = Vec::new();
    for _ in 0..7 {
        let avant = demandes(&monde);
        joue(&monde).await;
        demandees.push(demandes(&monde) - avant);
    }
    assert_eq!(demandees, [3, 3, 3, 2, 3, 3, 3]);
}
