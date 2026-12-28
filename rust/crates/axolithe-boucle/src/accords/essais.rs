use super::*;
use std::path::{Path, PathBuf};

/// La règle pour un modèle proche, et une adresse que la conversation n'a pas vue.
fn decider(niveau: Niveau, demande: &Demande, retenus: &[Retenu]) -> Decision {
    decider_vu(niveau, true, demande, retenus, false)
}

fn commande(texte: &str, lieu: Lieu) -> Demande {
    Demande {
        outil: "shell".into(),
        genre: Genre::Commande,
        detail: texte.into(),
        chemin: PathBuf::from("/projet"),
        lieu,
        lecture_seule: false,
        supprime: false,
        continue_: false,
        ecrit: None,
        deplacements: None,
        avec: Vec::new(),
        actions: Vec::new(),
    }
}

fn lecture_seule(texte: &str) -> Demande {
    Demande {
        lecture_seule: true,
        supprime: false,
        ..commande(texte, Lieu::Dedans)
    }
}

fn ecriture(lieu: Lieu) -> Demande {
    Demande {
        outil: "write".into(),
        genre: Genre::Ecriture,
        detail: "../ailleurs/notes.txt".into(),
        chemin: PathBuf::from("/ailleurs/notes.txt"),
        lieu,
        lecture_seule: false,
        supprime: false,
        continue_: false,
        ecrit: None,
        deplacements: None,
        avec: Vec::new(),
        actions: Vec::new(),
    }
}

fn lecture(lieu: Lieu) -> Demande {
    Demande {
        outil: "read".into(),
        genre: Genre::Lecture,
        detail: "../ailleurs/notes.txt".into(),
        chemin: PathBuf::from("/ailleurs/notes.txt"),
        lieu,
        lecture_seule: true,
        supprime: false,
        continue_: false,
        ecrit: None,
        deplacements: None,
        avec: Vec::new(),
        actions: Vec::new(),
    }
}

/// Des fichiers du Workspace qui partent chez le modèle en ligne.
fn envoi() -> Demande {
    Demande {
        outil: "ask_each_file".into(),
        genre: Genre::Envoi { fichiers: 378 },
        detail: "factures".into(),
        ..lecture(Lieu::Dedans)
    }
}

/// Cet envoi dit combien de fichiers partent, et rien ne le retient : la fois d'après se redemande.
#[test]
fn un_envoi_dit_combien_et_ne_se_retient_pas() {
    let retenus = [Retenu::LecturePartout, Retenu::LectureDehors];
    let Decision::Demander(question) = decider(Niveau::Workspace, &envoi(), &retenus) else {
        panic!("un envoi se demande");
    };
    let vue = question.json("1", "ask_each_file");
    assert_eq!(
        vue,
        json!({"kind": "accord", "id": "1", "outil": "ask_each_file", "genre": "envoi", "lieu": "dedans", "raison": "envoi",
            "detail": "factures", "fichiers": 378, "unique": false})
    );
    assert_eq!(repondre(&question, Choix::Autoriser), (true, None));
}

const NIVEAUX: [Niveau; 3] = [Niveau::ToujoursDemander, Niveau::Workspace, Niveau::ToutAutoriser];

/// Une commande qui ne fait que lire, et peut lire hors du Workspace.
fn lit_ailleurs(lieu: Lieu) -> Demande {
    Demande {
        lieu,
        ..lecture_seule("cat ../a")
    }
}

/// Ce que chaque niveau fait de chaque demande, sans rien de retenu : vrai, elle vous est demandée. Pour un modèle
/// proche, puis pour un modèle en ligne.
#[test]
fn chaque_niveau_fait_ce_que_dit_sa_ligne_grise() {
    let demandee = |niveau, proche, demande: &Demande| {
        matches!(decider_vu(niveau, proche, demande, &[], false), Decision::Demander(_))
    };
    let recherche_chez_vous = Demande {
        genre: Genre::Conversations { ouvre: false },
        ..lecture(Lieu::Dedans)
    };
    let (jamais, au_premier) = ([false, false, false], [true, false, false]);
    let jusqu_au_deuxieme = [true, true, false];
    let tableau = [
        // (demande, à la maison puis en ligne : Toujours demander, Dans le Workspace, Tout autoriser)
        (lecture(Lieu::Dedans), jamais, jamais),
        (lecture(Lieu::Dehors), au_premier, jusqu_au_deuxieme),
        (lecture(Lieu::SansWorkspace), au_premier, jusqu_au_deuxieme),
        (ecriture(Lieu::Dedans), au_premier, au_premier),
        (ecriture(Lieu::Dehors), jusqu_au_deuxieme, jusqu_au_deuxieme),
        (ecriture(Lieu::SansWorkspace), jusqu_au_deuxieme, jusqu_au_deuxieme),
        (ecriture(Lieu::SeLance), jusqu_au_deuxieme, jusqu_au_deuxieme),
        (ecriture(Lieu::DAxolithe), jusqu_au_deuxieme, jusqu_au_deuxieme),
        (lecture_seule("ls -la"), au_premier, au_premier),
        (lit_ailleurs(Lieu::Dehors), au_premier, jusqu_au_deuxieme),
        (lit_ailleurs(Lieu::SansWorkspace), au_premier, jusqu_au_deuxieme),
        (commande("npm test", Lieu::Dedans), jusqu_au_deuxieme, jusqu_au_deuxieme),
        (commande("rm -rf /", Lieu::Dehors), jusqu_au_deuxieme, jusqu_au_deuxieme),
        (envoi(), jusqu_au_deuxieme, jusqu_au_deuxieme),
        (recherche_chez_vous, jamais, au_premier),
    ];
    for (demande, proche, en_ligne) in tableau {
        for (proche, attendu) in [(true, proche), (false, en_ligne)] {
            for (niveau, attendu) in NIVEAUX.into_iter().zip(attendu) {
                assert_eq!(
                    demandee(niveau, proche, &demande),
                    attendu,
                    "{niveau:?} {proche} {demande:?}"
                );
            }
        }
    }
}

