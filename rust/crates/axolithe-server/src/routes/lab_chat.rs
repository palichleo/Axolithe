//! Le Lab pour un modèle de chat (`axolithe_models::lab::chat`) : ce que `routes/lab.rs` lui passe. La prévision de chaque taille et
//! de chaque contexte, la conversion par le llama.cpp installé, « L'utiliser », et la suppression de l'original.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};

use axolithe_core::{Code, Probleme};
use axolithe_engines::builds::{Genres, builds_dans};
use axolithe_engines::llama::atelier::{AEcrire, Atelier};
use axolithe_models::bibliotheque::Llm;
use axolithe_models::conversion::{Convertisseur, Etat as EtatConversion, Piece, Sorte, effacer_tous, passage};
use axolithe_models::lab::Methode;
use axolithe_models::lab::chat::{self, Carnet, Demande, EnDossier, Etude, Grille, Partage, Seize, Version};
use axolithe_models::origine::{self, Marque};
use axolithe_models::versions::meme;
use serde_json::{Map, Value, json};

use super::catalogue::hors_du_fil;
use crate::etat::Etat;

/// Ce que le serveur garde du Lab des modèles de chat.
pub struct LabChat {
    carnet: Carnet,
    /// Un original demandé à la fois au moteur : la page qui insiste n'en lance pas dix.
    etude: tokio::sync::Mutex<()>,
    /// Ceux dont le moteur a répondu, depuis ce lancement, pour chaque contexte. Une étude incomplète d'avant se redemande.
    repondus: std::sync::Mutex<HashSet<String>>,
}

impl LabChat {
    pub fn new(donnees: &Path) -> Self {
        let carnet = Carnet::new(donnees.join("lab"));
        carnet.nettoyer();
        LabChat {
            carnet,
            etude: tokio::sync::Mutex::default(),
            repondus: std::sync::Mutex::default(),
        }
    }
}

