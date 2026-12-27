//! Réécrire un modèle de chat avec les outils que llama.cpp range à côté de `llama-server` : `llama-quantize` dit ce qu'il sait
//! arrondir d'un modèle, puis l'écrit aux types choisis (`axolithe_models::lab::chat`) ; `llama-fit-params` compte la place de
//! chaque contexte. Aucun ne se sert de la carte : elle leur est cachée, ils tournent pendant une création.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use axolithe_core::{Annulation, Code, Probleme};
use axolithe_machine::commande;
use axolithe_machine::processus::{self, Commande};
use axolithe_models::lab::chat::{Compte, Original};
use tokio::io::{AsyncRead, AsyncReadExt};

use super::arguments::HUIT_BITS;
use super::environnement;
use super::sonde::{self, Ouverture, a_cote};

/// Le temps de lire un en-tête, même sur un disque lent.
const DELAI: Duration = Duration::from_secs(60);
/// Ce qu'il écrit d'un grand modèle : deux cents octets par tenseur.
const LISTE: usize = 16 << 20;
/// Ce qui est gardé de ses derniers mots quand il échoue.
const FIN: usize = 4000;
/// Les lignes d'un tenseur gardées en mémoire à la fois, en Mio.
const LIGNES: &str = "1024";

/// Les outils d'un moteur.
#[derive(Debug, Clone)]
pub struct Atelier {
    moteur: PathBuf,
    ecrire: PathBuf,
    compter: PathBuf,
}

/// Un modèle à écrire.
pub struct AEcrire<'a> {
    pub original: &'a Path,
    pub sortie: &'a Path,
    /// Chaque tenseur, et son type.
    pub types: Vec<(String, String)>,
    /// Ce que le fichier dira de lui-même : chaque clé, et sa valeur avec son type (« int:8 »).
    pub marques: Vec<(&'static str, String)>,
    /// Le nom que llama.cpp donne à l'ensemble, écrit dans le fichier.
    pub ensemble: &'static str,
    /// Où écrire la liste des types, que l'outil lit : dans les notes de ce modèle.
    pub liste: &'a Path,
}

/// La carte cachée, et le dossier du moteur devant ses bibliothèques.
fn variables(moteur: &Path) -> Vec<(String, OsString)> {
    let mut variables = environnement::natif(moteur, 0, &super::lire_variable);
    environnement::sans_carte(&mut variables);
    variables
}

fn commande(programme: &Path, moteur: &Path) -> Commande {
    let depart = Commande::new(programme).priorite_basse();
    variables(moteur)
        .into_iter()
        .fold(depart, |commande, (nom, valeur)| commande.variable(nom, valeur))
}

/// Un motif qui ne désigne que ce tenseur. L'outil met le motif en minuscules et le compare tel quel : une majuscule devient
/// « n'importe quel caractère ».
fn motif(nom: &str) -> String {
    let mut motif = String::from("^");
    for lettre in nom.chars() {
        match lettre {
            _ if lettre.is_uppercase() => motif.push('.'),
            _ if lettre.is_ascii_punctuation() && lettre != '_' && lettre != '-' => {
                motif.push('\\');
                motif.push(lettre);
            }
            _ => motif.push(lettre),
        }
    }
    motif.push('$');
    motif
}

/// Les derniers mots d'un flux.
async fn derniers_mots(flux: Option<impl AsyncRead + Unpin>) -> Vec<u8> {
    let mut gardes = Vec::new();
    let Some(mut flux) = flux else { return gardes };
    let mut tampon = [0u8; 8192];
    while let Ok(lus @ 1..) = flux.read(&mut tampon).await {
        gardes.extend_from_slice(&tampon[..lus]);
        let trop = gardes.len().saturating_sub(FIN);
        gardes.drain(..trop);
    }
    gardes
}

/// « Host 8023 2228 638 », en Mio : la place d'un contexte, où que ses morceaux soient.
fn lire_compte(sortie: &str, contexte: u32) -> Option<Compte> {
    const MIO: u64 = 1 << 20;
    let mut trouve = None;
    for ligne in sortie.lines() {
        let mots: Vec<&str> = ligne.split_whitespace().collect();
        let [_, poids, sienne, calcul] = mots[..] else { continue };
        let (Ok(_), Ok(sienne), Ok(calcul)) = (poids.parse::<u64>(), sienne.parse::<u64>(), calcul.parse::<u64>())
        else {
            continue;
        };
        let compte = trouve.get_or_insert(Compte {
            contexte,
            octets: 0,
            calcul: 0,
        });
        compte.octets += sienne * MIO;
        compte.calcul = compte.calcul.max(calcul * MIO);
    }
    trouve
}

impl Atelier {
    /// Les outils rangés à côté de ce moteur ; rien s'il en manque un.
    pub fn trouver(moteur: &Path) -> Option<Atelier> {
        Some(Atelier {
            ecrire: a_cote(moteur, "llama-quantize")?,
            compter: a_cote(moteur, "llama-fit-params")?,
            moteur: moteur.to_path_buf(),
        })
    }

    /// Ce moteur tel qu'il est : mis à jour, il est redemandé.
    pub fn marque(&self) -> String {
        let infos = std::fs::metadata(&self.ecrire);
        let taille = infos.map_or(0, |infos| infos.len());
        format!("{}|{taille}", self.ecrire.display())
    }

