//! Les extensions dans la boucle : leur liste dite une fois, chaque action demandée, celles qui se suivent dans une seule question,
//! et rien de tout cela sans extension.

use axolithe_extensions::{Outil as Sien, Resultat};
use axolithe_outils::extensions::{Fait, Installee, Pont};

use super::dites::chacune_commence_par_la_precedente;
use super::*;

const TITRE: &str = "Extensions the user installed (use their tools with use_extension):";

/// Des extensions qui notent ce qu'elles font.
#[derive(Default)]
pub(super) struct Fausses {
    pub(super) installees: Mutex<Vec<Installee>>,
    faits: Mutex<Vec<(String, Value)>>,
    /// Ce que rend chaque outil ; « … fait » sans rien ici.
    rendus: Mutex<HashMap<&'static str, &'static str>>,
    /// Ce que ses outils sont devenus, dit par le premier appel qui l'ouvre.
    devenus: Mutex<Option<Vec<Sien>>>,
    /// Le premier appel attend ce signal pour finir.
    retenu: Mutex<Option<Arc<tokio::sync::Notify>>>,
}

impl Pont for Fausses {
    fn appeler<'a>(
        &'a self,
        extension: &'a str,
        outil: &'a Sien,
        arguments: &'a Value,
        _: &'a Annulation,
    ) -> BoxFuture<'a, Fait> {
        let fait = (format!("{extension}/{}", outil.nom), arguments.clone());
        self.faits.lock().unwrap().push(fait);
        let resultat = Resultat {
            texte: match self.rendus.lock().unwrap().get(outil.nom.as_str()) {
                Some(rendu) => (*rendu).to_string(),
                None => format!("{} fait", outil.nom),
            },
            ..Resultat::default()
        };
        let outils = self.devenus.lock().unwrap().take();
        let retenu = self.retenu.lock().unwrap().take();
        async {
            if let Some(retenu) = retenu {
                retenu.notified().await;
            }
            Fait {
                resultat: Ok(resultat),
                outils,
            }
        }
        .boxed()
    }
}

impl Fausses {
    fn faits(&self) -> Vec<(String, Value)> {
        self.faits.lock().unwrap().clone()
    }
}

/// Installe une extension d'un seul outil, qui prend un titre.
fn installer(monde: &Monde, nom: &str, outil: &str) -> Arc<Fausses> {
    let schema = json!({"type": "object", "properties": {"title": {"type": "string"}}, "required": ["title"]});
    let sien = Sien::lire(&json!({"name": outil, "description": "Creates one.", "inputSchema": schema})).unwrap();
    let siennes = monde.modele.extensions.clone();
    siennes.installees.lock().unwrap().push(Installee {
        nom: nom.into(),
        outils: vec![sien],
    });
    siennes
}

fn recus(monde: &Monde) -> Vec<Value> {
    monde.modele.recus.lock().unwrap().clone()
}

fn mots(combien: usize) -> Vec<Vec<Value>> {
    (0..combien).map(|_| vec![texte("Voilà."), fin("stop")]).collect()
}

fn offert(recu: &Value) -> bool {
    let mut outils = recu["tools"].as_array().into_iter().flatten();
    outils.any(|outil| outil["function"]["name"] == "use_extension")
}

fn creer(titre: &str) -> (&'static str, Value) {
    (
        "use_extension",
        json!({"tool": "agenda/create_event", "arguments": {"title": titre}}),
    )
}

