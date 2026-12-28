//! Un tour qui n'avance plus s'arrête, ou demande, au lieu de recommencer sans fin (`conduite::sur_place`).

use super::*;

/// Le refus d'un contexte dépassé, toujours, dans un monde où Axolithe ajoute une ligne à la demande (un skill) : elle était redite
/// à chaque fois, et la demande repartait sans fin (347 fois en dix secondes, le 28/12).
#[tokio::test(flavor = "multi_thread")]
async fn un_contexte_depasse_finit_le_tour_meme_avec_ce_qu_axolithe_ajoute() {
    for fenetre in [None, Some(32_768)] {
        let monde = monde_a_fenetre((0..40).map(|_| deborde()).collect(), fenetre, true);
        let skills = monde.dossier.path().join("skills");
        std::fs::create_dir_all(skills.join("factures")).unwrap();
        let fiche = "---\nname: factures\ndescription: Mettre en page mes factures.\n---\nTexte.\n";
        std::fs::write(skills.join("factures/SKILL.md"), fiche).unwrap();
        *monde.modele.skills.lock().unwrap() = Some(skills);
        let fini = un_tour_qui_finit(&monde, "Bonjour.").await;
        assert_eq!(fini["etat"], "echec", "{fini}");
        assert_eq!(fini["fin"]["code"], "compaction-impossible");
        let recus = monde.modele.recus.lock().unwrap().clone();
        assert!(
            recus[0]["messages"].to_string().contains("factures"),
            "le skill est dit"
        );
        assert!(recus.len() <= 3, "{} demandes", recus.len());
    }
}

/// Le filet pour toute autre façon de redemander : un moteur qui dit tomber à chaque réponse la faisait refaire sans fin.
#[tokio::test(flavor = "multi_thread")]
async fn la_meme_demande_ne_part_pas_sans_fin_quoi_qui_la_redemande() {
    let monde = monde((0..40).map(|_| vec![json!({"coupee": true})]).collect());
    monde.modele.tombe.store(true, std::sync::atomic::Ordering::SeqCst);
    let fini = un_tour_qui_finit(&monde, "Bonjour.").await;
    assert_eq!(fini["fin"]["code"], "boucle-meme-demande", "{fini}");
    assert_eq!(monde.modele.recus.lock().unwrap().len(), 5);
}

fn chercher(motif: &str) -> Vec<Value> {
    vec![appels(&[("glob", json!({"pattern": motif}))]), fin("tool_calls")]
}

/// Le même appel, ou deux qui alternent : « Continuer ? » bien avant la fin du bloc de réponses. Continuer lui en redonne autant.
#[tokio::test(flavor = "multi_thread")]
async fn un_modele_qui_refait_les_memes_appels_vous_demande_avant_la_fin_du_bloc() {
    for motifs in [["*a", "*a"], ["*a", "*b"]] {
        let monde = monde((0..40).map(|rang| chercher(motifs[rang % 2])).collect());
        let vue = monde.boucle.commencer(nouveau("Cherche.")).await.unwrap();
        let tour = vue["id"].as_str().unwrap().to_string();
        let attente = attendre_l_etat(&monde.boucle, &tour, "attente").await;
        let demandees = monde.modele.recus.lock().unwrap().len();
        assert_eq!(attente["attente"]["kind"], "continuer", "{attente}");
        assert_eq!(attente["attente"]["surPlace"], true, "{attente}");
        assert!(demandees < LIMITE as usize, "{demandees} réponses");
        let id = attente["attente"]["id"].as_str().unwrap();
        repondre(&monde, &tour, id, Choix::Refuser).await.unwrap();
        attendre_l_etat(&monde.boucle, &tour, "interrompu").await;
        assert_eq!(monde.modele.recus.lock().unwrap().len(), demandees);
    }
}

/// Surveiller un programme n'est pas tourner en rond : sa sortie inchangée apprend quelque chose. Arrêté, la relire sans fin le
/// redevient.
#[tokio::test(flavor = "multi_thread")]
async fn relire_la_sortie_d_un_programme_ne_compte_que_s_il_est_fini() {
    for fini in [false, true] {
        let cahier = super::programmes::Cahier(axolithe_essais::dossier().unwrap(), Default::default());
        let journal = cahier.0.path().join("1.log");
        let un_appel = |nom: &str, arguments: Value| vec![appels(&[(nom, arguments)]), fin("tool_calls")];
        let regarder = || {
            let lire = ("read", json!({"path": journal}));
            let chercher = ("glob", json!({"pattern": "*.rs"}));
            vec![appels(&[lire, chercher]), fin("tool_calls")]
        };
        let mut reponses = vec![un_appel("shell", json!({"command": "sleep 60", "timeout": 300}))];
        if fini {
            reponses.push(un_appel("stop_program", json!({"program": 1})));
        }
        reponses.extend((0..10).map(|_| regarder()));
        reponses.push(vec![texte("Rien de neuf."), fin("stop")]);
        let monde = monde(reponses);
        let programmes = axolithe_outils::programmes::Programmes::new(Arc::new(cahier));
        *monde.modele.programmes.lock().unwrap() = Some(programmes.clone());
        let vue = monde.boucle.commencer(nouveau("Surveille.")).await.unwrap();
        let tour = vue["id"].as_str().unwrap().to_string();
        let (_, id) = attendre_l_accord(&monde, &tour).await;
        repondre(&monde, &tour, &id, Choix::Autoriser).await.unwrap();
        let attendu = "la fin, ou « Continuer ? »";
        let pose = |vue: &Value| vue["etat"] == "fini" || vue["attente"]["kind"] == "continuer";
        let vue = attendre_la_vue(&monde.boucle, &tour, attendu, pose).await;
        if fini {
            assert_eq!(vue["attente"]["surPlace"], true, "{vue}");
            let id = vue["attente"]["id"].as_str().unwrap();
            repondre(&monde, &tour, id, Choix::Refuser).await.unwrap();
            attendre_l_etat(&monde.boucle, &tour, "interrompu").await;
        } else {
            assert_eq!(vue["etat"], "fini", "arrêté en surveillant : {vue}");
            assert_eq!(monde.modele.recus.lock().unwrap().len(), 12);
        }
        programmes
            .arreter_ceux_de(None, axolithe_outils::programmes::Cause::Utilisateur)
            .await;
    }
}
