//! Ce que les essais partagent : une fausse version d'Axolithe, son paquet, des emplacements d'essai.

use std::fs;
use std::path::{Path, PathBuf};

use crate::disposition::{self, Disposition};
use crate::installation::{Choix, EtatTravail, Provenance, Suivi, Travail, installer_le_programme};
use crate::source::SourcePaquet;
use crate::version::Version;

/// Le dossier d'une version, tel qu'il sera installé : un faux programme, une page, un moteur, les outils.
pub fn fausse_version(dossier: &Path, marque: &str) {
    let fichiers: [(&str, &[u8]); 6] = [
        (disposition::nom_programme(), b"programme"),
        ("public/index.html", b"<!doctype html>"),
        ("public/icon-512.png", b"png"),
        ("runner/moteur.py", b"print('moteur')"),
        (disposition::outil_lanceur(), b"lanceur"),
        (disposition::outil_installeur(), b"installeur"),
    ];
    for (nom, octets) in fichiers {
        let chemin = dossier.join(nom);
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        fs::write(&chemin, [octets, marque.as_bytes()].concat()).unwrap();
    }
}

/// Le paquet d'une fausse version, dans `ici`.
pub fn faux_paquet(ici: &Path, version: &str) -> PathBuf {
    let source = ici.join(format!("source-{version}"));
    fausse_version(&source, version);
    let vers = ici.join(crate::source::nom_du_paquet(version));
    crate::paquet::fabriquer(&source, &Version::lire(version).unwrap(), &vers).unwrap();
    vers
}

/// `tempfile::tempdir`, pour les essais qui installent : une installation d'essai note une clé dans le registre de Windows,
/// elle part avec le dossier.
pub struct Dossier(tempfile::TempDir);

pub fn tempdir() -> std::io::Result<Dossier> {
    tempfile::tempdir().map(Dossier)
}

impl Dossier {
    pub fn path(&self) -> &Path {
        self.0.path()
    }
}

impl Drop for Dossier {
    fn drop(&mut self) {
        #[cfg(windows)]
        crate::integration::retirer_les_cles_sous(self.0.path());
    }
}

/// `fichier` ne se laisse plus effacer tant que ce qui est rendu vit : ouvert par un autre sous Windows, dans un dossier qui ne
/// s'écrit pas ailleurs. Rien : l'administrateur de Linux (celui de Docker) efface tout, il n'y a rien à essayer.
pub fn tenir(fichier: &Path) -> Option<impl Drop + use<>> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        struct Tenu(Option<fs::File>);
        impl Drop for Tenu {
            fn drop(&mut self) {
                self.0.take();
            }
        }
        Some(Tenu(Some(
            fs::OpenOptions::new().read(true).share_mode(1).open(fichier).unwrap(),
        )))
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        struct Tenu(PathBuf);
        impl Drop for Tenu {
            fn drop(&mut self) {
                let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
            }
        }
        let dossier = fichier.parent().unwrap().to_path_buf();
        fs::set_permissions(&dossier, fs::Permissions::from_mode(0o555)).unwrap();
        let tenu = Tenu(dossier);
        fs::write(tenu.0.join("essai"), b"").is_err().then_some(tenu)
    }
}

/// Un lien vers un dossier : symbolique sous Linux et Mac, une jonction sous Windows (sans droits particuliers).
pub fn lier_dossier(cible: &Path, lien: &Path) -> bool {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(cible, lien).is_ok()
    }
    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(lien)
            .arg(cible)
            .output()
            .is_ok_and(|sortie| sortie.status.success())
    }
}

/// Une installation d'essai faite sous `ici`, dans `racine` ; et son paquet.
pub async fn installe(
    ici: &Path,
    racine: &Path,
    choix_modifie: impl FnOnce(&mut Choix),
) -> (Disposition, Choix, PathBuf) {
    let mut choix = choix(racine);
    choix_modifie(&mut choix);
    let paquet = faux_paquet(ici, "0.7.0");
    let provenance = Provenance::Locale(SourcePaquet::Fichier(paquet.clone()));
    let (disposition, _) = installer_le_programme(&choix, &provenance, &Muet::new()).await.unwrap();
    (disposition, choix, paquet)
}

pub fn choix(racine: &Path) -> Choix {
    Choix {
        emplacements: crate::emplacements::Emplacements::rediriger(racine),
        bureau: true,
        creation_possible: false,
        blocs: Vec::new(),
        dictee: false,
        moteurs: false,
        ancien: None,
        canal: "stable".into(),
    }
}

/// Un suivi muet, qui s'arrête au premier « Programme » au-delà de `arret_a` octets (pour couper une installation).
pub struct Muet {
    pub arret_a: Option<u64>,
    pub arrete: std::sync::atomic::AtomicBool,
}

impl Muet {
    pub fn new() -> Self {
        Muet {
            arret_a: None,
            arrete: false.into(),
        }
    }
}

impl Suivi for Muet {
    fn dire(&self, travail: Travail, etat: EtatTravail) {
        if let (Travail::Programme, EtatTravail::EnCours { fait, .. }, Some(limite)) = (travail, &etat, self.arret_a)
            && *fait >= limite
        {
            self.arrete.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    fn arrete(&self) -> bool {
        self.arrete.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// Un point d'analyse de Windows qui ne mène nulle part ailleurs, posé sur le fichier `fichier` (ce que fait OneDrive) :
/// une étiquette d'un autre éditeur, qui ne demande aucun droit.
#[cfg(windows)]
pub fn poser_un_point_d_analyse(fichier: &Path) -> bool {
    const POSER: &str = r#"
Add-Type -Namespace A -Name P -MemberDefinition '[DllImport("kernel32.dll", CharSet=CharSet.Unicode)] public static extern Microsoft.Win32.SafeHandles.SafeFileHandle CreateFileW(string n, uint a, uint s, System.IntPtr se, uint d, uint f, System.IntPtr t); [DllImport("kernel32.dll")] public static extern bool DeviceIoControl(Microsoft.Win32.SafeHandles.SafeFileHandle h, uint c, byte[] i, int il, System.IntPtr o, int ol, out int r, System.IntPtr ov);'
$h = [A.P]::CreateFileW($env:POINT, 0x40000000, 0, [IntPtr]::Zero, 3, 0x02200000, [IntPtr]::Zero)
$point = [byte[]](0x42,0,0,0, 4,0,0,0) + [guid]::NewGuid().ToByteArray() + [byte[]](1,2,3,4)
$r = 0
if (-not [A.P]::DeviceIoControl($h, 0x900A4, $point, $point.Length, [IntPtr]::Zero, 0, [ref]$r, [IntPtr]::Zero)) { exit 1 }
"#;
    std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", POSER])
        .env("POINT", fichier)
        .output()
        .is_ok_and(|sortie| sortie.status.success())
}
