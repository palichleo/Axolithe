//! Le Lab pour un modèle de chat (`axolithe_models::lab::chat`) : ce que `routes/lab.rs` lui passe. La prévision de chaque taille et
//! de chaque contexte, la conversion par le llama.cpp installé, « L'utiliser », et la suppression de l'original (`original` : ce qui se
//! sait de lui).

mod ecriture;
mod lecon;
mod original;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use axolithe_core::{Code, Probleme};
use axolithe_models::bibliotheque::Llm;
use axolithe_models::conversion::{Passage, Sorte, commencee, effacer_tous, place_voulue};
use axolithe_models::lab::Methode;
use axolithe_models::lab::chat::disques::{Disques, EnPassant, dossiers, ou_ecrire};
use axolithe_models::lab::chat::fiche::Surs;
use axolithe_models::lab::chat::notes::recette::recette;
use axolithe_models::lab::chat::notes::{Arrondi, Priorites};
use axolithe_models::lab::chat::{self, Choisi, Demande, Devineur, Grille, Notes, Partage, Version};
use axolithe_models::origine::{self, Marque, Signature};
use axolithe_models::placement::Memoire;
use axolithe_models::versions::meme;
use serde_json::{Map, Value, json};

pub use self::ecriture::convertir;
pub use self::lecon::faire_apprendre;
pub use self::original::LabChat;
use self::original::cle;
pub(super) use self::original::{Etudie, des_cartes_d_ici, etudier, les_cartes_le_pourraient};
use super::catalogue::hors_du_fil;
use super::lab_etude::{sans_les_cartes, sur_le_disque_de_la_version};
use crate::etat::Etat;

/// Ce que la page demande : une taille en Go entiers (rien : sa première carte), un contexte, la place de ce qui devine les mots suivants
/// (`guess`, gardée d'office), et ce qui se garde d'abord, le poids de chaque sorte de texte (`{ "en": 3 }`).
struct Voulu {
    go: Option<u64>,
    contexte: Option<u32>,
    devine: bool,
    priorites: Priorites,
}

impl Voulu {
    fn lire(demande: &Map<String, Value>) -> Voulu {
        let nombre = |cle: &str| demande.get(cle).and_then(Value::as_u64);
        let pesees = demande
            .get("priorities")
            .and_then(Value::as_object)
            .into_iter()
            .flatten();
        let pesees = pesees.filter_map(|(sorte, poids)| Some((sorte.clone(), poids.as_f64()?)));
        Voulu {
            priorites: pesees.collect(),
            go: nombre("go").filter(|go| (1..=1024).contains(go)),
            contexte: nombre("context").and_then(|jetons| u32::try_from(jetons).ok()),
            devine: demande.get("guess").and_then(Value::as_bool).unwrap_or(true),
        }
    }
}

/// Le LLM de la bibliothèque fait de ce fichier, sa vision avec lui.
async fn connu(etat: &Etat, chemin: &Path) -> Option<Llm> {
    let donnees = super::modeles::llm_connus(etat).await;
    let siens = |llm: &&Llm| meme(Path::new(&llm.model_path), chemin);
    if let Some(llm) = donnees.models.iter().find(siens) {
        return Some(llm.clone());
    }
    let trouves = super::modeles::llm_trouves(etat, &donnees).await;
    trouves.iter().find(siens).cloned()
}

/// Ce que donne chaque taille, d'après ce qu'une étude en a appris quand il y en a une.
struct Prevue {
    etudie: Etudie,
    grille: Grille,
    etudiee: bool,
    devine: bool,
    /// Ce qui fait voir les images aux versions d'un modèle livré en dossier, et ce qu'il en reste à écrire.
    vision: PathBuf,
    neuve: u64,
    /// Les cartes l'écriront : d'un trait, qu'il soit livré en dossier ou non.
    par_les_cartes: bool,
    /// La recette que la version suivra d'un bout à l'autre.
    suivie: Option<Signature>,
    /// La place de ce qu'entend chaque matrice a été reprise : la version relira nos textes d'abord, et voici ce que cela prendra à son disque.
    /// Rien quand c'est encore là, ou qu'un autre disque le portera.
    relecture: Option<EnPassant>,
}

