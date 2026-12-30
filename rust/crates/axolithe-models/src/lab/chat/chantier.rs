//! Les fichiers d'une étude pendant qu'elle se fait : les petits à côté des notes du modèle, ceux qui pèsent là où il y a la place.
//! Finie, rien n'en reste, que ce qui se garde (`garder`). Arrêtée, les gros fichiers partent ; les petits, quelques mégaoctets, disent ce
//! qui est déjà appris, et la suivante reprend là. Coupée avec Axolithe, ou ratée, elle garde aussi ce que ses matrices ont entendu, des
//! minutes de lecture : jusqu'au lancement d'après, si personne ne la redemande.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::gros;
use super::notes::{Essai, textes};
use crate::conversion::notes_de;

/// Où va ce qui se garde d'une étude finie (`Carnet::gardes`).
#[derive(Debug, Clone)]
pub struct Gardes {
    pub importance: PathBuf,
    /// La note qui dit où est ce qu'entend chaque matrice : lui ne bouge pas.
    pub entendu: PathBuf,
    /// Ce que les cartes ont trouvé.
    pub trouve: PathBuf,
    /// Les réponses de l'original aux textes qui jugent ses versions, quand il a pu répondre.
    pub reponses: PathBuf,
    /// Ce qu'il a répondu à nos textes : ses versions en apprennent, aussi souvent qu'on le leur demande.
    pub lecons: PathBuf,
}

/// Le dossier d'une étude qui se fait, dans les notes de son modèle.
const EN_COURS: &str = "en-cours";
/// À qui sont les petits : d'un autre moteur, ou d'après d'autres textes, ils ne valent plus rien.
const POUR: &str = "pour.txt";
/// Où sont notés les fichiers qui pèsent, et à part ceux de ce qui est entendu : là, et dans les notes d'un modèle étudié.
const NOTE: &str = "passage.json";
pub(super) const ENTENDU: &str = "entendu.json";
/// Elle a déjà attendu un lancement qu'on la redemande.
const ATTEND: &str = "attend.txt";
const ESSAIS: &str = "essais.json";
/// Le nom de la version légère, et de ce qu'elle entend.
const LEGERE: &str = "legere";
/// Ce que les cartes ont trouvé, une ligne chaque fois.
pub(super) const TROUVE: &str = "trouve.lignes";
pub(super) const REPONSES: &str = "reponses.npz";
pub(super) const LECONS: &str = "lecons.npz";
/// Les essais d'effacer un fichier encore tenu par un programme tout juste arrêté : dix secondes.
const PATIENCE: usize = 20;
const PAS: Duration = Duration::from_millis(500);

#[derive(Debug)]
pub struct Chantier {
    ici: PathBuf,
    /// Le modèle en 16 bits, et sa version légère.
    seize: PathBuf,
    legere: PathBuf,
}

/// Comment une étude s'arrête.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Issue {
    Finie,
    /// Arrêtée par l'utilisateur, ou faute de disque : la place lui revient.
    Laissee,
    /// Autre chose l'a arrêtée : redemandée, elle retrouvera ce qu'elle a entendu.
    Ratee,
    /// Axolithe se ferme.
    Suspendue,
}

/// Le dossier des notes de tous les modèles, d'un chantier.
fn lab(ici: &Path) -> &Path {
    ici.ancestors().nth(2).unwrap_or(ici)
}

/// Efface les fichiers de cette note du chantier ; faux si l'un d'eux résiste.
fn rendre(ici: &Path, note: &str) -> bool {
    gros::effacer(&ici.join(note), lab(ici))
}

/// Efface les gros fichiers qu'une étude a laissés ; faux si l'un d'eux résiste.
fn alleger(ici: &Path) -> bool {
    let _ = fs::remove_file(ici.join(ATTEND));
    let partis = [NOTE, ENTENDU].map(|note| rendre(ici, note));
    partis == [true; 2]
}

/// Efface tout.
fn effacer(ici: &Path) -> bool {
    let _ = alleger(ici) && fs::remove_dir_all(ici).is_ok();
    !ici.exists()
}

/// Ce que la fabrique note à côté de ce qu'elle a entendu : ce qui y est, et où (`runner/factory/heard.py`).
pub(super) fn lignes(entendu: &Path) -> PathBuf {
    let mut nom = entendu.as_os_str().to_owned();
    nom.push(".lines");
    PathBuf::from(nom)
}

