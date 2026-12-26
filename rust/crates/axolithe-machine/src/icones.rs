//! Les icônes d'Axolithe dans Windows. La barre des tâches est claire ou sombre : le « mode Windows »
//! (`SystemUsesLightTheme`), réglé à part de celui des applications. Et Windows garde en mémoire l'icône d'un
//! programme : remplacé, il faut lui dire de la relire. Ailleurs qu'en Windows : une barre sombre, rien à relire.

/// La barre des tâches de Windows est-elle claire ? Le réglage illisible ou absent : sombre.
pub fn barre_claire() -> bool {
    #[cfg(windows)]
    {
        windows::Cle::ouvrir(windows::THEMES).is_some_and(|cle| cle.claire() == Some(true))
    }
    #[cfg(not(windows))]
    false
}

/// `dire` le mode de la barre tout de suite, puis à chaque changement, depuis un fil qui dort jusqu'à ce que Windows
/// le réveille : rien n'est regardé en boucle.
pub fn suivre_la_barre(dire: impl Fn(bool) + Send + 'static) {
    #[cfg(windows)]
    windows::suivre(windows::THEMES, dire);
    #[cfg(not(windows))]
    let _ = dire;
}

/// Après une installation ou une mise à jour : Windows relit les icônes, sinon il montre souvent l'ancienne.
pub fn relire_les_icones() {
    #[cfg(windows)]
    windows::relire();
}

#[cfg(windows)]
mod windows {
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, KEY_QUERY_VALUE, REG_NOTIFY_CHANGE_LAST_SET, RRF_RT_REG_DWORD,
        RegCloseKey, RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW,
    };
    use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};

    /// Sous HKEY_CURRENT_USER.
    pub const THEMES: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

    fn large(texte: &str) -> Vec<u16> {
        texte.encode_utf16().chain([0]).collect()
    }

    /// Une clé ouverte, refermée avec elle.
    pub struct Cle(HKEY);

    impl Cle {
        pub fn ouvrir(chemin: &str) -> Option<Cle> {
            let mut cle = null_mut();
            // SAFETY : le chemin finit par un zéro ; `cle` reçoit la clé ouverte.
            let rendu = unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    large(chemin).as_ptr(),
                    0,
                    KEY_NOTIFY | KEY_QUERY_VALUE,
                    &mut cle,
                )
            };
            (rendu == 0).then_some(Cle(cle))
        }

        /// `SystemUsesLightTheme` ; `None` s'il ne se lit pas.
        pub fn claire(&self) -> Option<bool> {
            let (mut valeur, mut taille) = (0_u32, 4_u32);
            // SAFETY : la clé est ouverte ; `valeur` a la taille annoncée, et seul un DWORD est accepté.
            let rendu = unsafe {
                RegGetValueW(
                    self.0,
                    null(),
                    large("SystemUsesLightTheme").as_ptr(),
                    RRF_RT_REG_DWORD,
                    null_mut(),
                    (&raw mut valeur).cast(),
                    &mut taille,
                )
            };
            (rendu == 0).then_some(valeur != 0)
        }
    }

    impl Drop for Cle {
        fn drop(&mut self) {
            // SAFETY : la clé a été ouverte par `ouvrir`, refermée une seule fois.
            unsafe { RegCloseKey(self.0) };
        }
    }

    pub fn suivre(chemin: &str, dire: impl Fn(bool) + Send + 'static) {
        let chemin = chemin.to_string();
        std::thread::spawn(move || {
            let Some(cle) = Cle::ouvrir(&chemin) else {
                return;
            };
            // SAFETY : un événement sans nom, remis à zéro par son attente ; il vit autant que ce fil.
            let reveil = unsafe { CreateEventW(null(), 0, 0, null()) };
            if reveil.is_null() {
                return;
            }
            let mut dite = None;
            loop {
                // La veille est posée avant la lecture : un changement entre les deux réveille aussi.
                // SAFETY : la clé et l'événement sont ouverts.
                if unsafe { RegNotifyChangeKeyValue(cle.0, 0, REG_NOTIFY_CHANGE_LAST_SET, reveil, 1) } != 0 {
                    break;
                }
                let claire = cle.claire() == Some(true);
                if dite != Some(claire) {
                    dite = Some(claire);
                    dire(claire);
                }
                // SAFETY : l'événement est ouvert.
                unsafe { WaitForSingleObject(reveil, INFINITE) };
            }
        });
    }

    pub fn relire() {
        // SAFETY : l'annonce n'a pas d'élément, les deux adresses sont nulles comme elle le demande.
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED.cast_signed(), SHCNF_IDLIST, null(), null()) };
    }
}

#[cfg(test)]
#[cfg(windows)]
mod essais {
    use std::process::Command;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    fn reg(arguments: &[&str]) {
        assert!(
            Command::new("reg.exe")
                .args(arguments)
                .output()
                .unwrap()
                .status
                .success()
        );
    }

    /// Sur une clé d'essai : le réglage de l'utilisateur n'est jamais touché.
    #[test]
    fn la_barre_est_suivie_quand_son_reglage_change() {
        let cle = format!(r"Software\Axolithe-Essais\barre-{}", std::process::id());
        let entiere = format!(r"HKCU\{cle}");
        let poser = |valeur: &str| {
            reg(&[
                "add",
                &entiere,
                "/v",
                "SystemUsesLightTheme",
                "/t",
                "REG_DWORD",
                "/d",
                valeur,
                "/f",
            ]);
        };
        poser("0");
        let (dire, entendu) = channel();
        super::windows::suivre(&cle, move |claire| {
            let _ = dire.send(claire);
        });
        let attendre = || entendu.recv_timeout(Duration::from_secs(20)).unwrap();
        assert!(!attendre());
        poser("1");
        assert!(attendre());
        poser("0");
        assert!(!attendre());
        reg(&["delete", &entiere, "/f"]);
    }
}
