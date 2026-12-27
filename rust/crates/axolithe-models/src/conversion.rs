//! La conversion d'un modèle que le moteur ne lit pas tel quel : un GGUF déplié et réécrit en INT8
//! (`runner/convert.py`), ou un modèle de chat réécrit par llama.cpp (`lab::chat`), dans un fichier à côté de l'original. Une à
//! la fois.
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
use crate::origine;
use crate::reunis;
use crate::telechargements::{EtatTache, Futur, PlaceDe, octets_lisibles};

/// La place laissée libre sur le disque après une conversion.
const MARGE: u64 = 2 * 1024 * 1024 * 1024;
/// En dessous, un échec d'écriture est celui d'un disque plein.
const PLEIN: u64 = 64 * 1024 * 1024;
/// Entre deux lectures de ce qui est écrit.
const PAS: Duration = Duration::from_millis(500);
/// Les essais d'effacer un fichier encore tenu : dix secondes.
const PATIENCE: usize = 20;
/// Ce que porte un fichier pas encore entier.
const EN_COURS: &str = ".conversion";

/// Un fichier à convertir, celui qu'il donne, et ce qu'il prendra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub de: PathBuf,
    /// Les autres morceaux du même modèle, quand il en a.
    pub suite: Vec<PathBuf>,
    pub vers: PathBuf,
    pub octets: u64,
    /// Ce qu'il faut d'abord écrire, puis effacer (`passage`) : 0 quand il s'écrit d'un coup.
    pub passage: u64,
}

impl Piece {
    /// Tout ce qu'elle écrit sur le disque, et la place qu'il lui faut.
    fn ecrit(&self) -> u64 {
        self.octets.saturating_add(self.passage)
    }
}

/// Écrit un fichier d'après ceux d'un modèle, le premier d'abord ; arrêté si on l'annule. Ce qu'il écrit porte `.part` tant qu'il n'est pas entier :
/// l'avancée y est lue.
pub type Convertisseur = dyn Fn(Vec<PathBuf>, PathBuf, Annulation) -> Futur<Result<(), Probleme>> + Send + Sync;

/// Où en est la conversion, tel que la page le lit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Etat {
    pub state: EtatTache,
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
            path: None,
            target: None,
            written: 0,
            total: 0,
            remaining: None,
            error: String::new(),
        }
    }
}

/// Ce qui est converti : chacun a sa vitesse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sorte {
    Creation,
    Chat,
    /// Un modèle de chat livré en dossier, écrit deux fois.
    Dossier,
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