impl Prevue {
    /// Ce que la version dira d'elle-même.
    fn marque(&self, choisi: &Choisi) -> Marque {
        Marque {
            original: self.etudie.empreinte.clone(),
            go: choisi.go,
            contexte: choisi.context,
            etudiee: self.etudiee,
            devine: self.devine,
            autres: Some(choisi.autres),
            recette: self.suivie.clone(),
        }
    }

    /// Ce qu'une version de tant d'octets demande à son disque, relecture comprise.
    fn sur_son_disque(&self, octets: u64) -> u64 {
        self.relecture.map_or(octets, |passage| passage.puis(octets))
    }

    /// Ce qui en est déjà écrit : Axolithe s'est fermé pendant que les cartes l'écrivaient, elles reprendront là.
    fn commencee(&self, chemin: &Path, choisi: &Choisi) -> u64 {
        match self.par_les_cartes {
            true => commencee(&chat::cible(chemin, &self.marque(choisi))),
            false => 0,
        }
    }

    /// D'un modèle livré en dossier, le fichier en 16 bits s'écrit d'abord, puis s'efface : à côté de la version quand son disque a la
    /// place des deux, sinon sur un autre qui l'a, celui des `notes` d'abord. Rien d'un GGUF, ni quand les cartes écrivent.
    fn passage(
        &self,
        disques: &dyn Disques,
        (chemin, notes): (&Path, &Path),
        octets: u64,
        reserve: u64,
    ) -> Option<Passage> {
        let seize = self.etudie.etude.seize.filter(|_| !self.par_les_cartes)?.modele;
        let ici = chemin.parent().unwrap_or(chemin);
        let tient = |octets: u64| {
            let libre = disques.libre(ici);
            libre.is_ok_and(|libre| libre >= place_voulue(octets, reserve))
        };
        let autres = || {
            let ailleurs = dossiers(disques, &[notes])
                .into_iter()
                .filter(|dossier| !disques.le_meme(dossier, ici));
            ou_ecrire(disques, seize, &ailleurs.collect::<Vec<_>>())
        };
        let serre = !tient(octets + self.neuve + seize) && tient(octets + self.neuve);
        Some(Passage {
            octets: seize,
            ailleurs: if serre { autres() } else { None },
        })
    }
}

