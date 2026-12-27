//! Visual C++ avec un faux fichier, un faux serveur et un faux Windows : rien n'est installé, rien n'est demandé. La
//! vérification de signature, elle, est la vraie (elle ne fait que lire).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;

const FAUX: &[u8] = b"un faux vc_redist";

/// Un faux Windows : `code`, ce que rend l'installation ; `pose` : elle y met les bibliothèques.
struct Faux {
    manque: AtomicBool,
    signataire: Option<&'static str>,
    code: i32,
    pose: bool,
    lances: AtomicUsize,
    /// La version de celui qui est là, puis de celui que l'installation met.
    version: Mutex<Option<Version>>,
    apportee: Version,
    /// Ce qui a été lancé, lu au moment de le lancer.
    lu: Mutex<Vec<u8>>,
}

fn faux(code: i32, pose: bool) -> Arc<Faux> {
    Arc::new(Faux {
        manque: AtomicBool::new(true),
        signataire: Some("Microsoft Corporation"),
        code,
        pose,
        lances: AtomicUsize::new(0),
        version: Mutex::default(),
        apportee: (14, 51),
        lu: Mutex::default(),
    })
}

impl Poste for Arc<Faux> {
    fn manque(&self) -> bool {
        self.manque.load(Ordering::SeqCst)
    }

    fn version(&self) -> Option<Version> {
        *self.version.lock().unwrap()
    }

    fn signataire(&self, _fichier: &Path) -> BoxFuture<'static, Option<String>> {
        let nom = self.signataire.map(String::from);
        Box::pin(async move { nom })
    }

    fn poser(&self, fichier: &Path) -> BoxFuture<'static, Option<i32>> {
        let (moi, fichier) = (self.clone(), fichier.to_path_buf());
        Box::pin(async move {
            moi.lances.fetch_add(1, Ordering::SeqCst);
            *moi.lu.lock().unwrap() = std::fs::read(fichier).unwrap();
            // Le temps qu'une autre demande arrive pendant que Windows attend une réponse.
            tokio::time::sleep(Duration::from_millis(200)).await;
            if moi.pose {
                moi.manque.store(false, Ordering::SeqCst);
                *moi.version.lock().unwrap() = Some(moi.apportee);
            }
            Some(moi.code)
        })
    }
}

/// L'adresse permanente et sa redirection, comme chez Microsoft ; rend les chemins demandés.
async fn serveur() -> (String, Arc<Mutex<Vec<String>>>) {
    let ecoute = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let adresse = format!("http://{}", ecoute.local_addr().unwrap());
    let demandes: Arc<Mutex<Vec<String>>> = Arc::default();
    let (base, vues) = (adresse.clone(), demandes.clone());
    tokio::spawn(async move {
        while let Ok((mut flux, _)) = ecoute.accept().await {
            let (base, vues) = (base.clone(), vues.clone());
            tokio::spawn(async move {
                let mut lu = Vec::new();
                let mut tampon = [0u8; 4096];
                while !lu.windows(4).any(|f| f == b"\r\n\r\n") {
                    let Ok(n @ 1..) = flux.read(&mut tampon).await else {
                        return;
                    };
                    lu.extend_from_slice(&tampon[..n]);
                }
                let texte = String::from_utf8_lossy(&lu);
                let chemin = texte.split_whitespace().nth(1).unwrap_or_default().to_string();
                vues.lock().unwrap().push(chemin.clone());
                let (entete, corps) = if chemin == "/permanente" {
                    (
                        format!("302 X\r\nLocation: {base}/fichier\r\nContent-Length: 0"),
                        &b""[..],
                    )
                } else {
                    (format!("200 X\r\nContent-Length: {}", FAUX.len()), FAUX)
                };
                let _ = flux
                    .write_all(format!("HTTP/1.1 {entete}\r\nConnection: close\r\n\r\n").as_bytes())
                    .await;
                let _ = flux.write_all(corps).await;
            });
        }
    });
    (format!("{adresse}/permanente"), demandes)
}

struct Banc {
    visual_cpp: VisualCpp,
    demandes: Arc<Mutex<Vec<String>>>,
    dossier: PathBuf,
    _ici: tempfile::TempDir,
}

async fn banc(poste: &Arc<Faux>) -> Banc {
    let ici = tempfile::tempdir().unwrap();
    let (adresse, demandes) = serveur().await;
    let dossier = ici.path().join("attente");
    Banc {
        visual_cpp: VisualCpp::new(adresse, dossier.clone(), Arc::new(poste.clone())),
        demandes,
        dossier,
        _ici: ici,
    }
}