impl Chantier {
    /// `notes` : le dossier des notes du modèle ; `passage` : celui des fichiers qui pèsent ; `cle` : à qui ils sont ; `moteur` : celui
    /// qui étudie.
    pub fn ouvrir(notes: &Path, passage: &Path, cle: &str, moteur: &str) -> io::Result<Chantier> {
        let ici = notes.join(EN_COURS);
        let pour = format!("{moteur}\n{}", textes::empreinte());
        let les_siens = fs::read_to_string(ici.join(POUR)).is_ok_and(|dit| dit == pour);
        let nom = |quoi: &str| passage.join(format!("{cle}-{quoi}.gguf"));
        let entendu = nom(LEGERE).with_extension("entendu");
        // (Lui d'abord : tant qu'il résiste, ce qui le décrit reste.)
        let entendu = [entendu.clone(), lignes(&entendu)];
        let libre = match les_siens {
            // Ce qu'une étude coupée avait entendu, là où celle-ci l'écrirait.
            true if gros::notes(&ici.join(ENTENDU)) == entendu => {
                let _ = fs::remove_file(ici.join(ATTEND));
                rendre(&ici, NOTE)
            }
            true => alleger(&ici),
            false => effacer(&ici),
        };
        if !libre {
            return Err(io::Error::other(format!("{} est encore tenu", ici.display())));
        }
        fs::create_dir_all(&ici)?;
        fs::create_dir_all(passage)?;
        let chantier = Chantier {
            ici,
            seize: nom("16-bits"),
            legere: nom(LEGERE),
        };
        fs::write(chantier.ici.join(POUR), pour)?;
        // Avec la version légère, ce qui se note à côté d'elle le temps de l'écrire.
        let [journal, entete] = notes_de(&chantier.legere);
        let passent = [chantier.seize.clone(), chantier.legere.clone(), journal, entete];
        gros::noter(&chantier.ici.join(NOTE), &passent)?;
        gros::noter(&chantier.ici.join(ENTENDU), &entendu)?;
        // Une étude finie qui se refait, pour ce qu'entendent ses matrices, garde ce qu'elle a trouvé.
        for garde in [TROUVE, REPONSES] {
            let (fini, ici) = (notes.join(garde), chantier.ici.join(garde));
            if fini.is_file() && !ici.is_file() {
                fs::copy(&fini, &ici)?;
            }
        }
        Ok(chantier)
    }

    pub fn seize(&self) -> PathBuf {
        self.seize.clone()
    }

    pub fn legere(&self) -> PathBuf {
        self.legere.clone()
    }

    /// Elle est là, en entier : ce qui se note à côté d'elle le temps de l'écrire n'y est plus.
    pub fn legere_entiere(&self) -> bool {
        self.legere.is_file() && !notes_de(&self.legere).iter().any(|note| note.exists())
    }

    pub fn textes(&self) -> PathBuf {
        self.ici.join("textes.txt")
    }

    pub fn types(&self) -> PathBuf {
        self.ici.join("types.txt")
    }

    /// Ce que l'étude par les cartes demande, ce qu'elle trouve, et ce qu'entend chaque matrice : quelques gigaoctets, à côté de la version
    /// qui lit.
    pub fn demande(&self) -> PathBuf {
        self.ici.join("etude.json")
    }

    pub fn trouve(&self) -> PathBuf {
        self.ici.join(TROUVE)
    }

    pub fn entendu(&self) -> PathBuf {
        self.legere.with_extension("entendu")
    }

    pub fn reponses(&self) -> PathBuf {
        self.ici.join(REPONSES)
    }

    pub fn lecons(&self) -> PathBuf {
        self.ici.join(LECONS)
    }

    /// L'importance de chaque colonne, entière ; puis la même avec les essais de la sonde.
    pub fn importance(&self) -> PathBuf {
        self.ici.join("importance.gguf")
    }

    /// Elle, tant qu'elle s'écrit.
    pub fn importance_commencee(&self) -> PathBuf {
        self.ici.join("importance.part.gguf")
    }

    /// Les essais de la sonde, quand elle a fini.
    pub fn essais(&self) -> Option<Vec<Essai>> {
        serde_json::from_slice(&fs::read(self.ici.join(ESSAIS)).ok()?).ok()
    }

