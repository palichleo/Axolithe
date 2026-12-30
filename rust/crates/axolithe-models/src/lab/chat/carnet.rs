//! Ce qui se retient d'un original : ce que le moteur en a dit, pour ne le lui demander qu'une fois, et ce qu'une étude en a appris.
//! Le fichier est reconnu à ce qu'il contient, pas à son nom : renommé ou déplacé, il garde ses notes ; remplacé, il les perd.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::chantier::{self, ENTENDU, Gardes};
use super::disques::joignable;
use super::dossier::Seize;
use super::fiche::Fiche;
use super::gros;
use super::notes::Notes;
use super::original::Original;
use super::prevision::Compte;
use crate::gguf::nature;
use crate::origine::{self, Marque};

/// Un fichier tel qu'il est : son chemin, sa taille, sa date.
type Fichier = (PathBuf, u64, SystemTime);

/// Ce que cette version d'Axolithe lit de ce que le moteur dit : une note qui n'en dit pas autant se redemande.
const FORME: u32 = 5;

/// Les mélanges de l'outil du moteur que l'on trouve partout ; celui que presque tout le monde prend ; et le plus léger, qu'un nom de
/// fichier peut dire et que la page ne montre pas.
pub const CONNUS: [&str; 6] = ["Q8_0", "Q6_K", "Q5_K_M", ORDINAIRE, "Q3_K_M", DERNIER];
pub const ORDINAIRE: &str = "Q4_K_M";
pub const DERNIER: &str = "Q2_K";

/// Le type que l'outil donne à chaque tenseur, dans un de ses mélanges.
pub type Melange = BTreeMap<String, String>;

/// Ce que le moteur dit d'un original.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Etude {
    #[serde(default)]
    pub forme: u32,
    /// Le moteur qui l'a dit : un autre ne compte peut-être pas pareil.
    pub moteur: String,
    pub original: Original,
    /// Ce que son en-tête dit de lui : un modèle livré en dossier n'en a plus une fois décrit, et c'est à lui que son devineur se reconnaît.
    #[serde(default)]
    pub entete: nature::Fiche,
    pub comptes: Vec<Compte>,
    /// Son plus long contexte.
    #[serde(default)]
    pub max: u32,
    /// Ce que le moteur prend pour lui faire lire nos textes, ses poids à part ; rien : il n'a pas pu le dire.
    #[serde(default)]
    pub travail: Option<u64>,
    /// Ses mélanges connus (`CONNUS`), pour ce modèle : à quoi nos versions se comparent.
    #[serde(default)]
    pub connus: BTreeMap<String, Melange>,
    /// D'un original livré en dossier : ce que son passage en GGUF écrira.
    #[serde(default)]
    pub seize: Option<Seize>,
}

/// Ce qu'entend chaque matrice d'un modèle étudié a déjà attendu un lancement qu'on en écrive une version.
const ATTEND: &str = "entendu.attend";

/// Les moteurs que les cartes ne connaissent pas, chacun avec l'Axolithe qui l'a vu.
const INCONNUS: &str = "moteurs-inconnus.json";

/// Pourquoi les cartes ne peuvent rien avec un moteur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Refus {
    /// Ses structures ne sont pas celles qu'elles connaissent.
    Inconnu,
    /// Il ne calcule pas sur elles.
    SansCuda,
}

/// Ce qu'entend ce modèle sert à une version : tant qu'il est tenu, personne ne l'efface.
pub struct Tenu {
    tenus: Arc<Mutex<Vec<String>>>,
    cle: String,
}

impl Drop for Tenu {
    fn drop(&mut self) {
        let mut tenus = self.tenus.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(rang) = tenus.iter().position(|cle| *cle == self.cle) {
            tenus.swap_remove(rang);
        }
    }
}

/// Ce moteur, vu par cet Axolithe.
fn vu_par(marque: &str) -> String {
    format!("{}|{marque}", axolithe_core::VERSION)
}

/// Les notes de tous les originaux, un dossier chacun.
pub struct Carnet {
    dossier: PathBuf,
    empreintes: Mutex<HashMap<Vec<Fichier>, String>>,
    marques: Mutex<HashMap<Fichier, Option<Marque>>>,
    /// Ceux dont une version se sert (`tenir`).
    tenus: Arc<Mutex<Vec<String>>>,
}