#[test]
fn un_modele_en_ligne_demande_une_fois_par_projet_a_lire_dehors() {
    let question = |niveau, demande: &Demande| match decider_vu(niveau, false, demande, &[], false) {
        Decision::Demander(question) => question,
        Decision::Accorde => panic!("demandée : {demande:?}"),
    };
    // « Autoriser » retient le même accord par les outils et par les commandes, et la raison dit vrai.
    for (lieu, raison, retenu) in [
        (Lieu::Dehors, Raison::Dehors, Retenu::LectureDehors),
        (Lieu::SansWorkspace, Raison::SansWorkspace, Retenu::LecturePartout),
    ] {
        for demande in [lecture(lieu), lit_ailleurs(lieu)] {
            let posee = question(Niveau::Workspace, &demande);
            assert_eq!(posee.raison, raison, "{demande:?}");
            assert_eq!(posee.retenu_par_autoriser, Some(retenu.clone()), "{demande:?}");
            let decision = decider_vu(Niveau::Workspace, false, &demande, std::slice::from_ref(&retenu), false);
            assert_eq!(decision, Decision::Accorde, "{demande:?}");
        }
    }
    // « Toujours demander » redemande chaque fois.
    for demande in [lecture(Lieu::Dehors), lit_ailleurs(Lieu::Dehors)] {
        assert_eq!(question(Niveau::ToujoursDemander, &demande).retenu_par_autoriser, None);
    }
    assert_eq!(
        question(Niveau::ToujoursDemander, &lit_ailleurs(Lieu::Dehors)).raison,
        Raison::Niveau
    );
    // Ce qu'une version d'avant avait retenu vaut encore : cette commande, ce dossier.
    for (demande, retenu) in [
        (lit_ailleurs(Lieu::Dehors), Retenu::Commande("cat ../a".into())),
        (lecture(Lieu::Dehors), Retenu::LectureDossier(ailleurs())),
    ] {
        let decision = decider_vu(Niveau::Workspace, false, &demande, &[retenu], false);
        assert_eq!(decision, Decision::Accorde, "{demande:?}");
    }
}

#[test]
fn l_accord_de_lire_dehors_n_ouvre_rien_d_autre() {
    let retenus = [Retenu::LectureDehors];
    let decide = |demande: &Demande, vue| decider_vu(Niveau::Workspace, false, demande, &retenus, vue);
    let envoi_de_dehors = Demande {
        lieu: Lieu::Dehors,
        ..envoi()
    };
    for demande in [
        ecriture(Lieu::Dehors),
        ecriture(Lieu::SeLance),
        commande("rm ../a", Lieu::Dehors),
        commande("npm test", Lieu::Dedans),
        lecture(Lieu::Reseau),
        envoi_de_dehors,
    ] {
        assert!(matches!(decide(&demande, false), Decision::Demander(_)), "{demande:?}");
    }
    // Un serveur que vous avez nommé est ailleurs, lui aussi : le même accord l'ouvre, et se demande de même.
    assert_eq!(decide(&lecture(Lieu::Reseau), true), Decision::Accorde);
    let Decision::Demander(question) = decider_vu(Niveau::Workspace, false, &lecture(Lieu::Reseau), &[], true) else {
        panic!("un modèle en ligne demande à lire un serveur nommé");
    };
    assert_eq!(
        (question.raison, question.retenu_par_autoriser),
        (Raison::Dehors, Some(Retenu::LectureDehors))
    );
}

