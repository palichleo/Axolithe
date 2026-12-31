//! La description du modèle dont part un LoRA (son `config.json`) : le convertisseur en tire le nom et l'ordre de ses poids. Elle
//! se cherche sur cet ordinateur, et ne se télécharge que sur un clic. Laquelle est la bonne, c'est le convertisseur qui le dit
//! (`runner/lora_to_gguf.py`) : ici, celles qui n'ont pas la largeur du modèle sont seulement écartées.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{Atelier, Base, Livre, livre::Lu};

const DESCRIPTION: &str = "config.json";
/// Ce qu'une commande peut nommer de dossiers sans dépasser ce que Windows accepte (32 767 caractères, 260 par chemin d'ordinaire).
const AU_PLUS: usize = 64;

/// Les dossiers à donner au convertisseur.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Descriptions {
    /// Celles qui parlent du LoRA lui-même : à côté de lui, là où il dit que son modèle est, ou téléchargée pour lui.
    pub siennes: Vec<PathBuf>,
    /// Celles des modèles de l'utilisateur, celui qu'il a choisi d'abord.
    pub autres: Vec<PathBuf>,
}

/// Où chercher celles des modèles de l'utilisateur.
#[derive(Debug, Clone, Default)]
pub struct Rangements {
    /// Des dossiers lus pour eux seuls, celui du modèle choisi d'abord.
    pub seuls: Vec<PathBuf>,
    /// D'autres, avec leurs sous-dossiers.
    pub entiers: Vec<PathBuf>,
}

/// La page d'un modèle sur Hugging Face.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub depot: String,
    pub revision: String,
}

impl Page {
    /// Celle que ce LoRA nomme ; rien quand il nomme un dossier de qui l'a fait.
    pub fn de(lu: &Lu) -> Option<Page> {
        let permis = |texte: &str| {
            let signe = |octet: u8| octet.is_ascii_alphanumeric() || b"-_.".contains(&octet);
            !texte.is_empty() && !texte.starts_with('.') && texte.bytes().all(signe)
        };
        let depot = lu.modele().trim();
        let (auteur, nom) = depot.split_once('/')?;
        let dite = lu.reglages.get("revision").and_then(Value::as_str);
        (permis(auteur) && permis(nom)).then(|| Page {
            depot: depot.to_string(),
            revision: dite.filter(|dite| permis(dite)).unwrap_or("main").to_string(),
        })
    }

    /// Où sa description se garde, pour ce LoRA et les suivants du même modèle.
    pub fn dossier(&self, atelier: &Atelier) -> PathBuf {
        let nom = format!("{}--{}", self.depot.replace('/', "--"), self.revision);
        atelier.secours.join("descriptions").join(nom)
    }
}

/// Celles de cet ordinateur, pour préparer `livre` pour le modèle de `base`.
pub fn descriptions(
    (livre, lu): (&Livre, &Lu),
    base: &Base,
    rangements: &Rangements,
    atelier: &Atelier,
) -> Descriptions {
    let nomme = Path::new(lu.modele());
    let siennes = [
        Some(livre.dossier().to_path_buf()),
        nomme.is_absolute().then(|| nomme.to_path_buf()),
        Page::de(lu).map(|page| page.dossier(atelier)),
    ];
    let siennes: Vec<PathBuf> = siennes
        .into_iter()
        .flatten()
        .filter(|dossier| dossier.join(DESCRIPTION).is_file())
        .collect();
    let mut autres = Vec::new();
    let mut voir = |dossier: &Path| {
        let neuf = !siennes.iter().chain(&autres).any(|connu| connu == dossier);
        if neuf && autres.len() < AU_PLUS && de_cette_largeur(&dossier.join(DESCRIPTION), base) {
            autres.push(dossier.to_path_buf());
        }
    };
    rangements.seuls.iter().for_each(|dossier| voir(dossier));
    for dossier in &rangements.entiers {
        parcourir(dossier, &mut voir);
    }
    Descriptions { siennes, autres }
}

/// Ce dossier et ses sous-dossiers ; un lien n'est pas suivi.
fn parcourir(dossier: &Path, voir: &mut impl FnMut(&Path)) {
    voir(dossier);
    let mut siens: Vec<PathBuf> = fs::read_dir(dossier)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entree| entree.file_type().is_ok_and(|genre| genre.is_dir()))
        .map(|entree| entree.path())
        .collect();
    siens.sort();
    for sien in &siens {
        parcourir(sien, voir);
    }
}

/// Cette description parle-t-elle d'un modèle de cette largeur ? Le nom de ce réglage change d'une famille à l'autre, pas sa valeur.
fn de_cette_largeur(description: &Path, base: &Base) -> bool {
    fn tient(valeur: &Value, nombre: u64) -> bool {
        match valeur {
            Value::Number(sien) => sien.as_u64() == Some(nombre),
            Value::Array(liste) => liste.iter().any(|un| tient(un, nombre)),
            Value::Object(objet) => objet.values().any(|un| tient(un, nombre)),
            Value::Null | Value::Bool(_) | Value::String(_) => false,
        }
    }
    let lue = fs::read(description)
        .ok()
        .and_then(|texte| serde_json::from_slice::<Value>(&texte).ok());
    lue.is_some_and(|lue| base.largeur().is_none_or(|largeur| tient(&lue, largeur)))
}
