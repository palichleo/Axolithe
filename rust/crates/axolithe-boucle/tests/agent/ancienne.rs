//! « Régénérer » : la réponse d'avant ne part qu'au premier mot, ou au premier outil, de la nouvelle ; alors il n'en reste rien.

use super::*;

/// Une réflexion du modèle, sans un mot de réponse.
fn reflexion(mots: &str) -> Value {
    json!({"choices": [{"index": 0, "delta": {"reasoning_content": mots}}]})
}

async fn revision(monde: &Monde) -> i64 {
    let dossier = monde.services.historique_dossier.clone();
    let lire = move |c: &mut _| axolithe_store::conversations::lire(c, &dossier, CONVERSATION);
    monde.services.base.faire(lire).await.unwrap()["revision"]
        .as_i64()
        .unwrap()
}

/// La conversation telle qu'une page qui la rouvre la reçoit.
async fn montree(monde: &Monde) -> Vec<Value> {
    let mut gardes = messages(monde).await;
    let voir = move |c: &mut _| {
        axolithe_boucle::conduite::cacher_l_ancienne(c, CONVERSATION, &mut gardes)?;
        Ok(gardes)
    };
    monde.services.base.faire(voir).await.unwrap()
}

fn refaire() -> Nouveau {
    Nouveau {
        regenerer: true,
        ..nouveau("Raconte.")
    }
}

/// Les fichiers des données qui portent `mot`, où que ce soit : la base, son journal, les dossiers des conversations.
fn portent(dossier: &std::path::Path, mot: &str) -> Vec<std::path::PathBuf> {
    let mut trouves = Vec::new();
    for entree in std::fs::read_dir(dossier).unwrap().flatten() {
        let chemin = entree.path();
        if chemin.is_dir() {
            trouves.extend(portent(&chemin, mot));
        } else if std::fs::read(&chemin).is_ok_and(|octets| octets.windows(mot.len()).any(|w| w == mot.as_bytes())) {
            trouves.push(chemin);
        }
    }
    trouves
}

const CONTE: &str = "Le long conte du zyxopode.";

fn le_conte() -> Vec<Value> {
    vec![reflexion("Un quorvex me vient."), texte(CONTE), fin("stop")]
}

/// « Régénérer », et la nouvelle réponse n'écrit pas un mot : le moteur refuse, on l'arrête pendant sa réflexion, ou elle reste
/// vide. Celle d'avant est toujours là, mot pour mot, et une page qui tenait la conversation coupée la relit.
#[tokio::test(flavor = "multi_thread")]
async fn une_reponse_refaite_qui_n_a_pas_un_mot_rend_celle_d_avant() {
    let cas: [(Vec<Value>, &str); 3] = [
        (vec![json!({"refus": "panne"})], "echec"),
        (vec![reflexion("Autre chose."), json!({"attendre": true})], "interrompu"),
        (vec![reflexion("Rien à dire."), fin("stop")], "fini"),
    ];
    for (nouvelle, etat) in cas {
        let monde = monde(vec![le_conte(), nouvelle]);
        un_tour_qui_finit(&monde, "Raconte.").await;
        let (avant, lue) = (messages(&monde).await, revision(&monde).await);
        let vue = monde.boucle.commencer(refaire()).await.unwrap();
        let id = vue["id"].as_str().unwrap().to_string();
        // La page qui l'a demandée la voit coupée ; une autre qui l'ouvre aussi.
        assert_eq!(vue["conversation"]["messages"].as_array().unwrap().len(), 1, "{etat}");
        if etat == "interrompu" {
            attendre_la_demande(&monde, 1).await;
            assert_eq!(montree(&monde).await.len(), 1);
            monde.boucle.arreter(&id).await.unwrap();
        }
        let fini = attendre_l_etat(&monde.boucle, &id, etat).await;
        assert_eq!(fini["fin"]["ancienne"], true, "{fini}");
        assert_ne!(fini["fin"]["rendu"], true, "{fini}");
        assert_eq!(messages(&monde).await, avant, "{etat}");
        assert_eq!(montree(&monde).await, avant, "{etat}");
        assert!(revision(&monde).await > lue, "{etat}");
    }
}

