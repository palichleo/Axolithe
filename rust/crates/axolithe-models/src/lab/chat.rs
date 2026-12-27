//! Le Lab pour un modèle de chat : un GGUF en 16 ou 32 bits réécrit par le llama.cpp installé (`llama-quantize`), au type
//! choisi ici pour chacun de ses tenseurs. Ce que la page montre est ce qui est écrit : le même partage sert aux deux.
//!
//! - `carnet` : ce qui se retient d'un original ;
//! - `dossier` : un original livré en dossier entier, écrit d'abord en GGUF ;
//! - `original` : ce que le moteur dit de ses tenseurs, et ses couches ;
//! - `types` : ceux de llama.cpp, leur poids et ce qu'ils abîment ;
//! - `partage` : le type de chaque tenseur sous un poids donné ;
//! - `poids` : un modèle de chat en safetensors, reconnu à sa forme ;
//! - `prevision` : ce que donnent chaque taille de carte et chaque contexte.

pub mod carnet;
pub mod dossier;
pub mod original;
pub mod partage;
pub mod poids;
pub mod prevision;
pub mod types;

use std::path::{Path, PathBuf};

use crate::contexte;
use crate::gguf::{decouper_nom, entete, morceaux};
use crate::origine::{self, Marque};
use crate::reunis;

pub use carnet::{Carnet, Etude};
pub use dossier::{EnDossier, Seize, decrit, en_dossier, vision, vision_faite};
pub use original::{Original, Sort};
pub use partage::{Partage, Plan};
pub use prevision::{Compte, Demande, Grille, Prevu, prevoir};

/// Le contexte pris d'office, quand le modèle va jusque-là.
pub const CONTEXTE: u32 = 131_072;

/// Ce format (« GGUF BF16 ») est celui d'un original.
pub fn original(format: &str) -> bool {
    format
        .strip_prefix("GGUF ")
        .and_then(types::du_nom)
        .is_some_and(|genre| !genre.arrondit())
}

/// Le premier fichier d'un modèle, quel que soit celui de ses morceaux qui est montré : le seul que le moteur ouvre.
pub fn premier(chemin: &Path) -> PathBuf {
    morceaux(chemin).swap_remove(0)
}

/// Tous les fichiers des poids d'un original.
pub fn fichiers(chemin: &Path) -> Vec<PathBuf> {
    en_dossier(chemin).map_or_else(|| morceaux(chemin), |dossier| dossier.morceaux)
}

/// Le plus long contexte de ce modèle, un GGUF.
pub fn contexte_max(chemin: &Path) -> u32 {
    let sien = entete(&premier(chemin), crate::gguf::LIMITE_ENTETE).and_then(|entete| contexte::du_modele(&entete));
    contexte::plafond(sien)
}

/// Les contextes proposés, jusqu'au plus grand de tous ; ceux que ce modèle n'accepte pas se voient, grisés. Le sien y est,
/// même s'il tombe entre deux.
pub fn contextes(max: u32) -> Vec<u32> {
    let mut liste: Vec<u32> = std::iter::successors(Some(contexte::MIN), |jetons| jetons.checked_mul(2))
        .take_while(|jetons| *jetons <= contexte::MAX)
        .collect();
    if !liste.contains(&max) {
        liste.push(max);
        liste.sort_unstable();
    }
    liste
}

/// « 128K », « 1M » : dans un nom de fichier.
fn en_court(contexte: u32) -> String {
    match contexte / 1024 {
        // Tombé entre deux : son nombre entier, pour que deux contextes voisins ne se confondent pas.
        _ if !contexte.is_multiple_of(1024) => contexte.to_string(),
        milliers if milliers >= 1024 && milliers % 1024 == 0 => format!("{}M", milliers / 1024),
        milliers => format!("{milliers}K"),
    }
}

/// Le nom d'un original sans ce qui ne vaudra plus pour sa version : le morceau, la précision. Livré en dossier, c'est celui du
/// dossier.
pub fn tige(chemin: &Path) -> String {
    let nom = chemin.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let safetensors = nom.to_ascii_lowercase().ends_with(".safetensors");
    let tige = match decouper_nom(&nom) {
        Some((tige, _)) => tige.to_string(),
        None if safetensors => reunis::en_fichier(&reunis::identite(chemin).1),
        None => chemin.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
    };
    let majuscules = tige.to_ascii_uppercase();
    let court = ["BF16", "FP16", "F16", "FP32", "F32"].iter().find_map(|precision| {
        let reste = majuscules.strip_suffix(precision)?;
        reste
            .ends_with(['-', '_', '.'])
            .then(|| tige[..reste.len() - 1].to_string())
    });
    court.filter(|court| !court.is_empty()).unwrap_or(tige)
}

