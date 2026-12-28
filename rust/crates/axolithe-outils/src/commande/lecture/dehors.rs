//! Ce qu'une ligne qui ne fait que lire peut lire ailleurs que dans ce qui est permis (le Workspace, et ce qui est à la
//! conversation) : un de ses mots, ou un de ses `cd`, mène à quelque chose qui existe ailleurs, liens et motifs de noms
//! suivis ; ou une commande parcourt un dossier qui n'en est pas. Dans le doute, oui. Un dépôt git se lit entier, même
//! quand le Workspace n'en est qu'une partie : c'est le même projet.

use std::fs;
use std::path::{Component, Path, PathBuf};

use super::dossiers::{joindre, visites};
use super::git_bash::{self, peut_etre};
use super::mots::{MOTIF, Mot, Valeurs};
use super::options::{self, Argument};
use super::{Lecture, lire};
use crate::workspace::defait;

/// Les noms regardés pour les motifs d'un mot, au plus.
const NOMS: usize = 20_000;

/// Une commande de la ligne, pour ce qu'elle peut lire.
#[derive(Debug)]
pub(super) struct Etape {
    /// Les chemins que ses mots peuvent désigner, ou ceux où son `cd` mène ; rien : l'un ne se devine pas.
    pub(super) mots: Option<Vec<String>>,
    /// Elle peut lire le dossier où elle est sans le nommer (`options::parcourt`).
    pub(super) parcourt: bool,
    /// D'un `cd` ; vrai quand aucun `&&`, `||` ni `|` ne le retient : il emmène alors toute la suite.
    pub(super) cd: Option<bool>,
}

/// Les chemins que les mots de la commande `nom` peuvent désigner ; rien : l'un ne se devine pas.
pub(super) fn designes(nom: &str, mots: &[&Mot], arguments: &[Argument], valeurs: &Valeurs) -> Option<Vec<String>> {
    let powershell = valeurs.powershell;
    let programme = nom.starts_with("git") || nom == "where.exe";
    let nommant = mots
        .iter()
        .enumerate()
        .filter(|(rang, _)| options::peut_nommer(nom, arguments, *rang));
    let mut designes = Vec::new();
    for (_, mot) in nommant {
        for mut ecrit in mot.chemins(valeurs)? {
            if powershell && !programme {
                // PowerShell suit lui-même les motifs qu'on lui donne.
                ecrit = ecrit.replace(['*', '?', '['], MOTIF.encode_utf8(&mut [0; 4]));
            }
            if cfg!(windows) {
                ecrit = ecrit.replace('\\', "/");
            }
            // Un programme reçoit ses options comme sous un shell POSIX.
            designes.extend(collees(&ecrit, powershell && !programme).into_iter().map(str::to_owned));
            // `FileSystem::C:\…` : le chemin est ce qui suit le fournisseur.
            if powershell {
                designes.extend(ecrit.rsplit_once("::").map(|(_, chemin)| chemin.to_owned()));
            }
            designes.push(ecrit);
        }
    }
    Some(designes)
}

/// Ce qui peut être un chemin collé à une option : `--file=../x`, `-f../x`, `-rf/x`, `-Path:../x`.
fn collees(mot: &str, powershell: bool) -> Vec<&str> {
    if powershell {
        let option = mot.starts_with(['-', '–', '—', '―']);
        return option
            .then(|| mot.split_once(':'))
            .flatten()
            .map(|(_, v)| v)
            .into_iter()
            .collect();
    }
    if !mot.starts_with('-') {
        return Vec::new();
    }
    if mot.starts_with("--") {
        return mot.split_once('=').map(|(_, valeur)| valeur).into_iter().collect();
    }
    // Après une ou plusieurs lettres : chaque fin du mot peut être le chemin.
    mot.char_indices().skip(2).map(|(rang, _)| &mot[rang..]).collect()
}

/// D'où la ligne est jugée.
struct Juge<'a> {
    /// Ce chemin qui existe se lit-il sans rien demander ?
    permis: &'a dyn Fn(&Path) -> bool,
    /// La racine de Git Bash, quand on la trouve.
    git_bash: Option<&'a Path>,
    powershell: bool,
}

