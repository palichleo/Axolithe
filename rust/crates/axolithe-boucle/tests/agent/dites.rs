//! Ce que le modèle a déjà lu ne change plus : chaque demande d'une conversation commence exactement par la précédente, jusqu'à
//! ce qu'elle s'allège. Le moteur, ou le cache d'un service en ligne, n'a que la suite à lire.

use axolithe_agent::compaction::rythme::{cause_d_une_relecture, empreintes};

use super::*;

const COPIE: &str = "data:image/png;base64,iVBORw0KGgo=";

/// Ce que lit le modèle, dans l'ordre, octet pour octet : les outils, puis les messages.
fn lu(corps: &Value) -> String {
    let messages = corps["messages"].as_array().into_iter().flatten();
    std::iter::once(&corps["tools"])
        .chain(messages)
        .map(|partie| format!("{partie}\n"))
        .collect()
}

/// Le même, tel que Claude puis ChatGPT le reçoivent.
fn lu_en_ligne(corps: &Value) -> [String; 2] {
    let (systeme, tours) = axolithe_distants::claude::messages_claude(corps["messages"].as_array().unwrap());
    let blocs = tours.iter().flat_map(|tour| {
        let blocs = tour["content"].as_array().unwrap();
        blocs.iter().map(|bloc| format!("{} {bloc}\n", tour["role"]))
    });
    let responses = axolithe_distants::chatgpt::requete_responses(corps, "gpt", "medium", "", false);
    let entrees = responses["input"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entree| format!("{entree}\n"));
    [
        std::iter::once(systeme).chain(blocs).collect(),
        std::iter::once(responses["instructions"].to_string())
            .chain(entrees)
            .collect(),
    ]
}

/// Chaque demande commence par la précédente ; sinon, la partie fautive est nommée.
pub(super) fn chacune_commence_par_la_precedente(recus: &[Value]) {
    for (rang, paire) in recus.windows(2).enumerate() {
        let [avant, apres] = paire else { unreachable!() };
        if !lu(apres).starts_with(&lu(avant)) {
            let cause = cause_d_une_relecture(&empreintes(avant), &empreintes(apres), Some(1), Some(0));
            panic!(
                "la demande {} ne commence pas par la {} ; a changé : {}\n--- avant\n{}\n--- après\n{}",
                rang + 2,
                rang + 1,
                cause.unwrap_or_default(),
                lu(avant),
                lu(apres)
            );
        }
        let (avant, apres) = (lu_en_ligne(avant), lu_en_ligne(apres));
        for (service, (avant, apres)) in ["Claude", "ChatGPT"].iter().zip(avant.iter().zip(&apres)) {
            assert!(apres.starts_with(avant), "{service}, demande {}", rang + 2);
        }
    }
}

/// Une image de cette conversation, sa copie réduite en mémoire ; ce que son outil en a rendu.
async fn une_image(monde: &Monde, prise: i64) -> Value {
    let id = format!("a000000{prise}-3f2a-4b1c-8d7e-9a0b1c2d3e4f");
    let entree = json!({"mediaType": "image", "id": id, "conversationId": CONVERSATION, "workflowId": "krea-2",
        "workflowName": "Krea 2", "prompt": "Un phare.", "parameters": {}, "provider": "native",
        "createdAt": axolithe_store::instants::maintenant(),
        "outputs": [{"source": {"filename": format!("{prise}.png"), "subfolder": "image", "type": "output"}, "take": prise,
            "width": 1280, "height": 720, "analysisDataUrl": COPIE}]});
    let session = monde.services.session.clone();
    let mettre = move |connexion: &mut _| axolithe_store::prises::mettre(connexion, &session, &entree, true);
    monde.services.base.faire(mettre).await.unwrap();
    // Deux dates de la même milliseconde ne se départagent pas.
    tokio::time::sleep(Duration::from_millis(5)).await;
    json!({"status": "success", "run_id": id, "takes": [prise], "prompt": "Un phare.", "note": "Ne la décris pas."})
}

/// La conversation gardée, avec ces messages de plus : la création demandée plus tôt a fini.
async fn ajouter(monde: &Monde, neufs: &[Value]) {
    let tous = [messages(monde).await, neufs.to_vec()].concat();
    let dossier = monde.services.historique_dossier.clone();
    let entree = json!({"id": CONVERSATION, "messages": tous, "projectId": "inbox"});
    let garder = move |connexion: &mut _| {
        let options = axolithe_store::conversations::Options::default();
        axolithe_store::conversations::enregistrer(connexion, &dossier, entree.as_object().unwrap(), &options)
    };
    monde.services.base.faire(garder).await.unwrap();
}