/// `cartes` : les siennes, sans rien d'Axolithe.
async fn prevue(etat: &Etat, chemin: &Path, voulu: &Voulu, cartes: Vec<Memoire>) -> Result<Prevue, Probleme> {
    let etudie = etudier(etat, chemin).await?;
    let outil = sans_les_cartes(etat, &etudie).await;
    let par_les_cartes = outil.is_none();
    let passe = super::lab_etude::passe(etat, &etudie).await.filter(|_| par_les_cartes);
    let outil = outil.map(|pourquoi| {
        let raison = Probleme::new(pourquoi).texte();
        Probleme::new(Code::LabOutil).avec("raison", raison).texte()
    });
    let llm = connu(etat, chemin).await;
    let a_part = match &etudie.dossier {
        Some(_) => super::modeles::devineur_d_un_dossier(etat, chemin, etudie.etude.entete.clone()).await,
        None => super::modeles::devineur_de(etat, chemin, llm.as_ref()).await,
    };
    let vision = llm.map(|llm| PathBuf::from(llm.projector_path));
    let (go, contexte, devine, priorites) = (voulu.go, voulu.contexte, voulu.devine, voulu.priorites.clone());
    let (suivi, chemin) = (etat.clone(), chemin.to_path_buf());
    hors_du_fil(move || {
        // L'étude d'une autre recette ne dit pas quoi écrire avec celle-ci : ce modèle est à étudier de nouveau.
        let a_jour = |notes: &Notes| !par_les_cartes || notes.recette == recette().numero;
        let notes = suivi.lab_chat.carnet.notes(&etudie.cle).filter(a_jour);
        let efface = || suivi.lab_chat.carnet.entendu(&etudie.cle).is_none();
        let a_relire = passe.filter(|_| notes.is_some() && efface());
        let relecture = a_relire.and_then(|passe| sur_le_disque_de_la_version(&suivi, &etudie, &chemin, passe));
        let suivie = notes.as_ref().filter(|_| par_les_cartes).map(|_| recette().signature());
        let vision = vision.and_then(|vision| std::fs::metadata(vision).ok());
        let sienne = etudie.etude.seize.map_or(0, |seize| seize.vision);
        let marque = |voisin: &Path| suivi.lab_chat.carnet.marque(voisin);
        let mut versions = chat::versions(&chemin, &etudie.empreinte, marque);
        let commencees = chat::commencees(&chemin, &etudie.empreinte);
        for version in &mut versions {
            if let Some(fiche) = suivi.lab_chat.carnet.fiche(&etudie.cle, &version.chemin) {
                (version.surs, version.appris, version.sans) = (Surs::comptes(&fiche.mesure), fiche.appris, fiche.sans);
            }
        }
        let devineur = Devineur::de(&etudie.etude, a_part.as_deref());
        let arrondi = if par_les_cartes { Arrondi::Fin } else { Arrondi::Simple };
        let demande = Demande {
            sert: etudie.dossier.is_none(),
            cartes: &cartes,
            go,
            contexte: contexte.unwrap_or(chat::CONTEXTE).min(etudie.etude.max),
            max: etudie.etude.max,
            contextes: etudie.contextes.clone(),
            comptes: etudie.etude.comptes.clone(),
            projecteur: vision.map_or(sienne, |infos| infos.len()),
            devineur: devineur.as_ref(),
            devine,
            versions: &versions,
            commencees: &commencees,
            notes: notes.as_ref(),
            arrondi,
            connus: &etudie.etude.connus,
            suivie: suivie.as_ref(),
            sans: &lecon::dite,
            outil: outil.as_deref(),
        };
        let vision = chat::vision(&chemin, &etudie.empreinte);
        let neuve = if vision.is_file() { 0 } else { sienne };
        let partage = Partage::en_gardant(etudie.etude.original.clone(), notes.as_ref(), (&priorites, arrondi));
        let grille = chat::prevoir(&partage, &demande);
        Ok(Prevue {
            neuve,
            vision,
            etudie,
            grille,
            etudiee: partage.etudiee(),
            devine,
            par_les_cartes,
            suivie,
            relecture,
        })
    })
    .await
}

fn sorte(etudie: &Etudie, par_les_cartes: bool) -> Sorte {
    match etudie.dossier {
        _ if par_les_cartes => Sorte::Cartes,
        Some(_) => Sorte::Dossier,
        None => Sorte::Chat,
    }
}

