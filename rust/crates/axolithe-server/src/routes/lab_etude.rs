//! L'étude d'un modèle de chat (le Lab) : ce que coûte chaque type de chacune de ses parties, appris avec son llama.cpp
//! (`axolithe_engines::llama::atelier::etude`, qui choisit comment). Une à la fois, en fond : la page se quitte et la retrouve.
//!
//! Les cartes d'abord. L'outil du moteur, au processeur, y passerait des heures : il ne s'en charge que pour un modèle dont elles ne peuvent
//! rien apprendre ici (`sans_les_cartes`), jamais parce que la place ou la mémoire a manqué. Là, l'étude s'arrête et le dit, et la même
//! demande reprend.
//!
//! - `cartes` : les prendre à tous, et les rendre dès que la dernière étape qui en a besoin est finie ;
//! - `vue` : ce que la page en lit.

pub(super) mod cartes;
mod vue;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use axolithe_core::cadence::{Cadence, Quand};
use axolithe_core::evenements::Genre as Evenement;
use axolithe_core::{Annulation, Code, Probleme};
use axolithe_engines::llama::atelier::etude::{Banc, Facon, Pas, Seize, Suivi, par_l_outil, par_les_cartes};
use axolithe_models::conversion::place_voulue;
use axolithe_models::lab::chat::disques::{AILLEURS, EnPassant, dossiers, ou_passer};
use axolithe_models::lab::chat::moyens::Moyens;
use axolithe_models::lab::chat::notes::{Notes, cloches};
use axolithe_models::lab::chat::{Chantier, Issue, Refus};
use axolithe_models::telechargements::octets_lisibles;
use axolithe_models::versions::meme;
use serde_json::Value;

use self::cartes::Tenues;
use self::vue::{EtatEtude, Parties, Vue};
use super::catalogue::hors_du_fil;
use super::lab_chat::{Etudie, des_cartes_d_ici, etudier};
use crate::etat::Etat;

/// Entre deux regards sur une étude dont on attend la fin.
const REGARD: Duration = Duration::from_millis(250);

#[derive(Default)]
struct Tache {
    vue: Vue,
    depuis: Option<Instant>,
    annulation: Option<Annulation>,
    fin: Option<tokio::task::JoinHandle<()>>,
    /// Quelque chose a changé que la page ne sait pas ; et les parties qu'elle a déjà.
    a_dire: bool,
    dites: usize,
    /// Axolithe se ferme : ce que ses matrices ont entendu reste pour la fois suivante.
    ferme: bool,
}

/// L'étude en cours, ou la dernière.
#[derive(Default)]
pub struct Etudes {
    tache: Mutex<Tache>,
    cadence: Cadence,
}

impl Etudes {
    fn verrou(&self) -> MutexGuard<'_, Tache> {
        self.tache.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn vue(&self) -> Vue {
        self.verrou().vue.clone()
    }

    /// Ce modèle est-il en train d'être étudié ?
    pub fn etudie(&self, chemin: &Path) -> bool {
        let tache = self.verrou();
        let sien = tache
            .vue
            .path
            .as_ref()
            .is_some_and(|sien| meme(Path::new(sien), chemin));
        tache.vue.en_cours() && sien
    }

    pub fn arreter(&self) {
        if let Some(annulation) = &self.verrou().annulation {
            annulation.annuler();
        }
    }

    /// Axolithe se ferme : celle qui tourne s'arrête, et la suivante reprendra où elle en est.
    pub async fn fermer(&self) {
        let fin = {
            let mut tache = self.verrou();
            tache.ferme = true;
            tache.fin.take()
        };
        self.arreter();
        if let Some(fin) = fin {
            let _ = fin.await;
        }
    }

    /// Attend la fin de celle qui tourne.
    async fn attendre(&self, annulation: &Annulation) -> Result<(), Probleme> {
        while self.verrou().vue.en_cours() {
            tokio::select! {
                () = tokio::time::sleep(REGARD) => {}
                () = annulation.annulee() => return Err(Probleme::new(Code::OperationAnnulee)),
            }
        }
        Ok(())
    }

    /// Comment celle-ci s'arrête, selon ce qui l'arrête.
    fn issue(&self, fait: &Result<(), Probleme>, annulation: &Annulation) -> Issue {
        match fait {
            Ok(()) => Issue::Finie,
            Err(_) if self.verrou().ferme => Issue::Suspendue,
            Err(probleme) if annulation.est_annulee() || probleme.code == Code::LabEtudeDisque => Issue::Laissee,
            Err(_) => Issue::Ratee,
        }
    }
}