#[test]
fn le_niveau_se_lit_par_fournisseur_et_vaut_son_defaut_sans_reglage() {
    let local = Fournisseur::local();
    let claude = Fournisseur {
        cle: "claude".into(),
        proche: false,
    };
    let serveur = Fournisseur {
        cle: "service:192.168.1.20:8080".into(),
        proche: true,
    };
    // Les défauts de la maquette : le local et un serveur de la maison dans le Workspace, le cloud demande.
    assert_eq!(Niveau::lu(None, &local), Niveau::Workspace);
    assert_eq!(Niveau::lu(None, &serveur), Niveau::Workspace);
    assert_eq!(Niveau::lu(None, &claude), Niveau::ToujoursDemander);
    let reglage = json!({"niveaux": {"claude": "tout-autoriser", "local": "toujours-demander", "openrouter": "?"}});
    assert_eq!(Niveau::lu(Some(&reglage), &claude), Niveau::ToutAutoriser);
    assert_eq!(Niveau::lu(Some(&reglage), &local), Niveau::ToujoursDemander);
    // Un autre fournisseur n'en hérite pas ; un mot inconnu vaut le défaut.
    assert_eq!(Niveau::lu(Some(&reglage), &serveur), Niveau::Workspace);
    let openrouter = Fournisseur {
        cle: "openrouter".into(),
        proche: false,
    };
    assert_eq!(Niveau::lu(Some(&reglage), &openrouter), Niveau::ToujoursDemander);
    // L'ancien réglage général ne décide plus rien.
    assert_eq!(
        Niveau::lu(Some(&json!({"accords": "tout"})), &claude),
        Niveau::ToujoursDemander
    );
    for niveau in NIVEAUX {
        assert_eq!(Niveau::depuis(niveau.mot()), Some(niveau));
    }
    assert_eq!(Niveau::depuis("demander"), None);
}

#[test]
fn une_commande_se_demande_avec_sa_raison_sauf_la_commande_exacte_retenue() {
    let Decision::Demander(question) = decider(Niveau::Workspace, &commande("npm test", Lieu::Dedans), &[]) else {
        panic!("demandée");
    };
    assert_eq!(question.retenu_par_autoriser, None);
    assert_eq!(
        question.json("q1", "shell"),
        json!({"kind": "accord", "id": "q1", "outil": "shell", "genre": "commande", "lieu": "dedans",
            "raison": "commande", "detail": "npm test", "unique": false})
    );
    // « Autoriser » ne retient rien.
    assert_eq!(repondre(&question, Choix::Autoriser), (true, None));
    assert_eq!(repondre(&question, Choix::Refuser), (false, None));
    // Retenue par une version d'avant : la commande exacte.
    let retenus = [Retenu::Commande("npm test".into())];
    for niveau in [Niveau::ToujoursDemander, Niveau::Workspace] {
        assert_eq!(
            decider(niveau, &commande("npm test", Lieu::Dedans), &retenus),
            Decision::Accorde
        );
    }
    // Une autre commande, même proche, se demande encore.
    for autre in ["npm test -- archives", "npm test ", "npm  test", "npm test && rm -rf ~"] {
        assert!(matches!(
            decider(Niveau::Workspace, &commande(autre, Lieu::Dedans), &retenus),
            Decision::Demander(_)
        ));
    }
}

#[test]
fn en_toujours_demander_une_commande_de_lecture_se_demande_et_se_retient_comme_une_autre() {
    let ls = lecture_seule("ls -la");
    assert_eq!(decider(Niveau::Workspace, &ls, &[]), Decision::Accorde);
    let Decision::Demander(question) = decider(Niveau::ToujoursDemander, &ls, &[]) else {
        panic!("demandée");
    };
    assert_eq!(question.raison, Raison::Niveau);
    assert_eq!(question.json("q", "shell")["raison"], "niveau");
    assert_eq!(
        decider(Niveau::ToujoursDemander, &ls, &[Retenu::Commande("ls -la".into())]),
        Decision::Accorde
    );
}

/// Le dossier de `notes.txt` dans ces essais, tel que le disque le nomme.
fn ailleurs() -> String {
    let dossier = std::path::absolute("/ailleurs").unwrap();
    dossier.to_string_lossy().into_owned()
}

#[test]
fn une_commande_qui_peut_effacer_le_dit() {
    let vue = |supprime| {
        let demande = Demande {
            supprime,
            ..commande("rm a", Lieu::Dedans)
        };
        let Decision::Demander(question) = decider(Niveau::Workspace, &demande, &[]) else {
            panic!("demandée");
        };
        question.json("q", "shell")
    };
    assert_eq!(vue(true)["supprime"], true);
    assert!(vue(false).get("supprime").is_none());
}

/// Lancée pour durer, une commande a l'accord d'une commande : la même règle, et ce fait en plus.
#[test]
fn une_commande_qui_continuera_le_dit() {
    for (continue_, dit) in [(true, json!(true)), (false, Value::Null)] {
        let demande = Demande {
            continue_,
            ..commande("npm run dev", Lieu::Dedans)
        };
        let Decision::Demander(question) = decider(Niveau::Workspace, &demande, &[]) else {
            panic!("demandée");
        };
        let vue = question.json("q", "shell");
        assert_eq!(vue["continue"], dit);
        let retenus = [Retenu::Commande("npm run dev".into())];
        assert_eq!(decider(Niveau::Workspace, &demande, &retenus), Decision::Accorde);
    }
}

