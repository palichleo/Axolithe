//! La capacité Agent vue du serveur : son réglage (`agent`, allumée tant que l'utilisateur ne l'a pas éteinte), le dossier choisi
//! (`axolithe_store::dossiers` : celui du projet, ou de la conversation qui n'en a pas), et la boîte d'outils d'un tour, ses résultats à
//! la taille de la fenêtre du modèle choisi. Sans Workspace, l'agent travaille sur tout l'ordinateur, et ce qui se demande
//! suit `axolithe_boucle::accords` : écrire dans les travaux d'une conversation sans projet est libre.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use futures_util::future::BoxFuture;
use serde_json::Value;

use axolithe_core::blocs::{CREATION, Creation};
use axolithe_core::{Annulation, Code, Probleme};
use axolithe_outils::apercu::Montrer;
use axolithe_outils::chaque_fichier::ChaqueFichier;
use axolithe_outils::commande::Interprete;
use axolithe_outils::feuille::Tableur;
use axolithe_outils::image::Images;
use axolithe_outils::taille::taille_pour;
use axolithe_outils::web::{Lecture, Toile};
use axolithe_outils::workspace::maison;
use axolithe_outils::{Boite, Limites, Options, Workspace, dossiers, outils_d_agent, skills};
use axolithe_store::projets::INBOX;
use axolithe_store::reglages::{self, Cle};

use crate::etat::{Etat, Interieur};
use crate::routes::apercus::dessins::VitrineDuServeur;
use crate::routes::feuilles::CarnetDuServeur;
use crate::routes::lectures::LecteurDuServeur;

/// La capacité Agent est allumée : sauf `{"allume": false}` dans le réglage `agent`, écrit quand l'utilisateur l'éteint
/// (allumée par défaut depuis le 21/12, à côté de la Création ; celui qui l'avait éteinte la garde éteinte).
pub(crate) fn allumee(reglage: Option<&Value>) -> bool {
    reglage.and_then(|reglage| reglage.get("allume")) != Some(&Value::Bool(false))
}

/// La capacité Création est allumée : sauf `{"creation": false}` dans le réglage `agent` (allumée par défaut).
pub(crate) fn creation_allumee(reglage: Option<&Value>) -> bool {
    reglage.and_then(|reglage| reglage.get("creation")) != Some(&Value::Bool(false))
}

/// La création telle que le modèle la voit : le bloc qui l'apporte, puis la permission de l'utilisateur.
pub(crate) fn creation_vue(etat: &Etat, reglage: Option<&Value>) -> Creation {
    match (etat.blocs.apporte(CREATION), creation_allumee(reglage)) {
        (false, _) => Creation::Absente,
        (true, false) => Creation::Eteinte,
        (true, true) => Creation::Offerte,
    }
}

/// Le dossier d'où partent les chemins relatifs sans Workspace : celui de l'utilisateur.
fn depart(etat: &Etat) -> PathBuf {
    maison().unwrap_or_else(|| etat.dossiers.donnees.clone())
}

/// D'où part l'agent dans `projet` : son Workspace `choisi`, sinon les travaux (projet par défaut) ou tout
/// l'ordinateur depuis le dossier personnel.
pub(crate) fn depart_de(etat: &Etat, projet: &str, choisi: Option<String>) -> PathBuf {
    match choisi {
        Some(dossier) => PathBuf::from(dossier),
        None if projet == INBOX => travaux(etat),
        None => depart(etat),
    }
}

/// Les travaux du projet par défaut, un dossier chacun, dans le dossier des données.
pub(crate) fn travaux(etat: &Etat) -> PathBuf {
    etat.dossiers.donnees.join(dossiers::DOSSIER)
}

/// Les outils d'agent d'un tour de `conversation`, dans le projet `projet`, sur le dossier choisi (`axolithe_store::dossiers`) ; rien
/// quand la capacité est éteinte. Un dossier choisi qui n'existe plus n'est jamais remplacé en silence par tout l'ordinateur : l'erreur le dit.
///
/// Dans le projet par défaut sans Workspace, l'agent part du dossier des travaux et range chacun dans le sien
/// (`axolithe_outils::dossiers`). Partout ailleurs, rien n'en est dit au modèle.
pub(crate) async fn boite(
    etat: &Etat,
    projet: &str,
    conversation: &str,
    memoire: &Arc<dossiers::Memoire>,
) -> Result<Option<Boite>, Probleme> {
    // Le client du web, gardé de cet ordinateur et du réseau de la maison ; sans lui, pas de `webfetch`.
    boite_avec(etat, projet, conversation, memoire, Toile::new().ok()).await
}