/// Au premier mot, ou au premier outil, celle d'avant part comme si elle n'avait jamais été : arrêter ou échouer ensuite ne la
/// rend pas, et il n'en reste rien nulle part.
#[tokio::test(flavor = "multi_thread")]
async fn au_premier_mot_ou_outil_la_reponse_d_avant_part_et_rien_n_en_reste() {
    let cas: [(Vec<Vec<Value>>, &str, bool); 3] = [
        (vec![vec![texte("Une autre."), fin("stop")]], "fini", false),
        (
            vec![vec![texte("Une au"), json!({"attendre": true})]],
            "interrompu",
            true,
        ),
        (
            vec![
                vec![appels(&[("read", json!({"path": "absent.txt"}))]), fin("tool_calls")],
                vec![json!({"refus": "panne"})],
            ],
            "echec",
            false,
        ),
    ];
    for (nouvelles, etat, arreter) in cas {
        let monde = monde([vec![le_conte()], nouvelles].concat());
        un_tour_qui_finit(&monde, "Raconte.").await;
        assert!(!portent(monde.dossier.path(), "zyxopode").is_empty());
        let vue = monde.boucle.commencer(refaire()).await.unwrap();
        let id = vue["id"].as_str().unwrap().to_string();
        if arreter {
            attendre_la_vue(&monde.boucle, &id, "ses premiers mots", |vue| vue["texte"] == "Une au").await;
            // Dès ce mot, plus aucune page ne montre celle d'avant.
            assert_eq!(montree(&monde).await.len(), 1);
            monde.boucle.arreter(&id).await.unwrap();
        }
        let fini = attendre_l_etat(&monde.boucle, &id, etat).await;
        assert_ne!(fini["fin"]["ancienne"], true, "{fini}");
        let gardes = messages(&monde).await;
        assert!(!json!(gardes).to_string().contains("zyxopode"), "{etat} : {gardes:?}");
        for mot in ["zyxopode", "quorvex"] {
            assert_eq!(
                portent(monde.dossier.path(), mot),
                Vec::<std::path::PathBuf>::new(),
                "{etat} : {mot}"
            );
        }
    }
}

/// Le programme coupé pendant la nouvelle réponse : au lancement suivant, celle d'avant est là si la nouvelle n'avait rien
/// écrit, et partie si elle avait commencé.
#[tokio::test(flavor = "multi_thread")]
async fn une_reponse_refaite_coupee_par_l_arret_du_programme_se_regle_au_lancement() {
    for mots in ["", "Une au"] {
        let nouvelle = vec![reflexion("Voyons."), texte(mots), json!({"attendre": true})];
        let monde = monde(vec![le_conte(), nouvelle]);
        un_tour_qui_finit(&monde, "Raconte.").await;
        let (avant, lue) = (messages(&monde).await, revision(&monde).await);
        let vue = monde.boucle.commencer(refaire()).await.unwrap();
        let id = vue["id"].as_str().unwrap().to_string();
        // Ce qu'il a écrit est gardé dans la ligne du tour toutes les deux secondes.
        attendre_que("la ligne du tour", async || {
            let lire = |c: &mut _| axolithe_store::tours::ouvert_de(c, CONVERSATION);
            let ligne = monde.services.base.faire(lire).await.unwrap().unwrap();
            let garde = ligne.json["raisonnement"] == "Voyons." && ligne.json["texte"] == mots;
            if garde { Ok(()) } else { Err(ligne.json) }
        })
        .await;
        assert_eq!(messages(&monde).await, avant, "rien ne s'est récrit");
        let relancee = Boucle::new(monde.services.clone());
        assert_eq!(relancee.au_lancement().await.unwrap(), 1);
        let fini = attendre_l_etat(&relancee, &id, "interrompu").await;
        let gardes = messages(&monde).await;
        if mots.is_empty() {
            assert_eq!(gardes, avant);
            assert_eq!(fini["fin"]["ancienne"], true, "{fini}");
        } else {
            assert_eq!(echanges(&monde).await, ["user : Raconte.", "assistant : Une au"]);
            assert!(!json!(gardes).to_string().contains("zyxopode"));
        }
        assert!(revision(&monde).await > lue);
    }
}

