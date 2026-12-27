//! La conversion avec un moteur d'essai : l'original intact, rien à moitié, rien de remplacé, la place d'abord.

use std::sync::atomic::{AtomicUsize, Ordering};

use axolithe_core::disque::Place;
use axolithe_essais::attendre_que;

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
            passage: 0,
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

/// Comme le moteur : `<sortie>.part`, puis son nom.
fn ecrit(octets: usize) -> Arc<Convertisseur> {
    Arc::new(move |_, sortie, _| {
        Box::pin(async move {
            let part = avec_suffixe(&sortie, ".part");
            fs::write(&part, entier(octets)).unwrap();
            fs::rename(part, sortie).unwrap();
            Ok(())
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

#[tokio::test]
async fn ratee_au_second_fichier_le_premier_n_est_pas_pose_et_la_raison_est_dite() {
    for (dit, attendu) in [
        ("Ce fichier ne se convertit pas.", "Ce fichier ne se convertit pas."),
        (
            "Traceback (most recent call last): …",
            "b.gguf n’a pas pu être converti.",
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
    let tenir: Arc<Convertisseur> = Arc::new(|_, sortie, annulation| {
        Box::pin(async move {
            let mut ouvrir = fs::OpenOptions::new();
            ouvrir.write(true).create(true).truncate(true);
            #[cfg(windows)]
            std::os::windows::fs::OpenOptionsExt::share_mode(&mut ouvrir, 1);
            let tenu = ouvrir.open(passage(&sortie)).unwrap();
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
        passage: 40,
        ..monde.piece("m.gguf", 100)
    };
    let reste = passage(&en_cours(&piece.vers)[2]);
    conversions.commencer(vec![piece], 0).unwrap();
    while !reste.exists() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    conversions.arreter();
    conversions.attendre().await;
    assert_eq!(conversions.etat().state, EtatTache::Cancelled);
    assert_eq!(monde.fichiers(), ["m.gguf"]);
}

#[tokio::test]
async fn un_modele_de_chat_est_ecrit_par_un_autre_et_garde_sa_vitesse_a_part() {
    let monde = Monde::new();
    let vitesse = monde.chemin("vitesse.json");
    let conversions = monde.conversions(GRAND, sans_fin()).avec_vitesse(vitesse);
    let faire = |octets: Vec<u8>| -> Arc<Convertisseur> {
        Arc::new(move |_, sortie, _| {
            let octets = octets.clone();
            Box::pin(async move {
                tokio::time::sleep(Duration::from_millis(20)).await;
                fs::write(sortie, octets).map_err(Probleme::interne)
            })
        })
    };
    let piece = || Piece {
        de: monde.chemin("chat-BF16.gguf"),
        suite: Vec::new(),
        vers: monde.chemin("chat-8Go-128K.gguf"),
        octets: 60,
        passage: 0,
    };
    fs::write(piece().de, b"original").unwrap();
    // Un safetensors sous le nom d'un GGUF n'est jamais posé.
    conversions
        .commencer_un_chat(Sorte::Chat, vec![piece()], 0, faire(entier(100)))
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
        .commencer_un_chat(Sorte::Chat, vec![piece()], 0, faire(gguf))
        .unwrap();
    assert_eq!(dit.total, 60);
    conversions.attendre().await;
    assert_eq!(conversions.etat().state, EtatTache::Done, "{:?}", conversions.etat());
    assert!(conversions.vitesse_de(Sorte::Chat).unwrap() > 0.0 && conversions.vitesse().is_none());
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
