//! La conversion avec un moteur d'essai : l'original intact, rien à moitié, rien de remplacé, la place d'abord.

use std::sync::atomic::{AtomicUsize, Ordering};

use axolithe_core::disque::Place;
use axolithe_essais::attendre_que;

use super::restes::notes_de;
use super::*;

/// Un safetensors valide de `octets` octets de poids.
fn entier(octets: usize) -> Vec<u8> {
    let entete = format!(r#"{{"a.weight":{{"dtype":"I8","shape":[{octets}],"data_offsets":[0,{octets}]}}}}"#);
    let mut tout = (entete.len() as u64).to_le_bytes().to_vec();
    tout.extend(entete.as_bytes());
    tout.extend(vec![7u8; octets]);
    tout
}

struct Monde {
    dossier: tempfile::TempDir,
    dits: Arc<Mutex<Vec<Etat>>>,
}

impl Monde {
    fn new() -> Self {
        Monde {
            dossier: tempfile::tempdir().unwrap(),
            dits: Arc::default(),
        }
    }

    fn chemin(&self, nom: &str) -> PathBuf {
        self.dossier.path().join(nom)
    }

    fn piece(&self, nom: &str, octets: u64) -> Piece {
        let de = self.chemin(nom);
        fs::write(&de, format!("original {nom}")).unwrap();
        Piece {
            vers: cible(&de),
            de,
            suite: Vec::new(),
            octets,
            passage: None,
        }
    }

    fn conversions(&self, libre: u64, convertir: Arc<Convertisseur>) -> Conversions {
        let dits = self.dits.clone();
        let place = move |_: &Path| {
            Ok(Place {
                libre,
                totale: u64::MAX,
            })
        };
        Conversions::new(
            convertir,
            Arc::new(place),
            self.chemin("conversion.json"),
            move |etat| {
                dits.lock().unwrap().push(etat.clone());
            },
        )
    }

    /// Les fichiers du dossier, par leur nom.
    fn fichiers(&self) -> Vec<String> {
        let mut noms: Vec<String> = fs::read_dir(self.dossier.path())
            .unwrap()
            .map(|entree| entree.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        noms.sort();
        noms
    }
}

const GRAND: u64 = 1 << 50;
const VISEE: Visee = Visee {
    go: 8,
    contexte: 32_768,
    devine: true,
};

/// Comme le moteur : `<sortie>.part`, puis son nom.
fn ecrit(octets: usize) -> Arc<Convertisseur> {
    Arc::new(move |_, sortie, _| {
        Box::pin(async move {
            let part = avec_suffixe(&sortie, ".part");
            fs::write(&part, entier(octets)).unwrap();
            fs::rename(part, sortie).unwrap();
            Ok(None)
        })
    })
}

/// Commence à écrire, puis attend qu'on l'arrête, comme le moteur tué au milieu.
fn sans_fin() -> Arc<Convertisseur> {
    Arc::new(|_, sortie, annulation| {
        Box::pin(async move {
            fs::write(avec_suffixe(&sortie, ".part"), [1; 40]).unwrap();
            annulation.annulee().await;
            Err(Probleme::new(Code::OperationAnnulee))
        })
    })
}

#[tokio::test]
async fn un_modele_en_deux_fichiers_est_ecrit_a_cote_ses_originaux_intacts() {
    let m = Monde::new();
    let conversions = m.conversions(GRAND, ecrit(100));
    let pieces = vec![m.piece("haut-Q4_K.gguf", 100), m.piece("bas-Q4_K.gguf", 100)];
    let commencee = conversions.commencer(pieces, 0).unwrap();
    assert_eq!((commencee.state, commencee.total), (EtatTache::Running, 200));
    conversions.attendre().await;
    let finie = conversions.etat();
    assert_eq!(
        (finie.state, finie.written, finie.error.as_str()),
        (EtatTache::Done, 200, "")
    );
    assert_eq!(
        m.fichiers(),
        [
            "bas-Q4_K-int8.safetensors",
            "bas-Q4_K.gguf",
            "haut-Q4_K-int8.safetensors",
            "haut-Q4_K.gguf"
        ]
    );
    assert_eq!(
        fs::read(m.chemin("haut-Q4_K.gguf")).unwrap(),
        b"original haut-Q4_K.gguf"
    );
    assert_eq!(m.dits.lock().unwrap().last(), Some(&finie), "la fin est dite");
}

#[tokio::test]
async fn la_place_un_fichier_deja_la_et_une_seconde_conversion_se_disent_avant_d_ecrire() {
    let m = Monde::new();
    let piece = m.piece("a.gguf", 1000);
    let code = |c: &Conversions, reserve| c.commencer(vec![piece.clone()], reserve).unwrap_err().code;
    assert_eq!(code(&m.conversions(MARGE + 999, ecrit(1000)), 0), Code::ConversionPlace);
    // Un téléchargement en cours a encore à écrire sur ce disque.
    assert_eq!(
        code(&m.conversions(MARGE + 1000, ecrit(1000)), 1),
        Code::ConversionPlace
    );
    assert_eq!(m.fichiers(), ["a.gguf"]);

    let conversions = m.conversions(MARGE + 1000, sans_fin());
    assert_eq!(
        conversions.commencer(Vec::new(), 0).unwrap_err().code,
        Code::ConversionInutile
    );
    conversions.commencer(vec![piece.clone()], 0).unwrap();
    assert_eq!(code(&conversions, 0), Code::ConversionEnCours);
    conversions.arreter();
    conversions.attendre().await;

    fs::write(&piece.vers, b"celui de l'utilisateur").unwrap();
    assert_eq!(code(&conversions, 0), Code::ConversionDejaFaite);
    assert_eq!(fs::read(&piece.vers).unwrap(), b"celui de l'utilisateur");
}

#[tokio::test]
async fn arretee_elle_dit_ou_elle_en_etait_et_ne_laisse_rien() {
    let m = Monde::new();
    let conversions = m.conversions(GRAND, sans_fin());
    conversions.commencer(vec![m.piece("a.gguf", 100)], 0).unwrap();
    attendre_que("l'avancement, ce qui est écrit", async || {
        let ecrit = conversions.etat().written;
        if ecrit == 40 { Ok(()) } else { Err(ecrit) }
    })
    .await;
    conversions.arreter();
    conversions.attendre().await;
    assert_eq!(conversions.etat().state, EtatTache::Cancelled);
    assert_eq!(m.fichiers(), ["a.gguf"]);
}

/// Le pas où elle cessera d'apprendre va à qui l'écrit, reste dit à chaque pas, et ne vaut pas pour la suivante.
#[tokio::test]
async fn elle_apprend_jusqu_au_pas_que_l_utilisateur_veut() {
    let m = Monde::new();
    let conversions = m.conversions(GRAND, sans_fin());
    let mut jusqua = conversions.jusqua();
    let a = |step: u32| Apprentissage {
        step,
        most: 9,
        ..Apprentissage::default()
    };
    conversions.commencer(vec![m.piece("a.gguf", 100)], 0).unwrap();
    jusqua.mark_unchanged();
    conversions.apprendre_jusqu_a(Some(4));
    assert_eq!(conversions.etat().learning, None);
    assert!(!jusqua.has_changed().unwrap(), "elle n'apprend pas encore");
    conversions.apprend(a(1));
    conversions.apprendre_jusqu_a(Some(4));
    assert_eq!(*jusqua.borrow_and_update(), Some(4));
    conversions.apprend(a(2));
    let ou = conversions.etat().learning.unwrap();
    assert_eq!((ou.step, ou.until), (2, Some(4)));
    conversions.apprendre_jusqu_a(None);
    assert_eq!(*jusqua.borrow_and_update(), None);
    conversions.apprendre_jusqu_a(Some(0));
    conversions.arreter();
    conversions.attendre().await;
    conversions.commencer(vec![m.piece("b.gguf", 100)], 0).unwrap();
    assert_eq!((conversions.etat().learning, *jusqua.borrow()), (None, None));
    conversions.arreter();
    conversions.attendre().await;
}

#[tokio::test]
async fn ratee_a_son_second_fichier_l_autre_n_est_pas_pose_et_la_raison_est_dite() {
    for (dit, attendu) in [
        ("Ce fichier ne se convertit pas.", "Ce fichier ne se convertit pas."),
        (
            "Traceback (most recent call last): …",
            // (La première pièce s'écrit la dernière.)
            "a.gguf n’a pas pu être converti.",
        ),
    ] {
        let m = Monde::new();
        let fois = AtomicUsize::new(0);
        let bon = ecrit(100);
        let conversions = m.conversions(
            GRAND,
            Arc::new(move |source, sortie, annulation| {
                if fois.fetch_add(1, Ordering::SeqCst) == 0 {
                    return bon(source, sortie, annulation);
                }
                Box::pin(async move { Err(Probleme::new(Code::PythonDit).avec("message", dit)) })
            }),
        );
        let pieces = vec![m.piece("a.gguf", 100), m.piece("b.gguf", 100)];
        conversions.commencer(pieces, 0).unwrap();
        conversions.attendre().await;
        let etat = conversions.etat();
        assert_eq!((etat.state, etat.error.as_str()), (EtatTache::Error, attendu));
        assert_eq!(m.fichiers(), ["a.gguf", "b.gguf"]);
    }
}

#[tokio::test]
async fn un_fichier_trop_court_n_est_jamais_pose() {
    let m = Monde::new();
    let conversions = m.conversions(GRAND, ecrit(10));
    conversions.commencer(vec![m.piece("a.gguf", 5000)], 0).unwrap();
    conversions.attendre().await;
    assert_eq!(conversions.etat().state, EtatTache::Error);
    assert_eq!(m.fichiers(), ["a.gguf"]);
}

#[test]
fn axolithe_coupe_au_milieu_le_lancement_suivant_efface_ce_qu_elle_avait_commence() {
    let m = Monde::new();
    let piece = m.piece("a.gguf", 100);
    for chemin in en_cours(&piece.vers) {
        fs::write(chemin, b"commence").unwrap();
    }
    fs::write(m.chemin("autre.safetensors"), b"a lui").unwrap();
    fs::write(
        m.chemin("conversion.json"),
        serde_json::to_vec(&vec![&piece.vers]).unwrap(),
    )
    .unwrap();
    m.conversions(GRAND, ecrit(1)).nettoyer();
    assert_eq!(m.fichiers(), ["a.gguf", "autre.safetensors"]);
}

/// Ce que les cartes écrivaient quand Axolithe s'est fermé attend un lancement, pas deux ; une autre demande l'efface aussi.
#[tokio::test]
async fn une_version_des_cartes_attend_qu_on_la_redemande() {
    let m = Monde::new();
    let conversions = m.conversions(GRAND, ecrit(1));
    let (piece, autre) = (m.piece("a.gguf", 100), m.piece("b.gguf", 100));
    let [part, _, ici] = en_cours(&piece.vers);
    let [journal, entete] = notes_de(&part);
    let couper = || {
        for chemin in [&part, &journal, &entete, &ici] {
            fs::write(chemin, [1; 40]).unwrap();
        }
        noter(&m.chemin("conversion.json"), &a_noter(std::slice::from_ref(&piece))).unwrap();
    };
    couper();
    conversions.nettoyer();
    assert_eq!(commencee(&piece.vers), 40);
    conversions.nettoyer();
    assert_eq!(commencee(&piece.vers), 0);
    assert_eq!(m.fichiers(), ["a.gguf", "b.gguf"]);
    // Redemandée, elle reprend : la place et l'avancée comptent ce qui est déjà là.
    couper();
    conversions.nettoyer();
    let juste = m.conversions(MARGE + 60, ecrit(100));
    let reprise = juste.commencer_un_chat((Sorte::Cartes, VISEE), vec![piece.clone()], 0, (ecrit(100), None));
    assert_eq!(reprise.unwrap().written, 40);
    juste.attendre().await;
    assert_eq!((juste.etat().state, commencee(&piece.vers)), (EtatTache::Done, 0));
    fs::remove_file(&piece.vers).unwrap();
    // Une autre commence : elle s'efface. Sans les cartes, rien ne se reprend.
    for (sorte, demandee) in [(Sorte::Cartes, &autre), (Sorte::Chat, &piece)] {
        couper();
        conversions.nettoyer();
        let lancee = conversions.commencer_un_chat((sorte, VISEE), vec![demandee.clone()], 0, (ecrit(100), None));
        assert_eq!(lancee.unwrap().written, 0);
        assert_eq!(commencee(&piece.vers), 0);
        conversions.attendre().await;
        fs::remove_file(&demandee.vers).unwrap();
    }
    assert_eq!(m.fichiers(), ["a.gguf", "b.gguf"]);
}

/// Axolithe se ferme pendant qu'elle s'écrit : gardée si les cartes l'écrivent, effacée sinon ; et toujours quand l'utilisateur l'arrête.
#[tokio::test]
async fn axolithe_qui_se_ferme_garde_ce_que_les_cartes_ont_ecrit() {
    let journalise: Arc<Convertisseur> = Arc::new(|_, sortie, annulation| {
        Box::pin(async move {
            let part = avec_suffixe(&sortie, ".part");
            fs::write(&part, [1; 40]).unwrap();
            fs::write(&notes_de(&part)[0], "journal").unwrap();
            annulation.annulee().await;
            Err(Probleme::new(Code::OperationAnnulee))
        })
    });
    for (sorte, il_ferme, gardes) in [
        (Sorte::Cartes, true, 40),
        (Sorte::Chat, true, 0),
        (Sorte::Cartes, false, 0),
    ] {
        let m = Monde::new();
        let conversions = m.conversions(GRAND, journalise.clone());
        let piece = m.piece("a.gguf", 100);
        let vers = piece.vers.clone();
        conversions
            .commencer_un_chat((sorte, VISEE), vec![piece], 0, (journalise.clone(), None))
            .unwrap();
        attendre_que("le début de la version", async || match commencee(&vers) {
            0 => Err("rien"),
            ecrit => Ok(ecrit),
        })
        .await;
        if il_ferme {
            conversions.fermer().await;
        } else {
            conversions.arreter();
            conversions.attendre().await;
        }
        assert_eq!(conversions.etat().state, EtatTache::Cancelled);
        assert_eq!(commencee(&vers), gardes, "{sorte:?} {il_ferme}");
    }
}

#[tokio::test]
async fn la_vitesse_de_la_derniere_conversion_reussie_est_gardee_pour_la_suivante() {
    let m = Monde::new();
    let fichier = m.chemin("vitesse.json");
    let conversions = m.conversions(GRAND, ecrit(100)).avec_vitesse(fichier.clone());
    assert_eq!(conversions.vitesse(), None);
    conversions.commencer(vec![m.piece("a.gguf", 100)], 0).unwrap();
    conversions.attendre().await;
    assert!(conversions.vitesse().unwrap() > 0.0);
    // Relue au lancement suivant.
    assert!(m.conversions(GRAND, ecrit(1)).avec_vitesse(fichier).vitesse().is_some());
}

/// Le moteur arrêté tient encore un instant ce qu'il écrivait. Ailleurs que sous Windows, un fichier ouvert s'efface quand même.
#[tokio::test]
async fn un_fichier_encore_tenu_par_le_moteur_arrete_part_aussi() {
    let monde = Monde::new();
    let passage = Passage {
        octets: 40,
        ailleurs: None,
    };
    let reste = passage.chemin(&monde.chemin("m-int8.safetensors"));
    let tenu_ici = reste.clone();
    let tenir: Arc<Convertisseur> = Arc::new(move |_, _, annulation| {
        let ici = tenu_ici.clone();
        Box::pin(async move {
            let mut ouvrir = fs::OpenOptions::new();
            ouvrir.write(true).create(true).truncate(true);
            #[cfg(windows)]
            std::os::windows::fs::OpenOptionsExt::share_mode(&mut ouvrir, 1);
            let tenu = ouvrir.open(ici).unwrap();
            annulation.annulee().await;
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(1_200)).await;
                drop(tenu);
            });
            Err(Probleme::new(Code::OperationAnnulee))
        })
    });
    let conversions = monde.conversions(GRAND, tenir);
    let piece = Piece {
        passage: Some(passage),
        ..monde.piece("m.gguf", 100)
    };
    conversions.commencer(vec![piece], 0).unwrap();
    while !reste.exists() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    conversions.arreter();
    conversions.attendre().await;
    assert_eq!(conversions.etat().state, EtatTache::Cancelled);
    assert_eq!(monde.fichiers(), ["m.gguf"]);
}