/// Change ce qui est dit, et le dit sur le fil : dix fois par seconde au plus, mais une étape ou une fin tout de suite.
fn changer(etat: &Etat, changer: impl FnOnce(&mut Vue, Option<Instant>)) {
    let pressant = {
        let mut tache = etat.etudes.verrou();
        let (avant, depuis) = (tache.vue.moment(), tache.depuis);
        changer(&mut tache.vue, depuis);
        tache.a_dire = true;
        tache.vue.moment() != avant
    };
    match etat.etudes.cadence.demander(pressant) {
        Quand::Maintenant => publier(etat),
        Quand::Dans(attente) => {
            let suivi = etat.clone();
            tokio::spawn(async move {
                tokio::time::sleep(attente).await;
                suivi.etudes.cadence.echoir();
                publier(&suivi);
            });
        }
        Quand::Deja => {}
    }
}

/// Dit ce que la page ne sait pas encore : elle a déjà les premières parties.
fn publier(etat: &Etat) {
    let dite = {
        let mut tache = etat.etudes.verrou();
        if !std::mem::take(&mut tache.a_dire) {
            return;
        }
        let toutes = tache.vue.parts.len();
        let dites = std::mem::replace(&mut tache.dites, toutes);
        tache.vue.depuis_la_partie(dites)
    };
    let dite = serde_json::to_value(&dite).unwrap_or(Value::Null);
    etat.fil.publier(Evenement::Etude, dite);
}

/// Ce qu'on veut d'une étude.
#[derive(Clone, Copy)]
enum But<'a> {
    /// Tout ce que ce modèle peut apprendre.
    Apprendre,
    /// Il est étudié, et ce qu'entend chaque matrice n'est plus là : une version en a besoin, de tant d'octets, qui s'écrira ensuite dans ce
    /// dossier. `dire` : où elle en est, pour elle.
    Relire {
        version: (&'a Path, u64),
        dire: &'a (dyn Fn(Code) + Send + Sync),
    },
}

/// Une étude prête à commencer : tout ce qui pouvait la refuser a été regardé.
struct Prete {
    chemin: PathBuf,
    etudie: Etudie,
    moyens: Moyens,
    facon: &'static dyn Facon,
    /// Où elle écrira ce qui ne fait que passer.
    passage: PathBuf,
}

async fn moyens(etat: &Etat, etudie: &Etudie, fabrique: bool) -> Moyens {
    // (Un moteur qui n'a pas su dire ce que la lecture lui prend compte comme pour le plus court des contextes, plus long qu'elle.)
    let le_plus_court = etudie.etude.comptes.first().map(|compte| compte.octets + compte.calcul);
    Moyens {
        cartes: etat.moteurs.cartes.memoires().await,
        vive: axolithe_machine::direct::memoire_installee(),
        travail: etudie.etude.travail.or(le_plus_court).unwrap_or_default(),
        fabrique,
    }
}

/// Pourquoi l'outil du moteur, au processeur, étudie et écrit ce modèle à la place des cartes ; rien : elles le font elles-mêmes.
pub(super) async fn sans_les_cartes(etat: &Etat, etudie: &Etudie) -> Option<Code> {
    let original = &etudie.etude.original;
    if let Some(pourquoi) = des_cartes_d_ici(etat, &etudie.atelier).await {
        return Some(pourquoi);
    }
    if !original.tous_a_choisir() {
        return Some(Code::LabOutilParties);
    }
    let moyens = moyens(etat, etudie, true).await;
    par_les_cartes(original, &moyens)
        .is_none()
        .then_some(Code::LabOutilTropGros)
}

/// Comment l'étudier ici, et avec quoi.
async fn facon(etat: &Etat, etudie: &Etudie) -> Option<(&'static dyn Facon, Moyens)> {
    let fabrique = sans_les_cartes(etat, etudie).await.is_none();
    let moyens = moyens(etat, etudie, fabrique).await;
    let choisir = if fabrique { par_les_cartes } else { par_l_outil };
    let facon = choisir(&etudie.etude.original, &moyens)?;
    Some((facon, moyens))
}