/// Un message, l'interface montrant cette version de la maquette (0 : aucune).
fn devant(mots: &str, version: i64) -> Nouveau {
    let mut message = nouveau(mots);
    message.demande.screen = (version > 0).then(|| json!({"maquette": {"nom": "affiche", "version": version}}));
    message
}

async fn dire(monde: &Monde, message: Nouveau) {
    let vue = monde.boucle.commencer(message).await.unwrap();
    attendre_l_etat(&monde.boucle, vue["id"].as_str().unwrap(), "fini").await;
    tokio::time::sleep(Duration::from_millis(5)).await;
}

/// Une réponse arrêtée en route : le modèle avait lu sa demande, la suivante commence encore par elle.
#[tokio::test(flavor = "multi_thread")]
async fn une_reponse_arretee_en_route_ne_fait_rien_relire() {
    let monde = monde(vec![
        vec![texte("Je"), json!({"attendre": "jamais"}), fin("stop")],
        vec![texte("Oui."), fin("stop")],
    ]);
    une_image(&monde, 5).await;
    let vue = monde.boucle.commencer(devant("Bonjour", 1)).await.unwrap();
    let id = vue["id"].as_str().unwrap();
    attendre_la_vue(&monde.boucle, id, "ses premiers mots", |vue| vue["texte"] == "Je").await;
    monde.boucle.arreter(id).await.unwrap();
    attendre_l_etat(&monde.boucle, id, "interrompu").await;
    dire(&monde, devant("Et alors ?", 1)).await;
    let recus = monde.modele.recus.lock().unwrap().clone();
    assert!(recus.len() == 2 && lu(&recus[0]).contains("images 5"));
    chacune_commence_par_la_precedente(&recus);
}

/// Un modèle en ligne ne reçoit un outil que quand un message s'y prête : il le garde ensuite, le retirer ferait relire, et payer,
/// une fois de plus.
#[tokio::test(flavor = "multi_thread")]
async fn un_outil_qu_un_message_a_fait_offrir_le_reste() {
    let monde = monde((0..4).map(|_| vec![texte("Oui."), fin("stop")]).collect());
    monde.modele.grand.store(true, std::sync::atomic::Ordering::Relaxed);
    une_image(&monde, 5).await;
    une_image(&monde, 6).await;
    for mots in [
        "Bonjour",
        "[Prise 5] plus sombre, [Prise 6] plus claire",
        "Merci",
        "Bonne nuit",
    ] {
        dire(&monde, nouveau(mots)).await;
    }
    let recus = monde.modele.recus.lock().unwrap().clone();
    let offert = |recu: &Value| recu["tools"].to_string().contains("confirm_remarks");
    assert_eq!(recus.iter().map(offert).collect::<Vec<_>>(), [false, true, true, true]);
    chacune_commence_par_la_precedente(&recus[1..]);
}

