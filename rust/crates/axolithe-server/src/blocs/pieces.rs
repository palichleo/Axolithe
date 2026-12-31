//! Les pièces communes : ce qu'un bloc et le Lab demandent tous les deux (Python et ses bibliothèques), préparé une seule fois, à la
//! première demande. Qui la demande pendant qu'elle se prépare attend la même ; quand plus personne ne l'attend, elle s'arrête, et ce
//! qui est déjà téléchargé reste.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use axolithe_core::{Annulation, Code, Probleme, disque};
use axolithe_engines::python::MoteurPython;
use axolithe_engines::python::environnement::{octets_a_telecharger, place_prise};
use axolithe_models::telechargements::octets_lisibles;
use futures_util::FutureExt;
use futures_util::future::{BoxFuture, Shared};

/// Ce qu'une préparation dit d'elle : fait, sur combien.
pub type Dire<'a> = &'a (dyn Fn(u64, u64) + Send + Sync);

pub trait Piece: Send + Sync {
    /// Cet ordinateur peut l'avoir.
    fn possible(&self) -> bool;
    /// Elle est prête.
    fn la(&self) -> bool;
    /// Ce qu'il en reste à télécharger ; 0 quand elle est là, ou qu'elle ne peut pas l'être.
    fn octets(&self) -> u64;
    /// Où elle se pose, et la place qu'elle y prendra.
    fn place(&self) -> (PathBuf, u64);
    fn preparer<'a>(&'a self, annulation: &'a Annulation, dire: Dire<'a>) -> BoxFuture<'a, Result<(), Probleme>>;
}

/// Python et ses bibliothèques (`runner/`), pour la création et pour le Lab.
pub struct Python(pub MoteurPython);

impl Piece for Python {
    fn possible(&self) -> bool {
        self.0.impossible().is_none()
    }

    fn la(&self) -> bool {
        self.0.reglages_actuels().python.is_some() || self.0.environnement().prepare()
    }

    fn octets(&self) -> u64 {
        if self.la() || !self.possible() {
            return 0;
        }
        octets_a_telecharger(self.0.environnement().options().systeme.os)
    }

    fn place(&self) -> (PathBuf, u64) {
        let environnement = self.0.environnement();
        let prise = place_prise(environnement.options().systeme.os);
        (environnement.dossier().to_path_buf(), prise)
    }

    fn preparer<'a>(&'a self, annulation: &'a Annulation, dire: Dire<'a>) -> BoxFuture<'a, Result<(), Probleme>> {
        Box::pin(async move {
            let avancee = |fait, total, _: String| dire(fait, total);
            self.0.environnement().assurer_en_disant(annulation, &avancee).await
        })
    }
}

/// Pour les essais seulement : une pièce qui se prépare sans rien télécharger.
#[cfg(debug_assertions)]
pub struct Fausse {
    octets: u64,
    duree: std::time::Duration,
    rate: Mutex<Option<String>>,
    la: std::sync::atomic::AtomicBool,
}

#[cfg(debug_assertions)]
impl Fausse {
    /// Elle manque ; prête après `duree`, ou, la première fois, en échec avec les mots de `rate`.
    pub fn new(octets: u64, duree: std::time::Duration, rate: Option<String>) -> Fausse {
        Fausse {
            octets,
            duree,
            rate: Mutex::new(rate),
            la: Default::default(),
        }
    }
}

#[cfg(debug_assertions)]
impl Piece for Fausse {
    fn possible(&self) -> bool {
        true
    }

    fn la(&self) -> bool {
        self.la.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn octets(&self) -> u64 {
        if self.la() { 0 } else { self.octets }
    }

    fn place(&self) -> (PathBuf, u64) {
        (PathBuf::new(), 0)
    }

    fn preparer<'a>(&'a self, annulation: &'a Annulation, dire: Dire<'a>) -> BoxFuture<'a, Result<(), Probleme>> {
        Box::pin(async move {
            const PAS: u32 = 50;
            for fait in 1..=PAS {
                tokio::select! {
                    () = annulation.annulee() => return Err(Probleme::new(Code::OperationAnnulee)),
                    () = tokio::time::sleep(self.duree / PAS) => dire(u64::from(fait), u64::from(PAS)),
                }
                if fait == PAS / 2
                    && let Some(message) = tenir(&self.rate).take()
                {
                    return Err(Probleme::new(Code::PythonDit).avec("message", message));
                }
            }
            self.la.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        })
    }
}