/// Les outils du moteur réglé ; à défaut, ceux du dernier build installé par Axolithe.
async fn atelier(etat: &Etat) -> Result<Atelier, Probleme> {
    let regle = super::moteurs::config(etat).await?.engine_path;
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
struct Etudie {
    atelier: Atelier,
    /// Celle de ses poids, et le nom de ses notes.
    empreinte: String,
    cle: String,
    etude: Etude,
    contextes: Vec<u32>,
    /// Livré en dossier entier : à écrire d'abord en GGUF.
    dossier: Option<EnDossier>,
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

async fn etudier(etat: &Etat, chemin: &Path) -> Result<Etudie, Probleme> {
    let atelier = atelier(etat).await?;
    let marque = atelier.marque();
    let _seul = etat.lab_chat.etude.lock().await;
    let (suivi, modele, moteur) = (etat.clone(), chemin.to_path_buf(), marque.clone());
    let (empreinte, cle, connue, dossier, tige) = hors_du_fil(move || {
        let carnet = &suivi.lab_chat.carnet;
        let empreinte = carnet.empreinte(&modele).map_err(Probleme::interne)?;
        let dossier = chat::en_dossier(&modele);
        let cle = match &dossier {
            Some(dossier) => format!("{empreinte}-{}", dossier.etat()),
            None => empreinte.clone(),
        };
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
    if let Some(etude) = &connue
        && (repondus().contains(&cle) || a_compter(etude).is_empty())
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
    let mut etude = match connue {
        Some(etude) => etude,
        None => Etude {
            moteur: marque,
            original: atelier.decrire(lu).await?,
            comptes: Vec::new(),
            max: chat::contexte_max(lu),
            seize: creux.as_ref().map(|(_, seize)| *seize),
        },
    };
    let table = etude.original.tenseurs.iter().any(|un| un.sur_disque());
    let (comptes, repondu) = atelier.compter(lu, &a_compter(&etude), table).await;
    etude.comptes.extend(comptes);
    etude.comptes.sort_by_key(|compte| compte.contexte);
    if repondu {
        repondus().insert(cle.clone());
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

/// Les contextes que ce modèle accepte et que le moteur n'a pas comptés.
fn a_compter(etude: &Etude) -> Vec<u32> {
    let compte = |contexte: &u32| etude.comptes.iter().any(|un| un.contexte == *contexte);
    let siens = chat::contextes(etude.max).into_iter();
    siens
        .filter(|contexte| *contexte <= etude.max && !compte(contexte))
        .collect()
}

/// Ce que la page demande : une taille en Go entiers (rien : sa première carte) et un contexte.
struct Voulu {
    go: Option<u64>,
    contexte: Option<u32>,
}

impl Voulu {
    fn lire(demande: &Map<String, Value>) -> Voulu {
        let nombre = |cle: &str| demande.get(cle).and_then(Value::as_u64);
        Voulu {
            go: nombre("go").filter(|go| (1..=1024).contains(go)),
            contexte: nombre("context").and_then(|jetons| u32::try_from(jetons).ok()),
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

async fn prevue(etat: &Etat, chemin: &Path, voulu: &Voulu) -> Result<(Etudie, Grille), Probleme> {
    let etudie = etudier(etat, chemin).await?;
    let carte = super::lab::carte(etat).await;
    let vision = connu(etat, chemin).await.map(|llm| PathBuf::from(llm.projector_path));
    let (go, contexte) = (voulu.go, voulu.contexte);
    let chemin = chemin.to_path_buf();
    hors_du_fil(move || {
        let vision = vision.and_then(|vision| std::fs::metadata(vision).ok());
        let sienne = etudie.etude.seize.map_or(0, |seize| seize.vision);
        let versions = chat::versions(&chemin, &etudie.empreinte);
        let demande = Demande {
            sert: etudie.dossier.is_none(),
            carte,
            go,
            contexte: contexte.unwrap_or(chat::CONTEXTE).min(etudie.etude.max),
            max: etudie.etude.max,
            contextes: etudie.contextes.clone(),
            comptes: etudie.etude.comptes.clone(),
            projecteur: vision.map_or(sienne, |infos| infos.len()),
            versions: &versions,
        };
        let grille = chat::prevoir(&Partage::new(etudie.etude.original.clone(), None), &demande);
        Ok((etudie, grille))
    })
    .await
}

fn sorte(etudie: &Etudie) -> Sorte {
    match etudie.dossier {
        Some(_) => Sorte::Dossier,
        None => Sorte::Chat,
    }
}

/// La réponse de `POST /api/lab/preview`, sans `file` : toutes les tailles à tous les contextes, et le choix de la page.
pub async fn prevision(etat: &Etat, chemin: &Path, demande: &Map<String, Value>) -> Result<Value, Probleme> {
    let (etudie, grille) = prevue(etat, chemin, &Voulu::lire(demande)).await?;
    let vitesse = etat.conversions.vitesse_de(sorte(&etudie));
    let vision = chat::vision(chemin, &etudie.empreinte);
    // Ce qu'un modèle livré en dossier écrit en plus : lui-même en 16 bits, effacé à la fin, et sa vision la première fois.
    let seize = etudie.etude.seize.unwrap_or_default();
    let en_plus = seize.modele + if vision.is_file() { 0 } else { seize.vision };
    let reserve = super::conversion::a_telecharger(etat, chemin);
    let dossier = chemin.parent().unwrap_or(chemin).to_path_buf();
    let libre = hors_du_fil(move || Ok(axolithe_core::disque::place(&dossier).ok().map(|place| place.libre))).await?;
    let mut dite = serde_json::to_value(&grille).map_err(Probleme::interne)?;
    dite["contextMax"] = json!(etudie.etude.max);
    // D'un modèle livré en dossier : ses versions verront-elles les images ?
    dite["vision"] = json!(etudie.etude.seize.map(|seize| seize.vision > 0));
    if let Some(choisi) = &grille.forecast {
        let octets = choisi.prevu.bytes + en_plus;
        let suite = &mut dite["forecast"];
        // D'un dossier, le modèle s'écrit d'abord en 16 bits : ses couches viennent après.
        let ecrits = choisi.written.iter().map(|fin| fin + seize.modele);
        suite["written"] = json!(ecrits.collect::<Vec<u64>>());
        suite["method"] = json!(Methode::Gguf);
        suite["quality"] = Value::Null;
        suite["seconds"] = json!(vitesse.map(|vitesse| (octets as f64 / vitesse).ceil() as u64));
        suite["disk"] = json!(libre.map(|free| {
            let needed = axolithe_models::conversion::place_voulue(octets, reserve);
            json!({ "needed": needed, "free": free, "enough": free >= needed })
        }));
    }
    Ok(dite)
}

/// Commence la conversion pour la taille et le contexte de la demande : exactement ce que la prévision a montré. Trop petit ou
/// inutile, elle se fait quand même : l'utilisateur est libre (Léo, 27/12/2026).
pub async fn convertir(etat: &Etat, chemin: &Path, demande: &Map<String, Value>) -> Result<EtatConversion, Probleme> {
    let (etudie, grille) = prevue(etat, chemin, &Voulu::lire(demande)).await?;
    let (Some(choisi), Some(plan)) = (grille.forecast, grille.plan) else {
        return Err(Probleme::new(Code::LabContextePasCompte));
    };
    let (sorte, seize) = (sorte(&etudie), etudie.etude.seize.unwrap_or_default());
    let original = etudie.etude.original;
    let types = chat::types_a_ecrire(&original, &plan);
    let ensemble = chat::ensemble(&original, &plan);
    let liste = etat.lab_chat.carnet.dossier(&etudie.cle).join("types.txt");
    let vision = chat::vision(chemin, &etudie.empreinte);
    let marque = Marque {
        original: etudie.empreinte,
        go: choisi.go,
        contexte: choisi.context,
        mesuree: false,
    };
    // Pris maintenant : retouché pendant la conversion, l'original ne sera plus celui qu'elle a lu.
    let siens = chat::fichiers(chemin);
    let en_l_etat = hors_du_fil(move || origine::etat(&siens).map_err(Probleme::interne)).await?;
    let marques = chat::a_marquer(&marque, &en_l_etat);
    let atelier = Arc::new(etudie.atelier);
    let (dossier, python) = (etudie.dossier, etat.moteur_python.clone());
    let nom_de_la_vision = vision.file_name().unwrap_or_default().to_os_string();
    let convertir: Arc<Convertisseur> = Arc::new(move |mut siens, vers, annulation| {
        // Le moteur trouve lui-même les morceaux suivants à côté du premier.
        let de = siens.swap_remove(0);
        let (atelier, types, liste) = (atelier.clone(), types.clone(), liste.clone());
        let marques = marques.clone();
        let (dossier, python) = (dossier.clone(), python.clone());
        let voit = vers.file_stem() == Some(&nom_de_la_vision);
        Box::pin(async move {
            // Le fichier grossit sous ce nom-là : l'avancée y est lue.
            let mut nom = vers.clone().into_os_string();
            nom.push(".part");
            let part = PathBuf::from(nom);
            let de = match &dossier {
                Some(dossier) if voit => {
                    python.en_gguf(dossier, None, Some(&part), false, annulation).await?;
                    return tokio::fs::rename(&part, &vers).await.map_err(Probleme::interne);
                }
                Some(dossier) => {
                    let seize = passage(&vers);
                    let annulation = annulation.clone();
                    python.en_gguf(dossier, Some(&seize), None, false, annulation).await?;
                    seize
                }
                None => de,
            };
            let demande = AEcrire {
                original: &de,
                sortie: &part,
                types,
                marques,
                ensemble,
                liste: &liste,
            };
            atelier.ecrire(demande, &annulation).await?;
            tokio::fs::rename(&part, &vers).await.map_err(Probleme::interne)
        })
    });
    let piece = |vers: PathBuf, octets: u64, passage: u64| Piece {
        de: chemin.to_path_buf(),
        suite: Vec::new(),
        vers,
        octets,
        passage,
    };
    let vers = chat::cible(chemin, &marque);
    let reserve = super::conversion::a_telecharger(etat, &vers);
    let mut pieces = vec![piece(vers, plan.octets, seize.modele)];
    // Ce qui lui fait voir les images sert à toutes ses versions.
    if seize.vision > 0 && !vision.is_file() {
        pieces.push(piece(vision, seize.vision, 0));
    }
    etat.conversions.commencer_un_chat(sorte, pieces, reserve, convertir)
}

/// Le contexte pour lequel `version` est faite, et ce qui lui a été fait pour voir les images. Rien si elle n'est pas une version de cet
/// original, à côté de lui. Supprimé, il ne se compare plus : elle dit elle-même d'où elle vient.
async fn la_sienne(etat: &Etat, chemin: &Path, version: &Path) -> Result<Option<(u32, Option<PathBuf>)>, Probleme> {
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
        Ok(Some((marque.contexte, chat::vision_faite(ici, &marque.original))))
    })
    .await
}

/// La version devient le modèle de chat, avec la vision de son original et le contexte pour lequel elle est faite. L'original a pu être
/// supprimé juste avant.
pub async fn utiliser(etat: &Etat, chemin: &Path, demande: &Map<String, Value>) -> Result<Value, Probleme> {
    let absente = || Probleme::new(Code::VersionAbsente);
    let version = demande.get("target").and_then(Value::as_str).map(PathBuf::from);
    let version = version.ok_or_else(absente)?;
    let (contexte, faite) = la_sienne(etat, chemin, &version).await?.ok_or_else(absente)?;
    let original = connu(etat, chemin).await;
    let vision = match (&original, faite) {
        (Some(llm), _) => llm.projector_path.clone(),
        (None, Some(faite)) => faite.to_string_lossy().into_owned(),
        // Sans l'original, celle que la bibliothèque lui trouve à côté.
        (None, None) => connu(etat, &version)
            .await
            .map_or(String::new(), |llm| llm.projector_path),
    };
    let llm = super::modeles::prendre_une_version(etat, original.as_ref(), &version, vision, contexte).await?;
    Ok(json!({ "modelId": llm.id, "modelName": llm.name, "context": contexte }))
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
    let chemin = chemin.to_path_buf();
    hors_du_fil(move || {
        // Relus sur le disque, pas de mémoire : ce sont eux qui permettent d'effacer.
        let siens = chat::fichiers(&chemin);
        let empreinte = origine::empreinte(&siens).map_err(Probleme::interne)?;
        let en_l_etat = origine::etat(&siens).map_err(Probleme::interne)?;
        let prouvee = |version: &Version| origine::dans_cet_etat(&version.chemin, &en_l_etat);
        if !chat::versions(&chemin, &empreinte).iter().any(prouvee) {
            let voisine = chat::porte_son_nom(&chemin);
            let nom = chemin.file_name().unwrap_or_default().to_string_lossy();
            return Err(match voisine {
                Some(version) => origine::doute(&version, &chemin),
                None => Probleme::new(Code::ConversionOriginalGarde).avec("fichier", nom),
            });
        }
        effacer_tous(&siens)
    })
    .await
}
