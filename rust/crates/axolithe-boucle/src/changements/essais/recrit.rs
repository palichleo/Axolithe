//! Un texte récrit pendant une commande, que « Remettre » ferait partir, est annoncé (`recrits`), et part quand même.

use std::collections::HashMap;

use super::*;

/// Ce que « Remettre » la réponse « un » annonce récrit.
fn recrits(monde: &Monde) -> Vec<String> {
    let prevue = prevoir(&monde.carnet(), "un", Sens::Remettre).unwrap().unwrap();
    let recrits = prevue.prevision(Sens::Remettre)["recrits"].as_array().unwrap().clone();
    recrits
        .iter()
        .map(|recrit| recrit["nom"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn votre_texte_ecrit_pendant_une_commande_est_dit_recrit_remis_et_se_retablit() {
    let monde = Monde::new(&[("roman.txt", "vieux")]);
    monde.ecrire("un", "roman.txt", "le premier jet").await;
    monde.ecrire("un", "neuf.txt", "des notes").await;
    assert_eq!(recrits(&monde), Vec::<String>::new());
    monde.commande("un", |monde| {
        monde.mettre("roman.txt", "mon propre texte");
        monde.mettre("neuf.txt", "mes notes à moi");
    });
    let avec_vous = monde.tout();
    assert_eq!(recrits(&monde), ["roman.txt", "neuf.txt"]);
    assert_eq!(monde.laisses("un", Sens::Remettre), (2, vec![]));
    assert_eq!(monde.tout(), [("roman.txt".to_string(), "vieux".to_string())]);
    assert_eq!(monde.laisses("un", Sens::Retablir), (2, vec![]));
    assert_eq!(monde.tout(), avec_vous);
    // Toujours à dire avant de le remettre une autre fois.
    assert_eq!(recrits(&monde), ["roman.txt", "neuf.txt"]);
}

#[tokio::test]
async fn ni_la_mise_en_forme_ni_un_retour_en_arriere_ne_se_disent_recrits() {
    let monde = Monde::new(&[("a.rs", "fn vieux() {}")]);
    let ecrit = "use b::{B, A};\nfn neuf() { dire('oui') }";
    // (Deux écritures : les mots de chacune sont les siens.)
    monde.ecrire("un", "a.rs", "fn essai() {}").await;
    monde.ecrire("un", "a.rs", ecrit).await;
    // (Déplacé aussi, il reste montré même revenu à son contenu d'avant.)
    monde.deplacer("un", &[("a.rs", "b.rs")]).await;
    for (geste, contenu) in [
        ("mis en forme", "use b::{A, B};\n\nfn neuf() {\n    dire(\"oui\");\n}\n"),
        ("stash", "fn vieux() {}"),
        ("stash pop", "use b::{A, B};\n\nfn neuf() {\n    dire(\"oui\");\n}\n"),
        ("git checkout", "fn vieux() {}"),
    ] {
        monde.commande("un", |monde| monde.mettre("b.rs", contenu));
        assert_eq!(recrits(&monde), Vec::<String>::new(), "{geste}");
    }
    monde.commande("un", |monde| fs::remove_file(monde.a("b.rs")).unwrap());
    assert_eq!(recrits(&monde), Vec::<String>::new(), "effacé");
    // Refait par une autre commande, ce ne sont plus ses mots.
    monde.commande("un", |monde| monde.mettre("b.rs", "le résultat d'un programme"));
    assert_eq!(recrits(&monde), ["b.rs"]);
    assert_eq!(monde.laisses("un", Sens::Remettre), (1, vec![]));
    assert_eq!(monde.lire("a.rs").as_deref(), Some("fn vieux() {}"));
}

#[tokio::test]
async fn recrit_par_la_reponse_apres_une_commande_il_le_reste_et_l_original_revient() {
    let monde = Monde::new(&[("a.txt", "vieux")]);
    monde.ecrire("un", "a.txt", "modele").await;
    monde.commande("un", |monde| monde.mettre("a.txt", "modele corrigé par sed"));
    monde.ecrire("un", "a.txt", "modele, second essai").await;
    assert_eq!(recrits(&monde), ["a.txt"]);
    // Elle a pu reprendre vos mots : les siens d'à présent ne prouvent plus rien.
    monde.commande("un", |monde| monde.mettre("a.txt", "modele ; second essai"));
    assert_eq!(recrits(&monde), ["a.txt"]);
    assert_eq!(monde.laisses("un", Sens::Remettre), (1, vec![]));
    assert_eq!(monde.lire("a.txt").as_deref(), Some("vieux"));
}

#[tokio::test]
async fn sans_mots_a_comparer_le_contenu_entier_decide_et_sans_mots_ecrits_rien_n_est_dit() {
    // En UTF-16, des octets de ponctuation tombent au milieu des lettres : « РУС » et « ТЯФ » y auraient les mêmes mots.
    let utf16 = |texte: &str| -> Vec<u8> {
        [0xFF, 0xFE]
            .into_iter()
            .chain(texte.encode_utf16().flat_map(u16::to_le_bytes))
            .collect()
    };
    let monde = Monde::new(&[]);
    fs::write(monde.a("r.txt"), utf16("ОСТАВЬ")).unwrap();
    monde.faire("un", "read", json!({"path": "r.txt"})).await;
    monde
        .faire(
            "un",
            "edit",
            json!({"path": "r.txt", "oldString": "ОСТАВЬ", "newString": "ОН РУС"}),
        )
        .await;
    monde.commande("un", |monde| {
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(monde.a("r.txt"), utf16("ОН ТЯФ")).unwrap();
    });
    assert_eq!(recrits(&monde), ["r.txt"]);

    // Un journal d'avant : pas de mots, rien à en dire.
    let monde = Monde::new(&[("a.txt", "vieux")]);
    monde.ecrire("un", "a.txt", "modele").await;
    let journal = monde.historique().join(ICI).join("changements").join("journal.jsonl");
    let sans_mots: Vec<String> = fs::read_to_string(&journal)
        .unwrap()
        .lines()
        .map(|ligne| {
            let mut fiche: Value = serde_json::from_str(ligne).unwrap();
            oublier_les_mots(&mut fiche);
            fiche.to_string()
        })
        .collect();
    fs::write(&journal, sans_mots.join("\n") + "\n").unwrap();
    monde.commande("un", |monde| monde.mettre("a.txt", "autre chose"));
    assert_eq!(recrits(&monde), Vec::<String>::new());
    assert_eq!(monde.laisses("un", Sens::Remettre), (1, vec![]));
    assert_eq!(monde.lire("a.txt").as_deref(), Some("vieux"));
}

fn oublier_les_mots(valeur: &mut Value) {
    match valeur {
        Value::Object(champs) => {
            champs.remove("mots");
            champs.values_mut().for_each(oublier_les_mots);
        }
        Value::Array(valeurs) => valeurs.iter_mut().for_each(oublier_les_mots),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// `(raison, enPartie)` de ce que la remise laisse, seul.
fn laisse_en_partie(monde: &Monde) -> (String, bool) {
    let dit = monde.appliquer("un", Sens::Remettre).json();
    let [laisse] = dit["laisses"].as_array().unwrap().as_slice() else {
        panic!("{dit}")
    };
    (
        laisse["raison"].as_str().unwrap().to_string(),
        laisse["enPartie"].as_bool().unwrap(),
    )
}

#[tokio::test]
async fn revenu_en_partie_seul_un_texte_qui_s_en_va_est_annonce() {
    // Vous, entre deux écritures de la réponse puis pendant sa commande : la seconde se défait, pas la première.
    let monde = Monde::new(&[("roman.txt", "vieux")]);
    monde.ecrire("un", "roman.txt", "modele un").await;
    monde.mettre("roman.txt", "vous d'abord");
    monde.ecrire("un", "roman.txt", "modele deux").await;
    monde.commande("un", |monde| monde.mettre("roman.txt", "vous ensuite"));
    assert_eq!(recrits(&monde), ["roman.txt"]);
    assert_eq!(laisse_en_partie(&monde), ("change".to_string(), true));
    assert_eq!(monde.lire("roman.txt").as_deref(), Some("vous d'abord"));
    monde.laisses("un", Sens::Retablir);
    assert_eq!(monde.lire("roman.txt").as_deref(), Some("vous ensuite"));

    // Rangé puis écrit : son contenu revient, pas sa place, prise par un autre.
    let monde = Monde::new(&[("notes.txt", "vieux")]);
    monde.deplacer("un", &[("notes.txt", "docs/notes.txt")]).await;
    monde.ecrire("un", "docs/notes.txt", "modele").await;
    monde.commande("un", |monde| monde.mettre("docs/notes.txt", "vous pendant"));
    monde.mettre("notes.txt", "un autre");
    assert_eq!(recrits(&monde), ["notes.txt"]);
    assert_eq!(laisse_en_partie(&monde), ("place-prise".to_string(), true));
    assert_eq!(monde.lire("docs/notes.txt").as_deref(), Some("vieux"));

    // Récrit, changé par vous, puis rangé : il reprend sa place, et votre texte y reste.
    let monde = Monde::new(&[("notes.txt", "vieux")]);
    monde.ecrire("un", "notes.txt", "modele").await;
    monde.commande("un", |monde| monde.mettre("notes.txt", "genere"));
    monde.mettre("notes.txt", "vous après");
    monde.deplacer("un", &[("notes.txt", "docs/notes.txt")]).await;
    assert_eq!(recrits(&monde), Vec::<String>::new());
    assert_eq!(laisse_en_partie(&monde), ("change".to_string(), true));
    assert_eq!(monde.lire("notes.txt").as_deref(), Some("vous après"));

    // Récrit, puis changé par vous : rien ne bouge.
    let monde = Monde::new(&[("a.txt", "vieux")]);
    monde.ecrire("un", "a.txt", "modele").await;
    monde.commande("un", |monde| monde.mettre("a.txt", "genere"));
    monde.mettre("a.txt", "vous après");
    assert_eq!(recrits(&monde), Vec::<String>::new());
    assert_eq!(laisse_en_partie(&monde), ("change".to_string(), false));
}

/// Un tirage qui se rejoue (xorshift).
struct Sort(u64);

impl Sort {
    fn de(&mut self, choix: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from((self.0 >> 32) % choix as u64).unwrap()
    }
}

/// Des suites de gestes tirées au sort : la réponse écrit, ses commandes mettent en forme, effacent, reviennent en arrière,
/// récrivent ; et vous écrivez, pendant elles ou entre elles. Un texte à vous qui s'en va en remettant était dit récrit, et
/// « Rétablir » le rend.
#[tokio::test]
async fn au_hasard_aucun_texte_a_vous_ne_s_en_va_sans_etre_dit() {
    // (Un fichier qu'elle modifie, un qu'elle crée.)
    let noms = ["a.txt", "c.txt"];
    let mut partis = 0;
    for graine in 1..=24_u64 {
        let mut sort = Sort(graine.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let monde = Monde::new(&[("a.txt", "vieux a")]);
        let mut siens: HashMap<&str, String> = HashMap::new();
        let mut gestes = Vec::new();
        for pas in 0..6 {
            let nom = noms[sort.de(noms.len())];
            match sort.de(5) {
                0 => {
                    let texte = format!("modele{pas}");
                    gestes.push(format!("modèle {nom}={texte}"));
                    monde.ecrire("un", nom, &texte).await;
                    siens.insert(nom, texte);
                }
                1 => {
                    gestes.push(format!("vous {nom}"));
                    monde.mettre(nom, &format!("vous{pas} mot"));
                }
                geste => {
                    // (Une commande ne touche ici qu'à ce que la réponse a écrit : le reste n'est pas suivi.)
                    let Some(sien) = siens.get(nom) else { continue };
                    let ici = monde.lire(nom);
                    let contenu = match (geste, sort.de(3), ici) {
                        (2, 0, Some(ici)) => Some(format!("({ici});\n")),
                        (2, 1, _) => None,
                        (2, _, _) => Some(sien.clone()),
                        _ => Some(format!("vous{pas} mot")),
                    };
                    gestes.push(format!("commande {nom} -> {contenu:?}"));
                    monde.commande("un", |monde| match contenu {
                        Some(contenu) => monde.mettre(nom, &contenu),
                        None => _ = fs::remove_file(monde.a(nom)),
                    });
                }
            }
        }
        if monde.vue().is_empty() {
            continue;
        }
        let avant = monde.tout();
        let dits = recrits(&monde);
        monde.laisses("un", Sens::Remettre);
        let apres = monde.tout();
        let a_vous: Vec<_> = avant
            .iter()
            .filter(|fichier| fichier.1.contains("vous") && !apres.contains(fichier))
            .collect();
        for (nom, _) in &a_vous {
            assert!(dits.contains(nom), "graine {graine} : {nom} pas dit, {gestes:?}");
        }
        monde.laisses("un", Sens::Retablir);
        let retabli = monde.tout();
        for fichier in &a_vous {
            assert!(
                retabli.contains(fichier),
                "graine {graine} : {} pas rendu, {gestes:?}",
                fichier.0
            );
        }
        partis += a_vous.len();
    }
    // Le tirage passe bien par là.
    assert!(partis > 2, "{partis}");
}