/// Ce que cette façon de l'étudier écrira sur le disque, et n'y laissera pas.
fn a_ecrire(facon: &dyn Facon, etudie: &Etudie, moyens: &Moyens) -> EnPassant {
    let seize = etudie.etude.seize.filter(|_| facon.d_un_fichier());
    let passe = facon.passe(&etudie.etude.original, moyens, etudie.dossier.is_none());
    EnPassant {
        lecteur: passe.lecteur + seize.map_or(0, |seize| seize.modele),
        ..passe
    }
}

/// Tout ce que l'étude de ce modèle écrit ici, et n'y laisse pas.
pub(super) async fn passe(etat: &Etat, etudie: &Etudie) -> Option<EnPassant> {
    let (facon, moyens) = facon(etat, etudie).await?;
    Some(a_ecrire(facon, etudie, &moyens))
}

/// La place qu'elle prendra encore le temps de se faire, dite avant de commencer.
pub(super) async fn place(etat: &Etat, etudie: &Etudie) -> Option<u64> {
    let deja = etat.lab_chat.carnet().commence(&etudie.cle);
    let deja = deja.map_or(0, |(_, octets)| octets);
    Some(passe(etat, etudie).await?.reste(deja).tout())
}

/// Le dossier où écrire ce passage : celui où une étude coupée l'a commencé, s'il a la place du reste ; sinon le premier qui a la place de
/// tout, des notes du modèle, d'à côté de lui, et d'ailleurs. (À côté de lui, un dossier à part : ce qui s'ajoute à ses petits fichiers en
/// ferait un autre modèle, `EnDossier::etat`.) `ensuite` : la version qui s'écrira après, et où ; `permis` : seulement sur ces disques.
fn ou_passer_ici(
    etat: &Etat,
    (etudie, chemin): (&Etudie, &Path),
    passe: &EnPassant,
    ensuite: Option<(&Path, u64)>,
    permis: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let (carnet, disques) = (etat.lab_chat.carnet(), etat.lab_chat.disques());
    let (notes, a_cote) = (
        carnet.dossier(&etudie.cle),
        chemin.parent().unwrap_or(chemin).join(AILLEURS),
    );
    if passe.tout() == 0 {
        return Some(notes);
    }
    let commence = carnet
        .commence(&etudie.cle)
        .filter(|(dossier, _)| permis(dossier))
        .and_then(|(dossier, deja)| ou_passer(&*disques, &passe.reste(deja), &[dossier], ensuite));
    commence.or_else(|| {
        let siens = dossiers(&*disques, &[&notes, &a_cote]).into_iter();
        let siens: Vec<PathBuf> = siens.filter(|dossier| permis(dossier)).collect();
        ou_passer(&*disques, passe, &siens, ensuite)
    })
}

/// Ce que relire nos textes prendra au disque où s'écrira une version de ce modèle étudié (`passe`) ; rien quand un autre peut le porter.
pub(super) fn sur_le_disque_de_la_version(
    etat: &Etat,
    etudie: &Etudie,
    chemin: &Path,
    passe: EnPassant,
) -> Option<EnPassant> {
    let (ici, disques) = (chemin.parent().unwrap_or(chemin), etat.lab_chat.disques());
    let d_ici = |dossier: &Path| disques.le_meme(dossier, ici);
    if ou_passer_ici(etat, (etudie, chemin), &passe, None, |dossier| !d_ici(dossier)).is_some() {
        return None;
    }
    let commence = etat.lab_chat.carnet().commence(&etudie.cle);
    let deja = commence.filter(|(dossier, _)| d_ici(dossier));
    Some(passe.reste(deja.map_or(0, |(_, octets)| octets)))
}