/// Le disque de la version n'a pas la place des deux fichiers : celui de passage s'écrit sur un autre, et n'y reste jamais.
#[tokio::test]
async fn ce_qui_passe_s_ecrit_ailleurs_quand_la_place_manque_ici() {
    let monde = Monde::new();
    let ailleurs = monde.chemin("autre disque");
    fs::create_dir_all(&ailleurs).unwrap();
    let piece = |ailleurs: Option<PathBuf>| Piece {
        passage: Some(Passage {
            octets: 1_000_000,
            ailleurs,
        }),
        ..monde.piece("m.gguf", 100)
    };
    let chemin = piece(Some(ailleurs.clone())).en_cours()[1].clone();
    assert_eq!(chemin, ailleurs.join("m-int8.safetensors.conversion.passage"));
    let ici = chemin.clone();
    let ecrire: Arc<Convertisseur> = Arc::new(move |_, sortie, _| {
        fs::write(&ici, b"seize bits").unwrap();
        Box::pin(async move { fs::write(sortie, entier(100)).map(|()| None).map_err(Probleme::interne) })
    });
    let conversions = monde.conversions(MARGE + 1_000, ecrire);
    let refus = conversions.commencer(vec![piece(None)], 0).unwrap_err();
    assert_eq!(refus.code, Code::ConversionPlace);
    conversions.commencer(vec![piece(Some(ailleurs.clone()))], 0).unwrap();
    conversions.attendre().await;
    assert_eq!(conversions.etat().state, EtatTache::Done);
    assert!(!chemin.exists());
    // Axolithe coupé au milieu : le lancement suivant l'efface là où il est, et jamais la version.
    let vers = piece(None).vers;
    fs::write(&chemin, b"coupe").unwrap();
    let note = serde_json::to_vec(&a_noter(&[piece(Some(ailleurs))])).unwrap();
    fs::write(monde.chemin("conversion.json"), note).unwrap();
    conversions.nettoyer();
    assert!(!chemin.exists() && vers.exists());
}

