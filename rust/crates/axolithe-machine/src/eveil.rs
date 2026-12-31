//! L'ordinateur reste éveillé tant qu'une garde est tenue : la veille attend la fin d'une création. L'écran, lui,
//! peut s'éteindre.
//!
//! - Les gardes se comptent : la demande part au système avec la première, et revient `REPIT` après la dernière, le
//!   temps que la suivante parte (série, film, file). Une garde reprise entre-temps : rien n'est rendu.
//! - Windows : `PowerCreateRequest` et `PowerRequestSystemRequired`, qui valent pour le processus
//!   (`SetThreadExecutionState` vaut pour un fil, et tokio change les travaux de fil). La raison se lit dans
//!   `powercfg /requests`. Un échec est une ligne au journal, jamais une création gênée.
//! - Linux et Mac : les commandes du système, quand elles sont là (`systemd-inhibit` et `gnome-session-inhibit` ; sur
//!   Mac, `caffeinate`, jamais essayé sur un Mac). Aucune ne suffit seule partout. Chacune retient la veille tant que le
//!   programme qu'on lui donne vit : `cat`, qui lit un tuyau d'Axolithe. La garde rendue le ferme, et le système aussi
//!   quand Axolithe meurt, même tué. Absente ou refusée : une ligne au journal, jamais une création gênée.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Le temps laissé, après la dernière garde, à la création suivante. Entre deux, Windows compte depuis la dernière
/// action de l'utilisateur : une demande rendue quelques secondes suffit à l'endormir. C'est le temps au bout duquel
/// Axolithe tient déjà qu'aucune image suivante ne vient.
pub const REPIT: Duration = Duration::from_secs(60);

/// Ce qui retient la veille : le système, ou ce qu'un essai met à sa place. `retenir` et `rendre` alternent.
pub trait Veille: Send + Sync + 'static {
    fn retenir(&self);
    fn rendre(&self);
}

#[derive(Default)]
struct Compte {
    gardes: usize,
    retenue: bool,
    /// Change à chaque garde prise ou rendue : un répit dépassé par l'une d'elles ne rend rien.
    numero: u64,
}

struct Interieur {
    veille: Box<dyn Veille>,
    repit: Duration,
    compte: Mutex<Compte>,
}

impl Interieur {
    fn compte(&self) -> MutexGuard<'_, Compte> {
        self.compte.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn rendre(&self, compte: &mut Compte) {
        compte.retenue = false;
        self.veille.rendre();
    }
}

/// Ce qui compte les gardes. Se clone : toutes les copies comptent ensemble. Par défaut, rien n'est retenu.
#[derive(Clone)]
pub struct Eveil(Arc<Interieur>);

impl Eveil {
    pub fn du_systeme() -> Eveil {
        Eveil::avec(systeme::du_systeme(), REPIT)
    }

    pub fn avec(veille: impl Veille, repit: Duration) -> Eveil {
        Eveil(Arc::new(Interieur {
            veille: Box::new(veille),
            repit,
            compte: Mutex::default(),
        }))
    }

    /// L'ordinateur reste éveillé tant que la garde rendue ici n'est pas lâchée.
    pub fn garder(&self) -> Garde {
        let mut compte = self.0.compte();
        compte.gardes += 1;
        compte.numero += 1;
        if !compte.retenue {
            compte.retenue = true;
            self.0.veille.retenir();
        }
        Garde(self.0.clone())
    }

    /// Une création se fait, ou partira seule.
    pub fn garde(&self) -> bool {
        self.0.compte().gardes > 0
    }
}

impl Default for Eveil {
    fn default() -> Eveil {
        struct Rien;
        impl Veille for Rien {
            fn retenir(&self) {}
            fn rendre(&self) {}
        }
        Eveil::avec(Rien, Duration::ZERO)
    }
}

/// Une garde : lâchée (la création finie, ratée, arrêtée, ou sa tâche en panique), elle se décompte.
#[must_use = "lâchée aussitôt, elle ne retient rien"]
pub struct Garde(Arc<Interieur>);