impl Juge<'_> {
    /// `mot`, lu depuis `ici`, mène-t-il à quelque chose qui existe ailleurs ?
    fn mot(&self, ici: &Path, mot: &str) -> bool {
        if !self.powershell && mot == "/dev/null" {
            return false;
        }
        if cfg!(windows) && !self.powershell && mot.starts_with('/') {
            // `'\x'`, devenu `/x`, est aussi à la racine du disque d'ici.
            return self.sous_git_bash(ici, mot) || self.trouve(&ici.join(mot));
        }
        if mot.starts_with('~') {
            return joindre(ici, mot).is_none_or(|vers| self.trouve(&vers));
        }
        self.trouve(&ici.join(mot))
    }

    /// Sous Git Bash, `/c/…` est un disque ; le reste de `/` est à lui, hors du Workspace dès que sa racine en a le
    /// premier nom.
    fn sous_git_bash(&self, ici: &Path, mot: &str) -> bool {
        let mot = defait(Path::new(mot)).to_string_lossy().replace('\\', "/");
        if let Some(disque) = joindre(ici, &mot) {
            return self.trouve(&disque);
        }
        let premier = mot.trim_start_matches('/').split('/').next().unwrap_or_default();
        premier.contains(MOTIF) || self.git_bash.is_none_or(|racine| racine.join(premier).exists())
    }

    /// `chemin`, ses motifs de noms suivis, existe-t-il ailleurs ?
    fn trouve(&self, chemin: &Path) -> bool {
        let parties: Vec<Component> = chemin.components().collect();
        // `D:..\x` : sans racine, un disque se lit depuis le dossier où le shell l'a laissé, que rien ne dit.
        if !chemin.has_root() && parties.len() > 1 {
            return true;
        }
        let motif = |partie: &Component| partie.as_os_str().to_string_lossy().contains(MOTIF);
        match parties.iter().position(motif) {
            None => self.dehors(chemin),
            Some(rang) => self.suivre(parties[..rang].iter().collect(), &parties[rang..], &mut { NOMS }),
        }
    }

    fn suivre(&self, ici: PathBuf, parties: &[Component], reste: &mut usize) -> bool {
        let Some((premiere, suite)) = parties.split_first() else {
            return self.dehors(&ici);
        };
        let premiere = premiere.as_os_str().to_string_lossy();
        if !premiere.contains(MOTIF) {
            return self.suivre(ici.join(&*premiere), suite, reste);
        }
        // PowerShell et Windows ne tiennent pas compte de la casse : la passer partout ne fait que trouver plus.
        let motif = premiere.to_lowercase();
        // Avant Bash 5.2, `.*` trouve aussi `..`, que le disque n'énumère pas.
        if motif.starts_with('.') && peut_etre(&motif, "..") && self.suivre(ici.join(".."), suite, reste) {
            return true;
        }
        fs::read_dir(&ici).into_iter().flatten().flatten().any(|entree| {
            *reste = reste.saturating_sub(1);
            *reste == 0
                || peut_etre(&motif, &entree.file_name().to_string_lossy().to_lowercase())
                    && self.suivre(entree.path(), suite, reste)
        })
    }

    /// `chemin` existe-t-il ailleurs, liens suivis ? Tel que Linux et Git Bash le remontent (un lien avant son « .. »),
    /// et ses « .. » défaits d'abord (Windows).
    fn dehors(&self, chemin: &Path) -> bool {
        [physique(chemin), defait(chemin)]
            .iter()
            .any(|chemin| chemin.canonicalize().is_ok() && !(self.permis)(chemin))
    }
}

/// `chemin`, chacun de ses « .. » remonté depuis le vrai dossier.
fn physique(chemin: &Path) -> PathBuf {
    let mut ici = PathBuf::new();
    for partie in chemin.components() {
        if partie == Component::ParentDir {
            ici = ici.canonicalize().unwrap_or(ici);
            ici.pop();
        } else {
            ici.push(partie);
        }
    }
    ici
}

/// Une ligne qui ne fait que lire (`ne_fait_que_lire`), lancée dans `depart`, peut-elle lire ailleurs que dans ce qui
/// est `permis` ? `programme` : son interprète.
pub(in crate::commande) fn lit_dehors(
    ligne: &str,
    powershell: bool,
    depart: &Path,
    permis: &dyn Fn(&Path) -> bool,
    programme: &Path,
) -> bool {
    let juge = Juge {
        permis,
        git_bash: git_bash::racine(programme),
        powershell,
    };
    lire(ligne, powershell, depart).is_none_or(|lue| sort(&lue, &juge, depart))
}

fn sort(lue: &Lecture, juge: &Juge, depart: &Path) -> bool {
    // Avec une boucle ou un `if`, les dossiers viennent dans n'importe quel ordre : chaque commande peut être dans
    // chacun.
    let mut ici = if lue.blocs {
        match visites(depart, &lue.cd) {
            Some(dossiers) => dossiers,
            None => return true,
        }
    } else {
        vec![depart.to_owned()]
    };
    let mut passes = ici.clone();
    for etape in &lue.etapes {
        let Some(mots) = &etape.mots else {
            return true;
        };
        if ici.iter().any(|dossier| mots.iter().any(|mot| juge.mot(dossier, mot))) {
            return true;
        }
        let Some(libre) = etape.cd else {
            // Sans Workspace, le dossier de départ n'est pas à la conversation.
            if etape.parcourt && !ici.iter().all(|dossier| (juge.permis)(dossier)) {
                return true;
            }
            continue;
        };
        let vises = ici
            .iter()
            .flat_map(|dossier| mots.iter().map(move |vers| joindre(dossier, vers)));
        let Some(vises) = vises.collect::<Option<Vec<_>>>() else {
            return true;
        };
        // `cd -` revient à l'un des dossiers d'avant.
        let revient = mots.iter().any(|vers| vers == "-" || vers == "+");
        // Un `cd` vers un dossier absent échoue : la ligne reste où elle était.
        if lue.blocs || !libre || revient || !vises.iter().all(|vers| vers.is_dir()) {
            ici.extend(vises.into_iter().filter(|vers| vers.is_dir()));
        } else {
            ici = vises;
        }
        if revient {
            ici.extend(passes.iter().cloned());
        }
        ici.sort();
        ici.dedup();
        passes.extend(ici.iter().cloned());
    }
    false
}