async fn preparer(etat: &Etat, chemin: &Path, but: But<'_>) -> Result<Prete, Probleme> {
    let etudie = etudier(etat, chemin).await?;
    if !etudie.atelier.sait_etudier().await {
        return Err(Probleme::new(Code::LabEtudeSansMoteur));
    }
    let (facon, moyens) = facon(etat, &etudie)
        .await
        .ok_or_else(|| Probleme::new(Code::LabEtudeSansMoteur))?;
    if matches!(but, But::Relire { .. }) && facon.d_un_fichier() {
        // (Les cartes le pouvaient quand la version a été demandée. Redemandée, l'outil du moteur l'écrira, et la page dira pourquoi.)
        return Err(Probleme::new(Code::LabEcritureRatee));
    }
    let ensuite = match but {
        But::Apprendre => None,
        But::Relire {
            version: (dossier, octets),
            ..
        } => Some((dossier.to_path_buf(), octets)),
    };
    let (suivi, chemin) = (etat.clone(), chemin.to_path_buf());
    hors_du_fil(move || {
        let disques = suivi.lab_chat.disques();
        let passe = a_ecrire(facon, &etudie, &moyens);
        let ensuite = ensuite.as_ref().map(|(dossier, octets)| (dossier.as_path(), *octets));
        let trouver = || ou_passer_ici(&suivi, (&etudie, &chemin), &passe, ensuite, |_| true);
        // Ce qu'entendent d'autres modèles s'en va le premier.
        let rendre = || suivi.lab_chat.carnet().rendre_la_place(Some(&etudie.cle));
        let passage = trouver().or_else(|| rendre().then(trouver).flatten());
        let passage = passage.ok_or_else(|| {
            let ici = chemin.parent().unwrap_or(&chemin);
            let voulu = ensuite.map_or(passe.tout(), |(_, version)| passe.puis(version));
            Probleme::new(Code::ConversionPlace)
                .avec("dossier", ici.to_string_lossy())
                .avec("voulu", octets_lisibles(place_voulue(voulu, 0)))
                .avec("libre", octets_lisibles(disques.libre(ici).unwrap_or(0)))
        })?;
        Ok(Prete {
            chemin,
            etudie,
            moyens,
            facon,
            passage,
        })
    })
    .await
}

impl Tache {
    /// L'étude de `chemin` prend la place, si aucune ne se fait.
    fn prendre(&mut self, chemin: &Path, annulation: &Annulation) -> Result<(), Probleme> {
        if self.vue.en_cours() {
            return Err(Probleme::new(Code::LabEtudeEnCours));
        }
        self.vue = Vue::nouvelle(chemin);
        (self.a_dire, self.dites) = (false, 0);
        self.depuis = Some(Instant::now());
        self.annulation = Some(annulation.clone());
        Ok(())
    }
}

/// Commence l'étude de `chemin` ; rend ce qui en est dit tout de suite.
pub async fn commencer(etat: &Etat, chemin: &Path) -> Result<Vue, Probleme> {
    if etat.etudes.vue().en_cours() {
        return Err(Probleme::new(Code::LabEtudeEnCours));
    }
    let prete = preparer(etat, chemin, But::Apprendre).await?;
    let annulation = Annulation::new();
    let mut tache = etat.etudes.verrou();
    // (Une autre a pu commencer pendant que celle-ci se préparait.)
    tache.prendre(chemin, &annulation)?;
    let suivi = etat.clone();
    tache.fin = Some(tokio::spawn(async move {
        let _ = apprendre(&suivi, &prete, &annulation).await;
    }));
    Ok(tache.vue.clone())
}

/// Ce qu'entend chaque matrice d'un modèle étudié, pour écrire une version de lui (`version` : dans quel dossier, et de combien d'octets).
pub(super) async fn entendu(
    etat: &Etat,
    (chemin, cle): (&Path, &str),
    version: (&Path, u64),
    annulation: &Annulation,
    dire: &(dyn Fn(Code) + Send + Sync),
) -> Result<PathBuf, Probleme> {
    let carnet = etat.lab_chat.carnet();
    let garde = || carnet.se_servir_de_l_entendu(cle);
    relu(etat, chemin, version, annulation, (dire, &garde)).await
}

/// Ce que `garde` donne de l'étude de ce modèle. La place en a peut-être été reprise (`Carnet::rendre_la_place`) : nos textes se relisent alors,
/// et rien d'autre de son étude ne bouge. La page suit cette lecture comme une étude ; l'arrêter arrête la version. `dire` : ce qui est
/// attendu, ou en cours.
pub(super) async fn relu(
    etat: &Etat,
    chemin: &Path,
    version: (&Path, u64),
    annulation: &Annulation,
    (dire, garde): (
        &(dyn Fn(Code) + Send + Sync),
        &(dyn Fn() -> Option<PathBuf> + Send + Sync),
    ),
) -> Result<PathBuf, Probleme> {
    let but = But::Relire { version, dire };
    let mut relu = false;
    loop {
        if let Some(gardee) = garde() {
            return Ok(gardee);
        }
        if relu {
            let nom = chemin.file_name().unwrap_or_default().to_string_lossy();
            return Err(Probleme::new(Code::LabEtudeRatee).avec("fichier", nom));
        }
        if etat.etudes.vue().en_cours() {
            dire(Code::LabEtudeAttendue);
            etat.etudes.attendre(annulation).await?;
            continue;
        }
        let prete = preparer(etat, chemin, but).await?;
        // (Une autre a pu commencer pendant que celle-ci se préparait.)
        if etat.etudes.verrou().prendre(chemin, annulation).is_ok() {
            dire(Code::LabRelit);
            let fait = faire(etat, &prete, but, annulation).await;
            if let Some(refus) = fait.as_ref().err().and_then(refus_du_moteur) {
                noter_le_refus(etat, &prete, refus);
            }
            finir(etat, fait, annulation)?;
            relu = true;
        }
    }
}