/// `boite`, avec ce client du web.
async fn boite_avec(
    etat: &Etat,
    projet: &str,
    conversation: &str,
    memoire: &Arc<dossiers::Memoire>,
    toile: Option<Toile>,
) -> Result<Option<Boite>, Probleme> {
    let reglage = reglages::lire(&etat.base, Cle::Agent).await?;
    if !allumee(reglage.as_ref()) {
        return Ok(None);
    }
    let dossier = {
        let (projet, conversation) = (projet.to_string(), conversation.to_string());
        etat.base
            .faire(move |connexion| axolithe_store::dossiers::choisi(connexion, &projet, &conversation))
            .await?
    };
    // Les consignes du projet, relues à chaque message ; le projet par défaut n'en a pas.
    let racine_du_projet = workspace_du_projet(projet, dossier.as_deref());
    let du_projet = match racine_du_projet.clone() {
        Some(racine) => tokio::task::spawn_blocking(move || axolithe_outils::projet::consignes(&racine))
            .await
            .map_err(Probleme::interne)?,
        None => None,
    };
    let (workspace, du_tour) = match dossier {
        Some(dossier) => (Workspace::dossier(Path::new(&dossier))?, None),
        None if projet == INBOX => dans_ses_dossiers(&travaux(etat), maison().as_deref(), conversation, memoire)
            .map_or_else(
                |erreur| {
                    tracing::warn!("Dossier des travaux inaccessible : {erreur}");
                    Workspace::aucun(&depart(etat)).map(|workspace| (workspace, None))
                },
                |(workspace, du_tour)| Ok((workspace, Some(du_tour))),
            )?,
        None => (Workspace::aucun(&depart(etat))?, None),
    };
    let (_, vue) = super::modele_actuel(etat).await?;
    let images: Option<Arc<dyn Images>> = vue
        .vision
        .then(|| Arc::new(ImagesDuServeur { etat: etat.faible() }) as Arc<dyn Images>);
    let limites = Limites {
        octets: taille_d_un_resultat(vue.fenetre, vue.sortie.gardee(vue.fenetre)),
        dossier: axolithe_store::conversations::resultats(&etat.dossiers.historique, conversation),
    };
    // Ce qu'Axolithe lance lui-même : son programme, ses moteurs, et ce que nomment les extensions acceptées.
    let mut lances = etat.dossiers.lances();
    lances.extend(crate::routes::extensions::lances::fichiers(etat).await?);
    let boite = outils_d_agent(Options {
        // Un fichier que cette conversation a lu, changé depuis par un autre, se relit avant de s'écrire.
        workspace: workspace
            .avec_empreintes(etat.empreintes.de(conversation))
            .avec_secrets(&etat.dossiers.secrets())
            .avec_axolithe(&lances, &etat.dossiers.gardees()),
        creation: creation_vue(etat, reglage.as_ref()),
        limites: limites.clone(),
        images: images.clone(),
        interprete: Some(Interprete::detecter()),
        web: toile.map(|toile| Lecture {
            toile,
            icones: Some(crate::routes::web::dossier_des_icones(etat)),
        }),
        // La recherche par Exa, avec votre clé d'Exa si vous en avez gardé une (Paramètres › Cloud), sinon sans ;
        // sans elle, pas de `websearch`.
        recherche: match axolithe_outils::web::Exa::new() {
            Ok(exa) => Some(exa.avec_cle(crate::routes::web::cle_d_exa(etat).await)),
            Err(_) => None,
        },
    });
    let montrer = Montrer::new(
        boite.workspace.clone(),
        images,
        VitrineDuServeur::new(etat, conversation),
    );
    let boite = boite.avec(Box::new(montrer));
    let boite = if axolithe_outils::feuille::OFFERTE {
        boite.avec(Box::new(Tableur::new(CarnetDuServeur::new(etat, conversation))))
    } else {
        boite
    };
    let boite = if axolithe_outils::programmes::OFFERTS {
        boite.avec_programmes(&etat.programmes.pour(conversation))
    } else {
        boite
    };
    let boite = boite.avec(Box::new(axolithe_outils::questions::Demander::new()));
    let lecteur = Arc::new(LecteurDuServeur::new(etat, conversation));
    let workspace = boite.workspace.clone();
    let boite = boite.avec(Box::new(ChaqueFichier::new(workspace, lecteur)));
    let boite = match du_tour {
        Some(du_tour) => boite.avec_dossiers(du_tour),
        None => boite,
    };
    let place = place_d_une_liste(vue.fenetre);
    // Illisibles, le tour se fait sans eux.
    let trouves = les_skills(etat, racine_du_projet).await.unwrap_or_else(|probleme| {
        tracing::warn!("Skills non donnés : {probleme}");
        skills::Trouves::default()
    });
    let boite = boite.avec_les_skills(trouves.skills, place, limites.clone());
    let extensions = crate::routes::extensions::installees(etat).await?;
    let pont = Arc::new(crate::routes::extensions::PontDuServeur { etat: etat.faible() });
    let boite = boite.avec_les_extensions(extensions, pont, place, limites);
    Ok(Some(match du_projet {
        Some(du_projet) => boite.avec_consignes_du_projet(&du_projet),
        None => boite,
    }))
}

