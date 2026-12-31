//! Axolithe, les outils d'agent : ce que le modèle du chat fait sur les fichiers de l'ordinateur et par des
//! commandes. Repris d'Agentix (`crates/agent/src/tools`), dont les descriptions et les schémas ont été mesurés sur
//! deux modèles locaux : ils sont gardés mot pour mot. La boucle (`axolithe-boucle`) les donne au modèle du chat
//! quand la capacité Agent est allumée ; elle est éteinte par défaut.
//!
//! - `workspace` : le dossier où l'agent travaille, et où tombe un chemin (dedans, dehors, sans Workspace).
//! - `accord` : la pièce, donnée de l'extérieur, à qui un outil demande un accord ; il ne montre rien lui-même.
//! - `taille` : la taille d'un résultat, réglée sur la fenêtre du modèle ; ce qui dépasse est gardé sur le disque.
//! - `arguments` : les arguments d'un appel lus et réparés d'après le schéma de l'outil.
//! - `consignes` : ce que le modèle apprend de l'agent dans ses consignes (le dossier, le système, le shell).
//! - `dossiers` : où l'agent range ce qu'il fabrique dans le projet par défaut, un dossier par travail.
//! - `projet` : les consignes qu'un projet donne lui-même (`AGENTS.md`, `CLAUDE.md` à la racine de son Workspace).
//! - `extensions` (`use_extension`) : les outils des extensions que l'utilisateur a installées, derrière un seul.
//! - `skills` (`skill`) : les consignes que l'utilisateur garde pour un genre de travail, lues quand il en faut une.
//! - `changements` : ce qu'un appel change sur le disque, gardé avant de le faire ; `remettre` le défait, ou prévoit
//!   ce que ce serait, sur un disque imaginé (`couche`).
//! - `empreintes` : ce que chaque conversation a lu des fichiers ; une écriture sur un fichier changé depuis est refusée.
//! - `octets` : le texte d'un fichier, ses accents et ses fins de ligne, et une écriture qui ne le perd jamais.
//! - `outil` : ce qu'un outil dit au modèle (`Spec`) et ce qu'il rend (`Rendu`, `Echec`).
//! - `document` : le texte d'un document Word, Excel, PowerPoint, LibreOffice ou PDF, pour `read` ; un PDF est lu par un
//!   programme à part (`pdf`).
//! - `appel` : un appel du modèle conduit jusqu'à son résultat, ou jusqu'à l'erreur exacte.
//! - Les outils : `lire` (`read`, une image montrée comme une image par `image`), `ecrire` (`write`), `modifier`
//!   (`edit`), `chercher` (`glob`, `grep`), `commande` (`shell`).
//! - `deplacer` (`move`) : déplacer et renommer sans jamais écraser.
//! - `chaque_fichier` (`ask_each_file`) : la même question posée à chaque fichier, en fond ; ajouté par le serveur, qui les
//!   fait lire un par un. Pas encore offert.
//! - `programmes` : les commandes qui continuent après leur réponse, et l'outil qui les arrête (`stop_program`) ; ajoutés par le
//!   serveur, qui les suit.
//! - `plan` (`todowrite`) : le plan de travail du modèle, à part des autres. Il ne touche ni au disque ni au Workspace,
//!   et ne parle pas que de fichiers : il pourra être offert à la création aussi. Aujourd'hui, il n'est donné qu'avec
//!   les outils d'agent (`outils_d_agent`).
//! - `questions` (`ask_user`) : une à quatre questions du modèle, avec des réponses à cliquer ; ajouté par le serveur.
//! - `bloc` (`add_to_axolithe`) : un bloc d'Axolithe qui manque, proposé par une carte ; ajouté par le serveur. `posees` : ce que ces
//!   deux-là font demander à l'utilisateur.
//! - `apercu` (`preview`) : une maquette HTML montrée à l'utilisateur, et ce qui n'y va pas rendu au modèle ; ajouté par le
//!   serveur, qui garde les versions et les fait ouvrir.
//! - `feuille` (`worksheet`) : une feuille de calcul que l'utilisateur change sans le modèle (`axolithe_calcul`) ; ajoutée par le
//!   serveur, qui garde ses versions.
//! - `web` : le web pour l'agent : lire une page (`webfetch`, `web::lire`), une page devenue texte (`web::page`),
//!   chercher (`websearch`, `web::chercher`).
//!
//! Dépend d'`axolithe-core`, d'`axolithe-calcul`, d'`axolithe-machine` (les processus liés à Axolithe), d'`axolithe-net` (le web) et
//! d'`axolithe-extensions` (ce qu'une extension dit et rend).

pub mod accord;
pub mod anciennes;
pub mod apercu;
pub mod appel;
pub mod arguments;
pub mod bloc;
pub mod changements;
pub mod chaque_fichier;
pub mod chercher;
pub mod commande;
pub mod consignes;
mod couche;
pub mod deplacer;
mod document;
pub mod dossiers;
pub mod ecrire;
pub mod ecrit;
pub mod empreintes;
pub mod extensions;
pub mod feuille;
mod homonymes;
pub mod image;
mod lances;
pub mod lignes;
pub mod lire;
pub mod modifier;
mod octets;
pub mod outil;
pub mod plan;
pub mod posees;
pub mod programmes;
pub mod projet;
pub mod questions;
pub mod remettre;
pub mod skills;
pub mod sous_agent;
pub mod taille;
pub mod web;
pub mod workspace;

use std::sync::Arc;

pub use accord::{Accord, Contexte, Demande, Ecoute, Genre, Refus, Suivant};
pub use appel::{Boite, Sortie};
pub use document::pdf;
pub use lignes::Lignes;
pub use outil::{Echec, FinDeCommande, Outil, Rendu, Spec};
pub use taille::Limites;
pub use workspace::{Chemin, Lieu, Workspace};