/// La réponse de `POST /api/lab/preview`, sans `file` : toutes les tailles à tous les contextes, et le choix de la page.
pub async fn prevision(etat: &Etat, chemin: &Path, demande: &Map<String, Value>) -> Result<Value, Probleme> {
    let cartes = etat.moteurs.cartes.sans_axolithe(true).await;
    let prevue = prevue(etat, chemin, &Voulu::lire(demande), cartes).await?;
    // Ce qu'un téléchargement en cours a encore à écrire sur le même disque.
    let reserve = super::conversion::a_telecharger(etat, chemin);
    let (ici, notes) = (chemin.to_path_buf(), etat.lab_chat.carnet.dossier(&prevue.etudie.cle));
    let disques = etat.lab_chat.disques();
    let (prevue, passage, libre, deja) = hors_du_fil(move || {
        let choisi = prevue.grille.forecast.as_ref();
        let deja = choisi.map_or(0, |choisi| prevue.commencee(&ici, choisi));
        let passage = choisi.and_then(|choisi| prevue.passage(&*disques, (&ici, &notes), choisi.prevu.bytes, reserve));
        let libre = disques.libre(ici.parent().unwrap_or(&ici));
        Ok((prevue, passage, libre.ok(), deja))
    })
    .await?;
    let Prevue {
        etudie,
        grille,
        neuve,
        par_les_cartes,
        ..
    } = &prevue;
    let vitesse = etat.conversions.vitesse_de(sorte(etudie, *par_les_cartes));
    // Ce qu'un modèle livré en dossier écrit en plus : lui-même en 16 bits, effacé à la fin, sauf quand les cartes l'écrivent ; et sa
    // vision la première fois.
    let seize = etudie.etude.seize.unwrap_or_default();
    let seize = if *par_les_cartes { 0 } else { seize.modele };
    // De chaque taille, le temps de l'écrire, et ce qui manquerait sur le disque : la page glisse sans rien redemander.
    let mut grille = grille.clone();
    grille.completer(|octets| {
        let octets = octets + neuve + seize;
        let secondes = vitesse.map(|vitesse| (octets as f64 / vitesse).ceil() as u64);
        let voulu = place_voulue(prevue.sur_son_disque(octets), reserve);
        let manque = libre.map_or(0, |libre| voulu.saturating_sub(libre));
        (secondes, manque)
    });
    let mut dite = serde_json::to_value(&grille).map_err(Probleme::interne)?;
    dite["contextMax"] = json!(etudie.etude.max);
    dite["analysis"] = match (etat.etudes.etudie(chemin), prevue.etudiee) {
        (true, _) => json!("running"),
        (false, true) => json!("done"),
        (false, false) if etudie.atelier.sait_etudier().await => json!("none"),
        (false, false) => Value::Null,
    };
    // Ce que l'analyse garde encore, pour que les versions suivantes n'aient rien à relire.
    dite["kept"] = json!(etat.lab_chat.carnet.entendu_pese(&etudie.cle));
    if dite["analysis"] == "none" {
        let voulu = super::lab_etude::place(etat, etudie).await;
        // (Rien ne dit encore sur quel disque : celui de l'original.)
        dite["study"] = json!(voulu.map(|octets| json!({ "bytes": octets, "free": libre })));
    }
    let dites = recette().familles.iter().map(|(nom, famille)| (nom, &famille.dite));
    dite["kinds"] = json!(dites.collect::<BTreeMap<_, _>>());
    // D'un modèle livré en dossier : ses versions verront-elles les images ?
    dite["vision"] = json!(etudie.etude.seize.map(|seize| seize.vision > 0));
    if let Some(choisi) = &grille.forecast {
        let octets = choisi.prevu.bytes + neuve + seize;
        let ailleurs = passage.and_then(|passage| passage.ailleurs);
        let ici = if ailleurs.is_some() { octets - seize } else { octets };
        let ici = ici.saturating_sub(deja);
        let suite = &mut dite["forecast"];
        // D'un dossier, le modèle s'écrit d'abord en 16 bits : ses couches viennent après.
        let ecrits = choisi.written.iter().map(|fin| fin + seize);
        suite["written"] = json!(ecrits.collect::<Vec<u64>>());
        suite["method"] = json!(Methode::Gguf);
        suite["quality"] = Value::Null;
        // (Ce qui en est déjà écrit : la page dira « Reprendre ».)
        suite["started"] = json!(deja);
        let reste = octets.saturating_sub(deja) as f64;
        suite["seconds"] = json!(vitesse.map(|vitesse| (reste / vitesse).ceil() as u64));
        suite["disk"] = json!(libre.map(|free| {
            let needed = place_voulue(prevue.sur_son_disque(ici), reserve);
            // (`elsewhere` : ce qui passe par un autre disque, dit avant.)
            let elsewhere = ailleurs.map(|dossier| json!({ "folder": dossier.to_string_lossy(), "bytes": seize }));
            json!({ "needed": needed, "free": free, "enough": free >= needed, "elsewhere": elsewhere })
        }));
    }
    Ok(dite)
}

/// Ce que `version` dit d'elle-même, et ce qui lui a été fait pour voir les images. Rien si elle n'est pas une version de cet original, à
/// côté de lui. Supprimé, il ne se compare plus : elle dit elle-même d'où elle vient.
async fn la_sienne(etat: &Etat, chemin: &Path, version: &Path) -> Result<Option<(Marque, Option<PathBuf>)>, Probleme> {
    let (suivi, chemin, version) = (etat.clone(), chemin.to_path_buf(), version.to_path_buf());
    hors_du_fil(move || {
        let (Some(ici), Some(la)) = (chemin.parent(), version.parent()) else {
            return Ok(None);
        };
        let Some(marque) = origine::marque(&version).filter(|_| meme(ici, la)) else {
            return Ok(None);
        };
        if chemin.is_file() {
            let empreinte = suivi.lab_chat.carnet.empreinte(&chemin).map_err(Probleme::interne)?;
            if empreinte != marque.original {
                return Ok(None);
            }
        }
        let vision = chat::vision_faite(ici, &marque.original);
        Ok(Some((marque, vision)))
    })
    .await
}