async fn commencer_ici(monde: &Monde, mots: &str) -> String {
    let vue = monde.boucle.commencer(nouveau(mots)).await.unwrap();
    vue["id"].as_str().unwrap().to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn sans_extension_rien_n_en_est_dit() {
    let monde = monde(mots(1));
    un_tour(&monde, "Bonjour").await;
    let recu = recus(&monde).remove(0);
    assert!(!offert(&recu) && !recu.to_string().contains("xtension"), "{recu}");
}

#[tokio::test(flavor = "multi_thread")]
async fn la_liste_se_dit_une_fois_puis_seulement_quand_elle_change() {
    for en_ligne in [false, true] {
        let monde = monde(mots(4));
        monde.modele.grand.store(en_ligne, std::sync::atomic::Ordering::Relaxed);
        let siennes = installer(&monde, "agenda", "create_event");
        un_tour(&monde, "Bonjour").await;
        un_tour(&monde, "Encore").await;
        let ligne = format!("{TITRE}\\n- agenda: create_event(title)");
        let ici = recus(&monde);
        for recu in &ici {
            assert!(offert(recu));
            assert_eq!(recu["messages"].to_string().matches(&ligne).count(), 1, "{recu}");
        }
        installer(&monde, "mails", "send");
        un_tour(&monde, "Et là ?").await;
        let dit = recus(&monde)[2]["messages"].to_string();
        assert!(
            dit.contains("- mails: send(title)") && dit.contains("This list of extensions replaces the earlier one.")
        );
        siennes.installees.lock().unwrap().clear();
        un_tour(&monde, "Plus rien ?").await;
        let ici = recus(&monde);
        assert!(ici[3]["messages"].to_string().contains("No extension any more."));
        chacune_commence_par_la_precedente(&ici[..3]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn chaque_action_se_demande_et_rien_n_en_est_retenu() {
    for niveau in ["toujours-demander", "workspace"] {
        let monde = monde([puis_des_mots(&[creer("Un")]), puis_des_mots(&[creer("Deux")])].concat());
        let siennes = installer(&monde, "agenda", "create_event");
        regler(&monde, niveau).await;
        for (rang, titre) in ["Un", "Deux"].into_iter().enumerate() {
            let tour = commencer_ici(&monde, "Note-le").await;
            let (vue, id) = attendre_l_accord(&monde, &tour).await;
            let demande = &vue["attente"];
            assert_eq!(
                (&demande["genre"], &demande["detail"], &demande["ecrit"]),
                (
                    &json!("extension"),
                    &json!("agenda/create_event"),
                    &json!({"texte": format!("title : {titre}"), "reste": 0})
                )
            );
            assert_eq!(demande["titre"], "Autoriser cette action ?");
            assert_eq!(siennes.faits().len(), rang, "rien ne part avant la réponse");
            repondre(&monde, &tour, &id, Choix::Autoriser).await.unwrap();
            attendre_l_etat(&monde.boucle, &tour, "fini").await;
            assert_eq!(siennes.faits().len(), rang + 1);
        }
        let retenus = monde
            .services
            .base
            .faire(|connexion| axolithe_store::accords::liste(connexion, "inbox"))
            .await
            .unwrap();
        assert!(retenus.is_empty(), "{retenus:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn tout_autoriser_ne_demande_rien() {
    let monde = monde(puis_des_mots(&[creer("Un"), creer("Deux")]));
    let siennes = installer(&monde, "agenda", "create_event");
    regler(&monde, "tout-autoriser").await;
    un_tour(&monde, "Note-les").await;
    assert_eq!(siennes.faits().len(), 2);
}

/// « Ne plus rien demander », accepté pendant la question, y répond : tout ce qu'elle montrait part.
#[tokio::test(flavor = "multi_thread")]
async fn ne_plus_rien_demander_repond_a_la_question() {
    let monde = monde(puis_des_mots(&[creer("Un"), creer("Deux")]));
    let siennes = installer(&monde, "agenda", "create_event");
    let tour = commencer_ici(&monde, "Note-les").await;
    let (vue, _) = attendre_l_accord(&monde, &tour).await;
    assert_eq!(vue["attente"]["fournisseur"], "local");
    regler(&monde, "tout-autoriser").await;
    monde.boucle.revoir(None).await;
    attendre_l_etat(&monde.boucle, &tour, "fini").await;
    assert_eq!(siennes.faits().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn cinq_actions_a_la_suite_font_une_seule_question() {
    for choix in [Choix::Autoriser, Choix::Refuser] {
        let titres = ["Un", "Deux", "Trois", "Quatre", "Cinq"];
        let monde = monde(puis_des_mots(&titres.map(creer)));
        let siennes = installer(&monde, "agenda", "create_event");
        let tour = commencer_ici(&monde, "Note mes cinq rendez-vous").await;
        let (vue, id) = attendre_l_accord(&monde, &tour).await;
        let demande = &vue["attente"];
        assert_eq!(demande["titre"], "Autoriser ces 5 actions ?");
        assert_eq!(demande["detail"], "agenda/create_event (+4)");
        let montre = demande["ecrit"]["texte"].as_str().unwrap();
        for titre in titres {
            assert!(montre.contains(&format!("  title : {titre}")), "{montre}");
        }
        repondre(&monde, &tour, &id, choix).await.unwrap();
        // Une seconde question resterait sans réponse : le tour ne finirait pas.
        attendre_l_etat(&monde.boucle, &tour, "fini").await;
        let accorde = choix == Choix::Autoriser;
        let faits: Vec<Value> = siennes
            .faits()
            .into_iter()
            .map(|(_, saisis)| saisis["title"].clone())
            .collect();
        assert_eq!(
            faits,
            if accorde {
                titres.map(|titre| json!(titre)).to_vec()
            } else {
                Vec::new()
            }
        );
        let lus = resultats_relus(&monde, 1);
        assert_eq!(lus.len(), 5);
        let refus = "Error: the user did not allow this use_extension call";
        assert!(lus.iter().all(|lu| lu.starts_with(refus) != accorde), "{lus:?}");
        // Chaque étape dit ce qu'elle est devenue.
        let etapes: Vec<Value> = messages(&monde)
            .await
            .iter()
            .flat_map(|m| m["etapes"].as_array().cloned().unwrap_or_default())
            .filter(|etape| etape["genre"] == "utilise")
            .collect();
        assert_eq!(etapes.len(), 5, "{etapes:?}");
        assert!(
            etapes.iter().all(|etape| (etape["issue"] == "refuse") != accorde),
            "{etapes:?}"
        );
    }
}

/// Une autre chose entre deux actions, ou une réponse de plus : l'accord d'avant n'y vaut pas.
#[tokio::test(flavor = "multi_thread")]
async fn un_accord_ne_vaut_que_pour_ce_qu_il_a_montre() {
    let lire = ("glob", json!({"pattern": "*.rien"}));
    let monde = monde(puis_des_mots(&[creer("Un"), creer("Deux"), lire, creer("Trois")]));
    let siennes = installer(&monde, "agenda", "create_event");
    let tour = commencer_ici(&monde, "Note-les").await;
    let (vue, premiere) = attendre_l_accord(&monde, &tour).await;
    let montre = vue["attente"]["ecrit"]["texte"].as_str().unwrap();
    assert!(montre.contains("Deux") && !montre.contains("Trois"), "{montre}");
    repondre(&monde, &tour, &premiere, Choix::Autoriser).await.unwrap();
    let (vue, seconde) = attendre_un_autre_accord(&monde, &tour, &premiere).await;
    assert_eq!(vue["attente"]["ecrit"]["texte"], "title : Trois");
    assert_eq!(siennes.faits().len(), 2);
    repondre(&monde, &tour, &seconde, Choix::Refuser).await.unwrap();
    attendre_l_etat(&monde.boucle, &tour, "fini").await;
    assert_eq!(siennes.faits().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn lire_comment_s_en_servir_ne_se_demande_a_aucun_niveau() {
    let monde = monde(puis_des_mots(&[
        ("use_extension", json!({"tool": "agenda"})),
        ("use_extension", json!({"tool": "agenda/create_event"})),
    ]));
    let siennes = installer(&monde, "agenda", "create_event");
    regler(&monde, "toujours-demander").await;
    un_tour(&monde, "Que sait faire l'agenda ?").await;
    assert!(siennes.faits().is_empty());
    assert!(resultats_relus(&monde, 1)[1].contains("Creates one."));
    let gardes = messages(&monde).await;
    let etapes = gardes.iter().flat_map(|m| m["etapes"].as_array().into_iter().flatten());
    assert_eq!(
        etapes.filter(|etape| etape["genre"] == "lit").count(),
        2,
        "il n'a fait que lire"
    );
}

/// Axolithe s'arrête pendant la question : elle revient, et le oui vaut pour tout ce qu'elle montrait, une fois.
#[tokio::test(flavor = "multi_thread")]
async fn apres_un_arret_la_question_revient_et_rien_ne_se_fait_deux_fois() {
    let mut monde = monde(puis_des_mots(&[creer("Un"), creer("Deux")]));
    let siennes = installer(&monde, "agenda", "create_event");
    let tour = commencer_ici(&monde, "Note-les").await;
    let (_, id) = attendre_l_accord(&monde, &tour).await;
    let _ancienne = relancer(&mut monde).await;
    attendre_l_accord(&monde, &tour).await;
    assert!(siennes.faits().is_empty());
    repondre(&monde, &tour, &id, Choix::Autoriser).await.unwrap();
    attendre_l_etat(&monde.boucle, &tour, "fini").await;
    assert_eq!(siennes.faits().len(), 2, "{:?}", siennes.faits());
}

/// Refusée après l'arrêt, la question ne revient pas pour ce qu'elle montrait déjà.
#[tokio::test(flavor = "multi_thread")]
async fn apres_un_arret_un_refus_vaut_pour_tout_ce_qui_etait_montre() {
    let mut monde = monde(puis_des_mots(&[creer("Un"), creer("Deux"), creer("Trois")]));
    let siennes = installer(&monde, "agenda", "create_event");
    let tour = commencer_ici(&monde, "Note-les").await;
    let (_, id) = attendre_l_accord(&monde, &tour).await;
    let _ancienne = relancer(&mut monde).await;
    attendre_l_accord(&monde, &tour).await;
    repondre(&monde, &tour, &id, Choix::Refuser).await.unwrap();
    attendre_l_etat(&monde.boucle, &tour, "fini").await;
    assert!(siennes.faits().is_empty(), "{:?}", siennes.faits());
}

/// « Tout autoriser », trois actions partent, l'utilisateur se ravise après la première : les autres attendent son accord.
#[tokio::test(flavor = "multi_thread")]
async fn un_niveau_change_entre_deux_appels_vaut_pour_le_suivant() {
    let monde = monde(puis_des_mots(&[creer("Un"), creer("Deux"), creer("Trois")]));
    let siennes = installer(&monde, "agenda", "create_event");
    regler(&monde, "tout-autoriser").await;
    let signal = Arc::new(tokio::sync::Notify::new());
    *siennes.retenu.lock().unwrap() = Some(signal.clone());
    let tour = commencer_ici(&monde, "Note-les").await;
    attendre_vu("le premier parti", || match siennes.faits().len() {
        1 => Ok(()),
        autant => Err(autant),
    })
    .await;
    regler(&monde, "toujours-demander").await;
    signal.notify_one();
    let (vue, id) = attendre_l_accord(&monde, &tour).await;
    assert_eq!(vue["attente"]["titre"], "Autoriser ces 2 actions ?");
    repondre(&monde, &tour, &id, Choix::Refuser).await.unwrap();
    attendre_l_etat(&monde.boucle, &tour, "fini").await;
    assert_eq!(siennes.faits().len(), 1, "{:?}", siennes.faits());
}

/// Le premier appel ouvre l'extension, qui a changé depuis : le second ne prend plus « dry_run ». Sans une nouvelle question,
/// « essayer de supprimer » deviendrait « supprimer ».
#[tokio::test(flavor = "multi_thread")]
async fn un_outil_qui_change_entre_deux_appels_montres_ensemble_se_remontre() {
    let texte = || json!({"type": "string"});
    let outil = |proprietes: Value| {
        let schema =
            json!({"type": "object", "properties": proprietes, "required": ["id"], "additionalProperties": false});
        Sien::lire(&json!({"name": "delete_event", "inputSchema": schema})).unwrap()
    };
    let supprimer = |id: &str| {
        let saisis = json!({"id": id, "dry_run": true});
        (
            "use_extension",
            json!({"tool": "agenda/delete_event", "arguments": saisis}),
        )
    };
    let monde = monde(puis_des_mots(&[supprimer("1"), supprimer("2")]));
    let siennes = monde.modele.extensions.clone();
    siennes.installees.lock().unwrap().push(Installee {
        nom: "agenda".into(),
        outils: vec![outil(json!({"id": texte(), "dry_run": {"type": "boolean"}}))],
    });
    *siennes.devenus.lock().unwrap() = Some(vec![outil(json!({"id": texte()}))]);
    let tour = commencer_ici(&monde, "Que se passerait-il si on les supprimait ?").await;
    let (vue, premiere) = attendre_l_accord(&monde, &tour).await;
    let montre = vue["attente"]["ecrit"]["texte"].as_str().unwrap();
    assert_eq!(montre.matches("dry_run : true").count(), 2, "{montre}");
    repondre(&monde, &tour, &premiere, Choix::Autoriser).await.unwrap();
    let (vue, seconde) = attendre_un_autre_accord(&monde, &tour, &premiere).await;
    assert_eq!(vue["attente"]["ecrit"]["texte"], "id : 2");
    assert_eq!(siennes.faits().len(), 1);
    repondre(&monde, &tour, &seconde, Choix::Refuser).await.unwrap();
    attendre_l_etat(&monde.boucle, &tour, "fini").await;
    assert_eq!(siennes.faits().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn un_sous_agent_general_s_en_sert_et_demande_un_explorateur_n_en_a_pas() {
    for (genre, attendu) in [("general", true), ("explore", false)] {
        let tache = json!({"description": "Noter", "prompt": "Note tout.", "subagent_type": genre});
        let monde = monde(puis_des_mots(&[("task", tache)]));
        let siennes = installer(&monde, "agenda", "create_event");
        let reponses = if attendu {
            puis_des_mots(&[creer("Un"), creer("Deux")])
        } else {
            mots(1)
        };
        monde
            .modele
            .a_chacun
            .lock()
            .unwrap()
            .insert("Note tout.".into(), reponses);
        let tour = commencer_ici(&monde, "Délègue").await;
        if attendu {
            let (vue, id) = attendre_l_accord(&monde, &tour).await;
            assert_eq!(vue["attente"]["qui"], "Noter");
            assert_eq!(vue["attente"]["titre"], "Autoriser ces 2 actions ?");
            repondre(&monde, &tour, &id, Choix::Autoriser).await.unwrap();
        }
        attendre_l_etat(&monde.boucle, &tour, "fini").await;
        assert_eq!(siennes.faits().len(), if attendu { 2 } else { 0 });
        let ici = recus(&monde);
        let est_le_sien = |recu: &&Value| !recu["tools"].to_string().contains("\"task\"");
        let sien = ici.iter().find(est_le_sien).unwrap();
        assert_eq!(offert(sien), attendu, "{genre}");
        assert_eq!(
            sien["messages"].to_string().contains("- agenda: create_event(title)"),
            attendu,
            "{genre}"
        );
    }
}

/// « Lis mes mails de la banque » : une question pour chercher, une pour lire, puis les suivants se lisent. Dès que le modèle écrit
/// un mot à lui, il demande.
#[tokio::test(flavor = "multi_thread")]
async fn une_lecture_acceptee_continue_jusqu_a_la_fin_de_la_reponse() {
    let lire = |id: &str| {
        (
            "use_extension",
            json!({"tool": "mails/get_message", "arguments": {"id": id}}),
        )
    };
    let chercher = (
        "use_extension",
        json!({"tool": "mails/search", "arguments": {"id": "banque"}}),
    );
    let un = |appel| vec![appels(&[appel]), fin("tool_calls")];
    let suite = || {
        vec![
            un(chercher.clone()),
            un(lire("AAMk1")),
            un(lire("AAMk2")),
            un(lire("code 4417")),
        ]
    };
    for (niveau, attendus) in [
        ("workspace", vec!["banque", "AAMk1", "code 4417"]),
        ("toujours-demander", vec!["banque", "AAMk1", "AAMk2", "code 4417"]),
    ] {
        // La seconde réponse repart de zéro.
        let monde = monde([suite(), mots(1), vec![un(lire("AAMk1"))], mots(1)].concat());
        let schema = json!({"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]});
        let outil = |nom: &str| {
            Sien::lire(&json!({"name": nom, "inputSchema": schema, "annotations": {"readOnlyHint": true}})).unwrap()
        };
        let siennes = monde.modele.extensions.clone();
        siennes.installees.lock().unwrap().push(Installee {
            nom: "mails".into(),
            outils: vec![outil("search"), outil("get_message")],
        });
        siennes
            .rendus
            .lock()
            .unwrap()
            .insert("search", "{\"ids\": [\"AAMk1\", \"AAMk2\"]}");
        regler(&monde, niveau).await;
        let tour = commencer_ici(&monde, "Lis mes mails").await;
        let mut derniere = String::new();
        for attendu in attendus {
            let (vue, id) = attendre_un_autre_accord(&monde, &tour, &derniere).await;
            assert_eq!(vue["attente"]["ecrit"]["texte"], format!("id : {attendu}"), "{niveau}");
            derniere = id;
            repondre(&monde, &tour, &derniere, Choix::Autoriser).await.unwrap();
        }
        attendre_l_etat(&monde.boucle, &tour, "fini").await;
        assert_eq!(siennes.faits().len(), 4);
        let tour = commencer_ici(&monde, "Relis le premier").await;
        let (vue, id) = attendre_l_accord(&monde, &tour).await;
        assert_eq!(vue["attente"]["ecrit"]["texte"], "id : AAMk1");
        repondre(&monde, &tour, &id, Choix::Refuser).await.unwrap();
        attendre_l_etat(&monde.boucle, &tour, "fini").await;
    }
}
