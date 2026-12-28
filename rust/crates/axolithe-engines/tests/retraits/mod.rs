//! Ce qu'un incident fait retirer à un modèle (un devineur, des places, une part de sa carte) revient ; ce qui n'est pas de
//! lui ne compte pas contre lui.

use std::sync::Mutex;

use super::places::{carte, lieu, poser};
use super::*;

pub fn essais() -> Vec<(&'static str, Futur)> {
    vec![
        ("une_marge_prise_un_jour_est_rendue", || {
            une_marge_prise_un_jour_est_rendue().boxed()
        }),
        ("les_reponses_d_une_creation_ne_retirent_pas_le_dflash", || {
            les_reponses_d_une_creation_ne_retirent_pas_le_dflash().boxed()
        }),
        ("ce_qu_une_version_d_avant_a_ecarte_se_rejuge", || {
            ce_qu_une_version_d_avant_a_ecarte_se_rejuge().boxed()
        }),
        ("une_reponse_a_cote_d_un_jeu_ne_compte_pas", || {
            une_reponse_a_cote_d_un_jeu_ne_compte_pas().boxed()
        }),
    ]
}

/// Un jeu ouvert un jour pendant l'ouverture a rempli la carte : la marge prise ce jour-là est rendue après deux ouvertures
/// calmes, même à un modèle qui remplit sa carte et n'a jamais de place à revendre.
async fn une_marge_prise_un_jour_est_rendue() {
    let lieu = Lieu::new("marge-rendue", json!({ "couches": 33 })).avec_fit_params();
    let reste = |marges: f64| {
        let libre = marges * 12_282.0 / 20.0;
        Some(EtatCarte {
            totale: 12_282.0 * MIO,
            libre: libre * MIO,
            prise: (12_282.0 - libre) * MIO,
        })
    };
    let mut marges = Vec::new();
    for libre in [0.1, 2.1, 2.1, 1.1] {
        let avant = constats(&lieu);
        let moteur = lieu.moteur_avec(reste(libre));
        moteur.demarrer(lieu.lancement_dense()).await.unwrap();
        pret(&moteur).await;
        attendre_vu("la carte regardée", || {
            let vus: Vec<Value> = constats(&lieu).iter().map(|constat| constat["marge"].clone()).collect();
            let d_avant: Vec<Value> = avant.iter().map(|constat| constat["marge"].clone()).collect();
            if vus != d_avant {
                Ok(())
            } else {
                Err(format!("{vus:?}"))
            }
        })
        .await;
        moteur.arreter().await;
        marges.push(lieu.lancements().pop().unwrap()["env"]["LLAMA_ARG_FIT_TARGET"].clone());
    }
    assert_eq!(marges, ["614", "1228", "1228", "614"]);
    plus_rien(&lieu);
}

/// Le modèle de ce lieu ouvert puis fermé, une fois ses réponses comptées, à côté d'une création ou non.
async fn ouvrir_le_dflash(lieu: &Lieu, mtp: Mtp, creation: bool) {
    let moteur = Moteur::new(Options {
        lire_carte: Arc::new(|_| Box::pin(async { carte_de(24576.0) })),
        lire_memoire: Arc::new(|| Memoire {
            totale: 32.0 * GIO,
            libre: 24.0 * GIO,
        }),
        constats: Arc::new(Constats::new(Some(lieu.dossier.join("moteur-constats.json")))),
        creation: Some(Arc::new(move || creation)),
        journaux: Some(lieu.dossier.join("journaux")),
        ..systeme()
    });
    let mut lancement = lieu.lancement_entier();
    lancement.options.mtp = mtp;
    moteur.demarrer(lancement).await.unwrap();
    pret(&moteur).await;
    vitesses_lues(&moteur).await;
    moteur.arreter().await;
}

/// Le chat reste ouvert pendant une image, et répond bien moins vite : ces réponses-là ne font pas retirer son DFLASH. Les
/// mêmes sans création le retirent, et il revient plus tard.
async fn les_reponses_d_une_creation_ne_retirent_pas_le_dflash() {
    let lieu = lieu_dflash("dflash-creation", 60.0, 2, &json!({}));
    ouvrir_le_dflash(&lieu, Mtp::Never, false).await;
    for creation in [true, true, false, false] {
        ouvrir_le_dflash(&lieu, Mtp::Auto, creation).await;
    }
    assert_eq!(lieu.devines(), [false, true, true, true, false]);
    for _ in 0..8 {
        ouvrir_le_dflash(&lieu, Mtp::Auto, false).await;
    }
    let devines = lieu.devines();
    assert!(
        devines[5..12].iter().all(|devine| !devine) && devines[12],
        "{devines:?}"
    );
    let journal = std::fs::read_to_string(lieu.dossier.join("journaux").join("moteur.log")).unwrap();
    let dit = "Deviner les mots suivants lui faisait perdre du temps : laissé de côté pendant 8 ouvertures";
    assert_eq!(journal.matches(dit).count(), 1, "{journal}");
    plus_rien(&lieu);
}

