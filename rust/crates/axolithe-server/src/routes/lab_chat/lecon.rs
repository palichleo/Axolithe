//! Une version d'un modèle de chat apprend de ce que répondait son original : dès qu'elle est écrite, puis chaque fois que l'utilisateur le
//! redemande. L'étude a gardé ces réponses : rien d'elle ne se refait. Quand elles n'y sont pas (une étude d'avant), nos textes se relisent,
//! et elles sont gardées cette fois. Ce qui l'empêche d'apprendre se dit, et la version reste : `lab::chat::fiche` en garde la raison.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axolithe_core::{Annulation, Code, Probleme};
use axolithe_engines::python::fabrique::{Avancee, Fabrique, Lecon as Demande, Source};
use axolithe_models::conversion::{Etat as EtatConversion, Suite, Visee};
use axolithe_models::lab::chat::fiche::{Jugee, Sans};
use serde_json::{Map, Value};

use super::ecriture::sur_les_cartes;
use super::original::etudier;
use super::{la_sienne, sans_les_cartes};
use crate::etat::Etat;
use crate::routes::catalogue::hors_du_fil;
use crate::routes::lab_etude;

/// Ce qui se dit d'une version qui n'a pas appris.
pub fn dite(sans: Option<Sans>) -> String {
    let code = match sans {
        Some(Sans::Memoire) => Code::LabLeconMemoire,
        Some(Sans::Disque) => Code::LabLeconDisque,
        Some(Sans::Moteur) => Code::LabLeconMoteur,
        Some(Sans::Arretee) => Code::LabLeconArretee,
        Some(Sans::Rate) => Code::LabLeconRatee,
        Some(Sans::Inutile) | None => Code::LabLeconSans,
    };
    Probleme::new(code).texte()
}

/// Ce qu'il faut pour qu'une version de cet original apprenne de lui. `cle` : ses notes ; `utile` : elle a de quoi y gagner. Sinon elle se
/// compare seulement à lui, s'il a pu répondre.
pub struct Lecon {
    etat: Etat,
    chemin: PathBuf,
    cle: String,
    utile: bool,
}

impl Lecon {
    pub fn nouvelle(etat: &Etat, chemin: &Path, cle: &str, utile: bool) -> Lecon {
        Lecon {
            etat: etat.clone(),
            chemin: chemin.to_path_buf(),
            cle: cle.to_string(),
            utile,
        }
    }

    /// La même, prête à suivre une version (`Conversions`).
    pub fn suite(self) -> Arc<Suite> {
        let ici = Arc::new(self);
        Arc::new(move |version, annulation| {
            let ici = ici.clone();
            Box::pin(async move { ici.faire(version, &annulation).await })
        })
    }

    async fn faire(&self, version: PathBuf, annulation: &Annulation) {
        let conversions = &self.etat.conversions;
        conversions.faire_attendre(Some(Probleme::new(Code::LabLeconPrepare).texte()));
        // (Personne n'efface ses réponses pendant ce temps.)
        let _tenu = self.etat.lab_chat.carnet.tenir(&self.cle);
        let jugee = match self.apprendre(&version, annulation).await {
            Ok(jugee) => jugee,
            Err(probleme) => {
                tracing::warn!("lab, une version n'a pas pu apprendre : {probleme}");
                Jugee {
                    sans: Some(Sans::apres(probleme.code, annulation.est_annulee())),
                    ..Jugee::default()
                }
            }
        };
        let (suivi, cle) = (self.etat.clone(), self.cle.clone());
        let _ = hors_du_fil(move || {
            let carnet = &suivi.lab_chat.carnet;
            // (Une version dont la fiche a disparu a appris quand même : il n'y a que cela à en dire.)
            if let Some(mut fiche) = carnet.fiche(&cle, &version) {
                fiche.apprend(jugee);
                if let Err(erreur) = carnet.ficher(&cle, &fiche) {
                    tracing::warn!("lab, fiche pas gardée : {erreur}");
                }
            }
            Ok(())
        })
        .await;
    }

    async fn apprendre(&self, version: &Path, annulation: &Annulation) -> Result<Jugee, Probleme> {
        let (etat, carnet) = (&self.etat, &self.etat.lab_chat.carnet);
        let conversions = &etat.conversions;
        let dire = |quoi: Code| {
            // (Ce qui se dit d'une version qui va s'écrire : celle-ci l'est déjà.)
            let attend = [Code::LabEcritureAttend, Code::LabEtudeAttendue].contains(&quoi);
            let quoi = if attend { Code::LabLeconAttend } else { quoi };
            conversions.faire_attendre(Some(Probleme::new(quoi).texte()));
        };
        let reponses = Some(carnet.gardes(&self.cle).reponses).filter(|reponses| reponses.is_file());
        let inutile = Jugee {
            sans: Some(Sans::Inutile),
            ..Jugee::default()
        };
        if !self.utile && reponses.is_none() {
            return Ok(inutile);
        }
        let ici = version.parent().unwrap_or(version);
        let garde = || carnet.lecons(&self.cle);
        let lecons = match self.utile {
            true => Some(lab_etude::relu(etat, &self.chemin, (ici, 0), annulation, (&dire, &garde)).await?),
            false => None,
        };
        let etudie = etudier(etat, &self.chemin).await?;
        let voulue = carnet.dossier(&self.cle).join("lecon.json");
        let demande = Demande {
            engine: etudie.atelier.dossier(),
            lessons: lecons,
            judged: match reponses {
                Some(reponses) => Some(etudie.atelier.a_comparer(&voulue, reponses).await?),
                None => None,
            },
        };
        let suivre = |avancee: Avancee<'_>| match avancee {
            Avancee::Apprend(ou) => conversions.apprend(ou.clone()),
            Avancee::Comparee => dire(Code::LabCompte),
        };
        let fabrique = Fabrique::new(etat.moteur_python.clone(), Source::Fichier(version.to_path_buf()));
        let (demande, jusqua) = ((&demande, voulue.as_path()), conversions.jusqua());
        let apprendre = async || {
            dire(Code::LabLeconPrepare);
            Ok(fabrique.apprendre(demande, jusqua, annulation, &suivre).await)
        };
        let jugee = sur_les_cartes(etat, Code::LabLeconAttend, annulation, apprendre).await?;
        Ok(match self.utile {
            true => jugee,
            false => Jugee {
                mesure: jugee.mesure,
                ..inutile
            },
        })
    }
}

/// `{path, target}` : cette version, à côté de son original, apprend de lui, pour la première fois ou encore.
pub async fn faire_apprendre(
    etat: &Etat,
    chemin: &Path,
    demande: &Map<String, Value>,
) -> Result<EtatConversion, Probleme> {
    let absente = || Probleme::new(Code::VersionAbsente);
    let version = demande.get("target").and_then(Value::as_str).map(PathBuf::from);
    let version = version.ok_or_else(absente)?;
    let (marque, _) = la_sienne(etat, chemin, &version).await?.ok_or_else(absente)?;
    let etudie = etudier(etat, chemin).await?;
    if let Some(pourquoi) = sans_les_cartes(etat, &etudie).await {
        let raison = Probleme::new(pourquoi).texte();
        return Err(Probleme::new(Code::LabOutil).avec("raison", raison));
    }
    let visee = Visee {
        go: marque.go,
        contexte: marque.contexte,
        devine: marque.devine,
    };
    let suite = Lecon::nouvelle(etat, chemin, &etudie.cle, true).suite();
    let pourquoi = Probleme::new(Code::LabLeconPrepare).texte();
    etat.conversions
        .faire_apprendre((chemin, &version), visee, (suite, pourquoi))
}