    pub fn noter_les_essais(&self, essais: &[Essai]) -> io::Result<()> {
        axolithe_core::fichiers::ecrire_entier(&self.ici.join(ESSAIS), &serde_json::to_vec(essais)?)
    }

    /// Ce que le moteur garde de ses notes, d'un lancement à l'autre.
    pub fn etat(&self) -> PathBuf {
        self.ici.join("etat.bpw_state")
    }

    /// Ce qui se garde sort du chantier : l'importance ; et, d'une étude par les cartes, ce qu'elle a trouvé et ce qu'entend chaque matrice.
    pub fn garder(&self, gardes: &Gardes) -> io::Result<()> {
        self.garder_l_entendu(gardes)?;
        sortir(&[
            (self.importance(), &gardes.importance),
            (self.trouve(), &gardes.trouve),
            (self.reponses(), &gardes.reponses),
        ])
    }

    /// Seulement ce qui se relit : ce qu'entend chaque matrice, et ce que répond l'original. Le reste était déjà su. Des gigaoctets : ils
    /// restent où ils ont été écrits, et c'est leur note qui change de place.
    pub fn garder_l_entendu(&self, gardes: &Gardes) -> io::Result<()> {
        sortir(&[(self.lecons(), &gardes.lecons)])?;
        let note = self.ici.join(ENTENDU);
        let entendu = gros::notes(&note);
        if entendu.is_empty() || !entendu.iter().all(|chemin| chemin.is_file()) {
            return Ok(());
        }
        // Celui d'avant, s'il était ailleurs.
        if gros::notes(&gardes.entendu) != entendu {
            gros::effacer(&gardes.entendu, lab(&self.ici));
        }
        axolithe_core::fichiers::renommer_avec_reessai(&note, &gardes.entendu, 20)
    }

    /// Le chantier fini : plus rien n'en reste ; laissé en route, ce qui reprendra. Un outil tout juste arrêté tient encore un instant ce
    /// qu'il écrivait.
    pub async fn fermer(self, issue: Issue) {
        let ranger = match issue {
            Issue::Finie => effacer,
            Issue::Laissee => alleger,
            Issue::Suspendue => |ici: &Path| rendre(ici, NOTE),
            // (Au premier manque de place, ou au lancement suivant, elle ne l'attend plus.)
            Issue::Ratee => |ici: &Path| fs::write(ici.join(ATTEND), "").is_ok() && rendre(ici, NOTE),
        };
        for _ in 0..PATIENCE {
            if ranger(&self.ici) {
                return;
            }
            tokio::time::sleep(PAS).await;
        }
        tracing::warn!("lab, étude pas nettoyée : {}", self.ici.display());
    }
}

/// Ces fichiers, ceux qui y sont, prennent leur place dans les notes du modèle.
fn sortir(sortent: &[(PathBuf, &PathBuf)]) -> io::Result<()> {
    for (de, vers) in sortent.iter().filter(|(de, _)| de.is_file()) {
        axolithe_core::fichiers::renommer_avec_reessai(de, vers, 20)?;
    }
    Ok(())
}

/// Au lancement : les gros fichiers qu'une étude coupée avec Axolithe a laissés dans les notes d'un modèle. Ce qu'elle a entendu reste cette
/// fois-ci ; à la suivante, personne ne l'a redemandé.
pub fn nettoyer(notes: &Path) {
    let ici = notes.join(EN_COURS);
    if !ici.exists() {
        return;
    }
    let propre = if ici.join(ATTEND).exists() {
        alleger(&ici)
    } else {
        if ici.join(ENTENDU).is_file() {
            let _ = fs::write(ici.join(ATTEND), "");
        }
        rendre(&ici, NOTE)
    };
    if !propre {
        tracing::warn!("lab, étude coupée pas nettoyée : {}", ici.display());
    }
}

/// Ce qu'une étude coupée a déjà entendu de ce modèle : dans quel dossier, et combien d'octets.
pub fn commence(notes: &Path) -> Option<(PathBuf, u64)> {
    let siens = gros::notes(&notes.join(EN_COURS).join(ENTENDU));
    let entendu = siens.first()?;
    let octets = fs::metadata(entendu).ok()?.len();
    Some((entendu.parent()?.to_path_buf(), octets))
}

/// Le modèle est parti : tout ce que son étude avait commencé s'efface.
pub fn oublier(notes: &Path) {
    let ici = notes.join(EN_COURS);
    if !effacer(&ici) {
        tracing::warn!("lab, étude pas effacée : {}", ici.display());
    }
}