#[tokio::test(flavor = "multi_thread")]
async fn chaque_demande_commence_par_la_precedente_quoi_qu_il_arrive_entre_les_deux() {
    for en_ligne in [false, true] {
        let ecrire = |chemin: &str| appels(&[("write", json!({"path": chemin, "content": "x"}))]);
        let monde = monde(vec![
            vec![ecrire("affiche/index.html"), fin("tool_calls")],
            vec![texte("Une affiche."), fin("stop")],
            // Un résultat trop long, puis un message écrit pendant le travail.
            vec![
                appels(&[("read", json!({"path": "affiche/long.txt"}))]),
                fin("tool_calls"),
            ],
            vec![
                json!({"attendre": "long"}),
                ecrire("affiche/nuit.html"),
                fin("tool_calls"),
            ],
            vec![texte("De nuit, en bleu."), fin("stop")],
            vec![texte("Voilà."), fin("stop")],
            vec![texte("De rien."), fin("stop")],
            vec![texte("Au revoir."), fin("stop")],
        ]);
        let racine = monde.workspace.path().to_path_buf();
        *monde.modele.travaux.lock().unwrap() = Some(Arc::default());
        monde.modele.grand.store(en_ligne, std::sync::atomic::Ordering::Relaxed);
        regler(&monde, "tout-autoriser").await;
        std::fs::create_dir_all(racine.join("minuteur")).unwrap();
        une_image(&monde, 5).await;
        dire(&monde, devant("Fais une affiche", 0)).await;
        // Une création de la conversation finit, et sa maquette s'ouvre à l'écran.
        let rendu = une_image(&monde, 6).await;
        let appel = json!({"id": "call_c", "type": "function", "function": {"name": "create_image", "arguments": "{\"prompt\":\"Un phare.\"}"}});
        ajouter(
            &monde,
            &[
                json!({"role": "assistant", "content": "", "tool_calls": [appel]}),
                json!({"role": "tool", "tool_call_id": "call_c", "content": rendu.to_string()}),
                json!({"role": "assistant", "content": "La voici."}),
            ],
        )
        .await;
        std::fs::write(
            racine.join("affiche/long.txt"),
            "une ligne assez longue\n".repeat(2_000),
        )
        .unwrap();
        let tour = monde.boucle.commencer(devant("La même, de nuit", 1)).await.unwrap();
        attendre_que("la quatrième demande", async || {
            let recues = monde.modele.recus.lock().unwrap().len();
            if recues >= 4 { Ok(()) } else { Err(recues) }
        })
        .await;
        let depose = monde.boucle.commencer(devant("En bleu", 1)).await.unwrap();
        assert!(depose["enAttente"].is_object(), "{depose}");
        monde.modele.porte_de("long").annuler();
        attendre_l_etat(&monde.boucle, tour["id"].as_str().unwrap(), "fini").await;
        // Un dossier venu d'ailleurs, un autre parti, une autre version à l'écran.
        std::fs::create_dir_all(racine.join("tirage")).unwrap();
        std::fs::write(racine.join("tirage/AGENTS.md"), "# Tirage au sort\n").unwrap();
        std::fs::remove_dir(racine.join("minuteur")).unwrap();
        dire(&monde, devant("Et le tirage ?", 2)).await;
        // Puis plus rien ne change ; puis l'écran se ferme.
        dire(&monde, devant("Merci", 2)).await;
        dire(&monde, devant("Au revoir", 0)).await;

        let recus = monde.modele.recus.lock().unwrap().clone();
        assert_eq!(recus.len(), 8);
        chacune_commence_par_la_precedente(&recus);
        // La jauge du contexte les compte, la copie comprise ; un autre modèle ne les a pas lues.
        let image = axolithe_agent::compaction::estimation::JETONS_PAR_IMAGE;
        assert!(monde.boucle.dites(CONVERSATION, "faux").poids() > image);
        assert_eq!(monde.boucle.dites(CONVERSATION, "un autre").poids(), 0);
        // Chacune a pourtant dit ce qui changeait, une fois ; et rien du tout quand rien n'avait changé.
        let ajoute = |rang: usize| lu(&recus[rang])[lu(&recus[rang - 1]).len()..].to_string();
        assert!(ajoute(2).contains(COPIE), "{}", ajoute(2));
        let (images, maquette, dossiers, fermee) = match en_ligne {
            false => (
                "dans les outils : images 5, 6.",
                "Maquette à l’écran : affiche, version 2.",
                "Venus :\\n- tirage: Tirage au sort\\nPartis : minuteur\\n",
                "Maquette à l’écran : aucune.",
            ),
            true => (
                "Latest take of this conversation: PRISE 6 (image).",
                "mockup affiche, version 2.",
                "New:\\n- tirage: Tirage au sort\\nGone: minuteur]",
                "No mockup on the user’s screen.",
            ),
        };
        for (rang, attendu) in [(2, images), (5, maquette), (5, dossiers), (7, fermee)] {
            assert!(ajoute(rang).contains(attendu), "{rang} : {}", ajoute(rang));
            assert_eq!(lu(&recus[7]).matches(attendu).count(), 1, "{attendu}");
        }
        let rien_de_neuf = format!("{}\n", json!({"role": "user", "content": "Merci"}));
        assert!(
            ajoute(6).ends_with(&rien_de_neuf) && !ajoute(6).contains("Axolithe"),
            "{}",
            ajoute(6)
        );
        assert_eq!(ajoute(6).matches("\"role\":\"user\"").count(), 1, "{}", ajoute(6));
    }
}

