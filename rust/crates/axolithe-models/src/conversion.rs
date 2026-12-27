//! La conversion d'un modèle que le moteur ne lit pas tel quel : un GGUF déplié et réécrit en INT8
//! (`runner/convert.py`), dans un fichier à côté de l'original. Une à la fois.
//!
//! - L'original n'est que lu, et aucun fichier n'est remplacé.
//! - La place est vérifiée avant, avec 2 Gio laissés libres.
//! - Le fichier s'écrit sous `<nom>.conversion` et ne prend son nom qu'entier et relu : arrêtée ou ratée, elle ne laisse
//!   rien. Un modèle en deux fichiers prend ses deux noms ensemble.
//! - Axolithe coupé au milieu : les fichiers commencés sont notés avant d'être écrits, le lancement suivant les efface.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use axolithe_core::{Annulation, Code, Probleme};
use serde::Serialize;
use serde_json::Value;

use crate::bibliotheque::{self, fichiers::Garde};
use crate::fichiers::decrire;
use crate::telechargements::{EtatTache, Futur, PlaceDe, octets_lisibles};

/// La place laissée libre sur le disque après une conversion.
const MARGE: u64 = 2 * 1024 * 1024 * 1024;
/// En dessous, un échec d'écriture est celui d'un disque plein.
const PLEIN: u64 = 64 * 1024 * 1024;
/// Entre deux lectures de ce qui est écrit.
const PAS: Duration = Duration::from_millis(500);
/// Ce que porte un fichier pas encore entier.
const EN_COURS: &str = ".conversion";

/// Un fichier à convertir, celui qu'il donne, et ce qu'il prendra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub de: PathBuf,
    pub vers: PathBuf,
    pub octets: u64,
}

/// Écrit le second fichier d'après le premier (`runner/convert.py`) ; arrêté si on l'annule.
pub type Convertisseur = dyn Fn(PathBuf, PathBuf, Annulation) -> Futur<Result<(), Probleme>> + Send + Sync;

/// Où en est la conversion, tel que la page le lit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Etat {
    pub state: EtatTache,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workflow_id: Option<String>,
    /// Le fichier converti (son chemin), et celui qu'il donne.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub written: u64,
    pub total: u64,
    /// Ce qui reste, en secondes, d'après ce qui est déjà écrit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining: Option<u64>,
    pub error: String,
}

impl Etat {
    fn repos() -> Self {
        Etat {
            state: EtatTache::Idle,
            workflow_id: None,
            path: None,
            target: None,
            written: 0,
            total: 0,
            remaining: None,
            error: String::new(),
        }
    }
}

struct Tache {
    etat: Etat,
    annulation: Option<Annulation>,
    fin: Option<tokio::task::JoinHandle<()>>,
}

/// Les conversions : une à la fois.
pub struct Conversions(Arc<Interieur>);

struct Interieur {
    tache: Mutex<Tache>,
    convertir: Arc<Convertisseur>,
    place: Arc<PlaceDe>,
    /// Dit l'état à la page, à chaque changement.
    dire: Box<dyn Fn(&Etat) + Send + Sync>,
    /// Où sont notés les fichiers commencés.
    note: PathBuf,
    /// Où est gardée la vitesse de la dernière conversion, pour dire le temps de la suivante (le Lab).
    vitesse: OnceLock<PathBuf>,
}

/// Le fichier que donnera `source` : à côté de lui, son nom, puis son format.
pub fn cible(source: &Path) -> PathBuf {
    let mut nom = source.file_stem().unwrap_or_default().to_os_string();
    nom.push("-int8.safetensors");
    source.with_file_name(nom)
}

/// La place qu'une conversion demande sur le disque : ce qu'elle écrit, la marge, et ce qu'un téléchargement doit encore.
pub fn place_voulue(total: u64, reserve: u64) -> u64 {
    total.saturating_add(MARGE).saturating_add(reserve)
}

