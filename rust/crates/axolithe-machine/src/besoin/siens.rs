//! Ce qui est à Axolithe parmi les programmes qui tournent.

use sysinfo::{Pid, Process, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// Ce qui est à Axolithe, par numéro de processus.
#[derive(Debug, Clone, Default)]
pub struct Siens {
    /// Tout ce qu'il a lancé, sa fenêtre comprise : ce qu'ils dessinent n'est à personne d'autre.
    pub tous: Vec<u32>,
    /// Chacun de ses moteurs, ce qu'il a lancé compris : ce qu'ils tiennent d'une carte peut être rendu.
    pub moteurs: Vec<Vec<u32>>,
}

/// Les programmes qui tournent en ce moment.
pub struct Programmes(System);

impl Programmes {
    pub fn lire() -> Programmes {
        let mut systeme = System::new();
        let exe = ProcessRefreshKind::nothing().with_exe(UpdateKind::Always);
        systeme.refresh_processes_specifics(ProcessesToUpdate::All, true, exe);
        Programmes(systeme)
    }

    /// Celui-ci, puis celui qui l'a lancé, et ainsi de suite.
    fn lignee(&self, pid: Pid) -> impl Iterator<Item = &Process> {
        let parent = |processus: &&Process| self.0.process(processus.parent()?);
        // (Un numéro repris par un autre programme peut faire une boucle : bornée par leur nombre.)
        std::iter::successors(self.0.process(pid), parent).take(self.0.processes().len())
    }

    /// Ceux que `voulu` désigne.
    pub fn choisir(&self, voulu: impl Fn(&Process) -> bool) -> Vec<u32> {
        let tous = self.0.processes().iter();
        tous.filter(|(_, processus)| voulu(processus))
            .map(|(pid, _)| pid.as_u32())
            .collect()
    }

    /// Ceux que `voulu` désigne, et tout ce qu'ils ont lancé.
    pub fn issus(&self, voulu: impl Fn(&Process) -> bool) -> Vec<u32> {
        self.choisir(|processus| self.lignee(processus.pid()).any(&voulu))
    }

    /// Ce programme et ces moteurs (rien : celui-là ne tourne pas). La fenêtre qui a lancé ce serveur est le même programme :
    /// elle est à lui aussi.
    pub fn d_ici(&self, moteurs: &[Option<u32>]) -> Siens {
        let ici = Pid::from_u32(std::process::id());
        let nom = self.0.process(ici).and_then(|moi| moi.exe()?.file_name());
        let le_meme = |processus: &&Process| nom.is_some() && processus.exe().and_then(|exe| exe.file_name()) == nom;
        let premier = self.lignee(ici).take_while(le_meme).last().map_or(ici, Process::pid);
        let du_moteur = |moteur: &Option<u32>| {
            let sien = moteur.map(Pid::from_u32);
            sien.map_or_else(Vec::new, |sien| self.issus(|processus| processus.pid() == sien))
        };
        Siens {
            tous: self.issus(|processus| processus.pid() == premier),
            moteurs: moteurs.iter().map(du_moteur).collect(),
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn ce_programme_et_son_moteur_se_reconnaissent() {
        let moi = std::process::id();
        let lus = Programmes::lire().d_ici(&[Some(moi), None]);
        assert!(lus.tous.contains(&moi));
        assert!(lus.moteurs[0].contains(&moi));
        assert!(lus.moteurs[1].is_empty());
        // Le système, ou ce qui a lancé l'essai, n'est pas à lui.
        assert!(!lus.tous.contains(&1) && !lus.tous.contains(&4));
    }
}