fn etat(chemin: &Path) -> io::Result<Fichier> {
    let infos = fs::metadata(chemin)?;
    Ok((chemin.to_path_buf(), infos.len(), infos.modified()?))
}

impl Carnet {
    pub fn new(dossier: PathBuf) -> Self {
        Carnet {
            dossier,
            empreintes: Mutex::default(),
            marques: Mutex::default(),
            tenus: Arc::default(),
        }
    }

    /// L'empreinte d'un modèle, tous ses morceaux compris ; lue une fois par fichier (quelques Mo).
    pub fn empreinte(&self, chemin: &Path) -> io::Result<String> {
        let siens = super::fichiers(chemin);
        let cle = siens.iter().map(|un| etat(un)).collect::<io::Result<Vec<_>>>()?;
        let connues = || self.empreintes.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(connue) = connues().get(&cle) {
            return Ok(connue.clone());
        }
        let empreinte = origine::empreinte(&siens)?;
        connues().insert(cle, empreinte.clone());
        Ok(empreinte)
    }

    /// Ce qu'un GGUF entier dit de lui, s'il a été fait ici ; lu une fois par fichier : il est après tout un vocabulaire.
    pub fn marque(&self, chemin: &Path) -> Option<Marque> {
        let cle = etat(chemin).ok()?;
        let connues = || self.marques.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(connue) = connues().get(&cle) {
            return connue.clone();
        }
        let marque = origine::marque(chemin);
        connues().insert(cle, marque.clone());
        marque
    }

    /// Le dossier des notes d'un modèle.
    pub fn dossier(&self, cle: &str) -> PathBuf {
        self.dossier.join(cle)
    }