#[tokio::test]
async fn un_modele_de_chat_est_ecrit_par_un_autre_et_garde_sa_vitesse_a_part() {
    let monde = Monde::new();
    let vitesse = monde.chemin("vitesse.json");
    let conversions = monde.conversions(GRAND, sans_fin()).avec_vitesse(vitesse);
    // Son nom ne se sait qu'une fois le fichier écrit.
    let nomme = monde.chemin("chat-8.8GB.gguf");
    let faire = |octets: Vec<u8>| -> Arc<Convertisseur> {
        let nomme = nomme.clone();
        Arc::new(move |_, sortie, _| {
            let (octets, nomme) = (octets.clone(), nomme.clone());
            Box::pin(async move {
                tokio::time::sleep(Duration::from_millis(20)).await;
                fs::write(sortie, octets).map_err(Probleme::interne)?;
                Ok(Some(nomme))
            })
        })
    };
    let piece = || Piece {
        de: monde.chemin("chat-BF16.gguf"),
        suite: Vec::new(),
        vers: monde.chemin("chat-8Go-128K.gguf"),
        octets: 60,
        passage: None,
    };
    fs::write(piece().de, b"original").unwrap();
    // Un safetensors sous le nom d'un GGUF n'est jamais posé.
    conversions
        .commencer_un_chat((Sorte::Chat, VISEE), vec![piece()], 0, (faire(entier(100)), None))
        .unwrap();
    conversions.attendre().await;
    assert_eq!(
        (conversions.etat().state, piece().vers.exists()),
        (EtatTache::Error, false)
    );
    let tenseur = ("token_embd.weight".to_string(), vec![4], 0, 0);
    let mut gguf = crate::gguf::lecteur::fabrique::gguf(3, &[], &[tenseur]);
    gguf.resize(gguf.len() + 64, 0);
    let dit = conversions
        .commencer_un_chat((Sorte::Chat, VISEE), vec![piece()], 0, (faire(gguf), None))
        .unwrap();
    assert_eq!(dit.total, 60);
    conversions.attendre().await;
    assert_eq!(conversions.etat().state, EtatTache::Done, "{:?}", conversions.etat());
    let pose = conversions.etat().target.map(PathBuf::from);
    assert_eq!(
        (pose.as_ref(), nomme.is_file(), piece().vers.exists()),
        (Some(&nomme), true, false)
    );
    assert!(conversions.vitesse_de(Sorte::Chat).unwrap() > 0.0 && conversions.vitesse().is_none());
}