/// Un premier essai raté, un second réussi : c'est toujours la réponse du premier tour qui part, avec ce qu'elle avait laissé. Et
/// d'une conversation que la recherche n'a rangée qu'après elle (une ancienne, reprise), dont le passage ne la date pas.
#[tokio::test(flavor = "multi_thread")]
async fn refaite_apres_un_essai_rate_la_reponse_d_avant_part_tout_entiere() {
    let monde = monde(vec![
        le_conte(),
        vec![json!({"refus": "panne"})],
        vec![texte("Une autre."), fin("stop")],
    ]);
    un_tour_qui_finit(&monde, "Raconte.").await;
    let ranger_plus_tard = "UPDATE passages SET le = '9999-01-01T00:00:00.000Z'";
    let ranger = move |c: &mut rusqlite::Connection| {
        c.execute(ranger_plus_tard, [])
            .map_err(axolithe_core::Probleme::interne)
    };
    assert_eq!(monde.services.base.faire(ranger).await.unwrap(), 1);
    for etat in ["echec", "fini"] {
        let vue = monde.boucle.commencer(refaire()).await.unwrap();
        attendre_l_etat(&monde.boucle, vue["id"].as_str().unwrap(), etat).await;
    }
    assert_eq!(echanges(&monde).await, ["user : Raconte.", "assistant : Une autre."]);
    for mot in ["zyxopode", "quorvex"] {
        assert_eq!(
            portent(monde.dossier.path(), mot),
            Vec::<std::path::PathBuf>::new(),
            "{mot}"
        );
    }
}

/// L'historique éteint, la conversation n'est que dans la page : celle que le serveur lui rend garde la réponse d'avant.
#[tokio::test(flavor = "multi_thread")]
async fn l_historique_eteint_la_page_reprend_la_reponse_d_avant() {
    let monde = monde(vec![vec![json!({"refus": "panne"})]]);
    let demande = Nouveau {
        historique: false,
        messages: Some(vec![
            json!({"role": "user", "content": "Raconte."}),
            json!({"role": "assistant", "content": CONTE}),
        ]),
        ..refaire()
    };
    let vue = monde.boucle.commencer(demande).await.unwrap();
    attendre_l_etat(&monde.boucle, vue["id"].as_str().unwrap(), "echec").await;
    let gardee = monde.boucle.gardee(CONVERSATION).await.unwrap();
    assert_eq!(gardee["messages"].as_array().unwrap().len(), 2, "{gardee}");
    assert_eq!(gardee["messages"][1]["content"], CONTE);
}

/// Le programme coupé pendant qu'une réponse à refaire attend son dossier : relancé, le modèle ne relit pas celle d'avant, et
/// elle ne revient pas devant la nouvelle.
#[tokio::test(flavor = "multi_thread")]
async fn relancee_pendant_la_question_du_dossier_la_reponse_d_avant_ne_revient_pas() {
    let mut monde = monde(vec![le_conte(), vec![texte("Une autre."), fin("stop")]]);
    let ici = axolithe_essais::dossier().unwrap();
    let sien = ici.path().join("Recettes");
    std::fs::create_dir(&sien).unwrap();
    choisir_en_route(&monde, &sien).await;
    un_tour_qui_finit(&monde, "Raconte.").await;
    std::fs::remove_dir(&sien).unwrap();
    let vue = monde.boucle.commencer(refaire()).await.unwrap();
    let id = vue["id"].as_str().unwrap().to_string();
    let attente = attendre_l_etat(&monde.boucle, &id, "attente").await;
    let question = attente["attente"]["id"].as_str().unwrap();
    let _ancienne = relancer(&mut monde).await;
    attendre_l_etat(&monde.boucle, &id, "attente").await;
    repondre(&monde, &id, question, Choix::Refuser).await.unwrap();
    attendre_l_etat(&monde.boucle, &id, "fini").await;
    let recu = monde.modele.recus.lock().unwrap()[1].to_string();
    assert!(!recu.contains("zyxopode"), "{recu}");
    assert_eq!(echanges(&monde).await, ["user : Raconte.", "assistant : Une autre."]);
}