#[test]
fn une_ecriture_montre_ce_qu_elle_ecrira() {
    let demande = Demande {
        ecrit: Some(Box::new(axolithe_outils::ecrit::Ecrit::entier("un\ndeux"))),
        ..ecriture(Lieu::Dehors)
    };
    let Decision::Demander(question) = decider(Niveau::Workspace, &demande, &[]) else {
        panic!("demandée");
    };
    assert_eq!(
        question.json("q", "write")["ecrit"],
        json!({ "texte": "un\ndeux", "reste": 0 })
    );
    let Decision::Demander(question) = decider(Niveau::Workspace, &commande("rm a", Lieu::Dedans), &[]) else {
        panic!("demandée");
    };
    assert!(question.json("q", "shell").get("ecrit").is_none());
}

#[test]
fn hors_du_workspace_un_accord_retenu_se_limite_au_dossier_du_fichier() {
    let dossier = ailleurs();
    let a = |chemin: &str, demande: Demande| Demande {
        chemin: PathBuf::from(chemin),
        ..demande
    };
    let retenus = [Retenu::EcritureDossier(dossier)];
    let accorde = |demande: &Demande| decider(Niveau::Workspace, demande, &retenus) == Decision::Accorde;
    // Ce dossier et ce qu'il contient ; pas un voisin au nom semblable, ni ce qui en sort.
    assert!(accorde(&ecriture(Lieu::Dehors)));
    assert!(accorde(&a("/ailleurs/plus/loin.txt", ecriture(Lieu::Dehors))));
    assert!(!accorde(&a("/ailleurs-2/notes.txt", ecriture(Lieu::Dehors))));
    assert!(!accorde(&a("/autre/notes.txt", ecriture(Lieu::Dehors))));
    // Écrire n'accorde pas de lire, et rien n'en vaut sans Workspace.
    assert!(matches!(
        decider(Niveau::ToujoursDemander, &lecture(Lieu::Dehors), &retenus),
        Decision::Demander(_)
    ));
    assert!(!accorde(&ecriture(Lieu::SansWorkspace)));
}

#[test]
fn hors_du_workspace_lire_et_ecrire_se_retiennent_chacun_pour_le_projet() {
    let Decision::Demander(question) = decider(Niveau::ToujoursDemander, &lecture(Lieu::Dehors), &[]) else {
        panic!("demandée");
    };
    assert_eq!(question.raison, Raison::Dehors);
    assert_eq!(question.json("q", "read")["genre"], "lecture");
    assert_eq!(question.detail, "../ailleurs/notes.txt");
    let Decision::Demander(question) = decider(Niveau::Workspace, &ecriture(Lieu::Dehors), &[]) else {
        panic!("demandée");
    };
    assert_eq!(repondre(&question, Choix::Autoriser), (true, None));
    // Accordé partout par une version d'avant : toujours honoré.
    assert_eq!(
        decider(Niveau::Workspace, &ecriture(Lieu::Dehors), &[Retenu::EcritureDehors]),
        Decision::Accorde
    );
    // Lire retenu n'accorde pas d'écrire, ni l'inverse ; ni l'un ni l'autre ne vaut sans Workspace. À « Toujours
    // demander », la lecture se redemande.
    let lire = [Retenu::LectureDehors];
    assert_eq!(
        decider_vu(Niveau::Workspace, false, &lecture(Lieu::Dehors), &lire, false),
        Decision::Accorde
    );
    assert!(matches!(
        decider(Niveau::ToujoursDemander, &lecture(Lieu::Dehors), &lire),
        Decision::Demander(_)
    ));
    assert!(matches!(
        decider(Niveau::ToujoursDemander, &ecriture(Lieu::Dehors), &lire),
        Decision::Demander(_)
    ));
    assert!(matches!(
        decider(
            Niveau::ToujoursDemander,
            &lecture(Lieu::Dehors),
            &[Retenu::EcritureDehors]
        ),
        Decision::Demander(_)
    ));
    assert!(matches!(
        decider(
            Niveau::ToujoursDemander,
            &lecture(Lieu::SansWorkspace),
            &[Retenu::LectureDehors, Retenu::EcritureDehors]
        ),
        Decision::Demander(_)
    ));
    // Aucun retenu d'écriture ne vaut pour une commande.
    assert!(matches!(
        decider(
            Niveau::Workspace,
            &commande("ls", Lieu::Dedans),
            &[Retenu::EcritureDehors, Retenu::EcriturePartout, Retenu::EcritureDedans]
        ),
        Decision::Demander(_)
    ));
}

