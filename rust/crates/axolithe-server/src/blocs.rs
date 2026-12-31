//! Les blocs de cette instance (`axolithe_core::blocs`) : lesquels sont là, lequel s'ajoute, où en est la pièce qu'il attend. Tout le
//! serveur demande ici si un bloc est là (`present`, `apporte`) ; la réponse change en marche. Ce qu'elle fait bouger : `routes/blocs.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

use axolithe_core::blocs::{self, Fiche, fiche, fiches};
use axolithe_core::{Annulation, Code, Probleme};
use serde_json::{Value, json};
use tokio::sync::watch;

use pieces::{Piece, Preparations};

pub mod pieces;

/// Des pièces, par leur nom.
type Nommees = Vec<(String, Arc<dyn Piece>)>;

/// Un bloc qui s'ajoute, ou dont l'ajout n'a pas abouti.
#[derive(Debug, Clone)]
pub(crate) enum Ajout {
    EnCours(Annulation),
    Rate(String),
}

pub struct Blocs {
    presents: watch::Sender<BTreeSet<String>>,
    ajouts: Mutex<BTreeMap<String, Ajout>>,
    pieces: RwLock<BTreeMap<String, Arc<dyn Piece>>>,
    pub(crate) preparations: Preparations,
    /// Les pièces que la page prépare pour elles-mêmes (le Lab), et l'arrêt de chacune ; ou pourquoi elles n'ont pas pu l'être.
    seules: Mutex<BTreeMap<String, Ajout>>,
    /// Un bloc arrive ou s'en va à la fois.
    pub(crate) un_seul: tokio::sync::Mutex<()>,
}

impl Blocs {
    pub fn new(presents: BTreeSet<String>, pieces: BTreeMap<String, Arc<dyn Piece>>) -> Blocs {
        Blocs {
            presents: watch::Sender::new(presents),
            ajouts: Mutex::default(),
            pieces: RwLock::new(pieces),
            preparations: Preparations::default(),
            seules: Mutex::default(),
            un_seul: tokio::sync::Mutex::default(),
        }
    }

    pub fn present(&self, id: &str) -> bool {
        self.presents.borrow().contains(id)
    }

    /// Un des blocs présents apporte-t-il `quoi` (`blocs::CREATION`) ?
    pub fn apporte(&self, quoi: &str) -> bool {
        apportent(&self.presents.borrow(), quoi)
    }

    /// Refuse, en nommant le bloc à ajouter, quand rien n'apporte `quoi`.
    pub fn exiger(&self, quoi: &str) -> Result<(), Probleme> {
        self.apporte(quoi).then_some(()).ok_or_else(|| blocs::absent(quoi))
    }

    /// Ceux qui manquent, dans l'ordre des fiches.
    pub fn absents(&self) -> Vec<&'static Fiche> {
        fiches().iter().filter(|bloc| !self.present(&bloc.id)).collect()
    }

    /// Rend la main quand le bloc `id` est là, d'où qu'il soit ajouté.
    pub async fn attendre(&self, id: &str) {
        let mut presents = self.presents.subscribe();
        if presents.wait_for(|la| la.contains(id)).await.is_err() {
            std::future::pending::<()>().await;
        }
    }

    pub(crate) fn mettre(&self, id: &str, present: bool) {
        self.presents.send_modify(|la| {
            if present {
                la.insert(id.to_string());
            } else {
                la.remove(id);
            }
        });
    }

    pub(crate) fn ajouts(&self) -> MutexGuard<'_, BTreeMap<String, Ajout>> {
        self.ajouts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn seules(&self) -> MutexGuard<'_, BTreeMap<String, Ajout>> {
        self.seules.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Une pièce commune, par son nom.
    pub fn piece(&self, nom: &str) -> Option<Arc<dyn Piece>> {
        let pieces = self.pieces.read().unwrap_or_else(PoisonError::into_inner);
        pieces.get(nom).cloned()
    }

    /// Pour les essais seulement : une pièce qui ne télécharge rien, à la place de la vraie.
    #[cfg(debug_assertions)]
    pub fn poser_une_piece(&self, nom: &str, piece: Arc<dyn Piece>) {
        let mut pieces = self.pieces.write().unwrap_or_else(PoisonError::into_inner);
        pieces.insert(nom.to_string(), piece);
    }

    /// Les pièces que ce bloc demande et que cet ordinateur peut avoir ; vrai : il en manquera une.
    pub(crate) fn pieces_de(&self, bloc: &Fiche) -> (Nommees, bool) {
        let siennes = bloc
            .demande
            .iter()
            .filter_map(|nom| Some((nom.clone(), self.piece(nom)?)));
        let (possibles, impossibles): (Vec<_>, Vec<_>) = siennes.partition(|(_, piece)| piece.possible());
        (possibles, !impossibles.is_empty())
    }

    /// Ce que la page lit d'un bloc.
    fn vue_de(&self, bloc: &Fiche) -> Value {
        let (pieces, une_impossible) = self.pieces_de(bloc);
        let octets: u64 = pieces.iter().map(|(_, piece)| piece.octets()).sum();
        let (etat, part, erreur) = match self.ajouts().get(&bloc.id) {
            _ if self.present(&bloc.id) => ("present", None, String::new()),
            None => ("absent", None, String::new()),
            Some(Ajout::Rate(erreur)) => ("rate", None, erreur.clone()),
            Some(Ajout::EnCours(_)) => {
                let part = pieces.iter().find_map(|(nom, _)| self.preparations.part(nom));
                ("en-cours", part, String::new())
            }
        };
        json!({
            "id": bloc.id, "nom": bloc.nom, "leNom": bloc.le_nom, "phrase": bloc.phrase, "scenes": bloc.scenes, "reste": bloc.reste, "apporte": bloc.apporte,
            "note": if une_impossible { bloc.sans_piece.as_str() } else { "" },
            "octets": octets, "etat": etat, "part": part, "erreur": erreur,
        })
    }

    /// Tous les blocs, et où en est chaque pièce : ce que rend `GET /api/blocs` et ce que dit le fil.
    pub fn vue(&self) -> Value {
        let blocs: Vec<Value> = fiches().iter().map(|bloc| self.vue_de(bloc)).collect();
        let pieces = self.pieces.read().unwrap_or_else(PoisonError::into_inner);
        let seules = self.seules();
        let vue_de = |(nom, piece): (&String, &Arc<dyn Piece>)| {
            let erreur = match seules.get(nom) {
                Some(Ajout::Rate(erreur)) => erreur.as_str(),
                Some(Ajout::EnCours(_)) | None => "",
            };
            let vue = json!({
                "octets": piece.octets(), "possible": piece.possible(), "la": piece.la(), "part": self.preparations.part(nom),
                "erreur": erreur,
            });
            (nom.clone(), vue)
        };
        let pieces: serde_json::Map<String, Value> = pieces.iter().map(vue_de).collect();
        json!({ "blocs": blocs, "pieces": pieces })
    }
}

/// Un de ces blocs apporte-t-il `quoi` ?
pub(crate) fn apportent(presents: &BTreeSet<String>, quoi: &str) -> bool {
    blocs::qui_apportent(quoi).any(|bloc| presents.contains(&bloc.id))
}

/// La fiche de ce bloc, ou le refus que la page lit.
pub(crate) fn connu(id: &str) -> Result<&'static Fiche, Probleme> {
    fiche(id).ok_or_else(|| Probleme::new(Code::BlocInconnu))
}