impl Drop for Garde {
    fn drop(&mut self) {
        let mut compte = self.0.compte();
        compte.gardes -= 1;
        compte.numero += 1;
        if compte.gardes > 0 {
            return;
        }
        let numero = compte.numero;
        let interieur = self.0.clone();
        // Un fil à part : une garde se lâche aussi hors de tokio.
        let repit = !self.0.repit.is_zero()
            && std::thread::Builder::new()
                .name("axolithe-veille".into())
                .spawn(move || {
                    std::thread::sleep(interieur.repit);
                    let mut compte = interieur.compte();
                    if compte.numero == numero && compte.retenue {
                        interieur.rendre(&mut compte);
                    }
                })
                .is_ok();
        if !repit {
            self.0.rendre(&mut compte);
        }
    }
}

#[cfg(windows)]
mod systeme {
    use std::io;
    use std::sync::{Mutex, PoisonError};

    use axolithe_core::Code;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Power::{
        PowerClearRequest, PowerCreateRequest, PowerRequestSystemRequired, PowerSetRequest,
    };
    use windows_sys::Win32::System::Threading::{
        POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0,
    };

    /// `POWER_REQUEST_CONTEXT_VERSION` (winnt.h).
    const VERSION_DU_CONTEXTE: u32 = 0;

    /// La demande faite à Windows. Sa poignée, fermée avec elle ; Windows la ferme aussi à la mort du processus.
    pub(super) struct Demande(HANDLE);

    // SAFETY : la poignée d'une demande d'alimentation appartient au processus, pas à un fil.
    unsafe impl Send for Demande {}

    impl Demande {
        /// L'ordinateur retenu éveillé jusqu'à ce que la demande soit lâchée.
        pub(super) fn faire() -> io::Result<Demande> {
            let mut raison: Vec<u16> = axolithe_core::textes::texte(Code::VeilleRaison, &[])
                .encode_utf16()
                .chain([0])
                .collect();
            let contexte = REASON_CONTEXT {
                Version: VERSION_DU_CONTEXTE,
                Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
                Reason: REASON_CONTEXT_0 {
                    SimpleReasonString: raison.as_mut_ptr(),
                },
            };
            // SAFETY : le contexte et sa phrase finie par un zéro vivent pendant l'appel ; Windows en garde une copie.
            let poignee = unsafe { PowerCreateRequest(&contexte) };
            if poignee == INVALID_HANDLE_VALUE {
                return Err(io::Error::last_os_error());
            }
            let demande = Demande(poignee);
            // SAFETY : la poignée vient d'être créée et n'est pas fermée.
            if unsafe { PowerSetRequest(demande.0, PowerRequestSystemRequired) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(demande)
        }

        /// La demande retirée, sa poignée fermée par `drop`.
        pub(super) fn retirer(self) -> io::Result<()> {
            // SAFETY : la poignée reste ouverte tant que `self` vit.
            if unsafe { PowerClearRequest(self.0, PowerRequestSystemRequired) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        }
    }

    impl Drop for Demande {
        fn drop(&mut self) {
            // SAFETY : la poignée est à elle seule, fermée une fois.
            unsafe { CloseHandle(self.0) };
        }
    }

    #[derive(Default)]
    pub(super) struct DuSysteme(Mutex<Option<Demande>>);

    pub(super) fn du_systeme() -> DuSysteme {
        DuSysteme::default()
    }

    impl super::Veille for DuSysteme {
        fn retenir(&self) {
            match Demande::faire() {
                Ok(demande) => *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(demande),
                Err(erreur) => tracing::warn!("veille de l'ordinateur non retenue : {erreur}"),
            }
        }

        fn rendre(&self) {
            let demande = self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
            if let Some(Err(erreur)) = demande.map(Demande::retirer) {
                tracing::warn!("veille de l'ordinateur non rendue : {erreur}");
            }
        }
    }
}

#[cfg(not(windows))]
mod systeme {
    use std::ffi::OsString;
    use std::io;
    use std::process::{Child, ChildStdin, Command, Stdio};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, PoisonError};

    use axolithe_core::Code;