#[cfg(windows)]
#[test]
fn un_serveur_du_reseau_se_demande_meme_pour_lire_sauf_nomme_par_vous() {
    let a = |chemin: &str, demande: Demande| Demande {
        chemin: PathBuf::from(chemin),
        detail: chemin.into(),
        ..demande
    };
    // Une adresse qui n'existe pas : rien ne la joint pour décider, la réponse est immédiate.
    let photo = a(r"\\192.0.2.1\photos\2024\a.jpg", lecture(Lieu::Reseau));
    let debut = std::time::Instant::now();
    for niveau in [Niveau::ToujoursDemander, Niveau::Workspace] {
        let Decision::Demander(question) = decider(niveau, &photo, &[]) else {
            panic!("demandée");
        };
        assert_eq!(question.raison, Raison::Adresse);
        let vue = question.json("q", "read");
        assert_eq!((&vue["lieu"], &vue["raison"]), (&json!("dehors"), &json!("adresse")));
        // Accordé partout par une version d'avant : les fichiers de cet ordinateur, pas un serveur.
        let partout = [Retenu::LectureDehors, Retenu::LectureDossier(ailleurs())];
        assert!(matches!(decider(niveau, &photo, &partout), Decision::Demander(_)));
    }
    assert_eq!(decider(Niveau::ToutAutoriser, &photo, &[]), Decision::Accorde);
    // Nommé par vous : libre pour un modèle proche, au deuxième niveau seulement.
    assert_eq!(
        decider_vu(Niveau::Workspace, true, &photo, &[], true),
        Decision::Accorde
    );
    for (niveau, proche) in [(Niveau::ToujoursDemander, true), (Niveau::Workspace, false)] {
        assert!(matches!(
            decider_vu(niveau, proche, &photo, &[], true),
            Decision::Demander(_)
        ));
    }
    let ecrire = a(r"\\192.0.2.1\photos\a.jpg", ecriture(Lieu::Reseau));
    assert!(matches!(
        decider(Niveau::Workspace, &ecrire, &[]),
        Decision::Demander(_)
    ));
    assert!(debut.elapsed().as_secs() < 5, "le serveur a été joint");
}

/// Un crochet écrit dans `.git` partirait à la prochaine commande git de l'utilisateur.
#[test]
fn ecrire_ce_qui_se_lance_tout_seul_se_demande_malgre_tout_accord_plus_large() {
    let dans = |nom: &str| Demande {
        chemin: PathBuf::from(ailleurs()).join(".git").join(nom),
        detail: format!(".git/{nom}"),
        ..ecriture(Lieu::SeLance)
    };
    let crochet = dans("pre-commit");
    let larges = [
        Retenu::EcritureDedans,
        Retenu::EcritureDehors,
        Retenu::EcriturePartout,
        Retenu::EcritureDossier(ailleurs()),
        Retenu::EcritureDossier(crochet.chemin.parent().unwrap().to_string_lossy().into_owned()),
    ];
    for niveau in [Niveau::ToujoursDemander, Niveau::Workspace] {
        let Decision::Demander(question) = decider(niveau, &crochet, &larges) else {
            panic!("demandée");
        };
        assert_eq!(
            (question.raison, &question.retenu_par_autoriser),
            (Raison::SeLance, &None)
        );
        let vue = question.json("q", "write");
        assert_eq!((&vue["raison"], &vue["unique"]), (&json!("se-lance"), &json!(false)));
        // Retenu par une version d'avant pour ce fichier : pas pour ses voisins.
        let fichier = workspace::fichier_a_autoriser(&crochet.chemin);
        let retenu = [Retenu::EcritureDossier(fichier.to_string_lossy().into_owned())];
        assert_eq!(decider(niveau, &crochet, &retenu), Decision::Accorde);
        assert!(matches!(
            decider(niveau, &dans("config"), &retenu),
            Decision::Demander(_)
        ));
    }
    assert_eq!(decider(Niveau::ToutAutoriser, &crochet, &[]), Decision::Accorde);
}

#[test]
fn en_toujours_demander_ecrire_dans_le_workspace_se_demande_et_se_retient() {
    let Decision::Demander(question) = decider(Niveau::ToujoursDemander, &ecriture(Lieu::Dedans), &[]) else {
        panic!("demandée");
    };
    assert_eq!(question.raison, Raison::Niveau);
    assert_eq!(
        decider(
            Niveau::ToujoursDemander,
            &ecriture(Lieu::Dedans),
            &[Retenu::EcritureDedans]
        ),
        Decision::Accorde
    );
    // Écrire dans le Workspace retenu n'accorde pas d'écrire dehors.
    assert!(matches!(
        decider(
            Niveau::ToujoursDemander,
            &ecriture(Lieu::Dehors),
            &[Retenu::EcritureDedans]
        ),
        Decision::Demander(_)
    ));
}

/// Les conversations sans projet (Léo, 28/12) : « Autoriser » une fois valait pour tout l'ordinateur, pour toujours. Chaque
/// fichier hors des travaux se demande, et rien n'en est retenu ; les travaux sont `Dedans` (`workspace`).
#[test]
fn hors_des_travaux_ecrire_se_demande_fichier_par_fichier() {
    let demande = ecriture(Lieu::HorsDesTravaux);
    let avant = [Retenu::EcriturePartout, Retenu::EcritureDehors];
    for niveau in [Niveau::ToujoursDemander, Niveau::Workspace] {
        let Decision::Demander(question) = decider(niveau, &demande, &avant) else {
            panic!("demandée");
        };
        assert_eq!(
            (question.raison, &question.retenu_par_autoriser),
            (Raison::SansWorkspace, &None)
        );
        let json = question.json("q", "write");
        assert_eq!((&json["unique"], &json["lieu"]), (&json!(false), &json!("dehors")));
        assert_eq!(repondre(&question, Choix::Autoriser), (true, None));
    }
    // Un dossier nommé avant vaut encore.
    let nomme = [Retenu::EcritureDossier(ailleurs())];
    assert_eq!(decider(Niveau::Workspace, &demande, &nomme), Decision::Accorde);
}