/// La fenêtre se remplit de copies : ce sont elles qui partent, avec les vieilles notes. La conversation reste entière, le vieux
/// résultat d'outil aussi, et le dernier message redit ce qui vaut maintenant.
#[tokio::test(flavor = "multi_thread")]
async fn les_copies_partent_les_premieres_quand_la_fenetre_se_remplit() {
    let essai = monde_a_fenetre(vec![vec![texte("Oui."), fin("stop")]], None, true);
    un_tour(&essai, "Bonjour.").await;
    let fixe = axolithe_agent::compaction::estimation::fixe(&essai.modele.recus.lock().unwrap()[0]);
    let mut reponses = vec![vec![appels(&[("read", json!({"path": "a.txt"}))]), fin("tool_calls")]];
    reponses.extend((0..7).map(|_| vec![texte("Vu."), fin("stop")]));
    let monde = monde_a_fenetre(reponses, Some(fixe + 12_000 + 4_096), true);
    // Un projet qui a déjà quelque chose : ses outils ne changeront plus.
    une_image(&monde, 9).await;
    std::fs::write(monde.workspace.path().join("a.txt"), "une ligne à garder\n".repeat(300)).unwrap();
    un_tour_qui_finit(&monde, "Lis a.txt").await;
    for prise in 1..=6 {
        une_image(&monde, prise).await;
        dire(&monde, nouveau("Et celle-ci ?")).await;
    }
    let recus = monde.modele.recus.lock().unwrap().clone();
    assert_eq!(recus.len(), 8);
    let copies: Vec<usize> = recus.iter().map(|recu| lu(recu).matches(COPIE).count()).collect();
    let plein = copies
        .windows(2)
        .position(|deux| deux[1] < deux[0])
        .expect("un allègement")
        + 1;
    assert!(plein > 3 && copies[plein] == 1, "{copies:?}");
    // Avant lui, et après, rien de ce qui est lu ne change.
    chacune_commence_par_la_precedente(&recus[..plein]);
    chacune_commence_par_la_precedente(&recus[plein..]);
    let allegee = lu(&recus[plein]);
    assert_eq!(allegee.matches("une ligne à garder").count(), 300);
    assert_eq!(allegee.matches("Prises du projet").count(), 1, "{allegee}");
    assert!(etapes_allege(&messages(&monde).await).is_empty());
}

/// Une prise supprimée est encore dans la liste lue plus haut : la nouvelle dit qu'elle la remplace. Une prise nommée ramène la
/// liste près du message : plus loin, un petit modèle oubliait d'en partir.
#[tokio::test(flavor = "multi_thread")]
async fn la_liste_des_prises_dit_ce_qu_elle_remplace_et_revient_pres_d_une_prise_nommee() {
    let monde = monde((0..5).map(|_| vec![texte("Oui."), fin("stop")]).collect());
    une_image(&monde, 5).await;
    une_image(&monde, 6).await;
    dire(&monde, nouveau("Bonjour")).await;
    let id = "a0000005-3f2a-4b1c-8d7e-9a0b1c2d3e4f";
    let jeter = move |connexion: &mut _| {
        axolithe_store::prises::mettre_a_la_corbeille(connexion, CONVERSATION, id, None, "inbox")
    };
    assert!(monde.services.base.faire(jeter).await.unwrap().is_some());
    for mots in ["Merci", "Et toi ?", "Refais la prise 6 de nuit", "Merci"] {
        dire(&monde, nouveau(mots)).await;
    }
    let recus = monde.modele.recus.lock().unwrap().clone();
    chacune_commence_par_la_precedente(&recus);
    let listes = |recu: &Value| {
        let messages = recu["messages"].as_array().unwrap();
        let lignes = messages
            .iter()
            .filter_map(|message| message["content"].as_str())
            .flat_map(str::lines);
        lignes
            .filter(|ligne| ligne.starts_with("Prises du projet"))
            .map(String::from)
            .collect::<Vec<_>>()
    };
    let dite = "Prises du projet, {\"take\": n} dans les outils : images";
    let [une, deux, redite] = [
        format!("{dite} 5, 6."),
        format!("{dite} 6. Cette liste remplace celle d’avant."),
        format!("{dite} 6."),
    ];
    assert_eq!(listes(&recus[2]), [une.clone(), deux.clone()]);
    assert_eq!(listes(&recus[4]), [une, deux, redite]);
}