fn avec_suffixe(chemin: &Path, suffixe: &str) -> PathBuf {
    let mut nom: OsString = chemin.as_os_str().to_os_string();
    nom.push(suffixe);
    PathBuf::from(nom)
}

/// Le fichier pas encore entier, et celui que le moteur écrit d'abord à côté de lui.
fn en_cours(vers: &Path) -> [PathBuf; 2] {
    let ici = avec_suffixe(vers, EN_COURS);
    [avec_suffixe(&ici, ".part"), ici]
}

fn effacer(chemin: &Path) {
    if let Err(erreur) = fs::remove_file(chemin)
        && erreur.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!("conversion, {} : {erreur}", chemin.display());
    }
}

impl Conversions {
    pub fn new(
        convertir: Arc<Convertisseur>,
        place: Arc<PlaceDe>,
        note: PathBuf,
        dire: impl Fn(&Etat) + Send + Sync + 'static,
    ) -> Self {
        Conversions(Arc::new(Interieur {
            tache: Mutex::new(Tache {
                etat: Etat::repos(),
                annulation: None,
                fin: None,
            }),
            convertir,
            place,
            dire: Box::new(dire),
            note,
            vitesse: OnceLock::new(),
        }))
    }

    /// La vitesse de chaque conversion réussie, gardée dans `fichier`.
    pub fn avec_vitesse(self, fichier: PathBuf) -> Self {
        let _ = self.0.vitesse.set(fichier);
        self
    }

    pub fn etat(&self) -> Etat {
        self.0.verrou().etat.clone()
    }

    /// La vitesse d'écriture de la dernière conversion réussie ici, en octets par seconde ; rien avant la première.
    pub fn vitesse(&self) -> Option<f64> {
        let texte = fs::read(self.0.vitesse.get()?).ok()?;
        serde_json::from_slice::<f64>(&texte)
            .ok()
            .filter(|vitesse| *vitesse > 0.0)
    }

    /// Au lancement : ce qu'une conversion coupée avec Axolithe a laissé, effacé.
    pub fn nettoyer(&self) {
        let Ok(texte) = fs::read(&self.0.note) else { return };
        let notes: Vec<PathBuf> = serde_json::from_slice(&texte).unwrap_or_default();
        for vers in notes {
            en_cours(&vers).iter().for_each(|chemin| effacer(chemin));
        }
        effacer(&self.0.note);
    }

    /// Commence. `reserve` : ce qu'un téléchargement en cours a encore à écrire sur le même disque.
    pub fn commencer(&self, workflow: &str, pieces: Vec<Piece>, reserve: u64) -> Result<Etat, Probleme> {
        let mut tache = self.0.verrou();
        if tache.etat.state == EtatTache::Running {
            return Err(Probleme::new(Code::ConversionEnCours));
        }
        let Some(premiere) = pieces.first() else {
            return Err(Probleme::new(Code::ConversionInutile));
        };
        if let Some(deja) = pieces.iter().find(|piece| piece.vers.exists()) {
            return Err(Probleme::new(Code::ConversionDejaFaite).avec("fichier", nom(&deja.vers)));
        }
        let total: u64 = pieces.iter().map(|piece| piece.octets).sum();
        let dossier = premiere.vers.parent().unwrap_or(&premiere.vers);
        let libre = (self.0.place)(dossier).map_err(Probleme::interne)?.libre;
        let voulu = place_voulue(total, reserve);
        if libre < voulu {
            return Err(Probleme::new(Code::ConversionPlace)
                .avec("dossier", dossier.to_string_lossy())
                .avec("voulu", octets_lisibles(voulu))
                .avec("libre", octets_lisibles(libre)));
        }
        let vers: Vec<&PathBuf> = pieces.iter().map(|piece| &piece.vers).collect();
        let note = serde_json::to_vec(&vers).map_err(Probleme::interne)?;
        axolithe_core::fichiers::ecrire_entier(&self.0.note, &note).map_err(Probleme::interne)?;
        tache.etat = Etat {
            state: EtatTache::Running,
            workflow_id: Some(workflow.to_string()),
            path: Some(premiere.de.to_string_lossy().into_owned()),
            target: Some(premiere.vers.to_string_lossy().into_owned()),
            written: 0,
            total,
            remaining: None,
            error: String::new(),
        };
        let annulation = Annulation::new();
        tache.annulation = Some(annulation.clone());
        let interieur = self.0.clone();
        tache.fin = Some(tokio::spawn(async move { interieur.faire(pieces, annulation).await }));
        let etat = tache.etat.clone();
        drop(tache);
        (self.0.dire)(&etat);
        Ok(etat)
    }