/// Un projet qui a un nom et pas de dossier : une question, retenue pour le projet.
#[test]
fn sans_workspace_lire_ou_ecrire_se_demande_une_seule_fois_par_projet() {
    for (demande, niveau, retenu) in [
        (
            ecriture(Lieu::SansWorkspace),
            Niveau::Workspace,
            Retenu::EcriturePartout,
        ),
        (
            lecture(Lieu::SansWorkspace),
            Niveau::ToujoursDemander,
            Retenu::LecturePartout,
        ),
    ] {
        let Decision::Demander(question) = decider(niveau, &demande, &[]) else {
            panic!("demandée");
        };
        assert_eq!(question.raison, Raison::SansWorkspace);
        let json = question.json("q", "write");
        assert_eq!(
            (json["unique"].clone(), json["lieu"].clone()),
            (json!(true), json!("partout"))
        );
        assert_eq!(repondre(&question, Choix::Autoriser), (true, Some(retenu.clone())));
        assert_eq!(repondre(&question, Choix::Refuser), (false, None));
        assert_eq!(decider(niveau, &demande, &[retenu]), Decision::Accorde);
    }
}

#[test]
fn tout_autoriser_ne_demande_rien_meme_sans_rien_de_retenu() {
    for demande in [
        commande("rm -rf /", Lieu::Dehors),
        ecriture(Lieu::SansWorkspace),
        lecture(Lieu::SansWorkspace),
    ] {
        assert_eq!(decider(Niveau::ToutAutoriser, &demande, &[]), Decision::Accorde);
    }
}

#[test]
fn la_page_dit_oui_non_ou_de_regarder_de_nouveau_et_rien_d_autre() {
    assert_eq!(Choix::depuis("allow"), Some(Choix::Autoriser));
    assert_eq!(Choix::depuis("deny"), Some(Choix::Refuser));
    // Un dossier introuvable, à regarder de nouveau ; rien n'en est accordé.
    assert_eq!(Choix::depuis("retry"), Some(Choix::Revoir));
    // « Toujours » ne se propose plus : une page d'avant, encore ouverte, est refusée plutôt que mal comprise.
    assert_eq!(Choix::depuis("always"), None);
    assert_eq!(Choix::depuis("yes"), None);
}

fn page_web(adresse: &str) -> Demande {
    Demande {
        outil: "webfetch".into(),
        genre: Genre::Web,
        detail: adresse.into(),
        chemin: PathBuf::new(),
        lieu: Lieu::Dehors,
        lecture_seule: true,
        supprime: false,
        continue_: false,
        ecrit: None,
        deplacements: None,
        avec: Vec::new(),
        actions: Vec::new(),
    }
}

#[test]
fn une_page_vue_dans_la_conversation_se_lit_seule_dans_le_workspace_une_inventee_se_demande() {
    let page = page_web("https://www.docs.rs/reqwest/latest/reqwest/");
    // (Toujours demander, Dans le Workspace, Tout autoriser), l'adresse vue puis non vue.
    let demandee = |niveau, vue| matches!(decider_vu(niveau, true, &page, &[], vue), Decision::Demander(_));
    assert_eq!(NIVEAUX.map(|n| demandee(n, true)), [true, false, false]);
    assert_eq!(NIVEAUX.map(|n| demandee(n, false)), [true, true, false]);
    // Sans savoir, l'adresse est tenue pour non vue.
    assert!(matches!(decider(Niveau::Workspace, &page, &[]), Decision::Demander(_)));
}

#[test]
fn la_question_d_une_page_montre_le_site_et_un_site_retenu_vaut_pour_toutes_ses_pages() {
    let page = page_web("https://www.docs.rs/reqwest/latest/reqwest/?cle=1");
    let Decision::Demander(question) = decider_vu(Niveau::Workspace, true, &page, &[], false) else {
        panic!("une page inventée se demande");
    };
    assert_eq!(question.detail, "docs.rs");
    assert_eq!(question.raison, Raison::Adresse);
    let site = Retenu::Site("docs.rs".into());
    let json = question.json("q", "webfetch");
    assert_eq!(
        (json["genre"].clone(), json["raison"].clone(), json["detail"].clone()),
        (json!("web"), json!("adresse"), json!("docs.rs"))
    );
    assert_eq!(
        json["adresse"],
        json!("https://www.docs.rs/reqwest/latest/reqwest/?cle=1")
    );
    assert_eq!(repondre(&question, Choix::Autoriser), (true, None));
    // Le site retenu : toute page de ce site se lit seule, même à « Toujours demander » ; un autre site se demande.
    for niveau in NIVEAUX {
        assert_eq!(
            decider_vu(niveau, true, &page, std::slice::from_ref(&site), false),
            Decision::Accorde
        );
    }
    let autre = page_web("https://crates.io/");
    assert!(matches!(
        decider_vu(Niveau::Workspace, true, &autre, std::slice::from_ref(&site), false),
        Decision::Demander(_)
    ));
    // À « Toujours demander », la raison est le niveau.
    let Decision::Demander(question) = decider_vu(Niveau::ToujoursDemander, true, &autre, &[], true) else {
        panic!("toujours demander");
    };
    assert_eq!(
        (question.raison, question.detail.as_str()),
        (Raison::Niveau, "crates.io")
    );
    // Une autre question n'a pas d'adresse.
    assert_eq!(
        decider(Niveau::ToujoursDemander, &lecture(Lieu::Dehors), &[]),
        decider(Niveau::ToujoursDemander, &lecture(Lieu::Dehors), &[])
    );
    let Decision::Demander(lire) = decider(Niveau::ToujoursDemander, &lecture(Lieu::Dehors), &[]) else {
        panic!("lire dehors");
    };
    assert_eq!(lire.adresse, None);
    assert_eq!(lire.json("q", "read").get("adresse"), None);
}

