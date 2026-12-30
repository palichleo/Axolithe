//! Écrire une version d'un modèle de chat : par les cartes quand elles savent, sinon par l'outil du moteur ; le nom qu'elle a mérité, et sa
//! fiche. Quand les cartes ratent, elle s'arrête et le dit : l'outil ne l'écrit pas à leur place, et la même demande la reprend.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axolithe_core::{Annulation, Code, Probleme};
use axolithe_engines::llama::atelier::{AEcrire, Avancee, Dire, Ecrivain, Lecon};
use axolithe_engines::python::fabrique::Fabrique;
use axolithe_models::conversion::{Convertisseur, Etat as EtatConversion, Partie, Passage, Piece, Visee};
use axolithe_models::lab::chat::fiche::{Ecrite, Fiche, Jugee};
use axolithe_models::lab::chat::notes::Arrondi;
use axolithe_models::lab::chat::notes::fabrique::Trouve;
use axolithe_models::lab::chat::original::Couches;
use axolithe_models::lab::chat::{self, Melange, Plan, Tenu};
use axolithe_models::origine::{self, Marque};
use serde_json::{Map, Value};

use super::original::Etudie;
use super::{Prevue, Voulu, prevue, sorte};
use crate::etat::Etat;
use crate::routes::catalogue::hors_du_fil;
use crate::routes::lab_etude::cartes::Tenues;

/// Commence la conversion pour la taille et le contexte de la demande : exactement ce que la prévision a montré. Trop petit ou
/// inutile, elle se fait quand même : l'utilisateur est libre (Léo, 27/12/2026).
pub async fn convertir(etat: &Etat, chemin: &Path, demande: &Map<String, Value>) -> Result<EtatConversion, Probleme> {
    let reserve = crate::routes::conversion::a_telecharger(etat, chemin);
    let cartes = etat.moteurs.cartes.sans_axolithe(false).await;
    let mut prevue = prevue(etat, chemin, &Voulu::lire(demande), cartes).await?;
    let (Some(choisi), Some(plan)) = (prevue.grille.forecast.take(), prevue.grille.plan.take()) else {
        return Err(Probleme::new(Code::LabContextePasCompte));
    };
    if let Some(faite) = &choisi.prevu.made {
        let nom = Path::new(faite).file_name().unwrap_or_default().to_string_lossy();
        return Err(Probleme::new(Code::ConversionDejaFaite).avec("fichier", nom));
    }
    let (ici, octets, marque) = (chemin.to_path_buf(), plan.octets, prevue.marque(&choisi));
    let notes = etat.lab_chat.carnet.dossier(&prevue.etudie.cle);
    // Pris maintenant : retouché pendant la conversion, l'original ne sera plus celui qu'elle a lu.
    let siens = chat::fichiers(chemin);
    let disques = etat.lab_chat.disques();
    let (prevue, passage, en_l_etat) = hors_du_fil(move || {
        let passage = prevue.passage(&*disques, (&ici, &notes), octets, reserve);
        Ok((prevue, passage, origine::etat(&siens).map_err(Probleme::interne)?))
    })
    .await?;
    // Ce que relire nos textes prendra de plus au disque de la version.
    let de_plus = prevue.sur_son_disque(octets + prevue.neuve) - (octets + prevue.neuve);
    let Prevue {
        etudie,
        grille,
        vision,
        neuve,
        devine,
        par_les_cartes,
        ..
    } = prevue;
    let (vers, cle) = (chat::cible(chemin, &marque), etudie.cle.clone());
    let sorte = sorte(&etudie, par_les_cartes);
    let carnet = &etat.lab_chat.carnet;
    let ecriture = Arc::new(Ecriture {
        etat: etat.clone(),
        chemin: chemin.to_path_buf(),
        fabrique: par_les_cartes.then(|| etudie.fabrique(etat, chemin)),
        vaut: grille.vaut,
        seize: passage.as_ref().map(|passage| passage.chemin(&vers)),
        vision: vision.clone(),
        liste: carnet.dossier(&cle).join("types.txt"),
        importance: marque.etudiee.then(|| carnet.importance(&cle)),
        _tenu: carnet.tenir(&cle),
        etudie,
        plan,
        marque,
        en_l_etat,
    });
    let convertir: Arc<Convertisseur> = Arc::new(move |siens, vers, annulation| {
        let ecriture = ecriture.clone();
        Box::pin(async move { ecriture.faire(siens, &vers, &annulation).await })
    });
    let piece = |vers: PathBuf, octets: u64, passage: Option<Passage>| Piece {
        de: chemin.to_path_buf(),
        suite: Vec::new(),
        vers,
        octets,
        passage,
    };
    let mut pieces = vec![piece(vers, octets, passage)];
    // Ce qui lui fait voir les images sert à toutes ses versions.
    if neuve > 0 {
        pieces.push(piece(vision, neuve, None));
    }
    let visee = Visee {
        go: choisi.go,
        contexte: choisi.context,
        devine,
    };
    let commencer = || {
        etat.conversions
            .commencer_un_chat((sorte, visee), pieces.clone(), reserve + de_plus, convertir.clone())
    };
    match commencer() {
        // La place manque : ce qu'entendent d'autres modèles s'en va le premier.
        Err(probleme) if probleme.code == Code::ConversionPlace && carnet.rendre_la_place(Some(&cle)) => commencer(),
        commencee => commencee,
    }
}