/// Le disque d'une version commencée est débranché : ce qui en est écrit s'effacera quand il reviendra, si personne ne l'a redemandée.
#[tokio::test]
async fn ce_qui_est_sur_un_disque_debranche_ne_s_oublie_pas() {
    let monde = Monde::new();
    let conversions = monde.conversions(GRAND, ecrit(100));
    let disque = monde.chemin("amovible");
    let vers = disque.join("m-8Go-128K.gguf");
    let part = en_cours(&vers)[0].clone();
    noter(&monde.chemin("conversion.json"), &[vers]).unwrap();
    // Des lancements passent, une autre conversion aussi.
    conversions.nettoyer();
    conversions.commencer(vec![monde.piece("autre.gguf", 100)], 0).unwrap();
    conversions.attendre().await;
    conversions.nettoyer();
    fs::create_dir(&disque).unwrap();
    fs::write(&part, b"des dizaines de gigaoctets").unwrap();
    conversions.nettoyer();
    assert!(!part.exists());
}

/// Un reste que tient encore un autre programme au lancement ne s'oublie pas parce qu'une conversion passe entre-temps.
#[cfg(windows)]
#[tokio::test]
async fn un_reste_qui_resiste_attend_d_etre_efface() {
    use std::os::windows::fs::OpenOptionsExt;
    let monde = Monde::new();
    let conversions = monde.conversions(GRAND, ecrit(100));
    let vers = monde.chemin("m-8Go-128K.gguf");
    let part = en_cours(&vers)[0].clone();
    fs::write(&part, b"gros").unwrap();
    noter(&monde.chemin("conversion.json"), &[vers]).unwrap();
    let tenu = fs::File::options().read(true).share_mode(1).open(&part).unwrap();
    conversions.nettoyer();
    conversions.commencer(vec![monde.piece("autre.gguf", 100)], 0).unwrap();
    conversions.attendre().await;
    assert!(part.exists());
    drop(tenu);
    conversions.nettoyer();
    assert!(!part.exists() && !monde.chemin("conversion.json").exists());
}