/// Ce que l'utilisateur a changé dans une feuille de calcul se dit une fois, avec son message ; puis que le modèle l'a reprise.
#[tokio::test(flavor = "multi_thread")]
async fn une_feuille_que_l_utilisateur_a_changee_se_dit_une_fois() {
    const CHANGEE: &str = "Worksheet “Poutre”: the user changed q from 12 to 15 kN/m (version 2). Now M = 67.5 kN.m.";
    for en_ligne in [false, true] {
        let monde = monde((0..4).map(|_| vec![texte("Oui."), fin("stop")]).collect());
        monde.modele.grand.store(en_ligne, std::sync::atomic::Ordering::Relaxed);
        for (mots, changee) in [
            ("Bonjour", None),
            ("Et là ?", Some(CHANGEE)),
            ("Merci", Some(CHANGEE)),
            ("Refais-la", None),
        ] {
            let mut message = nouveau(mots);
            message.demande.feuilles = changee.map(str::to_string);
            dire(&monde, message).await;
        }
        let recus = monde.modele.recus.lock().unwrap().clone();
        chacune_commence_par_la_precedente(&recus);
        let ajoute = |rang: usize| lu(&recus[rang])[lu(&recus[rang - 1]).len()..].to_string();
        assert!(ajoute(1).contains(CHANGEE), "{}", ajoute(1));
        assert!(!ajoute(2).contains("orksheet"), "{}", ajoute(2));
        assert!(
            ajoute(3).contains("Worksheets: as you last wrote them."),
            "{}",
            ajoute(3)
        );
    }
}

/// Où il en est de sa fenêtre se dit avec chaque message après le premier, sans rien faire relire. Pleine, la conversation
/// s'allège : les vieux comptes partent.
#[tokio::test(flavor = "multi_thread")]
async fn le_modele_sait_ou_il_en_est_de_sa_fenetre_sans_rien_relire() {
    for en_ligne in [false, true] {
        let essai = monde_a_fenetre(vec![vec![texte("Oui."), fin("stop")]], None, true);
        essai.modele.grand.store(en_ligne, std::sync::atomic::Ordering::Relaxed);
        un_tour(&essai, "Bonjour.").await;
        let fixe = axolithe_agent::compaction::estimation::fixe(&essai.modele.recus.lock().unwrap()[0]);
        let lecture = |rang: usize| {
            vec![
                appels(&[("read", json!({"path": format!("{rang}.txt")}))]),
                fin("tool_calls"),
            ]
        };
        let reponses = (0..9).flat_map(|rang| [lecture(rang), vec![texte("Vu."), fin("stop")]]);
        let monde = monde_a_fenetre(reponses.collect(), Some(fixe + 24_000 + 4_096), true);
        monde.modele.grand.store(en_ligne, std::sync::atomic::Ordering::Relaxed);
        for rang in 0..9 {
            let lignes = "une ligne à garder\n".repeat(450);
            std::fs::write(monde.workspace.path().join(format!("{rang}.txt")), lignes).unwrap();
        }
        un_tour_qui_finit(&monde, "Lis 0").await;
        for rang in 1..9 {
            dire(&monde, nouveau(&format!("Lis {rang}"))).await;
        }
        let recus = monde.modele.recus.lock().unwrap().clone();
        // Un résumé se demande à part : sa demande n'est pas un passage.
        let recus: Vec<Value> = recus
            .into_iter()
            .filter(|recu| !lu(recu).contains("The context is almost full"))
            .collect();
        let comptes = |recu: &Value| -> Vec<u64> {
            let texte = lu(recu);
            let suites = texte.split("Context: ").skip(1);
            suites
                .filter_map(|suite| suite.split_once("k of ")?.0.parse().ok())
                .collect()
        };
        assert!(comptes(&recus[0]).is_empty(), "rien n'est encore compté");
        assert_eq!(comptes(&recus[2]).len(), 1);
        let plein = (1..recus.len()).find(|rang| !lu(&recus[*rang]).starts_with(&lu(&recus[*rang - 1])));
        let plein = plein.expect("un allègement");
        let montent = comptes(&recus[plein - 1]);
        assert!(montent.len() > 2 && montent.is_sorted(), "{montent:?}");
        assert_eq!(lu(&recus[plein - 1]).matches("never rush").count(), 1);
        assert!(comptes(&recus[plein]).is_empty(), "{:?}", comptes(&recus[plein]));
        chacune_commence_par_la_precedente(&recus[..plein]);
    }
}
