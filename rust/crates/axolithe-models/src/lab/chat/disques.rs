//! Où écrire ce qui ne fait que passer, et ce qui reste sur chaque disque.

use std::io;
use std::path::{Path, PathBuf};

use crate::conversion::place_voulue;

/// Le dossier fait pour cela, là où Axolithe n'a rien à lui.
pub const AILLEURS: &str = "Axolithe-temporaire";

/// Les disques de cet ordinateur ; les essais donnent les leurs.
pub trait Disques: Send + Sync {
    /// Ce qui reste libre là où est ce dossier, fait ou non.
    fn libre(&self, dossier: &Path) -> io::Result<u64>;

    /// Ces deux dossiers se partagent-ils la même place ?
    fn le_meme(&self, un: &Path, autre: &Path) -> bool;

    /// La racine de chaque disque fixe.
    fn fixes(&self) -> Vec<PathBuf>;
}

/// Les vrais.
pub struct CeuxDIci;

impl Disques for CeuxDIci {
    fn libre(&self, dossier: &Path) -> io::Result<u64> {
        axolithe_core::disque::place(dossier).map(|place| place.libre)
    }

    fn le_meme(&self, un: &Path, autre: &Path) -> bool {
        meme_disque(un, autre)
    }

    fn fixes(&self) -> Vec<PathBuf> {
        axolithe_machine::disques::fixes()
    }
}

/// Lu sur leur plus proche parent qui existe : l'un des deux n'est peut-être pas fait.
#[cfg(unix)]
fn meme_disque(un: &Path, autre: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let sien = |chemin: &Path| {
        chemin
            .ancestors()
            .find_map(|ici| std::fs::metadata(ici).ok())
            .map(|infos| infos.dev())
    };
    sien(un) == sien(autre)
}

/// Sous Windows, leur lettre le dit.
#[cfg(not(unix))]
fn meme_disque(un: &Path, autre: &Path) -> bool {
    let sien = |chemin: &Path| {
        chemin
            .components()
            .next()
            .map(|debut| debut.as_os_str().to_ascii_lowercase())
    };
    sien(un) == sien(autre)
}

/// Les dossiers où écrire en passant, du préféré au dernier : ceux donnés, puis un sur chacun des disques fixes.
pub fn dossiers(disques: &dyn Disques, preferes: &[&Path]) -> Vec<PathBuf> {
    let ailleurs = disques.fixes().into_iter().map(|racine| racine.join(AILLEURS));
    preferes
        .iter()
        .map(|dossier| dossier.to_path_buf())
        .chain(ailleurs)
        .collect()
}

/// Ce qu'une étude écrit sur un disque et n'y laisse pas, en octets : ce qui ne sert qu'à lire nos textes (le modèle en 16 bits, ou une
/// version légère) ; et ce qu'entendent ses matrices, qui attend une version.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EnPassant {
    pub lecteur: u64,
    pub entendu: u64,
}

impl EnPassant {
    pub fn tout(&self) -> u64 {
        self.lecteur.saturating_add(self.entendu)
    }

    /// Ce qu'il en reste à écrire là où une étude coupée en a déjà entendu tant.
    pub fn reste(&self, entendu: u64) -> EnPassant {
        EnPassant {
            entendu: self.entendu.saturating_sub(entendu),
            ..*self
        }
    }

    /// Ce qu'il en faut au plus fort sur un disque où une version de tant d'octets s'écrit ensuite : ce qui a lu est alors parti.
    pub fn puis(&self, version: u64) -> u64 {
        self.entendu.saturating_add(self.lecteur.max(version))
    }
}

/// Le premier de ces dossiers dont le disque peut porter ce passage, avec la version qui s'écrira ensuite, si c'est sur le même
/// (`ensuite` : dans quel dossier, et combien d'octets).
pub fn ou_passer(
    disques: &dyn Disques,
    passage: &EnPassant,
    dossiers: &[PathBuf],
    ensuite: Option<(&Path, u64)>,
) -> Option<PathBuf> {
    let recoit = |dossier: &&PathBuf| {
        let octets = match ensuite {
            Some((autre, version)) if disques.le_meme(dossier, autre) => passage.puis(version),
            Some(_) | None => passage.tout(),
        };
        ou_ecrire(disques, octets, std::slice::from_ref(*dossier)).is_some()
    };
    dossiers.iter().find(recoit).cloned()
}