#[test]
fn une_recherche_ne_se_demande_qu_a_toujours_demander_et_s_y_retient() {
    let recherche = Demande {
        outil: "websearch".into(),
        genre: Genre::Recherche,
        detail: "webview2 avif".into(),
        chemin: PathBuf::new(),
        lieu: Lieu::Dehors,
        lecture_seule: true,
        supprime: false,
        continue_: false,
        ecrit: None,
        deplacements: None,
        avec: Vec::new(),
        actions: Vec::new(),
    };
    let demandee = |niveau| matches!(decider(niveau, &recherche, &[]), Decision::Demander(_));
    assert_eq!(NIVEAUX.map(demandee), [true, false, false]);
    let Decision::Demander(question) = decider(Niveau::ToujoursDemander, &recherche, &[]) else {
        panic!("demandée");
    };
    assert_eq!(
        (question.raison, question.detail.as_str()),
        (Raison::Niveau, "webview2 avif")
    );
    assert_eq!(question.json("q", "websearch")["genre"], "recherche");
    assert_eq!(
        decider(Niveau::ToujoursDemander, &recherche, &[Retenu::Recherche]),
        Decision::Accorde
    );
}

#[test]
fn le_site_d_une_page_est_son_hote_sans_www() {
    assert_eq!(site("https://WWW.Exemple.test:8443/a?b#c"), "exemple.test");
    assert_eq!(site("http://docs.rs"), "docs.rs");
    assert_eq!(site(" pas une adresse "), "pas une adresse");
}