/// Le bloc à proposer tant qu'il en manque un, et de quoi savoir qu'il est arrivé.
pub(crate) fn bloc_absent(etat: &Etat) -> Option<Box<dyn axolithe_outils::Outil>> {
    let arrivee = Arc::new(BlocsDuServeur { etat: etat.faible() });
    let outil = axolithe_outils::bloc::Proposer::new(etat.blocs.absents(), arrivee)?;
    Some(Box::new(outil))
}

struct BlocsDuServeur {
    etat: Weak<Interieur>,
}

impl axolithe_outils::bloc::Arrivee for BlocsDuServeur {
    fn attendre<'a>(&'a self, id: &'a str) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            match Etat::depuis(&self.etat) {
                Some(etat) => etat.blocs.attendre(id).await,
                None => std::future::pending().await,
            }
        })
    }
}

/// Les skills de l'utilisateur et ceux du projet de `racine`, relus à chaque message : en poser un dans son dossier suffit.
pub(crate) async fn les_skills(etat: &Etat, racine: Option<PathBuf>) -> Result<skills::Trouves, Probleme> {
    let eteints = etat
        .base
        .faire(|connexion| axolithe_store::skills::eteints(connexion))
        .await?;
    let endroits = skills::Endroits {
        utilisateur: Some(etat.dossiers.donnees.join(skills::DOSSIER)),
        projet: racine,
        eteints: eteints.into_iter().map(PathBuf::from).collect(),
    };
    tokio::task::spawn_blocking(move || skills::lister(&endroits))
        .await
        .map_err(Probleme::interne)
}

/// Ce que la liste des skills peut prendre, et celle des extensions, en octets : 2 % de la fenêtre du modèle, comme les souvenirs.
fn place_d_une_liste(fenetre: Option<u64>) -> usize {
    let jetons = fenetre.unwrap_or(u64::from(axolithe_models::contexte::MIN)) / 50;
    let octets = jetons.saturating_mul(axolithe_agent::compaction::estimation::OCTETS_PAR_JETON);
    usize::try_from(octets).unwrap_or(usize::MAX)
}

/// Le dossier où chercher les consignes du projet : son Workspace, sauf pour le projet par défaut.
fn workspace_du_projet(projet: &str, dossier: Option<&str>) -> Option<PathBuf> {
    (projet != INBOX).then(|| dossier.map(PathBuf::from)).flatten()
}

/// Tout l'ordinateur, en partant du dossier des travaux, qui tient lieu de dossier pour écrire ; lire et les commandes suivent
/// la règle d'un projet sans Workspace.
fn dans_ses_dossiers(
    travaux: &Path,
    maison: Option<&Path>,
    conversation: &str,
    memoire: &Arc<dossiers::Memoire>,
) -> Result<(Workspace, dossiers::DuTour), Probleme> {
    let du_tour =
        dossiers::DuTour::ouvrir(travaux, maison, conversation, memoire.clone()).map_err(Probleme::interne)?;
    Ok((Workspace::par_travail(travaux)?, du_tour))
}

