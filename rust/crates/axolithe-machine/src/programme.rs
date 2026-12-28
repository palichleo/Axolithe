//! Où est un programme nommé comme on le tape dans un terminal. Windows ne trouve seul qu'un `.exe` : `npx` y est `npx.cmd`, à
//! côté d'un fichier `npx` écrit pour un autre système.

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// Les fins de nom que Windows lance quand `PATHEXT` ne les dit pas.
const FINS: &str = ".COM;.EXE;.BAT;.CMD";

/// Les dossiers où un terminal trouve des commandes et qu'un compte peut remplir, en minuscules, depuis la racine ou le dossier
/// personnel : y chercher un programme, c'est pouvoir lancer ce qui y a été posé. Une seule liste, lue aussi par les outils du modèle
/// (y écrire se demande). Rien ne les donne : chaque outil a choisi le sien.
pub const DES_COMMANDES: [&str; 7] = [
    "roaming/npm",
    ".local/bin",
    ".cargo/bin",
    ".bun/bin",
    ".deno/bin",
    "opt/homebrew/bin",
    "usr/local/bin",
];

/// Où les programmes se rangent d'habitude, quand le `PATH` ne le dit pas : installé depuis qu'Axolithe est ouvert (Windows ne le lui
/// dit pas), ou connu du terminal seul (Mac et Linux, une application lancée d'un menu).
fn d_habitude() -> Vec<PathBuf> {
    let sous = |variable: &str, suite: &str| env::var_os(variable).map(|racine| PathBuf::from(racine).join(suite));
    let lieux = if cfg!(windows) {
        vec![
            sous("PROGRAMFILES", "nodejs"),
            sous("APPDATA", "npm"),
            sous("USERPROFILE", r".local\bin"),
        ]
    } else {
        vec![
            Some("/usr/local/bin".into()),
            Some("/opt/homebrew/bin".into()),
            sous("HOME", ".local/bin"),
            sous("HOME", ".cargo/bin"),
            sous("HOME", ".bun/bin"),
            sous("HOME", ".deno/bin"),
        ]
    };
    lieux.into_iter().flatten().filter(|lieu| lieu.is_dir()).collect()
}

/// Le `PATH` de ce programme-ci, et à sa suite les endroits d'habitude qu'il oublie.
pub fn chemins() -> OsString {
    let siens = env::var_os("PATH").unwrap_or_default();
    let mut tous: Vec<PathBuf> = env::split_paths(&siens).collect();
    for lieu in d_habitude() {
        if !tous.contains(&lieu) {
            tous.push(lieu);
        }
    }
    env::join_paths(tous).unwrap_or(siens)
}