/// La 0.7.371 comptait les réponses écrites pendant une création, et ne rendait jamais ce qu'une chute retirait : ce qu'elle a
/// écarté sert de nouveau dès la première ouverture.
async fn ce_qu_une_version_d_avant_a_ecarte_se_rejuge() {
    for (nom, refus) in [("avant-lent", 0), ("avant-tombe", 2)] {
        let lieu = lieu_dflash(nom, 60.0, 2, &json!({}));
        ouvrir_le_dflash(&lieu, Mtp::Never, false).await;
        ouvrir_le_dflash(&lieu, Mtp::Auto, false).await;
        assert_eq!(lieu.devines(), [false, true], "{nom}");
        // Le fichier tel que cette version l'écrivait.
        let fichier = lieu.dossier.join("moteur-constats.json");
        let mut gardes: serde_json::Map<String, Value> =
            serde_json::from_slice(&std::fs::read(&fichier).unwrap()).unwrap();
        for constat in gardes.values_mut() {
            let constat = constat.as_object_mut().unwrap();
            for neuf in ["marge", "chute", "lenteur", "regle"] {
                constat.remove(neuf);
            }
            constat.insert("refus".into(), json!(refus));
        }
        let dflash = lieu.dossier.join("dflash-modele.gguf");
        let octets = std::fs::metadata(&dflash).unwrap().len();
        let pose = json!(["dflash", dflash, octets, lieu.moteur]);
        gardes.insert(pose.to_string(), json!({ "vu": 1, "refus": refus }));
        std::fs::write(&fichier, Value::from(gardes).to_string()).unwrap();
        ouvrir_le_dflash(&lieu, Mtp::Auto, false).await;
        assert_eq!(lieu.devines(), [false, true, true], "{nom}");
        plus_rien(&lieu);
    }
}

/// Un jeu prend 4 Gio de la carte une fois le modèle prêt : la réponse écrite à côté de lui ne dit rien de ce modèle. Le jeu
/// fermé, la suivante compte.
async fn une_reponse_a_cote_d_un_jeu_ne_compte_pas() {
    let lieu = lieu("places-jeu", &json!({}));
    let (reste, lues) = (Arc::new(Mutex::new(9000.0)), Arc::new(Mutex::new(0)));
    let moteur = Moteur::new(Options {
        lire_carte: Arc::new({
            let (reste, lues) = (reste.clone(), lues.clone());
            move |_| {
                *lues.lock().unwrap() += 1;
                let vue = carte(*reste.lock().unwrap());
                Box::pin(async move { vue })
            }
        }),
        constats: Arc::new(Constats::new(Some(lieu.dossier.join("moteur-constats.json")))),
        ..systeme()
    });
    let lectures = async |combien: usize| {
        attendre_vu("la carte lue", || {
            let lues = *lues.lock().unwrap();
            if lues >= combien { Ok(()) } else { Err(lues) }
        })
        .await;
    };
    moteur.demarrer(lieu.lancement_entier()).await.unwrap();
    pret(&moteur).await;
    lectures(3).await;
    for (jeu, lue) in [(4096.0, 4), (0.0, 5)] {
        *reste.lock().unwrap() = 9000.0 - jeu;
        poser(&moteur, "bonjour", 0).await.bytes().await.unwrap();
        lectures(lue).await;
    }
    let gardees = || -> usize {
        let constats = constats(&lieu);
        let gardees = constats.iter().filter_map(|constat| constat["reponses"].as_array());
        gardees.map(Vec::len).sum()
    };
    attendre_vu("la seconde gardée", || if gardees() > 0 { Ok(()) } else { Err("rien") }).await;
    assert_eq!(gardees(), 1, "{:?}", constats(&lieu));
    moteur.arreter().await;
    plus_rien(&lieu);
}