    /// Les commandes du système qui retiennent la veille tant que vit le programme ajouté à la fin de leurs arguments.
    fn commandes(raison: &str) -> Vec<(&'static str, Vec<String>)> {
        let mots = |mots: &[&str]| mots.iter().map(|mot| (*mot).to_owned()).collect();
        if cfg!(target_os = "macos") {
            vec![("caffeinate", mots(&["-i"]))]
        } else {
            vec![
                // La mise en veille et l'inactivité qui y mène ; jamais l'arrêt de l'ordinateur.
                (
                    "systemd-inhibit",
                    mots(&["--what=idle:sleep", "--who=Axolithe", &format!("--why={raison}")]),
                ),
                (
                    "gnome-session-inhibit",
                    mots(&["--app-id", "Axolithe", "--reason", raison, "--inhibit", "suspend"]),
                ),
            ]
        }
    }

    /// Une commande lancée : fermer son tuyau (la lâcher) rend la veille.
    struct Tenue {
        rendue: Arc<AtomicBool>,
        _tuyau: ChildStdin,
    }

    impl Drop for Tenue {
        // Dit avant que le tuyau se ferme (les champs sont lâchés après) : sa fin n'est plus un refus.
        fn drop(&mut self) {
            self.rendue.store(true, Ordering::SeqCst);
        }
    }

    #[derive(Default)]
    pub(super) struct DuSysteme {
        /// Où chercher les commandes, quand ce n'est pas le `PATH` d'Axolithe (les essais).
        pub(super) chemin: Option<OsString>,
        tenues: Mutex<Vec<Tenue>>,
    }

    pub(super) fn du_systeme() -> DuSysteme {
        DuSysteme::default()
    }

    impl DuSysteme {
        fn lancer(&self, programme: &'static str, arguments: Vec<String>) -> Option<Tenue> {
            let mut commande = Command::new(programme);
            commande
                .args(arguments)
                .arg("cat")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped());
            if let Some(chemin) = &self.chemin {
                commande.env("PATH", chemin);
            }
            match commande.spawn().and_then(|enfant| suivre(programme, enfant)) {
                Ok(tenue) => Some(tenue),
                Err(erreur) if erreur.kind() == io::ErrorKind::NotFound => {
                    tracing::info!("veille de l'ordinateur : {programme} n'est pas là");
                    None
                }
                Err(erreur) => {
                    tracing::warn!("veille de l'ordinateur non retenue par {programme} : {erreur}");
                    None
                }
            }
        }
    }

    /// Un fil attend sa fin : il ne reste pas en zombie, et un refus se lit au journal quand il arrive.
    fn suivre(programme: &'static str, mut enfant: Child) -> io::Result<Tenue> {
        let tuyau = enfant
            .stdin
            .take()
            .ok_or_else(|| io::Error::from(io::ErrorKind::BrokenPipe))?;
        let rendue = Arc::new(AtomicBool::new(false));
        let vue = rendue.clone();
        std::thread::Builder::new()
            .name("axolithe-veille".into())
            .spawn(move || match enfant.wait_with_output() {
                Ok(sortie) if !vue.load(Ordering::SeqCst) => tracing::warn!(
                    "veille de l'ordinateur non retenue par {programme} ({}) : {}",
                    sortie.status,
                    String::from_utf8_lossy(&sortie.stderr).trim()
                ),
                Ok(_) => {}
                Err(erreur) => tracing::warn!("veille de l'ordinateur, {programme} : {erreur}"),
            })?;
        Ok(Tenue { rendue, _tuyau: tuyau })
    }

    impl super::Veille for DuSysteme {
        fn retenir(&self) {
            let raison = axolithe_core::textes::texte(Code::VeilleRaison, &[]);
            let tenues = commandes(&raison)
                .into_iter()
                .filter_map(|(programme, arguments)| self.lancer(programme, arguments))
                .collect();
            *self.tenues.lock().unwrap_or_else(PoisonError::into_inner) = tenues;
        }

        fn rendre(&self) {
            self.tenues.lock().unwrap_or_else(PoisonError::into_inner).clear();
        }
    }
}