/// L'étude d'un modèle, jusqu'à ses notes. Les cartes ne peuvent rien avec ce moteur : c'est retenu, et l'outil du moteur l'étudie dans la
/// foulée ; la page dira pourquoi.
async fn apprendre(etat: &Etat, prete: &Prete, annulation: &Annulation) -> Result<(), Probleme> {
    let mut fait = faire(etat, prete, But::Apprendre, annulation).await;
    if let Some(refus) = fait.as_ref().err().and_then(refus_du_moteur) {
        noter_le_refus(etat, prete, refus);
        fait = match preparer(etat, &prete.chemin, But::Apprendre).await {
            Ok(suivante) => faire(etat, &suivante, But::Apprendre, annulation).await,
            Err(probleme) => Err(probleme),
        };
    }
    finir(etat, fait, annulation)
}

/// Les cartes ne peuvent rien avec ce moteur, d'après ce qui a arrêté une étude.
fn refus_du_moteur(probleme: &Probleme) -> Option<Refus> {
    let refus = [
        (Code::LabOutilMoteur, Refus::Inconnu),
        (Code::LabOutilSansCuda, Refus::SansCuda),
    ];
    let sien = refus.into_iter().find(|(code, _)| *code == probleme.code);
    sien.map(|(_, refus)| refus)
}

/// Dit comment une étude a fini.
fn finir(etat: &Etat, fait: Result<(), Probleme>, annulation: &Annulation) -> Result<(), Probleme> {
    let fin = match &fait {
        Ok(()) => (EtatEtude::Done, String::new()),
        Err(_) if annulation.est_annulee() => (EtatEtude::Cancelled, String::new()),
        Err(probleme) => {
            tracing::warn!("étude : {probleme}");
            (EtatEtude::Error, probleme.texte())
        }
    };
    changer(etat, |vue, _| vue.finir(fin));
    fait
}

fn noter_le_refus(etat: &Etat, prete: &Prete, refus: Refus) {
    let marque = prete.etudie.atelier.marque();
    if let Err(erreur) = etat.lab_chat.carnet().noter_le_refus(&marque, refus) {
        tracing::warn!("lab, moteur refusé pas noté : {erreur}");
    }
}

/// Une étude, puis ce qui en reste.
async fn faire(etat: &Etat, prete: &Prete, but: But<'_>, annulation: &Annulation) -> Result<(), Probleme> {
    let (carnet, cle) = (etat.lab_chat.carnet(), prete.etudie.cle.clone());
    let (notes, passage, nom) = (carnet.dossier(&cle), prete.passage.clone(), cle.clone());
    let moteur = prete.etudie.atelier.marque();
    let ouvrir = move || Chantier::ouvrir(&notes, &passage, &nom, &moteur).map_err(Probleme::interne);
    let chantier = hors_du_fil(ouvrir).await?;
    let mut tenues = Tenues::default();
    let appris = etapes(etat, prete, (but, &chantier), &mut tenues, annulation).await;
    // Raté ou arrêté au milieu : les cartes reviennent à qui les avait.
    let rendues = tenues.rendre(etat).await;
    let gardes = carnet.gardes(&cle);
    let garde = appris.and_then(|appris| {
        let garde = match appris {
            Some(appris) => chantier.garder(&gardes).and_then(|()| carnet.noter(&cle, &appris)),
            None => chantier.garder_l_entendu(&gardes),
        };
        garde.map_err(Probleme::interne)
    });
    chantier.fermer(etat.etudes.issue(&garde, annulation)).await;
    garde.and(rendues)
}