/// Une liste de déplacements : une seule question, et chacun de ses endroits doit être permis.
#[test]
fn une_liste_de_deplacements_n_est_permise_que_si_chaque_endroit_l_est() {
    let temp = tempfile::tempdir().expect("dossier");
    let ici = |nom: &str| {
        let dossier = temp.path().canonicalize().expect("réel").join(nom);
        std::fs::create_dir_all(&dossier).expect("dossier");
        let dit = dossier.to_string_lossy().into_owned();
        PathBuf::from(dit.strip_prefix(r"\\?\").unwrap_or(&dit))
    };
    let (a, b, travail) = (ici("a"), ici("b"), ici("travail"));
    let liste = |endroits: &[(&PathBuf, Lieu)]| Demande {
        outil: "move".into(),
        chemin: endroits[0].0.clone(),
        lieu: endroits[0].1,
        ecrit: Some(Box::new(Ecrit::entier("x → y"))),
        deplacements: Some(Box::new(Deplacements {
            endroits: endroits
                .iter()
                .map(|(chemin, lieu)| ((*chemin).clone(), *lieu))
                .collect(),
            total: 3,
            pris: 1,
            dossier: Some(temp.path().to_owned()),
            ..Deplacements::default()
        })),
        ..ecriture(Lieu::Dedans)
    };
    let question = |niveau, demande: &Demande, retenus: &[Retenu]| match decider(niveau, demande, retenus) {
        Decision::Accorde => None,
        Decision::Demander(question) => Some(question),
    };
    let ecrire_dans = |dossier: &Path| Retenu::EcritureDossier(dossier.to_string_lossy().into_owned());
    // Dans le Workspace seulement : comme une écriture.
    let dedans = liste(&[(&travail, Lieu::Dedans)]);
    assert_eq!(question(Niveau::Workspace, &dedans, &[]), None);
    let demandee = question(Niveau::ToujoursDemander, &dedans, &[]).expect("demandée");
    assert_eq!(demandee.raison, Raison::Niveau);
    let vue = demandee.json("q", "move");
    assert_eq!(vue["ecrit"], json!({"texte": "x → y", "reste": 0}));
    assert_eq!(
        vue["rangement"],
        json!({"total": 3, "dossiers": 0, "pris": 1, "absents": 0, "refuses": 0, "dossier": temp.path()})
    );
    // Un dossier accordé dehors ne vaut pas pour un autre.
    let deux = liste(&[(&a, Lieu::Dehors), (&b, Lieu::Dehors), (&travail, Lieu::Dedans)]);
    let demandee = question(Niveau::Workspace, &deux, &[]).expect("demandée");
    assert_eq!(demandee.raison, Raison::Dehors);
    assert!(question(Niveau::Workspace, &deux, &[ecrire_dans(&a)]).is_some());
    let les_deux = [ecrire_dans(&a), ecrire_dans(&b)];
    assert_eq!(question(Niveau::Workspace, &deux, &les_deux), None);
    // À « Toujours demander », le Workspace d'où les fichiers partent se demande aussi.
    let demandee = question(Niveau::ToujoursDemander, &deux, &les_deux).expect("demandée");
    assert_eq!(demandee.raison, Raison::Niveau);
    // Ce qui se lance tout seul, quel que soit le dossier accordé.
    let crochet = a.join(".git").join("hooks");
    let lance = liste(&[(&crochet, Lieu::SeLance), (&a, Lieu::Dehors)]);
    let demandee = question(Niveau::Workspace, &lance, &les_deux).expect("demandée");
    assert_eq!((demandee.raison, demandee.lieu), (Raison::SeLance, Lieu::SeLance));
    // Sans Workspace : une fois pour le projet, comme une écriture.
    let partout = liste(&[(&a, Lieu::SansWorkspace), (&b, Lieu::SansWorkspace)]);
    let demandee = question(Niveau::Workspace, &partout, &[]).expect("demandée");
    assert_eq!(demandee.retenu_par_autoriser, Some(Retenu::EcriturePartout));
    assert_eq!(question(Niveau::Workspace, &partout, &[Retenu::EcriturePartout]), None);
    assert_eq!(question(Niveau::ToutAutoriser, &lance, &[]), None);
    // Des factures rangées par année et par fournisseur, dans des dossiers qui n'existent pas encore : le leur suffit.
    let (edf, free) = (a.join("2026").join("EDF"), a.join("2026").join("Free"));
    let ranger = liste(&[(&edf, Lieu::Dehors), (&a, Lieu::Dehors), (&free, Lieu::Dehors)]);
    assert!(question(Niveau::Workspace, &ranger, &[]).is_some());
    assert_eq!(question(Niveau::Workspace, &ranger, &[ecrire_dans(&a)]), None);
}

/// Rien de ce qu'une extension dit d'elle-même n'y change quoi que ce soit, et aucun accord d'avant ne la couvre.
#[test]
fn une_action_d_extension_se_demande_sauf_quand_tout_est_autorise() {
    let demande = |se_dit_lecture| Demande {
        outil: "use_extension".into(),
        genre: Genre::Extension {
            appels: 2,
            se_dit_lecture,
        },
        detail: "agenda/create_event (+1)".into(),
        ecrit: Some(Box::new(Ecrit::entier("title : Un"))),
        avec: vec!["b".into()],
        ..lecture(Lieu::Dehors)
    };
    let retenus = [
        Retenu::LectureDehors,
        Retenu::EcritureDedans,
        Retenu::Recherche,
        Retenu::Conversations,
    ];
    for se_dit_lecture in [true, false] {
        for niveau in [Niveau::ToujoursDemander, Niveau::Workspace] {
            let Decision::Demander(question) = decider_vu(niveau, true, &demande(se_dit_lecture), &retenus, false)
            else {
                panic!("{niveau:?}");
            };
            assert_eq!(repondre(&question, Choix::Autoriser), (true, None));
            let json = question.json("id", "use_extension");
            assert_eq!(
                (&json["genre"], &json["titre"]),
                (&json!("extension"), &json!("Autoriser ces 2 actions ?"))
            );
            assert_eq!(
                json["pourquoi"].as_str().unwrap().contains("ne faire que lire"),
                se_dit_lecture
            );
        }
        assert_eq!(
            decider(Niveau::ToutAutoriser, &demande(se_dit_lecture), &[]),
            Decision::Accorde
        );
    }
}

#[test]
fn les_deux_crates_nomment_l_outil_des_extensions_pareil() {
    assert_eq!(
        axolithe_agent::transcription::EXTENSION,
        axolithe_outils::extensions::NOM
    );
}

/// Une lecture qui continue ce qui a été accepté dans cette réponse passe au niveau du milieu, jamais à « Toujours demander » ; la
/// première question le dit d'avance.
#[test]
fn une_lecture_d_extension_continue_au_niveau_du_milieu_seulement() {
    let demande = |se_dit_lecture| Demande {
        outil: "use_extension".into(),
        genre: Genre::Extension {
            appels: 1,
            se_dit_lecture,
        },
        ..lecture(Lieu::Dehors)
    };
    assert_eq!(
        decider_vu(Niveau::Workspace, true, &demande(true), &[], true),
        Decision::Accorde
    );
    assert!(matches!(
        decider_vu(Niveau::ToujoursDemander, true, &demande(true), &[], true),
        Decision::Demander(_)
    ));
    let continuera = |niveau, se_dit_lecture| match decider_vu(niveau, true, &demande(se_dit_lecture), &[], false) {
        Decision::Demander(question) => question.json("id", "use_extension")["pourquoi"]
            .as_str()
            .unwrap()
            .contains("jusqu’à la fin de cette réponse"),
        Decision::Accorde => panic!("{niveau:?}"),
    };
    assert!(continuera(Niveau::Workspace, true));
    assert!(!continuera(Niveau::Workspace, false) && !continuera(Niveau::ToujoursDemander, true));
}