type Fin = Shared<BoxFuture<'static, Result<(), Probleme>>>;

/// Tenue par qui attend la pièce ; lâchée par le dernier, la préparation s'arrête.
struct Attendue(Annulation);

impl Drop for Attendue {
    fn drop(&mut self) {
        self.0.annuler();
    }
}

struct EnCours {
    attendue: Weak<Attendue>,
    fin: Fin,
}

#[derive(Default)]
pub(crate) struct Preparations {
    en_cours: Mutex<BTreeMap<String, EnCours>>,
    /// La part faite de chacune, en centièmes.
    parts: Arc<Mutex<BTreeMap<String, u64>>>,
    /// Une préparation arrêtée finit avant que la suivante commence.
    a_la_suite: Arc<tokio::sync::Mutex<()>>,
}

fn tenir<T>(verrou: &Mutex<T>) -> MutexGuard<'_, T> {
    verrou.lock().unwrap_or_else(PoisonError::into_inner)
}

/// La place qu'il lui faut est-elle libre là où elle se pose ? (Un disque qui ne le dit pas ne retient rien.)
fn assez_de_place(piece: &dyn Piece) -> Result<(), Probleme> {
    let (dossier, voulu) = piece.place();
    let la = dossier.ancestors().find(|la| la.is_dir()).unwrap_or(&dossier);
    match disque::place(la) {
        Ok(place) if place.libre < voulu => Err(Probleme::new(Code::ConversionPlace)
            .avec("dossier", dossier.to_string_lossy())
            .avec("voulu", octets_lisibles(voulu))
            .avec("libre", octets_lisibles(place.libre))),
        Ok(_) | Err(_) => Ok(()),
    }
}

impl Preparations {
    /// Où en est cette pièce, en centièmes ; rien : elle ne se prépare pas.
    pub fn part(&self, nom: &str) -> Option<u64> {
        tenir(&self.parts).get(nom).copied()
    }

    /// La pièce prête, préparée s'il le faut. `dit` : sa part a changé.
    pub async fn preparer(
        &self,
        nom: &str,
        piece: Arc<dyn Piece>,
        annulation: &Annulation,
        dit: impl Fn() + Send + Sync + 'static,
    ) -> Result<(), Probleme> {
        if piece.la() {
            return Ok(());
        }
        let (_attendue, fin) = self.rejoindre(nom, piece, dit);
        tokio::select! {
            fait = fin => fait,
            () = annulation.annulee() => Err(Probleme::new(Code::OperationAnnulee)),
        }
    }

    /// Celle qui se fait déjà, sinon une nouvelle.
    fn rejoindre(
        &self,
        nom: &str,
        piece: Arc<dyn Piece>,
        dit: impl Fn() + Send + Sync + 'static,
    ) -> (Arc<Attendue>, Fin) {
        let mut en_cours = tenir(&self.en_cours);
        if let Some(elle) = en_cours.get(nom)
            && elle.fin.peek().is_none()
            && let Some(attendue) = elle.attendue.upgrade()
        {
            return (attendue, elle.fin.clone());
        }
        let annulation = Annulation::new();
        let attendue = Arc::new(Attendue(annulation.clone()));
        let (parts, a_la_suite, sien) = (self.parts.clone(), self.a_la_suite.clone(), nom.to_string());
        let tache = tokio::spawn(async move {
            let _seule = a_la_suite.lock().await;
            assez_de_place(piece.as_ref())?;
            tenir(&parts).insert(sien.clone(), 0);
            dit();
            let dire = |fait: u64, total: u64| {
                let part = (fait * 100).checked_div(total).unwrap_or(0).min(100);
                if tenir(&parts).insert(sien.clone(), part) != Some(part) {
                    dit();
                }
            };
            let fait = piece.preparer(&annulation, &dire).await;
            tenir(&parts).remove(&sien);
            fait
        });
        let fin: Fin = async move { tache.await.unwrap_or_else(|erreur| Err(Probleme::interne(erreur))) }
            .boxed()
            .shared();
        let elle = EnCours {
            attendue: Arc::downgrade(&attendue),
            fin: fin.clone(),
        };
        en_cours.insert(nom.to_string(), elle);
        (attendue, fin)
    }
}