/// La place manque : ce qu'attend une étude coupée s'en va. Vrai quand cela en a rendu.
pub fn ne_plus_attendre(notes: &Path) -> bool {
    let ici = notes.join(EN_COURS);
    ici.join(ATTEND).exists() && fs::remove_file(ici.join(ATTEND)).is_ok() && rendre(&ici, ENTENDU)
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Le disque où une étude écrivait est débranché : elle se refait ailleurs, et ce qui y est resté s'efface quand il revient.
    #[test]
    fn ce_qui_est_reste_sur_un_disque_debranche_part_a_son_retour() {
        let racine = tempfile::tempdir().unwrap();
        let ici = |nom: &str| racine.path().join(nom);
        let (lab, passage) = (ici("lab"), ici("amovible").join("Axolithe-temporaire"));
        let notes = lab.join("cle");
        let carnet = super::super::Carnet::new(lab);
        let chantier = Chantier::ouvrir(&notes, &passage, "cle", "b1").unwrap();
        fs::write(chantier.legere(), b"gros").unwrap();
        fs::write(chantier.entendu(), b"gros aussi").unwrap();
        fs::rename(ici("amovible"), ici("range")).unwrap();
        carnet.nettoyer();
        assert!(Chantier::ouvrir(&notes, &notes, "cle", "b1").is_ok());
        carnet.nettoyer();
        carnet.nettoyer();
        fs::rename(ici("range"), ici("amovible")).unwrap();
        assert!(chantier.legere().exists());
        carnet.nettoyer();
        assert!(ici("amovible").exists() && !passage.exists());
    }

    #[test]
    fn une_etude_laissee_en_route_garde_ce_qu_elle_sait_et_rend_la_place() {
        let racine = tempfile::tempdir().unwrap();
        let notes = racine.path().join("lab").join("cle");
        let passage = racine.path().join("Axolithe-temporaire");
        let ouvrir = |moteur: &str| Chantier::ouvrir(&notes, &passage, "cle", moteur).unwrap();
        let chantier = ouvrir("b1");
        fs::write(chantier.legere(), b"gros").unwrap();
        fs::write(chantier.importance(), b"petit").unwrap();
        fs::write(chantier.entendu(), b"gros aussi").unwrap();
        // Coupée avec Axolithe : le lancement suivant rend la place, sauf ce qu'elle a entendu. Redemandée, elle le retrouve.
        nettoyer(&notes);
        assert!(!chantier.legere().exists() && chantier.entendu().exists());
        assert!(ouvrir("b1").entendu().exists());
        // Personne ne la redemande : au lancement d'après, tout est parti, le dossier fait pour cela compris.
        nettoyer(&notes);
        nettoyer(&notes);
        assert!(!passage.exists() && chantier.importance().exists());
        // La place a manqué entre-temps : pareil, et ce n'est rendu qu'une fois.
        fs::write(ouvrir("b1").entendu(), b"gros encore").unwrap();
        assert!(!ne_plus_attendre(&notes));
        nettoyer(&notes);
        assert!(ne_plus_attendre(&notes) && !ne_plus_attendre(&notes) && !passage.exists());
        // Ratée, elle l'attend aussi ; arrêtée par l'utilisateur, non.
        let fermer = |issue: Issue| {
            let chantier = ouvrir("b1");
            fs::write(chantier.entendu(), b"gros").unwrap();
            fs::write(notes_de(&chantier.legere())[0].clone(), b"son journal").unwrap();
            let entendu = chantier.entendu();
            futures_util::future::FutureExt::now_or_never(chantier.fermer(issue)).unwrap();
            assert!(!notes_de(&passage.join("cle-legere.gguf"))[0].exists());
            entendu.exists()
        };
        assert!(fermer(Issue::Ratee) && ne_plus_attendre(&notes));
        assert!(fermer(Issue::Suspendue) && !fermer(Issue::Laissee) && !passage.exists());
        // Reprise par le même moteur, elle retrouve ce qu'elle savait ; un autre recommence.
        assert!(ouvrir("b1").importance().exists());
        assert!(!ouvrir("b2").importance().exists());
        assert!(effacer(&notes.join(EN_COURS)) && !notes.join(EN_COURS).exists());
    }
}