#[cfg(test)]
mod essais {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    /// Une veille comptée : combien de fois retenue, combien rendue.
    #[derive(Clone, Default)]
    struct Comptee(Arc<(AtomicU32, AtomicU32)>);

    impl Comptee {
        fn lue(&self) -> (u32, u32) {
            (self.0.0.load(Ordering::SeqCst), self.0.1.load(Ordering::SeqCst))
        }
    }

    impl Veille for Comptee {
        fn retenir(&self) {
            self.0.0.fetch_add(1, Ordering::SeqCst);
        }
        fn rendre(&self) {
            self.0.1.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn plusieurs_gardes_se_comptent() {
        let veille = Comptee::default();
        let eveil = Eveil::avec(veille.clone(), Duration::ZERO);
        let premiere = eveil.garder();
        let seconde = eveil.clone().garder();
        assert_eq!(veille.lue(), (1, 0));
        drop(premiere);
        assert_eq!(veille.lue(), (1, 0));
        drop(seconde);
        assert_eq!(veille.lue(), (1, 1));
        drop(eveil.garder());
        assert_eq!(veille.lue(), (2, 2));
    }

    #[test]
    fn une_garde_est_rendue_meme_apres_une_panique() {
        let veille = Comptee::default();
        let eveil = Eveil::avec(veille.clone(), Duration::ZERO);
        let tombee = std::thread::spawn(move || {
            let _garde = eveil.garder();
            std::panic::resume_unwind(Box::new("panique voulue"));
        })
        .join();
        assert!(tombee.is_err());
        assert_eq!(veille.lue(), (1, 1));
    }

    #[test]
    fn la_garde_suivante_prise_pendant_le_repit_ne_lache_rien() {
        let veille = Comptee::default();
        // Large : la garde suivante doit être prise avant sa fin, même sur une machine chargée.
        let repit = Duration::from_secs(1);
        let eveil = Eveil::avec(veille.clone(), repit);
        drop(eveil.garder());
        assert_eq!(veille.lue(), (1, 0), "pas rendue avant le répit");
        let suivante = eveil.garder();
        std::thread::sleep(repit * 2);
        assert_eq!(veille.lue(), (1, 0), "le répit dépassé ne rend rien sous une garde");
        drop(suivante);
        axolithe_essais::attendre_ici("la veille rendue après le répit", || match veille.lue() {
            (1, 1) => Ok(()),
            vue => Err(format!("{vue:?}")),
        });
    }

    #[cfg(windows)]
    #[test]
    fn windows_prend_la_demande_et_la_rend() {
        systeme::Demande::faire().unwrap().retirer().unwrap();
    }

    /// De fausses commandes dans un `PATH` à elles : ce qu'elles reçoivent, quand elles finissent.
    #[cfg(unix)]
    mod commandes {
        use std::path::{Path, PathBuf};
        use std::process::Command;

        use super::*;

        const SYSTEMD: &str = "systemd-inhibit";
        const GNOME: &str = "gnome-session-inhibit";
        /// La commande du système : elle note ce qu'elle a reçu, fait vivre `cat` comme la vraie, et note sa fin.
        const TIENT: &str = "#!/bin/sh\necho \"$@\" > \"$0.lance\"\n/bin/cat\n: > \"$0.fini\"\n";
        const REFUSE: &str = "#!/bin/sh\necho 'Access denied' >&2\n: > \"$0.fini\"\nexit 1\n";
        /// Mac n'en a qu'une.
        const NOMS: &[&str] = if cfg!(target_os = "macos") {
            &["caffeinate"]
        } else {
            &[SYSTEMD, GNOME]
        };

        /// Écrit par un autre programme : un fichier qu'un essai voisin tiendrait encore ouvert ne se lancerait pas.
        fn poser(dossier: &Path, nom: &str, texte: &str) {
            let fait = Command::new("/bin/sh")
                .args(["-c", "printf '%s' \"$1\" > \"$0\" && chmod +x \"$0\""])
                .arg(dossier.join(nom))
                .arg(texte)
                .status()
                .unwrap();
            assert!(fait.success());
        }

        fn eveil(dossier: &Path, repit: Duration) -> Eveil {
            let mut veille = systeme::du_systeme();
            veille.chemin = Some(dossier.into());
            Eveil::avec(veille, repit)
        }

        fn note(dossier: &Path, nom: &str, quoi: &str) -> PathBuf {
            dossier.join(format!("{nom}.{quoi}"))
        }

        fn attendre(dossier: &Path, nom: &str, quoi: &str) -> String {
            let chemin = note(dossier, nom, quoi);
            axolithe_essais::attendre_ici(&format!("{nom} : {quoi}"), || match std::fs::read_to_string(&chemin) {
                Ok(texte) if quoi == "fini" || texte.ends_with('\n') => Ok(texte),
                vue => Err(format!("{vue:?}")),
            })
        }

        #[test]
        fn les_commandes_tiennent_de_la_premiere_garde_au_repit() {
            let dossier = axolithe_essais::dossier().unwrap();
            for nom in NOMS {
                poser(dossier.path(), nom, TIENT);
            }
            let repit = Duration::from_secs(1);
            let eveil = eveil(dossier.path(), repit);
            let garde = eveil.garder();
            for nom in NOMS {
                let recu = attendre(dossier.path(), nom, "lance");
                assert!(recu.ends_with(" cat\n"), "{nom} : {recu}");
                let voulu = match *nom {
                    SYSTEMD => "--what=idle:sleep --who=Axolithe --why=",
                    GNOME => "--inhibit suspend",
                    _ => "-i",
                };
                assert!(recu.contains(voulu), "{nom} : {recu}");
            }
            drop(garde);
            std::thread::sleep(repit / 4);
            for nom in NOMS {
                assert!(
                    !note(dossier.path(), nom, "fini").exists(),
                    "{nom} rendue avant le répit"
                );
            }
            for nom in NOMS {
                attendre(dossier.path(), nom, "fini");
            }
        }

        #[test]
        fn une_commande_absente_ou_qui_refuse_ne_gene_rien() {
            let dossier = axolithe_essais::dossier().unwrap();
            // Aucune commande.
            drop(eveil(dossier.path(), Duration::ZERO).garder());
            // La première refuse, la seconde (hors Mac) tient quand même.
            poser(dossier.path(), NOMS[0], REFUSE);
            for nom in &NOMS[1..] {
                poser(dossier.path(), nom, TIENT);
            }
            let eveil = eveil(dossier.path(), Duration::ZERO);
            let garde = eveil.garder();
            attendre(dossier.path(), NOMS[0], "fini");
            for nom in &NOMS[1..] {
                attendre(dossier.path(), nom, "lance");
                assert!(!note(dossier.path(), nom, "fini").exists());
            }
            drop(garde);
            for nom in &NOMS[1..] {
                attendre(dossier.path(), nom, "fini");
            }
        }

        /// L'essai se relance comme un « Axolithe » qui tient la veille, puis le tue sans le prévenir.
        #[test]
        fn axolithe_tue_rend_la_veille() {
            const TENIR: &str = "AXOLITHE_ESSAI_VEILLE";
            if let Some(dossier) = std::env::var_os(TENIR) {
                let _garde = eveil(Path::new(&dossier), REPIT).garder();
                std::thread::sleep(Duration::from_secs(600));
                return;
            }
            let dossier = axolithe_essais::dossier().unwrap();
            for nom in NOMS {
                poser(dossier.path(), nom, TIENT);
            }
            let (_, module) = module_path!().split_once("::").unwrap();
            let mut axolithe = Command::new(std::env::current_exe().unwrap())
                .args([&format!("{module}::axolithe_tue_rend_la_veille"), "--exact"])
                .env(TENIR, dossier.path())
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap();
            for nom in NOMS {
                attendre(dossier.path(), nom, "lance");
                assert!(!note(dossier.path(), nom, "fini").exists());
            }
            // SIGKILL : rien n'a le temps de se ranger.
            axolithe.kill().unwrap();
            axolithe.wait().unwrap();
            for nom in NOMS {
                attendre(dossier.path(), nom, "fini");
            }
        }
    }
}
