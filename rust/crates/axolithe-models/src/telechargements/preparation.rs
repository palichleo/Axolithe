//! Un fichier que le moteur ne lit pas tel quel (`convert` de sa source) : téléchargé, puis réécrit ici dans son format, par la même
//! conversion que celle du Lab (`conversion`). La page dit « Préparation… ».
//!
//! - Il arrive sous `<nom>.a-preparer` : aucun modèle ne le prend pour un des siens, et aucun fichier de l'utilisateur ne porte ce
//!   nom. Lui seul s'efface, une fois sa version écrite en entier et relue.
//! - Tout est téléchargé d'abord ; puis chacun se prépare à son tour, et sert dès qu'il l'est : rien de fini ne se refait.
//! - Arrêté ou coupé, ce qui est arrivé reste : la fois suivante, seule la préparation recommence.

use std::path::{Path, PathBuf};

use axolithe_core::{Code, Probleme};

use super::{Etape, Etat, EtatTache, PoisonError, Serialize, Telechargements, Travail, avec_suffixe};
use crate::conversion::{Conversions, Convertisseur, Piece};
use crate::dossiers::meme_chemin;
use crate::fichiers::octets_reecrits;
use crate::origine;
use crate::poids;
use crate::sources::Source;
use crate::workflows::Workflow;
use crate::workflows::travail::chemin_reel;

/// Ce que porte un fichier téléchargé tant qu'il n'est pas préparé.
const A_PREPARER: &str = ".a-preparer";

/// Où en est la préparation : tant d'octets écrits, sur tant.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Preparation {
    pub written: u64,
    pub total: u64,
    /// Ceux des fichiers déjà préparés.
    #[serde(skip)]
    faits: u64,
}

/// Où arrive le fichier `nom`, à préparer ensuite.
pub(super) fn a_preparer(dossier: &Path, nom: &str) -> PathBuf {
    avec_suffixe(&dossier.join(nom), A_PREPARER)
}

/// Ce que préparer ces fichiers demande sur leur disque, en plus d'eux tous : ce qui s'écrit, au moment où il y en a le plus. Chaque
/// source rend sa place avant la suivante. Avant de l'avoir, ce qu'elle donnera se compte au plus : sa taille, et une échelle de quatre
/// octets par ligne de 256 poids au moins.
pub(super) fn de_plus<'a>(etapes: impl Iterator<Item = &'a Etape>) -> u64 {
    let (mut pris, mut plus) = (0_u64, 0);
    let mut cibles: Vec<&Path> = Vec::new();
    for etape in etapes.filter(|etape| etape.conversion.is_some()) {
        if cibles.iter().any(|cible| meme_chemin(cible, &etape.cible)) {
            continue;
        }
        cibles.push(&etape.cible);
        let pese = etape.manquant.source.as_ref().map_or(0, |source| source.size);
        pris += pese + pese / 64;
        plus = pris.max(plus);
        pris -= pese.min(pris);
    }
    plus
}

impl Etat {
    /// Ce qu'il peut encore écrire sur le disque des modèles.
    pub fn reste_a_ecrire(&self) -> u64 {
        match self.state {
            EtatTache::Running => self.total.saturating_sub(self.received) + self.de_plus,
            EtatTache::Idle | EtatTache::Done | EtatTache::Error | EtatTache::Cancelled => 0,
        }
    }
}

impl Telechargements {
    /// Ce qui réécrit un fichier que le moteur ne lit pas tel quel ; `note` : où ce qui est commencé se note, pour s'effacer s'il est
    /// coupé. (Après `avec_place` : la place se demande au même endroit.)
    pub fn avec_conversion(mut self, convertir: std::sync::Arc<Convertisseur>, note: PathBuf) -> Self {
        let tache = self.tache.clone();
        let dire = move |vue: &crate::conversion::Etat| {
            let mut tache = tache.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(ou) = tache.etat.preparing.as_mut() {
                ou.written = (ou.faits + vue.written).clamp(ou.written, ou.total);
            }
        };
        self.conversions = Some(std::sync::Arc::new(Conversions::new(
            convertir,
            self.place.clone(),
            note,
            dire,
        )));
        self
    }

    /// Au lancement : ce qu'une préparation coupée a laissé à moitié écrit s'en va.
    pub fn nettoyer(&self) {
        if let Some(conversions) = &self.conversions {
            conversions.nettoyer();
        }
    }

    /// Les fichiers préparés dont la source est restée (Axolithe coupé juste après) : elle s'efface, sa version relue. `proprietaires` :
    /// comme pour `reparer_les_dossiers`.
    pub fn effacer_les_sources(
        &self,
        proprietaires: &std::collections::HashMap<String, std::collections::HashSet<String>>,
    ) {
        if self.en_cours() {
            return;
        }
        for (nom, source) in self.catalogue.iter().filter(|(_, source)| source.convert.is_some()) {
            for proprietaire in proprietaires.get(&nom.to_lowercase()).into_iter().flatten() {
                let (famille, role) = proprietaire.split_once('|').unwrap_or((proprietaire, ""));
                let Some(dossier) = (self.dossier_de)(famille, role) else {
                    continue;
                };
                let (version, reste) = (dossier.join(nom), a_preparer(&dossier, &nom_sur_place(source)));
                if version.is_file() && reste.is_file() {
                    effacer_la_source(&version, &reste);
                }
            }
        }
    }