async fn assurer(visual_cpp: &VisualCpp) -> (Result<(), Probleme>, Vec<Pas>) {
    let pas: Mutex<Vec<Pas>> = Mutex::default();
    let dire = |un: Pas| pas.lock().unwrap().push(un);
    let fait = visual_cpp.assurer(&Annulation::new(), &dire).await;
    (fait, pas.into_inner().unwrap())
}

#[tokio::test]
async fn absent_il_est_telecharge_verifie_pose_puis_le_fichier_part() {
    let poste = faux(0, true);
    let banc = banc(&poste).await;
    let (fait, pas) = assurer(&banc.visual_cpp).await;
    fait.unwrap();
    assert_eq!(*poste.lu.lock().unwrap(), FAUX);
    assert_eq!(poste.lances.load(Ordering::SeqCst), 1);
    assert_eq!(*banc.demandes.lock().unwrap(), ["/permanente", "/fichier"]);
    assert!(!banc.dossier.exists(), "rien ne reste sur le disque");
    let entier = Pas::Telechargement {
        recus: FAUX.len() as u64,
        total: FAUX.len() as u64,
    };
    assert!(pas.contains(&entier) && pas.last() == Some(&Pas::Accord), "{pas:?}");
    // Là, il ne demande plus rien.
    assurer(&banc.visual_cpp).await.0.unwrap();
    assert_eq!(poste.lances.load(Ordering::SeqCst), 1);
    assert_eq!(banc.demandes.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn deja_la_rien_n_est_telecharge_et_deja_plus_recent_est_un_succes() {
    let poste = faux(0, true);
    poste.manque.store(false, Ordering::SeqCst);
    let un = banc(&poste).await;
    let (fait, pas) = assurer(&un.visual_cpp).await;
    fait.unwrap();
    assert!(pas.is_empty() && un.demandes.lock().unwrap().is_empty());
    // Posé entre-temps par un autre : Microsoft répond « une version est déjà là » (1638), et tout y est.
    let poste = faux(1638, true);
    assurer(&banc(&poste).await.visual_cpp).await.0.unwrap();
}

#[tokio::test]
async fn un_redemarrage_demande_n_est_dit_que_s_il_manque_encore() {
    for code in [3010, 1641] {
        let reste = faux(code, false);
        let refus = assurer(&banc(&reste).await.visual_cpp).await.0.unwrap_err();
        assert_eq!(refus.code, Code::VisualCppARedemarrer, "{code}");
        let pose = faux(code, true);
        assurer(&banc(&pose).await.visual_cpp).await.0.unwrap();
    }
}

#[tokio::test]
async fn refuse_il_le_dit_et_la_fois_suivante_redemande() {
    let poste = faux(1602, false);
    let banc = banc(&poste).await;
    let refus = assurer(&banc.visual_cpp).await.0.unwrap_err();
    assert_eq!(
        refus.texte(),
        "Visual C++ n’a pas pu être installé. Acceptez la demande de Windows, puis réessayez."
    );
    assert!(!banc.dossier.exists());
    assurer(&banc.visual_cpp).await.0.unwrap_err();
    assert_eq!(poste.lances.load(Ordering::SeqCst), 2);
}

/// Deux moteurs qui en ont besoin en même temps (le chat et la création) : une seule demande de Windows.
#[tokio::test]
async fn deux_demandes_a_la_fois_ne_font_qu_une_demande_de_windows() {
    for pose in [false, true] {
        let poste = faux(if pose { 0 } else { 1602 }, pose);
        let banc = banc(&poste).await;
        let autre = banc.visual_cpp.clone();
        let (un, deux) = tokio::join!(assurer(&banc.visual_cpp), assurer(&autre));
        assert_eq!((un.0.is_ok(), deux.0.is_ok()), (pose, pose));
        assert_eq!(poste.lances.load(Ordering::SeqCst), 1);
    }
}

#[tokio::test]
async fn hors_ligne_rien_n_est_lance() {
    let poste = faux(0, true);
    let ici = tempfile::tempdir().unwrap();
    let muet = axolithe_essais::PortMuet::new().unwrap();
    let adresse = format!("http://127.0.0.1:{}/permanente", muet.port());
    let visual_cpp = VisualCpp::new(adresse, ici.path().join("attente"), Arc::new(poste.clone()));
    let refus = assurer(&visual_cpp).await.0.unwrap_err();
    assert_eq!(
        refus.texte(),
        "Visual C++, dont le moteur a besoin, n’a pas pu être téléchargé. Vérifiez votre connexion, puis réessayez."
    );
    assert_eq!(poste.lances.load(Ordering::SeqCst), 0);
    // Qui ne demande rien dit la même cause.
    let dit = assurer(&visual_cpp.sans_demander()).await.0.unwrap_err();
    assert_eq!(dit.code, Code::VisualCppNonTelecharge);
}

#[tokio::test]
async fn une_signature_qui_n_est_pas_celle_de_microsoft_n_est_jamais_lancee() {
    for signataire in [None, Some("Microsoft Corporatlon"), Some("Microsoft Windows")] {
        let mut poste = faux(0, true);
        Arc::get_mut(&mut poste).unwrap().signataire = signataire;
        let banc = banc(&poste).await;
        let refus = assurer(&banc.visual_cpp).await.0.unwrap_err();
        assert_eq!(
            refus.texte(),
            "Le fichier reçu n’est pas signé par Microsoft : Visual C++ n’a pas été installé. Réessayez plus tard.",
            "{signataire:?}"
        );
        assert_eq!(poste.lances.load(Ordering::SeqCst), 0);
        assert!(!banc.dossier.exists(), "le fichier refusé part");
    }
}

#[tokio::test]
async fn arrete_ou_sans_le_droit_de_demander_rien_n_est_fait() {
    let poste = faux(0, true);
    let banc = banc(&poste).await;
    let arretee = Annulation::new();
    arretee.annuler();
    let refus = banc.visual_cpp.assurer(&arretee, &|_| {}).await.unwrap_err();
    assert_eq!(refus.code, Code::TelechargementArrete);
    let refus = assurer(&banc.visual_cpp.sans_demander()).await.0.unwrap_err();
    assert_eq!(refus.code, Code::VisualCppNonInstalle);
    assert_eq!(poste.lances.load(Ordering::SeqCst), 0);
}

/// Un programme de Windows réduit à son en-tête : la version de son éditeur de liens et les bibliothèques qu'il charge.
fn programme(chemin: &Path, liens: (u8, u8), charge: &[&str]) {
    let mut octets = vec![0u8; 0x1000];
    let mettre = |octets: &mut Vec<u8>, ou: usize, quoi: &[u8]| octets[ou..ou + quoi.len()].copy_from_slice(quoi);
    mettre(&mut octets, 0, b"MZ");
    mettre(&mut octets, 0x3c, &0x80u32.to_le_bytes());
    mettre(&mut octets, 0x80, b"PE\0\0");
    mettre(&mut octets, 0x86, &1u16.to_le_bytes()); // une section
    mettre(&mut octets, 0x94, &240u16.to_le_bytes()); // la taille de la partie « optionnelle »
    mettre(&mut octets, 0x98, &0x20bu16.to_le_bytes()); // 64 bits
    mettre(&mut octets, 0x9a, &[liens.0, liens.1]);
    mettre(&mut octets, 0x98 + 112 + 8, &0x2000u32.to_le_bytes()); // la table des imports
    let section = 0x98 + 240;
    mettre(&mut octets, section + 8, &0x800u32.to_le_bytes());
    mettre(&mut octets, section + 12, &0x2000u32.to_le_bytes());
    mettre(&mut octets, section + 16, &0x800u32.to_le_bytes());
    mettre(&mut octets, section + 20, &0x400u32.to_le_bytes());
    for (rang, nom) in charge.iter().enumerate() {
        let ou = 0x200 + rang * 0x40;
        mettre(&mut octets, 0x400 + rang * 20 + 12, &(0x2000 + ou as u32).to_le_bytes());
        mettre(&mut octets, 0x400 + ou, nom.as_bytes());
    }
    std::fs::write(chemin, octets).unwrap();
}

/// Un Visual C++ là, mais plus ancien que ce qui a fait le moteur : le moteur s'y arrêterait net. Il est mis à jour.
#[tokio::test]
async fn trop_ancien_pour_le_moteur_il_est_pose_comme_s_il_manquait() {
    let poste = faux(0, true);
    poste.manque.store(false, Ordering::SeqCst);
    *poste.version.lock().unwrap() = Some((14, 30));
    let banc = banc(&poste).await;
    let moteur = tempfile::tempdir().unwrap();
    // llama.cpp officiel : la plupart de ses fichiers, faits avec LLVM, disent 14.0 ; sa partie CUDA dit la vraie.
    programme(&moteur.path().join("llama-server.exe"), (14, 0), &["VCRUNTIME140.dll"]);
    programme(
        &moteur.path().join("ggml-cuda.dll"),
        (14, 44),
        &["KERNEL32.dll", "MSVCP140.dll"],
    );
    // Une bibliothèque qui ne se sert pas de Visual C++ ne demande rien, d'où qu'elle vienne.
    programme(&moteur.path().join("autre.dll"), (14, 90), &["KERNEL32.dll"]);
    std::fs::write(moteur.path().join("abime.dll"), b"MZ").unwrap();
    let pour_lui = banc.visual_cpp.pour(moteur.path());
    assert!(!banc.visual_cpp.manque(), "sans moteur, il est là");
    assert!(pour_lui.manque(), "pour ce moteur, il est trop ancien");
    assurer(&pour_lui).await.0.unwrap();
    assert_eq!(poste.lances.load(Ordering::SeqCst), 1);
    assert!(!pour_lui.manque());
}

/// Ce qui suffit n'est pas remplacé ; un moteur qui apporte le sien, ou dont rien ne le demande, ne demande rien.
#[test]
fn assez_recent_ou_sans_besoin_rien_n_est_demande() {
    let ici = tempfile::tempdir().unwrap();
    let moteur = ici.path();
    let poste = faux(0, true);
    poste.manque.store(false, Ordering::SeqCst);
    let pour_lui = VisualCpp::new(String::new(), PathBuf::new(), Arc::new(poste.clone())).pour(moteur);
    programme(&moteur.join("c10.dll"), (14, 44), &["msvcp140.dll"]);
    for (version, manque) in [((14, 43), true), ((14, 44), false), ((14, 51), false), ((15, 0), false)] {
        *poste.version.lock().unwrap() = Some(version);
        assert_eq!(pour_lui.manque(), manque, "{version:?}");
    }
    *poste.version.lock().unwrap() = Some((14, 30));
    programme(&moteur.join("msvcp140.dll"), (14, 44), &[]);
    assert!(
        !pour_lui.manque(),
        "le sien, à côté de lui, passe avant celui de Windows"
    );
}

/// Microsoft n'a pas plus récent que ce qui a fait le moteur : le moteur essaie, sans redemander à chaque départ.
/// Refusé, lui, il se dit.
#[tokio::test]
async fn pose_et_toujours_plus_ancien_le_moteur_essaie() {
    let moteur = tempfile::tempdir().unwrap();
    programme(&moteur.path().join("torch_cpu.dll"), (14, 99), &["MSVCP140.dll"]);
    for (code, pose, reussi) in [
        (0, true, true),
        (1638, false, true),
        (1602, false, false),
        (3010, false, false),
    ] {
        let poste = faux(code, pose);
        poste.manque.store(false, Ordering::SeqCst);
        *poste.version.lock().unwrap() = Some((14, 30));
        let banc = banc(&poste).await;
        let fait = assurer(&banc.visual_cpp.pour(moteur.path())).await.0;
        assert_eq!(fait.is_ok(), reussi, "{code}");
    }
}

/// La vraie vérification de Windows : un fichier sans signature, un fichier signé, puis le même changé d'un octet.
#[cfg(windows)]
#[tokio::test]
async fn windows_dit_qui_a_signe_et_refuse_un_fichier_change() {
    let ici = tempfile::tempdir().unwrap();
    let faux = ici.path().join("vc_redist.x64.exe");
    std::fs::write(&faux, FAUX).unwrap();
    assert_eq!(Systeme.signataire(&faux).await, None);
    let racine = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
    let copie = ici.path().join("copie signée.dll");
    std::fs::copy(racine.join("System32").join("vcruntime140.dll"), &copie).unwrap();
    // Le fichier tenu comme au moment de le lancer : Windows le lit quand même.
    let tenu = tenir(&copie).unwrap();
    let signataire = Systeme.signataire(&copie).await.unwrap();
    assert!(signataire.starts_with("Microsoft "), "{signataire}");
    assert!(std::fs::write(&copie, FAUX).is_err(), "tenu, il ne se remplace pas");
    drop(tenu);
    let mut octets = std::fs::read(&copie).unwrap();
    octets[4096] ^= 1;
    std::fs::write(&copie, octets).unwrap();
    assert_eq!(Systeme.signataire(&copie).await, None);
    // Tenu de même, un programme se lance : ici un de Windows, qui ne comprend pas ses options et ne fait rien.
    let programme = ici.path().join("vc_redist.x64.exe");
    std::fs::copy(racine.join("System32").join("where.exe"), &programme).unwrap();
    let tenu = tenir(&programme).unwrap();
    assert!(Systeme.poser(&programme).await.is_some_and(|code| code != 0));
    drop(tenu);
    // Ce poste compile avec Visual C++ : rien n'y manque, et il est au moins aussi récent que ce programme d'essai.
    assert!(!Systeme.manque());
    let moi = ici.path().join("moi");
    std::fs::create_dir(&moi).unwrap();
    std::fs::copy(std::env::current_exe().unwrap(), moi.join("essai.exe")).unwrap();
    let voulue = entete::exigee(&moi).expect("un programme Rust charge vcruntime140");
    let posee = Systeme.version().unwrap();
    assert!(voulue.0 == 14 && voulue <= posee, "{voulue:?} {posee:?}");
}