/// Tout ce qu'il faut pour écrire une version, su avant de la commencer.
struct Ecriture {
    etat: Etat,
    chemin: PathBuf,
    etudie: Etudie,
    plan: Plan,
    /// Ce qu'elle dira d'elle-même, écrite comme prévu, et le mélange connu qu'elle vaudra ; et l'état de son original.
    marque: Marque,
    vaut: Option<String>,
    en_l_etat: String,
    fabrique: Option<Fabrique>,
    importance: Option<PathBuf>,
    liste: PathBuf,
    /// D'un modèle livré en dossier, pour l'outil du moteur : lui en 16 bits, le temps d'écrire.
    seize: Option<PathBuf>,
    vision: PathBuf,
    /// Personne n'efface ce qu'entendent ses matrices pendant ce temps.
    _tenu: Tenu,
}

impl Ecriture {
    /// Écrit une pièce dans `vers` : la version, et rend le nom qu'elle prend ; ou ce qui lui fait voir les images.
    async fn faire(
        self: Arc<Self>,
        mut siens: Vec<PathBuf>,
        vers: &Path,
        annulation: &Annulation,
    ) -> Result<Option<PathBuf>, Probleme> {
        // Le fichier grossit sous ce nom-là : l'avancée y est lue.
        let mut part = vers.as_os_str().to_owned();
        part.push(".part");
        let part = PathBuf::from(part);
        let python = &self.etat.moteur_python;
        let dossier = self.etudie.dossier.as_ref();
        if let Some(dossier) = dossier.filter(|_| vers.file_stem() == self.vision.file_name()) {
            let annulation = annulation.clone();
            python.en_gguf(dossier, None, Some(&part), false, annulation).await?;
            tokio::fs::rename(&part, vers).await.map_err(Probleme::interne)?;
            return Ok(None);
        }
        // (Le moteur trouve lui-même les morceaux suivants à côté du premier.)
        let mut de = siens.swap_remove(0);
        if let (Some(dossier), Some(seize)) = (dossier, &self.seize) {
            if let Some(ici) = seize.parent() {
                tokio::fs::create_dir_all(ici).await.map_err(Probleme::interne)?;
            }
            let annulation = annulation.clone();
            python.en_gguf(dossier, Some(seize), None, false, annulation).await?;
            de.clone_from(seize);
        }
        let entendu = self.entendu(vers, annulation).await?;
        let (marque, arrondi, jugee) = self.version((&de, &part), entendu.as_deref(), annulation).await?;
        tokio::fs::rename(&part, vers).await.map_err(Probleme::interne)?;
        let (ici, vers) = (self.clone(), vers.to_path_buf());
        hors_du_fil(move || {
            let octets = std::fs::metadata(vers).map_err(Probleme::interne)?.len();
            let nom = chat::nom_final(&ici.chemin, &marque, octets, ici.vaut(&marque));
            ici.ficher((&nom, octets), (&marque, arrondi), jugee);
            ici.etat.lab_chat.carnet.effacer_l_entendu(&ici.etudie.cle);
            Ok(Some(nom))
        })
        .await
    }

    /// Ce qu'entend chaque matrice de ce modèle étudié par les cartes : relu quand la dernière version l'a effacé.
    async fn entendu(&self, vers: &Path, annulation: &Annulation) -> Result<Option<PathBuf>, Probleme> {
        if self.fabrique.is_none() || !self.marque.etudiee {
            return Ok(None);
        }
        let conversions = &self.etat.conversions;
        let dire = |quoi: Code| conversions.faire_attendre(Some(Probleme::new(quoi).texte()));
        let version = (vers.parent().unwrap_or(vers), self.plan.octets);
        let lui = (&*self.chemin, &*self.etudie.cle);
        let entendu = crate::routes::lab_etude::entendu(&self.etat, lui, version, annulation, &dire).await;
        conversions.faire_attendre(None);
        entendu.map(Some)
    }

