//! Ce que le moteur dit d'un modèle de chat, demandé une fois et gardé : ses tenseurs, et la place de chaque contexte. D'un modèle livré
//! en dossier, il le lit dans un en-tête sans poids.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};

use axolithe_core::disque::Place;
use axolithe_core::{Code, Probleme};
use axolithe_engines::builds::{Genres, builds_dans};
use axolithe_engines::llama::atelier::Atelier;
use axolithe_engines::llama::garde_d_une_tete;
use axolithe_engines::python::fabrique::{Fabrique, Source};
use axolithe_models::gguf::{self, mtp};
use axolithe_models::lab::chat::disques::{CeuxDIci, Disques};
use axolithe_models::lab::chat::{self, Carnet, Compte, EnDossier, Etude, Melange, Refus, Seize};
use axolithe_models::telechargements::PlaceDe;

use crate::etat::Etat;
use crate::routes::catalogue::hors_du_fil;
use crate::routes::moteurs;

/// Ce que le serveur garde du Lab des modèles de chat.
pub struct LabChat {
    pub(super) carnet: Carnet,
    /// Un original demandé à la fois au moteur : la page qui insiste n'en lance pas dix.
    etude: tokio::sync::Mutex<()>,
    /// Ceux dont le moteur a répondu, depuis ce lancement, pour chaque contexte ; et s'il voyait une carte. Une étude incomplète d'avant se
    /// redemande.
    repondus: std::sync::Mutex<HashSet<(String, bool)>>,
    disques: Arc<RwLock<Arc<dyn Disques>>>,
}

impl LabChat {
    pub fn new(donnees: &Path) -> Self {
        let carnet = Carnet::new(donnees.join("lab"));
        carnet.nettoyer();
        LabChat {
            carnet,
            etude: tokio::sync::Mutex::default(),
            repondus: std::sync::Mutex::default(),
            disques: Arc::new(RwLock::new(Arc::new(CeuxDIci))),
        }
    }