    pub fn arreter(&self) {
        if let Some(annulation) = &self.0.verrou().annulation {
            annulation.annuler();
        }
    }

    /// Attend la fin de celle qui tourne (Axolithe qui se ferme).
    pub async fn attendre(&self) {
        let fin = self.0.verrou().fin.take();
        if let Some(fin) = fin {
            let _ = fin.await;
        }
    }
}

fn nom(chemin: &Path) -> String {
    chemin
        .file_name()
        .map(|nom| nom.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl Interieur {
    fn verrou(&self) -> MutexGuard<'_, Tache> {
        self.tache.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn changer(&self, changer: impl FnOnce(&mut Etat)) {
        let etat = {
            let mut tache = self.verrou();
            let avant = tache.etat.clone();
            changer(&mut tache.etat);
            if tache.etat == avant {
                return;
            }
            tache.etat.clone()
        };
        (self.dire)(&etat);
    }

    async fn faire(&self, pieces: Vec<Piece>, annulation: Annulation) {
        let debut = Instant::now();
        let mut fait = self.ecrire(&pieces, &annulation).await;
        if fait.is_ok() {
            fait = poser(&pieces);
        }
        for piece in &pieces {
            en_cours(&piece.vers).iter().for_each(|chemin| effacer(chemin));
        }
        effacer(&self.note);
        let secondes = debut.elapsed().as_secs_f64();
        if let Some(fichier) = self.vitesse.get()
            && fait.is_ok()
            && secondes > 0.0
        {
            let ecrit: u64 = pieces.iter().map(|piece| piece.octets).sum();
            let vitesse = (ecrit as f64 / secondes).to_string();
            if let Err(erreur) = axolithe_core::fichiers::ecrire_entier(fichier, vitesse.as_bytes()) {
                tracing::warn!("conversion, vitesse non notée : {erreur}");
            }
        }
        self.changer(|etat| match fait {
            Ok(()) => {
                etat.state = EtatTache::Done;
                etat.written = etat.total;
                etat.remaining = None;
            }
            Err(_) if annulation.est_annulee() => etat.state = EtatTache::Cancelled,
            Err(probleme) => {
                tracing::warn!("conversion : {probleme}");
                etat.state = EtatTache::Error;
                etat.error = probleme.texte();
            }
        });
    }

    async fn ecrire(&self, pieces: &[Piece], annulation: &Annulation) -> Result<(), Probleme> {
        let debut = Instant::now();
        let mut avant = 0;
        for piece in pieces {
            let [part, ici] = en_cours(&piece.vers);
            // Un reste du même nom : le moteur refuserait d'écrire dessus.
            effacer(&ici);
            let mut travail = (self.convertir)(piece.de.clone(), ici.clone(), annulation.clone());
            loop {
                tokio::select! {
                    fini = &mut travail => break fini.map_err(|probleme| self.dite(probleme, piece))?,
                    () = tokio::time::sleep(PAS) => {
                        let ecrit = fs::metadata(&part).map_or(0, |infos| infos.len()).min(piece.octets);
                        self.changer(|etat| {
                            etat.written = etat.written.max(avant + ecrit);
                            let reste = etat.total.saturating_sub(etat.written) as f64;
                            etat.remaining = (etat.written > 0)
                                .then(|| (debut.elapsed().as_secs_f64() * reste / etat.written as f64).ceil() as u64);
                        });
                    }
                }
            }
            if annulation.est_annulee() {
                return Err(Probleme::new(Code::OperationAnnulee));
            }
            verifier(&ici, piece)?;
            avant += piece.octets;
            self.changer(|etat| etat.written = avant);
        }
        Ok(())
    }
}

impl Interieur {
    /// Un échec du moteur : sa phrase quand il en dit une, le disque plein, sinon l'échec seul et sa cause au journal.
    fn dite(&self, probleme: Probleme, piece: &Piece) -> Probleme {
        let plein = piece
            .vers
            .parent()
            .and_then(|dossier| (self.place)(dossier).ok())
            .is_some_and(|place| place.libre < PLEIN);
        if plein {
            return Probleme::new(Code::DisquePlein).avec("nom", nom(&piece.vers));
        }
        if probleme.texte().contains("Traceback") {
            return Probleme::new(Code::ConversionRatee)
                .avec("fichier", nom(&piece.de))
                .cause(probleme.texte());
        }
        probleme
    }
}

/// Efface les originaux dont la version convertie est là (`chemins`), et rend la place libérée. Rien n'est effacé si l'un
/// d'eux n'est pas converti, est un lien ou a un autre nom ailleurs (la place ne serait pas rendue).
pub fn effacer_originaux(chemins: &[PathBuf]) -> Result<u64, Probleme> {
    let fichiers: Vec<_> = chemins
        .iter()
        .map(|chemin| bibliotheque::fichiers::seul(chemin))
        .collect();
    let retenu = chemins
        .iter()
        .zip(&fichiers)
        .find(|(chemin, fichier)| !cible(chemin).is_file() || fichier.keep != Garde::Aucune);
    if let Some((_, fichier)) = retenu {
        return Err(Probleme::new(Code::ConversionOriginalGarde).avec("fichier", &fichier.name));
    }
    Ok(bibliotheque::fichiers::effacer(&fichiers)?.freed)
}

/// Le fichier écrit se lit, tient ce qu'il doit tenir, et il est vraiment sur le disque.
fn verifier(ici: &Path, piece: &Piece) -> Result<(), Probleme> {
    let rate = || Probleme::new(Code::ConversionRatee).avec("fichier", nom(&piece.de));
    let taille = fs::metadata(ici).map_err(|erreur| rate().cause(erreur))?.len();
    let decrit = decrire(ici, false).map_err(|refus| rate().cause(refus.0))?;
    if taille < piece.octets || decrit.get("container").and_then(Value::as_str) != Some("safetensors") {
        return Err(rate());
    }
    fs::OpenOptions::new()
        .write(true)
        .open(ici)
        .and_then(|fichier| fichier.sync_all())
        .map_err(|erreur| rate().cause(erreur))
}

/// Chaque fichier entier prend son nom ; un nom pris entre-temps n'est jamais remplacé, et rien n'est posé à moitié.
fn poser(pieces: &[Piece]) -> Result<(), Probleme> {
    let mut poses: Vec<&Path> = Vec::new();
    for piece in pieces {
        let [_, ici] = en_cours(&piece.vers);
        let fait = if piece.vers.exists() {
            Err(Probleme::new(Code::ConversionDejaFaite).avec("fichier", nom(&piece.vers)))
        } else {
            fs::rename(&ici, &piece.vers).map_err(Probleme::interne)
        };
        if let Err(probleme) = fait {
            poses.iter().for_each(|chemin| effacer(chemin));
            return Err(probleme);
        }
        poses.push(&piece.vers);
    }
    Ok(())
}

#[cfg(test)]
mod essais;