/// Le fichier que donnera `source` : à côté de lui, son nom, puis son format. Un morceau donne celui de son modèle. Jamais celui
/// qu'un autre original a donné : il prend alors le nom suivant.
pub fn cible(source: &Path) -> PathBuf {
    let (premier, nom) = match reunis::morceau(source) {
        true => reunis::identite(source),
        false => {
            let nom = source.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            (source.to_path_buf(), nom)
        }
    };
    let voulue = source.with_file_name(format!("{}-int8.safetensors", reunis::en_fichier(&nom)));
    origine::place(voulue, |faite| !origine::d_un_autre(faite, &premier))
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

/// Le fichier de passage d'une conversion en deux temps, à côté de celui qu'elle écrit (`ici`).
pub fn passage(ici: &Path) -> PathBuf {
    avec_suffixe(ici, ".passage")
}

/// Le fichier pas encore entier, celui que le moteur écrit d'abord à côté de lui, et celui de passage.
fn en_cours(vers: &Path) -> [PathBuf; 3] {
    let ici = avec_suffixe(vers, EN_COURS);
    [avec_suffixe(&ici, ".part"), passage(&ici), ici]
}

/// Efface ce fichier ; faux s'il résiste.
fn effacer(chemin: &Path) -> bool {
    match fs::remove_file(chemin) {
        Err(erreur) if erreur.kind() != std::io::ErrorKind::NotFound => {
            tracing::warn!("conversion, {} : {erreur}", chemin.display());
            false
        }
        Ok(()) | Err(_) => true,
    }
}

/// Efface ce qu'une conversion a commencé ; faux s'il en reste. Sous Windows, un programme tout juste arrêté tient encore son fichier
/// un instant : on insiste (vu le 27/12, 9 Go restés sur le disque après un arrêt).
async fn effacer_les_restes(pieces: &[Piece]) -> bool {
    let mut restes: Vec<PathBuf> = pieces.iter().flat_map(|piece| en_cours(&piece.vers)).collect();
    for _ in 0..PATIENCE {
        restes.retain(|chemin| chemin.exists() && fs::remove_file(chemin).is_err());
        if restes.is_empty() {
            return true;
        }
        tokio::time::sleep(PAS).await;
    }
    restes.iter().filter(|chemin| !effacer(chemin)).count() == 0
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

    /// La vitesse d'écriture de la dernière conversion d'un modèle de création réussie ici, en octets par seconde ; rien avant la
    /// première.
    pub fn vitesse(&self) -> Option<f64> {
        self.vitesse_de(Sorte::Creation)
    }

    /// La même, pour ce genre de modèle.
    pub fn vitesse_de(&self, sorte: Sorte) -> Option<f64> {
        let texte = fs::read(self.0.vitesse_dans(sorte)?).ok()?;
        serde_json::from_slice::<f64>(&texte)
            .ok()
            .filter(|vitesse| *vitesse > 0.0)
    }

    /// Au lancement : ce qu'une conversion coupée avec Axolithe a laissé, effacé.
    pub fn nettoyer(&self) {
        let Ok(texte) = fs::read(&self.0.note) else { return };
        let notes: Vec<PathBuf> = serde_json::from_slice(&texte).unwrap_or_default();
        let restes = notes.iter().flat_map(|vers| en_cours(vers));
        // Tous essayés, même après un qui résiste.
        if restes.filter(|chemin| !effacer(chemin)).count() == 0 {
            effacer(&self.0.note);
        }
    }

    /// Commence. `reserve` : ce qu'un téléchargement en cours a encore à écrire sur le même disque.
    pub fn commencer(&self, pieces: Vec<Piece>, reserve: u64) -> Result<Etat, Probleme> {
        self.lancer(Sorte::Creation, pieces, reserve, self.0.convertir.clone())
    }

    /// Commence celle d'un modèle de chat, que `convertir` écrit.
    pub fn commencer_un_chat(
        &self,
        sorte: Sorte,
        pieces: Vec<Piece>,
        reserve: u64,
        convertir: Arc<Convertisseur>,
    ) -> Result<Etat, Probleme> {
        self.lancer(sorte, pieces, reserve, convertir)
    }

    fn lancer(
        &self,
        sorte: Sorte,
        pieces: Vec<Piece>,
        reserve: u64,
        convertir: Arc<Convertisseur>,
    ) -> Result<Etat, Probleme> {
        let mut tache = self.0.verrou();
        if tache.etat.state == EtatTache::Running {
            return Err(Probleme::new(Code::ConversionEnCours));
        }
        let Some(premiere) = pieces.first() else {
            return Err(Probleme::new(Code::ConversionInutile));
        };
        // Deux pièces au même endroit : la seconde effacerait la première.
        let prise = |rang: usize, piece: &Piece| pieces.iter().take(rang).any(|autre| autre.vers == piece.vers);
        let mut rangees = pieces.iter().enumerate();
        if let Some((_, deja)) = rangees.find(|(rang, piece)| piece.vers.exists() || prise(*rang, piece)) {
            return Err(Probleme::new(Code::ConversionDejaFaite).avec("fichier", nom(&deja.vers)));
        }
        let total: u64 = pieces.iter().map(Piece::ecrit).sum();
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
        tache.fin = Some(tokio::spawn(async move {
            interieur.faire(sorte, pieces, &*convertir, annulation).await
        }));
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

    /// Où est gardée la vitesse de ce genre de modèle.
    fn vitesse_dans(&self, sorte: Sorte) -> Option<PathBuf> {
        let fichier = self.vitesse.get()?;
        Some(match sorte {
            Sorte::Creation => fichier.clone(),
            Sorte::Chat => fichier.with_extension("chat.json"),
            Sorte::Dossier => fichier.with_extension("dossier.json"),
        })
    }

    async fn faire(&self, sorte: Sorte, pieces: Vec<Piece>, convertir: &Convertisseur, annulation: Annulation) {
        let debut = Instant::now();
        let mut fait = self.ecrire(&pieces, convertir, &annulation).await;
        if fait.is_ok() {
            fait = poser(&pieces);
        }
        let secondes = debut.elapsed().as_secs_f64();
        // Un reste qui résiste garde sa note : le prochain lancement l'effacera.
        if effacer_les_restes(&pieces).await {
            effacer(&self.note);
        }
        if let Some(fichier) = self.vitesse_dans(sorte)
            && fait.is_ok()
            && secondes > 0.0
        {
            let ecrit: u64 = pieces.iter().map(Piece::ecrit).sum();
            let vitesse = (ecrit as f64 / secondes).to_string();
            if let Err(erreur) = axolithe_core::fichiers::ecrire_entier(&fichier, vitesse.as_bytes()) {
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

    async fn ecrire(
        &self,
        pieces: &[Piece],
        convertir: &Convertisseur,
        annulation: &Annulation,
    ) -> Result<(), Probleme> {
        let debut = Instant::now();
        let mut avant = 0;
        for piece in pieces {
            let [part, passage, ici] = en_cours(&piece.vers);
            // Un reste du même nom : le moteur refuserait d'écrire dessus.
            effacer(&ici);
            let siens = std::iter::once(&piece.de).chain(&piece.suite).cloned().collect();
            let mut travail = convertir(siens, ici.clone(), annulation.clone());
            loop {
                tokio::select! {
                    fini = &mut travail => break fini.map_err(|probleme| self.dite(probleme, piece))?,
                    () = tokio::time::sleep(PAS) => {
                        let pese = |chemin: &Path, au_plus: u64| {
                            fs::metadata(chemin).map_or(0, |infos| infos.len()).min(au_plus)
                        };
                        let ecrit = pese(&part, piece.octets) + pese(&passage, piece.passage);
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
            effacer(&passage);
            avant += piece.ecrit();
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

/// Efface les originaux dont la version convertie est là (`chemins`), tous leurs morceaux avec eux, et rend la place libérée. Rien
/// n'est effacé si la version de l'un d'eux ne vient pas de lui à coup sûr (`origine`).
pub fn effacer_originaux(chemins: &[PathBuf]) -> Result<u64, Probleme> {
    let mut tous = Vec::new();
    for chemin in chemins {
        let (version, siens) = (cible(chemin), reunis::de(chemin).fichiers);
        if !version.is_file() {
            return Err(Probleme::new(Code::ConversionOriginalGarde).avec("fichier", nom(chemin)));
        }
        if !origine::vient_de(&version, &siens) {
            return Err(origine::doute(&version, chemin));
        }
        tous.extend(siens);
    }
    effacer_tous(&tous)
}

/// Efface ces fichiers, dont une version vérifiée est là. Aucun si l'un d'eux est un lien ou a un autre nom ailleurs : la place ne
/// serait pas rendue.
pub fn effacer_tous(chemins: &[PathBuf]) -> Result<u64, Probleme> {
    let seul = |chemin: &PathBuf| bibliotheque::fichiers::seul(chemin);
    let fichiers: Vec<_> = chemins.iter().map(seul).collect();
    if let Some(retenu) = fichiers.iter().find(|fichier| fichier.keep != Garde::Aucune) {
        return Err(Probleme::new(Code::ConversionOriginalGarde).avec("fichier", &retenu.name));
    }
    Ok(bibliotheque::fichiers::effacer(&fichiers)?.freed)
}

/// Le fichier écrit se lit, tient ce qu'il doit tenir, et il est vraiment sur le disque.
fn verifier(ici: &Path, piece: &Piece) -> Result<(), Probleme> {
    let rate = || Probleme::new(Code::ConversionRatee).avec("fichier", nom(&piece.de));
    let taille = fs::metadata(ici).map_err(|erreur| rate().cause(erreur))?.len();
    let decrit = decrire(ici, false).map_err(|refus| rate().cause(refus.0))?;
    let genre = piece.vers.extension().and_then(|genre| genre.to_str());
    if taille < piece.octets || decrit.get("container").and_then(Value::as_str) != genre {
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
        let [.., ici] = en_cours(&piece.vers);
        let fait = if piece.vers.exists() {
            Err(Probleme::new(Code::ConversionDejaFaite).avec("fichier", nom(&piece.vers)))
        } else {
            fs::rename(&ici, &piece.vers).map_err(Probleme::interne)
        };
        if let Err(probleme) = fait {
            for chemin in poses {
                effacer(chemin);
            }
            return Err(probleme);
        }
        poses.push(&piece.vers);
    }
    Ok(())
}

#[cfg(test)]
mod essais;