    /// Les fichiers de `workflow` (`pieces`, dans l'ordre de `Workflow::fichiers_fixes`), avec ceux qui sont arrivés sans être encore
    /// préparés : ils pèsent, et s'effacent avec lui.
    pub fn avec_les_arrives(&self, workflow: &Workflow, mut pieces: Vec<poids::Piece>) -> Vec<poids::Piece> {
        let mut arrives = Vec::new();
        for ((role, _, fichier), piece) in workflow.fichiers_fixes().into_iter().zip(&mut pieces) {
            let source = self.catalogue.get(fichier).filter(|source| source.convert.is_some());
            let (None, Some(source)) = (&piece.chemin, source) else {
                continue;
            };
            let dossier = (self.dossier_de)(workflow.pipeline(), role);
            let ici = dossier.map(|dossier| a_preparer(&dossier, &nom_sur_place(source)));
            if let Some(chemin) = ici.and_then(|ici| chemin_reel(&ici).ok()) {
                piece.attendu = 0;
                arrives.push(poids::Piece {
                    chemin: Some(chemin),
                    attendu: 0,
                    requise: false,
                    reprenable: true,
                });
            }
        }
        pieces.extend(arrives);
        pieces
    }
}

/// Le nom que sa source donne à ce fichier.
pub(super) fn nom_sur_place(source: &Source) -> String {
    match &source.path {
        Some(chemin) if !chemin.is_empty() => chemin.rsplit('/').next().unwrap_or(chemin).to_string(),
        Some(_) | None => super::reqwest_nom(source.url.as_deref().unwrap_or_default()),
    }
}

/// Efface `reste`, dont `version` vient à coup sûr ; sinon il reste, et c'est au journal.
fn effacer_la_source(version: &Path, reste: &Path) {
    if !origine::vient_de(version, &[reste.to_path_buf()]) {
        tracing::warn!("{} reste : sa version ne dit pas venir de lui", reste.display());
    } else if let Err(erreur) = std::fs::remove_file(reste) {
        tracing::warn!("{} reste jusqu'au prochain lancement : {erreur}", reste.display());
    }
}

/// Une conversion à faire.
struct Chantier<'a> {
    etape: &'a Etape,
    source: &'a Path,
    octets: u64,
}

impl Travail {
    /// Prépare les fichiers qui viennent d'arriver, l'un après l'autre ; chacun est enregistré dès qu'il est prêt.
    pub(super) async fn preparer_les_fichiers(&self, etapes: &[Etape]) -> Result<(), Probleme> {
        let mut chantiers: Vec<Chantier<'_>> = Vec::new();
        for etape in etapes {
            let Some(source) = etape.conversion.as_deref() else {
                continue;
            };
            let deja = chantiers
                .iter()
                .any(|autre| meme_chemin(&autre.etape.cible, &etape.cible));
            let octets = match deja {
                // (Le même fichier pour deux composants : préparé une fois, enregistré pour chacun.)
                true => 0,
                false => octets_reecrits(source)
                    .filter(|octets| *octets > 0)
                    .ok_or_else(|| self.pas_prepare(format!("{} ne se lit pas", source.display())))?,
            };
            chantiers.push(Chantier { etape, source, octets });
        }
        if chantiers.is_empty() {
            return Ok(());
        }
        let total = chantiers.iter().map(|chantier| chantier.octets).sum();
        self.dire(|etat| {
            etat.current = "Préparation".into();
            etat.preparing = Some(Preparation {
                total,
                ..Preparation::default()
            });
        });
        for (rang, chantier) in chantiers.iter().enumerate() {
            let Chantier { etape, source, octets } = chantier;
            if *octets > 0 {
                self.convertir(etape, source, *octets).await?;
            }
            self.enregistrer(etape).await?;
            let sert_encore = chantiers
                .iter()
                .skip(rang + 1)
                .any(|autre| meme_chemin(autre.source, source));
            if !sert_encore {
                let (version, reste) = (etape.cible.clone(), source.to_path_buf());
                tokio::task::spawn_blocking(move || effacer_la_source(&version, &reste))
                    .await
                    .map_err(Probleme::interne)?;
            }
        }
        Ok(())
    }

    async fn convertir(&self, etape: &Etape, source: &Path, octets: u64) -> Result<(), Probleme> {
        let conversions = self
            .conversions
            .as_ref()
            .ok_or_else(|| self.pas_prepare("rien ne convertit ici"))?;
        let piece = Piece {
            de: source.to_path_buf(),
            suite: Vec::new(),
            vers: etape.cible.clone(),
            octets,
            passage: None,
        };
        conversions.mener(piece, &self.annulation).await.map_err(|probleme| {
            // (L'arrêt et le disque ont leur phrase ; le reste ne dirait rien à qui télécharge un modèle.)
            match matches!(
                probleme.code,
                Code::OperationAnnulee | Code::DisquePlein | Code::ConversionPlace
            ) {
                true => probleme,
                false => self.pas_prepare(format!(
                    "{} {}",
                    probleme.texte(),
                    probleme.cause_journal().unwrap_or_default()
                )),
            }
        })?;
        self.dire(|etat| {
            if let Some(ou) = etat.preparing.as_mut() {
                ou.faits += octets;
                ou.written = ou.faits.max(ou.written);
            }
        });
        Ok(())
    }

    fn pas_prepare(&self, cause: impl std::fmt::Display) -> Probleme {
        tracing::warn!("préparation d'un modèle téléchargé : {cause}");
        let tache = self.tache.lock().unwrap_or_else(PoisonError::into_inner);
        Probleme::new(Code::TelechargementPasPrepare)
            .avec("nom", tache.etat.name.as_deref().unwrap_or_default())
            .cause(cause)
    }
}