    /// Où s'écrit ce que le Lab fait.
    pub fn disques(&self) -> Arc<dyn Disques> {
        self.disques.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Ce qui reste sur ces disques, pour qui écrit les versions (`Conversions`).
    pub fn place(&self) -> Arc<PlaceDe> {
        let disques = self.disques.clone();
        Arc::new(move |dossier| {
            let libre = disques.read().unwrap_or_else(PoisonError::into_inner).libre(dossier)?;
            Ok(Place { libre, totale: libre })
        })
    }

    /// Pour les essais seulement : ceux-là au lieu de ceux de l'ordinateur qui essaie.
    #[cfg(debug_assertions)]
    pub fn poser_des_disques(&self, disques: Arc<dyn Disques>) {
        *self.disques.write().unwrap_or_else(PoisonError::into_inner) = disques;
    }

    pub fn carnet(&self) -> &Carnet {
        &self.carnet
    }
}

/// Les outils du moteur réglé ; à défaut, ceux du dernier build installé par Axolithe.
async fn atelier(etat: &Etat) -> Result<Atelier, Probleme> {
    let regle = moteurs::config(etat).await?.engine_path;
    let racine = etat.llama.builds.racine().to_path_buf();
    hors_du_fil(move || {
        let siens = Some(PathBuf::from(regle)).filter(|chemin| !chemin.as_os_str().is_empty());
        siens
            .iter()
            .find_map(|moteur| Atelier::trouver(moteur))
            .or_else(|| {
                let builds = builds_dans(&racine, Genres::Tous);
                builds.iter().find_map(|build| Atelier::trouver(&build.chemin))
            })
            .ok_or_else(|| Probleme::new(Code::LabChatSansMoteur))
    })
    .await
}

/// Ce que le moteur dit de cet original, demandé une fois.
pub struct Etudie {
    pub atelier: Atelier,
    /// Celle de ses poids, et le nom de ses notes.
    pub empreinte: String,
    pub cle: String,
    pub etude: Etude,
    pub contextes: Vec<u32>,
    /// Livré en dossier entier : l'outil du moteur ne le lit qu'une fois écrit en GGUF.
    pub dossier: Option<EnDossier>,
}

/// Les cartes d'ici savent étudier et écrire un modèle de chat elles-mêmes, Python là ou non.
pub async fn les_cartes_le_pourraient(etat: &Etat) -> bool {
    let cartes = &etat.moteurs.cartes;
    !cartes.memoires().await.is_empty() && cartes.savent_fabriquer().await
}

/// Pourquoi les cartes d'ici ne peuvent rien faire d'elles-mêmes d'un modèle de chat, quel qu'il soit ; rien : elles le peuvent.
pub async fn des_cartes_d_ici(etat: &Etat, atelier: &Atelier) -> Option<Code> {
    let (cartes, python) = (&etat.moteurs.cartes, &etat.moteur_python);
    if cartes.memoires().await.is_empty() {
        return Some(Code::LabOutilSansCarte);
    }
    if !cartes.savent_fabriquer().await {
        return Some(Code::LabOutilCarteAncienne);
    }
    if !python.a_un_python() {
        return Some(Code::LabOutilSansPython);
    }
    let refus = etat.lab_chat.carnet().refus_du_moteur(&atelier.marque())?;
    Some(match refus {
        Refus::Inconnu => Code::LabOutilMoteur,
        Refus::SansCuda => Code::LabOutilSansCuda,
    })
}

impl Etudie {
    /// Les cartes, prêtes à étudier ou à écrire ce modèle, qu'il soit livré en dossier ou non.
    pub fn fabrique(&self, etat: &Etat, chemin: &Path) -> Fabrique {
        let source = match &self.dossier {
            Some(dossier) => Source::Dossier(dossier.clone()),
            None => Source::Fichier(chemin.to_path_buf()),
        };
        Fabrique::new(etat.moteur_python.clone(), source)
    }
}

/// Le nom des notes d'un modèle. D'un dossier, elles tiennent aussi à ses petits fichiers.
pub(super) fn cle(empreinte: &str, dossier: Option<&EnDossier>) -> String {
    dossier.map_or_else(
        || empreinte.to_string(),
        |dossier| format!("{empreinte}-{}", dossier.etat()),
    )
}

/// Les en-têtes d'un modèle livré en dossier, écrits sans ses poids, le temps de l'étudier. Son nom est celui du modèle : le moteur
/// le dit quand il refuse.
struct Creux {
    modele: PathBuf,
    vision: PathBuf,
}

impl Creux {
    async fn ecrire(etat: &Etat, dossier: &EnDossier, notes: PathBuf, tige: &str) -> Result<(Creux, Seize), Probleme> {
        if !chat::decrit(&dossier.dossier) {
            return Err(Probleme::new(Code::LabChatSansDescription));
        }
        let creux = Creux {
            modele: notes.join(format!("{tige}.gguf")),
            vision: notes.join(format!("{tige}-vision.gguf")),
        };
        tokio::fs::create_dir_all(&notes).await.map_err(Probleme::interne)?;
        let (modele, vision) = (Some(&*creux.modele), Some(&*creux.vision));
        let arret = etat.arret.clone();
        let lu = etat.moteur_python.en_gguf(dossier, modele, vision, true, arret).await;
        // Le convertisseur dit pourquoi, et quoi faire : c'est un refus, pas une panne.
        let voit = lu.map_err(|probleme| {
            if probleme.code == Code::PythonDit {
                Probleme::new(Code::LabChatPasConverti).avec("dit", probleme.texte())
            } else {
                probleme
            }
        })?;
        let taille = |chemin: &Path| std::fs::metadata(chemin).map_or(0, |infos| infos.len());
        let seize = Seize {
            modele: taille(&creux.modele),
            vision: if voit { taille(&creux.vision) } else { 0 },
        };
        Ok((creux, seize))
    }
}

impl Drop for Creux {
    fn drop(&mut self) {
        for chemin in [&self.modele, &self.vision] {
            let _ = std::fs::remove_file(chemin);
        }
    }
}

pub async fn etudier(etat: &Etat, chemin: &Path) -> Result<Etudie, Probleme> {
    let atelier = atelier(etat).await?;
    let carte = etat.moteurs.cartes.la_premiere_a_montrer().await;
    let marque = atelier.marque();
    let _seul = etat.lab_chat.etude.lock().await;
    let (suivi, modele, moteur) = (etat.clone(), chemin.to_path_buf(), marque.clone());
    let (empreinte, cle, connue, dossier, tige) = hors_du_fil(move || {
        let carnet = &suivi.lab_chat.carnet;
        let empreinte = carnet.empreinte(&modele).map_err(Probleme::interne)?;
        let dossier = chat::en_dossier(&modele);
        let cle = cle(&empreinte, dossier.as_ref());
        let connue = carnet.etude(&cle, &moteur);
        Ok((empreinte, cle, connue, dossier, chat::tige(&modele)))
    })
    .await?;
    let rendu = |etude: Etude| Etudie {
        atelier: atelier.clone(),
        empreinte: empreinte.clone(),
        cle: cle.clone(),
        contextes: chat::contextes(etude.max),
        etude,
        dossier: dossier.clone(),
    };
    let repondus = || etat.lab_chat.repondus.lock().unwrap_or_else(PoisonError::into_inner);
    let demande = (cle.clone(), carte.is_some());
    if let Some(etude) = &connue
        && (repondus().contains(&demande) || a_compter(etude, carte.is_some()).is_empty())
    {
        return Ok(rendu(etude.clone()));
    }
    // D'un dossier, le moteur lit l'en-tête que le convertisseur en fait ; d'un GGUF, lui-même.
    let creux = match &dossier {
        Some(dossier) => {
            let notes = etat.lab_chat.carnet.dossier(&cle);
            Some(Creux::ecrire(etat, dossier, notes, &tige).await?)
        }
        None => None,
    };
    let lu = creux.as_ref().map_or(chemin, |(creux, _)| &*creux.modele);
    let disposition = gguf::disposition(lu, gguf::LIMITE_DISPOSITION);
    let mut etude = match connue {
        Some(etude) => etude,
        None => {
            let original = atelier.decrire(lu).await?;
            let sienne = |nom: &str| disposition.as_ref().is_some_and(|lue| mtp::sienne(lue, nom));
            Etude {
                moteur: marque,
                original: original.avec_sa_tete(sienne),
                entete: (*gguf::nature::fiche(lu)).clone(),
                max: chat::contexte_max(lu),
                seize: creux.as_ref().map(|(_, seize)| *seize),
                connus: connus(&atelier, lu).await,
                ..Etude::default()
            }
        }
    };
    let table = etude.original.tenseurs.iter().any(|un| un.sur_disque());
    if etude.travail.is_none() {
        etude.travail = atelier.travail(lu, table).await;
    }
    let a_compter = a_compter(&etude, carte.is_some());
    let (mut comptes, repondu) = atelier.compter(lu, &a_compter, table, carte.as_ref()).await;
    // La tête qui devine ses mots s'ouvre avec lui : elle a sa place, comme au lancement.
    if let Some(lue) = disposition.filter(mtp::present) {
        let aide = atelier.aide().await;
        for compte in &mut comptes {
            let garde = garde_d_une_tete(aide.as_deref(), compte.seize);
            compte.tete = mtp::travail(&lue, compte.contexte, garde) as u64;
        }
    }
    let refait = |un: &Compte| comptes.iter().any(|neuf| neuf.contexte == un.contexte);
    etude.comptes.retain(|un| !refait(un));
    etude.comptes.extend(comptes);
    etude.comptes.sort_by_key(|compte| compte.contexte);
    if repondu {
        repondus().insert(demande);
    }
    let (suivi, sienne, gardee) = (etat.clone(), cle.clone(), etude.clone());
    hors_du_fil(move || {
        // Rien n'a pu se compter : à redemander, une panne passe.
        if gardee.comptes.is_empty() {
            return Ok(());
        }
        if let Err(erreur) = suivi.lab_chat.carnet.retenir(&sienne, &gardee) {
            tracing::warn!("lab, étude pas gardée : {erreur}");
        }
        Ok(())
    })
    .await?;
    Ok(rendu(etude))
}

/// Ce que l'outil du moteur ferait de ce modèle dans chacun de ses mélanges connus ; sans ceux qu'il ne sait pas dire.
async fn connus(atelier: &Atelier, lu: &Path) -> BTreeMap<String, Melange> {
    let dire = |nom: &'static str| async move { (nom.to_string(), atelier.melange(lu, nom).await) };
    let dits = futures_util::future::join_all(chat::CONNUS.map(dire)).await;
    dits.into_iter().filter(|(_, melange)| !melange.is_empty()).collect()
}

/// Les contextes que ce modèle accepte et que le moteur n'a pas comptés ; `carte` : il en voit une, et ceux du processeur se refont.
fn a_compter(etude: &Etude, carte: bool) -> Vec<u32> {
    let compte = |contexte: &u32| {
        let mut comptes = etude.comptes.iter();
        comptes.any(|un| un.contexte == *contexte && (un.sur_carte || !carte))
    };
    let siens = chat::contextes(etude.max).into_iter();
    siens
        .filter(|contexte| *contexte <= etude.max && !compte(contexte))
        .collect()
}