    /// Écrit la version : les cartes, sinon l'outil du moteur. Rend ce qu'elle dit d'elle-même, comment elle s'est arrondie, et ce qu'elle
    /// change aux réponses de son original. Celle qui n'a pas suivi la recette d'un bout à l'autre n'en porte jamais le nom.
    async fn version(
        &self,
        lieux: (&Path, &Path),
        entendu: Option<&Path>,
        annulation: &Annulation,
    ) -> Result<(Marque, Arrondi, Jugee), Probleme> {
        let couches = self.etudie.etude.original.couches();
        let conversions = &self.etat.conversions;
        let dire = |avancee: Avancee<'_>| match avancee {
            Avancee::Ecrit(tenseur, genre) => ecrite(&self.etat, &couches, tenseur, genre),
            Avancee::Apprend(ou) => conversions.apprend(ou.clone()),
            Avancee::Comparee => conversions.faire_attendre(Some(Probleme::new(Code::LabCompte).texte())),
        };
        let sans_recette = || Marque {
            recette: None,
            ..self.marque.clone()
        };
        let atelier = &self.etudie.atelier;
        if let Some(fabrique) = &self.fabrique {
            let (marque, arrondi) = match entendu {
                Some(_) => (self.marque.clone(), Arrondi::Fin),
                None => (sans_recette(), Arrondi::Simple),
            };
            let mut demande = self.a_ecrire(lieux, &marque, entendu);
            demande.lecon = entendu.map(|_| Lecon {
                moteur: atelier.dossier(),
                jusqua: conversions.jusqua(),
            });
            let reponses = self.etat.lab_chat.carnet.gardes(&self.etudie.cle).reponses;
            if reponses.is_file() {
                demande.comparaison = Some(atelier.a_comparer(&self.liste, reponses).await?);
            }
            let ecrite = ecrire_sur_les_cartes(&self.etat, fabrique, (&demande, &dire), annulation).await;
            conversions.faire_attendre(None);
            return ecrite.map(|jugee| (marque, arrondi, jugee));
        }
        let marque = sans_recette();
        let demande = self.a_ecrire(lieux, &marque, None);
        let jugee = atelier.ecrire(&demande, annulation, &dire).await?;
        Ok((marque, Arrondi::Simple, jugee))
    }

    /// Le mélange connu que vaut la version qui porte cette marque. Écrite autrement que prévu, elle ne vaut plus ce qu'on en disait.
    fn vaut(&self, marque: &Marque) -> Option<&str> {
        self.vaut.as_deref().filter(|_| *marque == self.marque)
    }

    fn a_ecrire<'a>(
        &'a self,
        (original, sortie): (&'a Path, &'a Path),
        marque: &Marque,
        entendu: Option<&'a Path>,
    ) -> AEcrire<'a> {
        let tenseurs = &self.etudie.etude.original;
        AEcrire {
            original,
            tenseurs,
            sortie,
            types: chat::types_a_ecrire(tenseurs, &self.plan),
            marques: chat::a_marquer(marque, &self.en_l_etat),
            ensemble: chat::ensemble(tenseurs, &self.plan, self.vaut(marque)),
            importance: self.importance.as_deref(),
            entendu,
            lecon: None,
            comparaison: None,
            liste: &self.liste,
        }
    }

    /// Garde la fiche de la version, qui prendra ce nom. Une fiche qui ne s'écrit pas n'empêche rien.
    fn ficher(&self, (version, octets): (&Path, u64), (marque, arrondi): (&Marque, Arrondi), jugee: Jugee) {
        let carnet = &self.etat.lab_chat.carnet;
        let Etudie { cle, etude, .. } = &self.etudie;
        let notes = carnet.notes(cle).filter(|_| marque.etudiee);
        let trouve = std::fs::read_to_string(carnet.gardes(cle).trouve).ok();
        let trouve = trouve.filter(|_| marque.etudiee).map(|lignes| Trouve::lire(&lignes));
        let fiche = Fiche::de(&Ecrite {
            version,
            octets,
            marque,
            moteur: &etude.moteur,
            arrondi,
            types: &chat::types_a_ecrire(&etude.original, &self.plan),
            notes: notes.as_ref(),
            trouve: trouve.as_ref(),
            ordinaire: etude.connus.get(chat::ORDINAIRE).unwrap_or(&Melange::new()),
            jugee,
        });
        if let Err(erreur) = carnet.ficher(cle, &fiche) {
            tracing::warn!("lab, fiche pas gardée : {erreur}");
        }
    }
}

/// Une partie de plus est écrite, à ce type : elle se dit.
fn ecrite(etat: &Etat, couches: &Couches, tenseur: &str, genre: &str) {
    let place = couches.place(tenseur);
    etat.conversions.ecrite(Partie {
        layer: place.map(|(couche, _)| couche),
        part: place.map_or(tenseur, |(_, partie)| partie).to_string(),
        genre: genre.to_string(),
    });
}

/// Une version écrite par les cartes, prises le temps qu'il faut.
async fn ecrire_sur_les_cartes(
    etat: &Etat,
    fabrique: &Fabrique,
    (demande, dire): (&AEcrire<'_>, Dire<'_>),
    annulation: &Annulation,
) -> Result<Jugee, Probleme> {
    let mut tenues = Tenues::default();
    let attendre = |quoi: Option<String>| etat.conversions.faire_attendre(quoi);
    let prises = tenues
        .prendre(etat, annulation, (Code::LabEcritureAttend, &attendre))
        .await;
    let ecrite = match prises {
        Ok(()) => fabrique.ecrire(demande, annulation, dire).await,
        Err(probleme) => Err(probleme),
    };
    // (Un modèle de chat qui ne se rouvre pas n'enlève rien à la version.)
    if let Err(probleme) = tenues.rendre(etat).await {
        tracing::warn!("lab, les cartes n'ont pas été bien rendues : {probleme}");
    }
    ecrite
}