/// La version devient le modèle de chat, avec la vision de son original et le contexte pour lequel elle est faite. L'original a pu être
/// supprimé juste avant.
pub async fn utiliser(etat: &Etat, chemin: &Path, demande: &Map<String, Value>) -> Result<Value, Probleme> {
    let absente = || Probleme::new(Code::VersionAbsente);
    let version = demande.get("target").and_then(Value::as_str).map(PathBuf::from);
    let version = version.ok_or_else(absente)?;
    let (marque, faite) = la_sienne(etat, chemin, &version).await?.ok_or_else(absente)?;
    let original = connu(etat, chemin).await;
    let vision = match (&original, faite) {
        (Some(llm), _) => llm.projector_path.clone(),
        (None, Some(faite)) => faite.to_string_lossy().into_owned(),
        // Sans l'original, celle que la bibliothèque lui trouve à côté.
        (None, None) => connu(etat, &version)
            .await
            .map_or(String::new(), |llm| llm.projector_path),
    };
    let llm = super::modeles::prendre_une_version(etat, original.as_ref(), &version, vision, &marque).await?;
    Ok(json!({ "modelId": llm.id, "modelName": llm.name, "context": marque.contexte }))
}

/// Rend la place que prend ce que l'analyse de ce modèle garde pour ses versions suivantes : combien d'octets.
pub async fn rendre_la_place(etat: &Etat, chemin: &Path) -> Result<u64, Probleme> {
    let cle = etudier(etat, chemin).await?.cle;
    let suivi = etat.clone();
    hors_du_fil(move || {
        let carnet = &suivi.lab_chat.carnet;
        // (Une version s'en sert : elle le garde.)
        let pese = carnet.entendu_pese(&cle).unwrap_or(0);
        let rendue = pese > 0 && carnet.effacer_l_entendu(&cle);
        Ok(if rendue { pese } else { 0 })
    })
    .await
}

/// Ce fichier est-il le modèle de chat choisi ?
pub async fn en_usage(etat: &Etat, chemin: &Path) -> Result<bool, Probleme> {
    let config = super::moteurs::config(etat).await?;
    Ok(meme(Path::new(&config.model_path), chemin))
}

/// L'original supprimé, tous ses morceaux : jamais sans une de ses versions à côté, ni celui dont le chat se sert.
pub async fn supprimer_original(etat: &Etat, chemin: &Path) -> Result<u64, Probleme> {
    if en_usage(etat, chemin).await? {
        let nom = chemin.file_name().unwrap_or_default().to_string_lossy();
        return Err(Probleme::new(Code::ConversionOriginalGarde).avec("fichier", nom));
    }
    if etat.etudes.etudie(chemin) {
        return Err(Probleme::new(Code::LabEtudeEnCours));
    }
    let (suivi, chemin) = (etat.clone(), chemin.to_path_buf());
    hors_du_fil(move || {
        // Relus sur le disque, pas de mémoire : ce sont eux qui permettent d'effacer.
        let siens = chat::fichiers(&chemin);
        let empreinte = origine::empreinte(&siens).map_err(Probleme::interne)?;
        let en_l_etat = origine::etat(&siens).map_err(Probleme::interne)?;
        let prouvee = |version: &Version| origine::dans_cet_etat(&version.chemin, &en_l_etat);
        if !chat::versions(&chemin, &empreinte, origine::marque).iter().any(prouvee) {
            let voisine = chat::porte_son_nom(&chemin);
            let nom = chemin.file_name().unwrap_or_default().to_string_lossy();
            return Err(match voisine {
                Some(version) => origine::doute(&version, &chemin),
                None => Probleme::new(Code::ConversionOriginalGarde).avec("fichier", nom),
            });
        }
        let cle = cle(&empreinte, chat::en_dossier(&chemin).as_ref());
        let rendus = effacer_tous(&siens)?;
        // Ses notes ne servaient qu'à lui.
        suivi.lab_chat.carnet.oublier(&cle);
        Ok(rendus)
    })
    .await
}