/// Un original en plusieurs morceaux part entier, ou pas du tout : l'un d'eux tenu par un autre programme, tous restent, et c'est dit.
#[cfg(windows)]
#[test]
fn un_original_en_morceaux_ne_part_jamais_a_moitie() {
    use std::os::windows::fs::OpenOptionsExt;
    let monde = Monde::new();
    let morceaux = [1, 2, 3].map(|rang| monde.chemin(&format!("m-0000{rang}-of-00003.gguf")));
    for morceau in &morceaux {
        fs::write(morceau, [1; 50]).unwrap();
    }
    let tenu = fs::File::options().read(true).share_mode(1).open(&morceaux[1]).unwrap();
    let refus = effacer_tous(&morceaux).unwrap_err();
    assert_eq!(refus.code, Code::ModeleFichierOuvert);
    assert!(refus.texte().contains("m-00002-of-00003.gguf"), "{}", refus.texte());
    assert!(morceaux.iter().all(|morceau| morceau.is_file()));
    drop(tenu);
    assert_eq!(effacer_tous(&morceaux).unwrap(), 150);
    assert!(!morceaux.iter().any(|morceau| morceau.exists()));
}

#[test]
fn supprimer_un_original_converti_rend_sa_place_et_rien_d_autre() {
    let dossier = tempfile::tempdir().unwrap();
    let (original, converti) = (
        dossier.path().join("a.safetensors"),
        dossier.path().join("a-int8.safetensors"),
    );
    fs::write(&original, [1; 300]).unwrap();
    // Pas encore converti : il est tout ce qu'on a.
    assert_eq!(
        effacer_originaux(std::slice::from_ref(&original)).unwrap_err().code,
        Code::ConversionOriginalGarde
    );
    // Un fichier de ce nom, sans rien qui dise d'où il vient, ne prouve rien.
    fs::write(&converti, [2; 100]).unwrap();
    assert_eq!(
        effacer_originaux(std::slice::from_ref(&original)).unwrap_err().code,
        Code::ConversionPasSaVersion
    );
    let faire = |preuve: Option<String>| {
        let mut dit = serde_json::json!({ "converted_from": "a.safetensors" });
        if let Some(preuve) = preuve {
            dit["converted_print"] = preuve.into();
        }
        let entete = serde_json::json!({
            "__metadata__": dit,
            "x": { "dtype": "I8", "shape": [4], "data_offsets": [0, 4] },
        });
        let entete = entete.to_string();
        let version = [&(entete.len() as u64).to_le_bytes()[..], entete.as_bytes(), &[1; 4]].concat();
        fs::write(&converti, version).unwrap();
    };
    let siens = std::slice::from_ref(&original);
    let reste = |cas: &str| {
        let refus = effacer_originaux(siens).unwrap_err();
        assert_eq!(refus.code, Code::ConversionPasSaVersion, "{cas}");
        assert!(original.exists(), "{cas}");
        refus.texte()
    };
    // Celui de la 0.7.370 : il ne dit que le nom de son original.
    faire(None);
    assert_eq!(
        reste("sans empreinte"),
        "a.safetensors reste : rien ne prouve que a-int8.safetensors vient de lui, tel qu’il est aujourd’hui. Effacez a-int8.safetensors et reconvertissez-le, ou effacez a.safetensors vous-même."
    );
    // Son empreinte seule ne suffit pas : elle est lue par morceaux.
    faire(Some(origine::empreinte(siens).unwrap()));
    reste("l'empreinte seule");
    // Remplacé depuis, à l'octet près le même pour l'empreinte : plus récent, puis plus ancien.
    faire(Some(origine::preuve(siens).unwrap()));
    let dater = |date: std::time::SystemTime| {
        let ouvert = fs::File::options().write(true).open(&original).unwrap();
        ouvert.set_modified(date).unwrap();
    };
    let sienne = fs::metadata(&original).unwrap().modified().unwrap();
    for (cas, date) in [
        ("plus récent", sienne + Duration::from_secs(3)),
        ("plus ancien", sienne - Duration::from_secs(3_000)),
    ] {
        dater(date);
        reste(cas);
    }
    dater(sienne);
    // Ses octets ont un autre nom ailleurs : l'effacer ne rendrait rien.
    let autre = dossier.path().join("ailleurs.safetensors");
    fs::hard_link(&original, &autre).unwrap();
    assert_eq!(
        effacer_originaux(std::slice::from_ref(&original)).unwrap_err().code,
        Code::ConversionOriginalGarde
    );
    fs::remove_file(&autre).unwrap();
    assert_eq!(effacer_originaux(std::slice::from_ref(&original)).unwrap(), 300);
    assert!(!original.exists() && converti.exists());
}