/// Le système lance-t-il ce fichier ? Sous Linux et Mac, il lui en faut le droit.
fn se_lance(chemin: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        chemin
            .metadata()
            .is_ok_and(|fichier| fichier.is_file() && fichier.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    chemin.is_file()
}

/// Le programme `nom` : un chemin (depuis `dossier` s'il est relatif), ou un nom cherché dans `chemins`.
pub fn trouver(nom: &str, dossier: &Path) -> Option<PathBuf> {
    let fins = cfg!(windows).then(|| {
        env::var_os("PATHEXT")
            .filter(|fins| !fins.is_empty())
            .unwrap_or_else(|| FINS.into())
    });
    trouver_dans(nom, dossier, &chemins(), fins.as_deref())
}

/// `fins` : les fins de nom à essayer (Windows) ; rien : le nom tel quel.
fn trouver_dans(nom: &str, dossier: &Path, chemins: &OsStr, fins: Option<&OsStr>) -> Option<PathBuf> {
    if nom.trim().is_empty() {
        return None;
    }
    let ici = |place: &Path| -> Option<PathBuf> {
        let entier = place.join(nom);
        let Some(fins) = fins else {
            return se_lance(&entier).then_some(entier);
        };
        let fins = fins.to_string_lossy();
        let mut fins = fins.split(';').map(str::trim).filter(|fin| fin.starts_with('.'));
        let sienne = Path::new(nom)
            .extension()
            .map(|fin| format!(".{}", fin.to_string_lossy()));
        if let Some(sienne) = sienne
            && fins.clone().any(|fin| fin.eq_ignore_ascii_case(&sienne))
            && se_lance(&entier)
        {
            return Some(entier);
        }
        fins.find_map(|fin| {
            let mut avec = OsString::from(&entier);
            avec.push(fin.to_ascii_lowercase());
            Some(PathBuf::from(avec)).filter(|chemin| se_lance(chemin))
        })
    };
    if nom.contains('/') || (cfg!(windows) && nom.contains('\\')) {
        return ici(dossier);
    }
    // Un dossier relatif du `PATH` (« . ») mènerait à ce qui traîne dans le dossier d'où Axolithe est parti.
    env::split_paths(chemins)
        .filter(|place| place.is_absolute())
        .find_map(|place| ici(&place))
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Un fichier vide, avec ces droits là où il y en a.
    fn poser(chemin: &Path, droits: u32) {
        std::fs::write(chemin, "").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(chemin, std::fs::Permissions::from_mode(droits)).unwrap();
        }
        #[cfg(not(unix))]
        let _ = droits;
    }

    #[test]
    fn un_nom_se_trouve_comme_dans_un_terminal() {
        let temp = axolithe_essais::dossier().unwrap();
        let [un, deux] = ["un", "deux"].map(|nom| temp.path().join(nom));
        for (dossier, noms) in [
            (&un, &["npx", "npx.cmd", "outil.v2"][..]),
            (&deux, &["npx.exe", "outil.v2.exe"]),
        ] {
            std::fs::create_dir(dossier).unwrap();
            for nom in noms {
                poser(&dossier.join(nom), 0o755);
            }
        }
        let chemins = env::join_paths([Path::new("."), &un, &deux]).unwrap();
        let sous_windows = |nom| trouver_dans(nom, temp.path(), &chemins, Some(OsStr::new(".COM;.EXE;.CMD")));
        // Le fichier `npx` sans fin n'est pas pour Windows ; le premier dossier l'emporte, même en `.cmd`.
        assert_eq!(sous_windows("npx"), Some(un.join("npx.cmd")));
        assert_eq!(sous_windows("npx.exe"), Some(deux.join("npx.exe")));
        // Un point dans le nom n'est pas une fin que Windows lance.
        assert_eq!(sous_windows("outil.v2"), Some(deux.join("outil.v2.exe")));
        assert_eq!(sous_windows("absent"), None);
        assert_eq!(sous_windows(" "), None);
        // Un chemin ne se cherche pas dans le `PATH`.
        assert_eq!(sous_windows("deux/npx"), Some(temp.path().join("deux/npx.exe")));
        assert_eq!(sous_windows("./npx"), None);
        // Ailleurs, le nom tel quel.
        let ailleurs = |nom| trouver_dans(nom, temp.path(), &chemins, None);
        assert_eq!(ailleurs("npx"), Some(un.join("npx")));
        assert_eq!(ailleurs("outil"), None);
    }

    /// Sous Linux et Mac, un fichier qui n'a pas le droit d'être lancé ne cache pas celui qui l'a, plus loin.
    #[cfg(unix)]
    #[test]
    fn un_fichier_sans_le_droit_d_etre_lance_est_passe() {
        let temp = axolithe_essais::dossier().unwrap();
        let [un, deux] = ["un", "deux"].map(|nom| temp.path().join(nom));
        for (dossier, droits) in [(&un, 0o644), (&deux, 0o755)] {
            std::fs::create_dir(dossier).unwrap();
            poser(&dossier.join("npx"), droits);
        }
        let chemins = env::join_paths([&un, &deux]).unwrap();
        assert_eq!(trouver_dans("npx", temp.path(), &chemins, None), Some(deux.join("npx")));
    }

    #[test]
    fn les_endroits_d_habitude_suivent_le_path_sans_le_changer() {
        let siens: Vec<PathBuf> = env::split_paths(&env::var_os("PATH").unwrap()).collect();
        let tous: Vec<PathBuf> = env::split_paths(&chemins()).collect();
        assert_eq!(tous[..siens.len()], siens);
        assert!(
            tous[siens.len()..]
                .iter()
                .all(|lieu| lieu.is_dir() && !siens.contains(lieu))
        );
    }
}