/// Ce qu'il y a à écrire de chaque tenseur, son nom et son type ; sans ceux que le moteur écrit toujours pareil.
pub fn types_a_ecrire(original: &Original, plan: &Plan) -> Vec<(String, String)> {
    let siens = original.tenseurs.iter().zip(&plan.types);
    let siens = siens.filter_map(|(un, genre)| {
        let genre = match un.sort {
            Sort::Libre => genre.nom.to_string(),
            Sort::Garde => un.genre.clone(),
            Sort::Impose(_) => return None,
        };
        Some((un.nom.clone(), genre))
    });
    siens.collect()
}

/// Le nom que llama.cpp donne à un modèle qui pèse tant de bits par poids : le premier de ses ensembles qui n'est pas plus léger.
/// Toujours un type arrondi : l'outil ne lit la liste des types que pour ceux-là.
pub fn ensemble(original: &Original, plan: &Plan) -> &'static str {
    const ENSEMBLES: [(f64, &str); 12] = [
        (1.5625, "IQ1_S"),
        (1.75, "IQ1_M"),
        (2.0625, "IQ2_XXS"),
        (2.3125, "IQ2_XS"),
        (2.5625, "IQ2_S"),
        (2.625, "Q2_K"),
        (3.0625, "IQ3_XXS"),
        (3.4375, "Q3_K"),
        (4.25, "IQ4_XS"),
        (4.5, "Q4_K"),
        (5.5, "Q5_K"),
        (6.5625, "Q6_K"),
    ];
    let valeurs: u64 = original.tenseurs.iter().map(|un| un.valeurs).sum();
    let bits = plan.octets as f64 * 8.0 / valeurs.max(1) as f64;
    let premier = ENSEMBLES.iter().find(|(siens, _)| *siens >= bits);
    premier.map_or("Q8_0", |(_, nom)| nom)
}

/// Une version d'un original, faite ici : son fichier, et ce pour quoi elle est faite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub chemin: PathBuf,
    pub marque: Marque,
}

/// Un GGUF nommé comme une version de cet original : « Nom-8Go-… ». Rien ne dit qu'il vient de lui.
pub fn porte_son_nom(chemin: &Path) -> Option<PathBuf> {
    let debut = format!("{}-", tige(chemin));
    let entrees = std::fs::read_dir(chemin.parent().unwrap_or(Path::new("")));
    let noms = entrees.into_iter().flatten().flatten().map(|entree| entree.file_name());
    let mut noms = noms.filter(|nom| {
        let nom = nom.to_string_lossy();
        let taille = nom.strip_prefix(&debut).and_then(|suite| suite.split_once("Go-"));
        taille.is_some_and(|(taille, _)| taille.parse::<u64>().is_ok()) && nom.ends_with(".gguf")
    });
    noms.next().map(|nom| chemin.with_file_name(nom))
}

/// Les versions entières de cet original, à côté de lui. Leur marque le dit, pas leur nom, qu'un autre original peut partager.
pub fn versions(chemin: &Path, empreinte: &str) -> Vec<Version> {
    let debut = format!("{}-", tige(chemin));
    let entrees = std::fs::read_dir(chemin.parent().unwrap_or(Path::new("")));
    let noms = entrees.into_iter().flatten().flatten().map(|entree| entree.file_name());
    let siennes = noms.filter(|nom| {
        let nom = nom.to_string_lossy();
        nom.starts_with(&debut) && nom.to_lowercase().ends_with(".gguf")
    });
    let lues = siennes.filter_map(|nom| {
        let chemin = chemin.with_file_name(nom);
        let marque = origine::marque(&chemin).filter(|marque| marque.original == empreinte)?;
        Some(Version { chemin, marque })
    });
    lues.collect()
}

/// Le fichier d'une version : à côté de l'original, son nom, puis ce pour quoi elle est faite. Celle d'avant l'analyse le dit.
/// Celui qui existe s'il vient de cet original, sinon un nom que personne n'a.
pub fn cible(chemin: &Path, marque: &Marque) -> PathBuf {
    let suite = if marque.mesuree { "" } else { "-estimation" };
    let nom = format!(
        "{}-{}Go-{}{suite}.gguf",
        tige(chemin),
        marque.go,
        en_court(marque.contexte)
    );
    origine::place(chemin.with_file_name(nom), |faite| {
        origine::marque(faite).as_ref() == Some(marque)
    })
}

/// Ce que l'outil du moteur écrit de cette marque dans le fichier, et l'état de son original (`origine::etat`).
pub fn a_marquer(marque: &Marque, etat: &str) -> Vec<(&'static str, String)> {
    vec![
        (origine::ORIGINAL, format!("str:{}", marque.original)),
        (origine::ETAT, format!("str:{etat}")),
        (origine::TAILLE, format!("int:{}", marque.go)),
        (origine::CONTEXTE, format!("int:{}", marque.contexte)),
        (origine::MESUREE, format!("bool:{}", marque.mesuree)),
    ]
}

#[cfg(test)]
mod essais;