/// Une version a son nom dès qu'elle est écrite ; elle apprend ensuite. Arrêtée là, elle reste. Et elle apprend encore, quand on veut.
#[tokio::test]
async fn une_version_a_son_nom_avant_d_apprendre_et_apprend_encore_quand_on_veut() {
    let monde = Monde::new();
    let conversions = monde.conversions(GRAND, ecrit(100));
    let mut gguf = crate::gguf::lecteur::fabrique::gguf(3, &[], &[("token_embd.weight".to_string(), vec![4], 0, 0)]);
    gguf.resize(gguf.len() + 64, 0);
    let ecrire: Arc<Convertisseur> = Arc::new(move |_, sortie, _| {
        let gguf = gguf.clone();
        Box::pin(async move {
            fs::write(sortie, gguf).map_err(Probleme::interne)?;
            Ok(None)
        })
    });
    let piece = Piece {
        de: monde.chemin("chat-BF16.gguf"),
        suite: Vec::new(),
        vers: monde.chemin("chat-8Go-128K.gguf"),
        octets: 60,
        passage: None,
    };
    fs::write(&piece.de, b"original").unwrap();
    // Une leçon qui ne finit que quand on l'arrête.
    let lecons = Arc::new(Mutex::new(Vec::new()));
    let suite: Arc<Suite> = {
        let lecons = lecons.clone();
        Arc::new(move |version: PathBuf, annulation: Annulation| {
            let lecons = lecons.clone();
            Box::pin(async move {
                lecons.lock().unwrap().push((version.is_file(), version));
                annulation.annulee().await;
            })
        })
    };
    let commencee = |rang: usize| {
        let (lecons, version) = (lecons.clone(), piece.vers.clone());
        async move {
            attendre_que("la leçon commence", async || {
                let vues = lecons.lock().unwrap().len();
                if vues == rang { Ok(()) } else { Err(vues) }
            })
            .await;
            assert_eq!(lecons.lock().unwrap()[rang - 1], (true, version));
        }
    };
    conversions
        .commencer_un_chat(
            (Sorte::Cartes, VISEE),
            vec![piece.clone()],
            0,
            (ecrire, Some(suite.clone())),
        )
        .unwrap();
    commencee(1).await;
    let etat = conversions.etat();
    assert_eq!((etat.state, etat.written), (EtatTache::Running, etat.total));
    conversions.arreter();
    conversions.attendre().await;
    assert_eq!(conversions.etat().state, EtatTache::Done);
    let encore = || {
        let siens = (piece.de.as_path(), piece.vers.as_path());
        conversions.faire_apprendre(siens, VISEE, (suite.clone(), "elle se prépare".to_string()))
    };
    let dit = encore().unwrap();
    assert_eq!(
        (dit.state, dit.why.as_deref()),
        (EtatTache::Running, Some("elle se prépare"))
    );
    assert_eq!(
        (dit.go, dit.context, dit.target),
        (Some(VISEE.go), Some(VISEE.contexte), etat.target)
    );
    commencee(2).await;
    assert_eq!(encore().unwrap_err().code, Code::ConversionEnCours);
    conversions.fermer().await;
    let fini = conversions.etat();
    assert_eq!(
        (fini.state, fini.why, piece.vers.is_file()),
        (EtatTache::Done, None, true)
    );
}