/// Ce que la boîte d'outils reçoit.
pub struct Options {
    pub workspace: Workspace,
    /// Ce que le modèle apprend de la création, à côté de ces outils.
    pub creation: consignes::Creation,
    /// La taille d'un résultat (`taille::taille_pour` la règle sur la fenêtre du modèle) et où garder ce qui dépasse.
    pub limites: Limites,
    /// De quoi montrer une image au modèle ; rien quand il ne voit pas les images.
    pub images: Option<Arc<dyn image::Images>>,
    /// Le programme qui lance les commandes (`commande::Interprete::detecter`) ; rien : pas d'outil de commande.
    pub interprete: Option<commande::Interprete>,
    /// Le client du web, et où garder l'icône des sites lus ; rien : pas de lecture de page (`webfetch`).
    pub web: Option<web::Lecture>,
    /// Le service de recherche (`axolithe_net::exa::Exa`) ; rien : pas de recherche sur le web (`websearch`).
    pub recherche: Option<axolithe_net::exa::Exa>,
}

/// Les noms des outils d'agent, sans le plan : ceux qu'une conversation garde dans ses appels (l'allègement du contexte
/// peut retirer leurs vieux résultats même quand la capacité Agent est éteinte). Un essai vérifie qu'ils sont tous là.
pub const NOMS: [&str; 11] = [
    "read",
    "glob",
    "grep",
    "edit",
    "write",
    "move",
    "shell",
    "webfetch",
    "websearch",
    "preview",
    "worksheet",
];

/// Ceux qui écrivent, renomment ou déplacent un fichier : ce qui se relit ensuite peut venir du modèle. (Une commande aussi, mais elle se
/// demande, et l'utilisateur l'a lue.) Un essai exige que chaque outil neuf soit rangé d'un côté ou de l'autre.
pub const ECRIVENT: [&str; 3] = ["edit", "write", "move"];

/// Les outils d'agent, dans l'ordre où Agentix les donnait au modèle, puis le plan.
/// Les outils d'agent et l'outil des sous-agents (`task`), pour la conversation principale.
pub fn avec_les_sous_agents(boite: Boite) -> Boite {
    boite.avec(Box::new(sous_agent::SousAgent::new()))
}

pub fn outils_d_agent(options: Options) -> Boite {
    let aujourd_hui = jiff::ZonedDateTime::now().date();
    let consignes_de = |pour| {
        consignes::systeme(
            &options.workspace,
            options.interprete.as_ref(),
            options.web.is_some() || options.recherche.is_some(),
            pour,
            aujourd_hui,
        )
    };
    let consignes = consignes_de(consignes::Pour::Principale {
        creation: options.creation,
    });
    let consignes_d_un_sous_agent = consignes_de(consignes::Pour::SousAgent);
    let workspace = Arc::new(options.workspace);
    let limites = options.limites;
    // La sortie entière d'une commande coupée y est gardée.
    if let Some(dossier) = &limites.dossier {
        workspace.a_soi(Box::new(dossier.clone()));
    }
    let mut outils: Vec<Box<dyn Outil>> = vec![
        Box::new(lire::Lire::new(
            workspace.clone(),
            limites.octets,
            options.images.clone(),
        )),
        Box::new(chercher::Noms::new(workspace.clone(), limites.clone())),
        Box::new(chercher::Contenu::new(workspace.clone(), limites.clone())),
        Box::new(modifier::Modifier::new(workspace.clone())),
        Box::new(ecrire::Ecrire::new(workspace.clone())),
        Box::new(deplacer::Deplacer::new(workspace.clone())),
    ];
    if let Some(interprete) = options.interprete {
        outils.push(Box::new(commande::Lancer::new(
            workspace.clone(),
            interprete,
            limites.clone(),
        )));
    }
    if let Some(lecture) = options.web {
        outils.push(Box::new(web::lire::LirePage::new(
            lecture,
            limites.clone(),
            options.images,
        )));
    }
    if let Some(exa) = options.recherche {
        outils.push(Box::new(web::chercher::Chercher::new(exa, limites)));
    }
    outils.push(Box::new(plan::Plan::new()));
    Boite::new(workspace, outils)
        .avec_consignes(consignes)
        .avec_consignes_d_un_sous_agent(consignes_d_un_sous_agent)
}

#[cfg(test)]
mod essais {
    use std::path::Path;

    use super::*;

    /// Un outil neuf qui écrirait sans le dire laisserait le modèle rendre « déjà vue » une adresse qu'il a inventée.
    #[test]
    fn chaque_outil_dit_s_il_ecrit_des_fichiers() {
        // `shell` écrit aussi : l'utilisateur a lu sa commande.
        let n_ecrivent_pas = ["read", "glob", "grep", "shell", "webfetch", "websearch", "todowrite"];
        let dossier = tempfile::tempdir().unwrap();
        let toile = || web::Toile::pour_essais(&[], &[]).unwrap();
        let boite = outils_d_agent(Options {
            workspace: Workspace::dossier(dossier.path()).unwrap(),
            creation: consignes::Creation::Offerte,
            limites: Limites {
                octets: 8 * 1024,
                dossier: None,
            },
            images: None,
            interprete: Some(commande::Interprete::new(Path::new("bash"))),
            web: Some(toile().into()),
            recherche: Some(web::Exa::pour_essais(toile(), "https://exa.test/mcp")),
        });
        for outil in boite.outils() {
            let nom = outil.spec().nom.as_str();
            assert!(
                ECRIVENT.contains(&nom) != n_ecrivent_pas.contains(&nom),
                "{nom} : écrit-il des fichiers ? À ranger dans ECRIVENT, ou ici"
            );
        }
    }
}