    /// Les tenseurs de ce modèle, et ceux que le moteur sait arrondir.
    pub async fn decrire(&self, modele: &Path) -> Result<Original, Probleme> {
        let commande = commande(&self.ecrire, &self.moteur)
            .argument("--dry-run")
            .argument(modele)
            .argument("Q8_0");
        let reponse = commande::repondre(commande, DELAI, LISTE).await;
        let sortie = reponse
            .as_ref()
            .map(|reponse| reponse.sortie.as_str())
            .unwrap_or_default();
        let fini = reponse.as_ref().is_some_and(|reponse| reponse.code == Some(0));
        let original = Original::lire(sortie).filter(|_| fini);
        original.ok_or_else(|| self.refus(modele, sortie))
    }

    /// Pourquoi le moteur n'ouvre pas ce fichier, avec ses mots.
    fn refus(&self, modele: &Path, sortie: &str) -> Probleme {
        let dit = match sonde::refus(&self.moteur, None, sortie) {
            Ouverture::Abime => return Probleme::new(Code::GgufAbime),
            Ouverture::Non(dit) => dit,
            Ouverture::Echoue(_) | Ouverture::Oui | Ouverture::Inconnue => {
                let sien = sortie
                    .lines()
                    .rev()
                    .find_map(|ligne| ligne.split_once("failed to quantize: "));
                match sien {
                    Some((_, dit)) => Probleme::new(Code::MoteurDit)
                        .avec("dit", dit.trim().chars().take(200).collect::<String>())
                        .texte(),
                    None => Probleme::new(Code::MoteurLectureEchouee).texte(),
                }
            }
        };
        let nom = modele.file_name().unwrap_or_default().to_string_lossy();
        let fin = sortie.len().saturating_sub(FIN);
        Probleme::new(Code::LabChatIllisible)
            .avec("fichier", nom)
            .avec("dit", dit)
            .cause(String::from_utf8_lossy(&sortie.as_bytes()[fin..]))
    }

    /// La place que prend chaque contexte, en 8 bits comme Axolithe l'ouvre. `table` : il a une table lue sur le disque. Ceux que le
    /// moteur ne sait pas compter n'y sont pas. Le second : il a répondu pour tous, même par un refus ; sinon ils se redemandent.
    pub async fn compter(&self, modele: &Path, contextes: &[u32], table: bool) -> (Vec<Compte>, bool) {
        let (mut comptes, mut repondu) = (Vec::new(), true);
        for contexte in contextes {
            // Un moteur qui refuse les 8 bits pour ce modèle l'ouvrira en 16.
            let compte = match self.compter_un(modele, *contexte, table, &HUIT_BITS).await {
                Some(None) => self.compter_un(modele, *contexte, table, &[]).await,
                huit => huit,
            };
            repondu &= compte.is_some();
            comptes.extend(compte.flatten());
        }
        (comptes, repondu)
    }

    /// Rien : il n'a pas répondu à temps, ou n'a pas pu se lancer.
    async fn compter_un(&self, modele: &Path, contexte: u32, table: bool, genre: &[&str]) -> Option<Option<Compte>> {
        let contexte_dit = contexte.to_string();
        let mut commande = commande(&self.compter, &self.moteur)
            .argument("-m")
            .argument(modele)
            .arguments(["-c", &contexte_dit, "--offline", "-ngl", "999", "--fit-print", "on"])
            .arguments(genre);
        if table {
            commande = commande.arguments(["--lazy-mode", "on"]);
        }
        let reponse = commande::repondre(commande, DELAI, commande::GARDE).await?;
        let compte = (reponse.code == Some(0)).then(|| lire_compte(&reponse.sortie, contexte));
        Some(compte.flatten())
    }

    /// Écrit le modèle ; arrêté si on l'annule.
    pub async fn ecrire(&self, demande: AEcrire<'_>, annulation: &Annulation) -> Result<(), Probleme> {
        let mut liste = String::new();
        for (nom, genre) in &demande.types {
            let _ = writeln!(liste, "{}={genre}", motif(nom));
        }
        if let Some(dossier) = demande.liste.parent() {
            std::fs::create_dir_all(dossier).map_err(Probleme::interne)?;
        }
        std::fs::write(demande.liste, liste).map_err(Probleme::interne)?;
        let commande = commande(&self.ecrire, &self.moteur)
            .argument("--tensor-type-file")
            .argument(demande.liste)
            .arguments(["--max-buffer-size", LIGNES]);
        let marquer = |commande: Commande, (cle, valeur): &(&str, String)| {
            commande.arguments(["--override-kv", &format!("{cle}={valeur}")])
        };
        let commande = demande.marques.iter().fold(commande, marquer);
        let commande = commande
            .argument(demande.original)
            .argument(demande.sortie)
            .argument(demande.ensemble);
        let mut enfant = processus::lancer(commande).await.map_err(Probleme::interne)?;
        let mots = tokio::spawn(derniers_mots(enfant.erreurs()));
        let sortie = tokio::spawn(derniers_mots(enfant.sortie()));
        let fin = tokio::select! {
            fin = enfant.attendre() => fin.map_err(Probleme::interne)?,
            () = annulation.annulee() => {
                let _ = crate::python::moteur::arreter_vite(&mut enfant, Duration::from_secs(3)).await;
                return Err(Probleme::new(Code::OperationAnnulee));
            }
        };
        if fin.success() {
            return Ok(());
        }
        let (mots, sortie) = (mots.await.unwrap_or_default(), sortie.await.unwrap_or_default());
        let nom = demande.original.file_name().unwrap_or_default().to_string_lossy();
        Err(Probleme::new(Code::ConversionRatee).avec("fichier", nom).cause(format!(
            "{}\n{}",
            String::from_utf8_lossy(&sortie),
            String::from_utf8_lossy(&mots)
        )))
    }
}

#[cfg(test)]
mod essais;