/// Chaque étape à son tour. Les cartes ne se prennent que pour celles qui en ont besoin. Rend ce qui est appris ; rien d'une relecture.
async fn etapes(
    etat: &Etat,
    prete: &Prete,
    (but, chantier): (But<'_>, &Chantier),
    tenues: &mut Tenues,
    annulation: &Annulation,
) -> Result<Option<Notes>, Probleme> {
    let Prete {
        chemin,
        etudie,
        moyens,
        facon,
        ..
    } = prete;
    let original = &etudie.etude.original;
    let moyens = &facon.moyens(original, moyens);
    let seize = chantier.seize();
    let modele = if etudie.dossier.is_some() { &seize } else { chemin };
    // Livré en dossier, c'est le nom du dossier que l'utilisateur connaît.
    let lui = etudie.dossier.as_ref().map_or(&**chemin, |dossier| &*dossier.dossier);
    let nom = lui.file_name().unwrap_or_default().to_string_lossy();
    let fabrique = moyens.fabrique.then(|| etudie.fabrique(etat, chemin));
    let outils = (&etudie.atelier, fabrique.as_ref());
    let modele_et_melanges = (original, &etudie.etude.connus);
    let banc = Banc::new(outils, (&nom, modele), modele_et_melanges, moyens, chantier);
    let relire = matches!(but, But::Relire { .. });
    let mut toutes = facon.etapes(relire);
    if let (Some(dossier), Some(seize)) = (&etudie.dossier, etudie.etude.seize)
        && facon.d_un_fichier()
    {
        let ecrire = Seize {
            python: etat.moteur_python.clone(),
            dossier: dossier.clone(),
            octets: seize.modele,
        };
        toutes.insert(0, Box::new(ecrire));
    }
    let durees: Vec<f64> = toutes.iter().map(|etape| etape.duree()).collect();
    let toute: f64 = durees.iter().sum();
    let (parties, mut lues) = (Parties::new(original), false);
    let _eveil = etat.eveil.garder();
    let mut fait = 0.0;
    for (rang, etape) in toutes.iter().enumerate() {
        // Une étude arrêtée en route reprend où elle en était.
        if etape.faite(&banc) {
            fait += etape.duree();
            continue;
        }
        if etape.cartes() {
            let attente = Instant::now();
            let attendre = |quoi: Option<String>| {
                let (ou, pour_elle) = match quoi {
                    Some(_) => (EtatEtude::Waiting, Code::LabEcritureAttend),
                    None => (EtatEtude::Running, Code::LabRelit),
                };
                if let But::Relire { dire, .. } = but {
                    dire(pour_elle);
                }
                changer(etat, |vue, _| (vue.state, vue.why) = (ou, quoi));
            };
            tenues
                .prendre(etat, annulation, (Code::LabEtudeAttend, &attendre))
                .await?;
            // Attendre n'est pas étudier : le temps qui reste ne s'en ressent pas.
            if let Some(depuis) = &mut etat.etudes.verrou().depuis {
                *depuis += attente.elapsed();
            }
        }
        if !lues && !relire && modele.is_file() {
            // Les poids eux-mêmes, dès que le fichier qui les tient est là.
            let (modele, original) = (modele.clone(), original.clone());
            parties.retenir(hors_du_fil(move || Ok(cloches::lire(&modele, &original))).await?);
            lues = true;
        }
        let (debut, part) = (fait / toute, etape.duree() / toute);
        changer(etat, |vue, _| vue.commencer(etape.travail()));
        // Où est son travail dans toute l'étude : une étape peut en enchaîner plusieurs.
        let place = Mutex::new((debut, part));
        let dire = |pas: Pas| {
            let ici = {
                let mut place = place.lock().unwrap_or_else(PoisonError::into_inner);
                if let Pas::Passe(_, de, sienne) = pas {
                    *place = (debut + part * de, part * sienne);
                }
                *place
            };
            changer(etat, |vue, depuis| vue.avancer(pas, ici, depuis, &parties));
        };
        let suivi = Suivi {
            dire: &dire,
            annulation,
        };
        etape.faire(&banc, &suivi).await?;
        if annulation.est_annulee() {
            return Err(Probleme::new(Code::OperationAnnulee));
        }
        fait += etape.duree();
        if !toutes[rang + 1..].iter().any(|suivante| suivante.cartes()) {
            tenues.rendre(etat).await?;
        }
    }
    if relire { Ok(None) } else { banc.notes(*facon).map(Some) }
}