/// La taille d'un résultat d'outil, d'après la fenêtre du modèle qui répond (celle que l'allègement de la conversation
/// lit), local ou distant ; inconnue : la plus petite qu'Axolithe accepte.
fn taille_d_un_resultat(fenetre: Option<u64>, reponse: u64) -> usize {
    let fenetre = fenetre.unwrap_or(u64::from(axolithe_models::contexte::MIN));
    taille_pour(
        usize::try_from(fenetre).unwrap_or(usize::MAX),
        usize::try_from(reponse).unwrap_or(usize::MAX),
    )
}

/// La copie réduite d'une image lue par l'agent, faite comme celle d'une image jointe.
struct ImagesDuServeur {
    etat: Weak<Interieur>,
}

impl Images for ImagesDuServeur {
    fn copie<'a>(&'a self, chemin: &'a Path, annulation: &'a Annulation) -> BoxFuture<'a, Result<String, Probleme>> {
        Box::pin(async move {
            let etat = Etat::depuis(&self.etat).ok_or_else(|| Probleme::new(Code::ApplicationFermeture))?;
            let ffmpeg = etat.ffmpeg.obtenir().await?;
            let travail = etat.dossiers.donnees.join("tmp");
            tokio::fs::create_dir_all(&travail).await.map_err(Probleme::interne)?;
            axolithe_media::copie::copie_reduite(&ffmpeg, chemin, 1, &travail, annulation).await
        })
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use serde_json::json;
    use std::io::{Read, Write};

    #[test]
    fn un_resultat_suit_la_fenetre_du_modele_qui_repond_distant_compris() {
        // Une grande fenêtre distante : les 50 Kio d'OpenCode, comme pour un modèle local de cette fenêtre.
        assert_eq!(taille_d_un_resultat(Some(400_000), 8192), 50 * 1024);
        // Une fenêtre moyenne : sa part.
        assert_eq!(taille_d_un_resultat(Some(65_536), 4096), (65_536 - 4096) / 12 * 3);
        // Un service qui ne dit pas la sienne : la plus petite qu'Axolithe accepte.
        assert_eq!(taille_d_un_resultat(None, 4096), 8 * 1024);
    }

    #[test]
    fn les_travaux_du_projet_par_defaut_n_ouvrent_que_leur_ecriture() {
        let temp = axolithe_essais::dossier().unwrap();
        let travaux = temp.path().join(dossiers::DOSSIER);
        let (workspace, _du_tour) = dans_ses_dossiers(&travaux, None, "a", &Arc::default()).unwrap();
        // Le dossier est fait, l'agent en part ; ce n'est pas un Workspace : y lire ne change pas, y écrire est comme dans un dossier
        // choisi (Léo, 28/12).
        assert!(travaux.is_dir());
        assert_eq!(workspace.racine(), None);
        let ecrit = workspace.resoudre("compteur/compter.py").unwrap();
        assert!(ecrit.absolu.ends_with("travaux/compteur/compter.py"));
        assert_eq!(ecrit.lieu, axolithe_outils::Lieu::SansWorkspace);
        assert_eq!(workspace.lieu_d_ecriture(&ecrit.absolu), axolithe_outils::Lieu::Dedans);
    }

    struct Oui;
    impl axolithe_outils::Accord for Oui {
        fn demander<'a>(&'a self, _: &'a axolithe_outils::Demande) -> BoxFuture<'a, bool> {
            Box::pin(async { true })
        }
    }

    /// Un site : une page trop longue pour le modèle, et son icône. Son port.
    fn site() -> u16 {
        let ecoute = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = ecoute.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for client in ecoute.incoming() {
                let (mut client, mut lu) = (client.unwrap(), [0; 4096]);
                let n = client.read(&mut lu).unwrap_or(0);
                let (genre, corps): (&str, Vec<u8>) = if lu[..n].starts_with(b"GET /i.png") {
                    ("image/png", ICONE.to_vec())
                } else {
                    let page = r#"<html><head><link rel="icon" href="/i.png"></head><body><p>mot </p></body></html>"#;
                    ("text/html", page.replace("mot ", &"mot ".repeat(30_000)).into_bytes())
                };
                let tete = format!(
                    "HTTP/1.1 200 X\r\nConnection: close\r\nContent-Type: {genre}\r\nContent-Length: {}\r\n\r\n",
                    corps.len()
                );
                let _ = client
                    .write_all(tete.as_bytes())
                    .and_then(|()| client.write_all(&corps));
            }
        });
        port
    }

    const ICONE: &[u8] = b"\x89PNG\r\n\x1a\nicone";

    /// Une page lue par l'agent : la route rend l'icône de son site, et la conversation ne garde que ses résultats entiers.
    #[tokio::test(flavor = "multi_thread")]
    async fn l_icone_d_un_site_que_l_agent_lit_est_rendue_a_la_page() {
        const UNE: &str = "aaaaaaaa-0000-4000-8000-000000000001";
        let [donnees, public] = [0; 2].map(|_| axolithe_essais::dossier().unwrap());
        std::fs::write(public.path().join("index.html"), "<!doctype html>").unwrap();
        let lance = crate::lancer(crate::Options {
            port: 0,
            dossiers: axolithe_core::chemins::Dossiers::depuis(
                donnees.path().to_path_buf(),
                None,
                public.path().to_path_buf(),
            ),
            coffre: crate::ChoixCoffre::Memoire,
            controle: Default::default(),
        })
        .await
        .unwrap();
        let ici = std::net::IpAddr::from([127, 0, 0, 1]);
        let toile = Toile::pour_essais(&[("site.test", ici)], &[ici]).unwrap();
        let boite = boite_avec(&lance.etat, INBOX, UNE, &Arc::default(), Some(toile))
            .await
            .unwrap()
            .unwrap();
        let contexte = axolithe_outils::Contexte {
            accord: &Oui,
            annulation: &Annulation::new(),
            lanceur: None,
            messager: None,
            ecoute: None,
            temoin: None,
        };
        let adresse = json!({"url": format!("http://site.test:{}/", site())}).to_string();
        assert!(boite.appeler("webfetch", &adresse, &contexte).await.is_ok());

        let (port, jeton) = (lance.adresse.port(), lance.etat.jeton.clone());
        let recu = tokio::task::spawn_blocking(move || {
            let mut flux = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            let tete = format!("Host: 127.0.0.1:{port}\r\nAuthorization: Bearer {jeton}\r\nConnection: close");
            write!(flux, "GET /api/web/icone/site.test HTTP/1.1\r\n{tete}\r\n\r\n").unwrap();
            let mut recu = Vec::new();
            flux.read_to_end(&mut recu).unwrap();
            recu
        });
        let recu = recu.await.unwrap();
        assert!(recu.ends_with(ICONE), "{}", String::from_utf8_lossy(&recu));
        let gardes: Vec<_> = std::fs::read_dir(lance.etat.dossiers.historique.join(UNE))
            .unwrap()
            .map(|entree| entree.unwrap().file_name())
            .collect();
        assert_eq!(gardes, ["resultats"]);
    }

    #[test]
    fn seul_un_vrai_projet_donne_ses_consignes() {
        assert_eq!(workspace_du_projet("p", Some("d")), Some(PathBuf::from("d")));
        assert_eq!(workspace_du_projet("p", None), None);
        assert_eq!(workspace_du_projet(INBOX, Some("d")), None);
        assert_eq!(workspace_du_projet(INBOX, None), None);
    }

    #[test]
    fn allumee_tant_que_l_utilisateur_ne_l_a_pas_eteinte() {
        // Jamais écrit, ou écrit sans l'interrupteur (les accords seuls) : allumée.
        assert!(allumee(None));
        assert!(allumee(Some(&json!({}))));
        assert!(allumee(Some(&json!({"accords": "demander"}))));
        assert!(allumee(Some(&json!({"allume": true}))));
        // Éteinte par l'utilisateur : elle le reste.
        assert!(!allumee(Some(&json!({"allume": false}))));
        assert!(!allumee(Some(&json!({"allume": false, "accords": "tout"}))));
        // La Création, elle, est allumée tant qu'elle n'est pas éteinte exprès.
        assert!(creation_allumee(None));
        assert!(creation_allumee(Some(&json!({"allume": true}))));
        assert!(!creation_allumee(Some(&json!({"creation": false}))));
    }
}
