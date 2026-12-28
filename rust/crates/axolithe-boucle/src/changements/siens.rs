//! Ce qui, dans les travaux, est à une conversation sans Workspace, à relire sans rien demander : son journal des changements,
//! rejoué dans l'ordre. Écrire lui donne ce qui n'existait pas, ce qu'elle déplace garde son état, ce qui part ne l'est plus.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use axolithe_outils::Workspace;
use axolithe_outils::changements::{Acte, Avant, Etat, Issue};
use axolithe_outils::workspace::Sien;
use axolithe_store::changements::{Carnet, Fiche};

use super::{Cle, actes_de, issues_de};

/// Les endroits dont le journal parle, et s'ils sont à elle. Le plus proche de ceux qui couvrent un chemin le dit.
#[derive(Debug)]
struct Endroits {
    travaux: PathBuf,
    /// Chacun depuis les travaux : sans la lettre du disque, deux chemins se comparent dix fois plus vite sous Windows.
    ou: BTreeMap<PathBuf, bool>,
}

impl Endroits {
    fn court<'a>(&self, chemin: &'a Path) -> &'a Path {
        chemin.strip_prefix(&self.travaux).unwrap_or(chemin)
    }

    fn est_a_elle(&self, chemin: &Path) -> bool {
        self.court(chemin).ancestors().find_map(|ici| self.ou.get(ici)) == Some(&true)
    }

    /// `endroit` est à elle, ou non, avec tout ce qu'il y a dessous ; rend ce qu'on savait de là.
    fn poser(&mut self, endroit: &Path, sien: bool) -> Vec<(PathBuf, bool)> {
        let endroit = self.court(endroit);
        // Les chemins se rangent partie par partie : ceux de dessous se suivent.
        let dessous = self.ou.range(endroit.to_owned()..).map(|(la, _)| la);
        let dessous: Vec<PathBuf> = dessous.take_while(|la| la.starts_with(endroit)).cloned().collect();
        let su = dessous.iter().filter_map(|la| self.ou.remove_entry(la)).collect();
        self.ou.insert(endroit.to_owned(), sien);
        su
    }

    fn oublier(&mut self, endroit: &Path) {
        let endroit = self.court(endroit);
        self.ou.remove(endroit);
    }

    /// L'ancienne place n'est plus à elle ; la nouvelle l'est si l'ancienne l'était, et ce qu'on savait dessous suit.
    fn deplacer(&mut self, de: &Path, vers: &Path) {
        let a_elle = self.est_a_elle(de);
        let suivent = self.poser(de, false);
        self.poser(vers, a_elle);
        let (de, vers) = (self.court(de), self.court(vers));
        for (la, sien) in suivent {
            if let Ok(reste) = la.strip_prefix(de)
                && !reste.as_os_str().is_empty()
            {
                self.ou.insert(vers.join(reste), sien);
            }
        }
    }
}

/// Une conversation sans Workspace devant ses travaux (`Workspace::a_soi`).
#[derive(Debug)]
pub(super) struct SesTravaux {
    historique: PathBuf,
    conversation: String,
    /// Le chemin réel des travaux.
    travaux: PathBuf,
    /// Le dernier rejeu, et la longueur du journal qui l'a donné (`Carnet::longueur`).
    rejoue: Mutex<Option<(u64, Endroits)>>,
}

impl SesTravaux {
    pub(super) fn new(historique: &Path, conversation: &str, travaux: &Path) -> SesTravaux {
        SesTravaux {
            historique: historique.to_owned(),
            conversation: conversation.to_owned(),
            travaux: travaux.to_owned(),
            rejoue: Mutex::default(),
        }
    }
}

impl Sien for SesTravaux {
    fn tient(&self, reel: &Path) -> bool {
        // Le journal ne se lit que pour ce qui est dans les travaux.
        if !reel.starts_with(&self.travaux) {
            return false;
        }
        let Ok(carnet) = Carnet::de(&self.historique, &self.conversation) else {
            return false;
        };
        let mut rejoue = self.rejoue.lock().unwrap_or_else(PoisonError::into_inner);
        let longueur = carnet.longueur();
        if rejoue.as_ref().is_none_or(|(avant, _)| *avant != longueur) {
            let Ok(journal) = carnet.lire() else {
                return false;
            };
            *rejoue = Some((longueur, rejouer(&self.travaux, &journal.fiches)));
        }
        rejoue.as_ref().is_some_and(|(_, endroits)| endroits.est_a_elle(reel))
    }
}

/// Sans Workspace, ces travaux sont à la conversation (`Workspace::a_soi`).
pub(crate) fn ouvrir_a_soi(workspace: &Workspace, historique: &Path, conversation: &str) {
    if let Some(travaux) = workspace.travaux() {
        workspace.a_soi(Box::new(SesTravaux::new(historique, conversation, travaux)));
    }
}

/// Le journal dans l’ordre : chaque geste dit si l’endroit qu’il touche est à elle.
fn rejouer(travaux: &Path, fiches: &[Fiche]) -> Endroits {
    let mut endroits = Endroits {
        travaux: travaux.to_owned(),
        ou: BTreeMap::new(),
    };
    // Les actes déjà passés, pour savoir ce qu'une remise défait.
    let mut passes: HashMap<&str, Vec<Acte>> = HashMap::new();
    for fiche in fiches {
        // Ce qu'une commande a effacé de ce que sa réponse avait changé.
        let laisses: Vec<(PathBuf, Option<Etat>)> =
            serde_json::from_value(fiche.annonce["laisse"].clone()).unwrap_or_default();
        for (chemin, _) in laisses.iter().filter(|(_, reste)| reste.is_none()) {
            endroits.poser(chemin, false);
        }
        let actes = actes_de(&fiche.annonce);
        let issues = issues_de(fiche).unwrap_or_default();
        let defait: Option<Vec<Cle>> = serde_json::from_value(fiche.annonce["defait"].clone()).ok();
        for (rang, acte) in actes.iter().enumerate() {
            if issues.get(rang) == Some(&Issue::PasFait) {
                continue;
            }
            let vise = defait.as_ref().and_then(|cles| cles.get(rang));
            let defaits = vise.and_then(|(id, rang)| passes.get(id.as_str())?.get(*rang));
            match acte {
                // Dans une remise, seul un retrait défait rend : recréer un fichier modifié puis effacé ne le donne pas.
                Acte::Ecrit {
                    chemin,
                    avant,
                    dossiers,
                    ..
                } if defait.is_none() || matches!(defaits, Some(Acte::Retire { .. })) => {
                    // (Les travaux, s'il a fallu les refaire pour l'écrire, restent à tout le monde.)
                    for dossier in dossiers.iter().filter(|dossier| *dossier != travaux) {
                        endroits.poser(dossier, true);
                    }
                    if *avant == Avant::Absent {
                        endroits.poser(chemin, true);
                    }
                }
                Acte::Deplace { de, vers, .. } => endroits.deplacer(de, vers),
                Acte::Retire { chemin, .. } => {
                    endroits.poser(chemin, false);
                }
                Acte::Ecrit { .. } | Acte::Rien { .. } => {}
            }
            // Défaire retire les dossiers créés pour l'acte, sans le noter : ils ne sont plus à elle.
            for dossier in defaits.map_or(&[][..], |defait| defait.dossiers(None)) {
                endroits.oublier(dossier);
            }
        }
        passes.insert(&fiche.id, actes);
    }
    endroits
}