/// Le disque de ce fichier est là : s'il n'y est pas, c'est qu'il n'existe plus. (Le dossier fait pour cela, lui, s'en va avec son dernier
/// fichier.)
pub fn joignable(fichier: &Path) -> bool {
    let dossier = fichier.parent().unwrap_or(Path::new(""));
    let dossier = match dossier.parent() {
        Some(parent) if dossier.ends_with(AILLEURS) => parent,
        Some(_) | None => dossier,
    };
    dossier.is_dir()
}

/// Le premier de ces dossiers dont le disque peut recevoir tant d'octets, et en garder un peu.
pub fn ou_ecrire(disques: &dyn Disques, octets: u64, dossiers: &[PathBuf]) -> Option<PathBuf> {
    let recoit = |dossier: &&PathBuf| {
        disques
            .libre(dossier)
            .is_ok_and(|libre| libre >= place_voulue(octets, 0))
    };
    dossiers.iter().find(recoit).cloned()
}

/// Le dossier fait pour cela s'en va avec son dernier fichier.
pub fn ranger(dossier: &Path) {
    if dossier.ends_with(AILLEURS) {
        // (Encore plein, il reste : quelqu'un d'autre y écrit.)
        let _ = std::fs::remove_dir(dossier);
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Trois dossiers, un par disque ; un même disque quand leur nom commence pareil.
    struct Trois;

    impl Disques for Trois {
        fn libre(&self, dossier: &Path) -> io::Result<u64> {
            let mio: u64 = match dossier.to_str() {
                Some("plein") => 10,
                Some("juste") => 100,
                _ => 10_000,
            };
            Ok(mio << 20)
        }

        fn le_meme(&self, un: &Path, autre: &Path) -> bool {
            un == autre
        }

        fn fixes(&self) -> Vec<PathBuf> {
            Vec::new()
        }
    }

    #[test]
    fn ce_qui_passe_va_au_premier_disque_qui_a_la_place() {
        let siens = ["plein", "juste", "grand"].map(PathBuf::from);
        // (Il en reste toujours un peu : cent Mio libres n'en reçoivent pas cent.)
        assert_eq!(ou_ecrire(&Trois, 100 << 20, &siens), Some("grand".into()));
        assert_eq!(ou_ecrire(&Trois, 20_000 << 20, &siens), None);
    }

    #[test]
    fn une_version_qui_s_ecrit_ensuite_compte_sur_son_disque_seulement() {
        let mio = |combien: u64| combien << 20;
        let passage = EnPassant {
            lecteur: mio(3000),
            entendu: mio(4000),
        };
        let siens = ["grand", "autre"].map(PathBuf::from);
        let ou = |version: u64| ou_passer(&Trois, &passage, &siens, Some((Path::new("grand"), mio(version))));
        // Dix gigaoctets, deux gardés libres : ce qui a lu est parti quand la version s'écrit.
        assert_eq!(ou(3900), Some("grand".into()));
        // Avec elle, il en manquerait : l'autre disque.
        assert_eq!(ou(4000), Some("autre".into()));
        assert_eq!(ou_passer(&Trois, &passage, &siens[..0], None), None);
    }

    #[test]
    fn un_dossier_et_celui_qu_il_contiendra_sont_sur_le_meme_disque() {
        let ici = tempfile::tempdir().unwrap();
        assert!(CeuxDIci.le_meme(ici.path(), &ici.path().join("pas").join("encore")));
        #[cfg(windows)]
        assert!(
            meme_disque(Path::new("d:\\a"), Path::new("D:\\b")) && !meme_disque(Path::new("C:\\a"), Path::new("D:\\a"))
        );
    }
}