    /// Au lancement : ce qu'une étude coupée avec Axolithe a laissé, et les en-têtes écrits pour prévoir, effacés. Ils n'occupent presque rien, mais disent
    /// la taille du modèle entier, et la prennent sur un disque sans fichiers à trous.
    pub fn nettoyer(&self) {
        let dedans = |dossier: &Path| {
            fs::read_dir(dossier)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entree| entree.path())
        };
        gros::effacer_les_absents(&self.dossier);
        dedans(&self.dossier).for_each(|notes| chantier::nettoyer(&notes));
        self.oublier_les_parties();
        for reste in dedans(&self.dossier).flat_map(|notes| dedans(&notes).collect::<Vec<_>>()) {
            let en_tete = reste.extension().is_some_and(|genre| genre == "gguf");
            if let Some(erreur) = en_tete.then(|| fs::remove_file(&reste).err()).flatten() {
                tracing::warn!("lab, {} : {erreur}", reste.display());
            }
        }
    }

    fn etude_dans(&self, cle: &str) -> PathBuf {
        self.dossier(cle).join("etude.json")
    }

    pub fn etude(&self, cle: &str, moteur: &str) -> Option<Etude> {
        let etude: Etude = serde_json::from_slice(&fs::read(self.etude_dans(cle)).ok()?).ok()?;
        (etude.moteur == moteur && etude.forme == FORME).then_some(etude)
    }

    pub fn retenir(&self, cle: &str, etude: &Etude) -> io::Result<()> {
        let etude = Etude {
            forme: FORME,
            ..etude.clone()
        };
        self.ecrire(&self.etude_dans(cle), &etude)
    }

    fn ecrire(&self, fichier: &Path, quoi: &impl Serialize) -> io::Result<()> {
        fs::create_dir_all(fichier.parent().unwrap_or(&self.dossier))?;
        axolithe_core::fichiers::ecrire_entier(fichier, &serde_json::to_vec(quoi)?)
    }

    fn notes_dans(&self, cle: &str) -> PathBuf {
        self.dossier(cle).join("notes.json")
    }

    /// L'importance de chaque colonne, gardée avec les notes : l'arrondi protège celles qui travaillent.
    pub fn importance(&self, cle: &str) -> PathBuf {
        self.dossier(cle).join("importance.imatrix")
    }

    /// Ce qu'entend chacune de ses matrices, en entier, là où une étude des cartes l'a écrit : l'erreur d'un poids s'y rattrape sur les
    /// suivants. Des gigaoctets, qui ne servent qu'à écrire : ils restent pour les versions suivantes, qui les reliraient en quelques minutes,
    /// jusqu'à ce que la place manque (`rendre_la_place`), que l'utilisateur la reprenne, ou que personne n'en veuille plus (`vieillir`).
    pub fn entendu(&self, cle: &str) -> Option<PathBuf> {
        let [entendu, lignes] = <[PathBuf; 2]>::try_from(gros::notes(&self.dossier(cle).join(ENTENDU))).ok()?;
        // (Sa dernière ligne le dit : `runner/factory/study.py`.)
        let entier =
            |ligne: &str| serde_json::from_str::<Value>(ligne).is_ok_and(|dite| dite["about"]["whole"] == true);
        let dites = fs::read_to_string(lignes).ok()?;
        (entendu.is_file() && dites.lines().rev().any(entier)).then_some(entendu)
    }

    /// Où va ce qu'une étude finie garde. Ce que les cartes ont trouvé ne se cherche qu'une fois : l'énergie de chaque type, et ce que
    /// chaque sorte de texte en sent, matrice par matrice.
    pub fn gardes(&self, cle: &str) -> Gardes {
        Gardes {
            importance: self.importance(cle),
            entendu: self.dossier(cle).join(ENTENDU),
            trouve: self.dossier(cle).join(chantier::TROUVE),
            reponses: self.dossier(cle).join(chantier::REPONSES),
            lecons: self.dossier(cle).join(chantier::LECONS),
        }
    }

    /// Ce qu'une étude coupée en a déjà entendu : dans quel dossier, et combien d'octets. Reprise là, elle ne demande que le reste.
    pub fn commence(&self, cle: &str) -> Option<(PathBuf, u64)> {
        chantier::commence(&self.dossier(cle))
    }

    /// Personne n'effacera ce qu'entend ce modèle tant que ceci vit.
    pub fn tenir(&self, cle: &str) -> Tenu {
        let mut tenus = self.tenus.lock().unwrap_or_else(PoisonError::into_inner);
        tenus.push(cle.to_string());
        Tenu {
            tenus: self.tenus.clone(),
            cle: cle.to_string(),
        }
    }

    /// Vrai quand il y était. Un fichier qui résiste garde sa note : le lancement suivant réessaiera.
    fn effacer_l_entendu_de(&self, notes: &Path) -> bool {
        let note = notes.join(ENTENDU);
        let _ = fs::remove_file(notes.join(ATTEND));
        note.is_file() && gros::effacer(&note, &self.dossier)
    }

    /// L'utilisateur reprend cette place : la version suivante relira nos textes. Vrai quand il y en avait.
    pub fn effacer_l_entendu(&self, cle: &str) -> bool {
        self.effacer_l_entendu_de(&self.dossier(cle))
    }

    /// Ce que pèse ce qu'entend ce modèle ; rien quand il n'est pas là, ou qu'une version s'en sert.
    pub fn entendu_pese(&self, cle: &str) -> Option<u64> {
        let tenu = || {
            let tenus = self.tenus.lock().unwrap_or_else(PoisonError::into_inner);
            tenus.iter().any(|sien| sien == cle)
        };
        let entendu = self.entendu(cle).filter(|_| !tenu())?;
        Some(fs::metadata(entendu).ok()?.len())
    }

    /// Ce que l'original a répondu à nos textes, si cela a été gardé (`Gardes::lecons`).
    pub fn lecons(&self, cle: &str) -> Option<PathBuf> {
        Some(self.gardes(cle).lecons).filter(|lecons| lecons.is_file())
    }

    /// La place manque : ce qu'entendent les modèles étudiés s'en va, et ce qu'attend une étude coupée ; sauf de celui-là, et de ceux dont une
    /// version se sert. Vrai quand cela a rendu de la place.
    pub fn rendre_la_place(&self, sauf: Option<&str>) -> bool {
        let tenus = self.tenus.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let dossiers = fs::read_dir(&self.dossier).into_iter().flatten().flatten();
        let autres = dossiers.filter(|entree| {
            let cle = entree.file_name().to_string_lossy().into_owned();
            sauf != Some(cle.as_str()) && !tenus.contains(&cle)
        });
        let partis = autres.filter(|entree| {
            let notes = entree.path();
            self.effacer_l_entendu_de(&notes) | chantier::ne_plus_attendre(&notes)
        });
        partis.count() > 0
    }

    /// Une version s'en sert : coupée, elle le retrouvera au lancement suivant.
    pub fn se_servir_de_l_entendu(&self, cle: &str) -> Option<PathBuf> {
        let _ = fs::remove_file(self.dossier(cle).join(ATTEND));
        self.entendu(cle)
    }

    fn refuses(&self) -> BTreeMap<String, Refus> {
        let lus = fs::read(self.dossier.join(INCONNUS)).unwrap_or_default();
        serde_json::from_slice(&lus).unwrap_or_default()
    }

    /// Les cartes d'ici ne peuvent rien avec ce moteur (`Atelier::marque`), et pourquoi : personne ne le leur redemande. Quand lui ou Axolithe
    /// se met à jour, il n'est plus celui-là.
    pub fn refus_du_moteur(&self, marque: &str) -> Option<Refus> {
        self.refuses().get(&vu_par(marque)).copied()
    }

    pub fn noter_le_refus(&self, marque: &str, refus: Refus) -> io::Result<()> {
        let mut refuses = self.refuses();
        refuses.insert(vu_par(marque), refus);
        self.ecrire(&self.dossier.join(INCONNUS), &refuses)
    }

    /// Au lancement : ce qu'entend un modèle étudié attend une version cette fois-ci encore. À la suivante, personne ne l'a voulue.
    pub fn vieillir(&self) {
        let dossiers = fs::read_dir(&self.dossier).into_iter().flatten().flatten();
        for notes in dossiers.map(|entree| entree.path()) {
            if notes.join(ATTEND).exists() {
                self.effacer_l_entendu_de(&notes);
            } else if notes.join(ENTENDU).is_file() {
                let _ = fs::write(notes.join(ATTEND), "");
            }
        }
    }

    /// Les fiches des versions de ce modèle : elles partent avec lui, ou avec la version (`oublier_les_parties`).
    fn fiches(&self, cle: &str) -> PathBuf {
        self.dossier(cle).join("versions")
    }

    fn fiche_dans(&self, cle: &str, version: &Path) -> PathBuf {
        let nom = version.file_name().unwrap_or_default().to_string_lossy();
        self.fiches(cle).join(format!("{nom}.json"))
    }

    pub fn ficher(&self, cle: &str, fiche: &Fiche) -> io::Result<()> {
        self.ecrire(&self.fiche_dans(cle, &fiche.version), fiche)
    }

    /// La fiche de cette version, si elle est bien d'elle : une autre a pu prendre son nom.
    pub fn fiche(&self, cle: &str, version: &Path) -> Option<Fiche> {
        let lue: Fiche = serde_json::from_slice(&fs::read(self.fiche_dans(cle, version)).ok()?).ok()?;
        let pese = fs::metadata(version).ok()?.len();
        (lue.version == version && lue.octets == pese).then_some(lue)
    }

    /// Efface la fiche de chaque version qui n'est plus là. Celle d'un disque débranché reste : ses tokens ne se recomptent qu'en la refaisant.
    pub fn oublier_les_parties(&self) {
        let dans = |dossier: PathBuf| fs::read_dir(dossier).into_iter().flatten().flatten();
        for fiche in dans(self.dossier.clone()).flat_map(|notes| dans(notes.path().join("versions"))) {
            let lue = fs::read(fiche.path()).ok();
            let lue = lue.and_then(|texte| serde_json::from_slice::<Fiche>(&texte).ok());
            if lue.is_none_or(|lue| !lue.version.exists() && joignable(&lue.version)) {
                let _ = fs::remove_file(fiche.path());
            }
        }
    }

    /// Ce qu'une étude finie a appris de ce modèle.
    pub fn notes(&self, cle: &str) -> Option<Notes> {
        let notes = serde_json::from_slice(&fs::read(self.notes_dans(cle)).ok()?).ok()?;
        self.importance(cle).is_file().then_some(notes)
    }

    /// Une étude vient de finir.
    pub fn noter(&self, cle: &str, notes: &Notes) -> io::Result<()> {
        self.se_servir_de_l_entendu(cle);
        self.ecrire(&self.notes_dans(cle), notes)
    }

    /// Le modèle est parti : ses notes aussi.
    pub fn oublier(&self, cle: &str) {
        self.effacer_l_entendu(cle);
        chantier::oublier(&self.dossier(cle));
        if let Err(erreur) = fs::remove_dir_all(self.dossier(cle))
            && erreur.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!("lab, notes pas effacées : {erreur}");
        }
    }
}
