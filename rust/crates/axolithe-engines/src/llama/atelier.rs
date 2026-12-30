//! Réécrire un modèle de chat avec les outils que llama.cpp range à côté de `llama-server` : `llama-quantize` dit ce qu'il sait
//! arrondir d'un modèle, puis l'écrit aux types choisis (`axolithe_models::lab::chat`) ; `llama-fit-params` compte la place de
//! chaque contexte. Le premier ne se sert pas de la carte : elle lui est cachée, il tourne pendant une création. Le second la regarde sans rien
//! y mettre, quand elle est libre : ses tampons ne sont pas ceux du processeur. `etude` apprend quels tenseurs comptent, et a besoin d'elle.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axolithe_core::{Annulation, Code, Probleme};
use axolithe_machine::commande;
use axolithe_machine::processus::Commande;
use axolithe_models::besoin::Mesure;
use axolithe_models::conversion::Apprentissage;
use axolithe_models::lab::chat::fiche::Jugee;
use axolithe_models::lab::chat::moyens::{Cadence, ecriture};
use axolithe_models::lab::chat::notes::recette::recette;
use axolithe_models::lab::chat::notes::textes::{self, Lot};
use axolithe_models::lab::chat::original::{ecrit, types_choisis};
use axolithe_models::lab::chat::{Chantier, Compte, Ensemble, Original};
use futures_util::FutureExt;
use futures_util::future::BoxFuture;
use tokio::sync::watch;

use super::arguments::HUIT_BITS;
use super::environnement;
use super::sonde::{self, Aide, Ouverture, a_cote};
use crate::outils::{Fin, suivre};
use crate::python::fabrique::{Comparaison, Juges, Textes};

pub mod etude;

/// Le temps de lire un en-tête, même sur un disque lent.
const DELAI: Duration = Duration::from_secs(60);
/// Ce qu'il écrit d'un grand modèle : deux cents octets par tenseur.
const LISTE: usize = 16 << 20;
/// Ce qui est gardé de la fin de cette liste quand il échoue.
const FIN: usize = 4000;

/// Les outils d'un moteur.
#[derive(Debug, Clone)]
pub struct Atelier {
    moteur: PathBuf,
    ecrire: PathBuf,
    compter: PathBuf,
}

/// Un modèle à écrire.
pub struct AEcrire<'a> {
    /// Lui, dans un GGUF, pour l'outil du moteur.
    pub original: &'a Path,
    /// Ses tenseurs : la mémoire que prendra l'outil se calcule d'après eux.
    pub tenseurs: &'a Original,
    pub sortie: &'a Path,
    /// Chaque tenseur, et son type.
    pub types: Vec<(String, String)>,
    /// Ce que le fichier dira de lui-même : chaque clé, et sa valeur avec son type (« int:8 »).
    pub marques: Vec<(&'static str, String)>,
    /// Ce que llama.cpp appelle un tel mélange, écrit dans le fichier.
    pub ensemble: Ensemble,
    /// Ce qu'une étude a noté de chaque colonne : l'arrondi protège celles qui travaillent.
    pub importance: Option<&'a Path>,
    /// Ce qu'une étude par les cartes sait de plus : comment les colonnes vont ensemble. L'erreur d'un poids se rattrape alors sur les
    /// suivants.
    pub entendu: Option<&'a Path>,
    /// Une fois écrite, de quoi apprendre des réponses gardées par l'étude (`runner.factory.tuning`).
    pub lecon: Option<Lecon>,
    /// De quoi la comparer à son original, une fois écrite, quand il a répondu lui-même.
    pub comparaison: Option<Comparaison>,
    /// Où écrire la liste des types, que l'outil lit : dans les notes de ce modèle.
    pub liste: &'a Path,
}

/// Le dossier du moteur avec lequel une version apprend, et le pas où l'utilisateur veut qu'elle cesse, à mesure qu'il le dit.
#[derive(Debug, Clone)]
pub struct Lecon {
    pub moteur: PathBuf,
    pub jusqua: watch::Receiver<Option<u32>>,
}

/// Ce qui se dit d'une version pendant qu'elle se fait.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Avancee<'a> {
    /// Ce tenseur est écrit, à ce type.
    Ecrit(&'a str, &'a str),
    /// Écrite, elle apprend de ce que répond son original.
    Apprend(&'a Apprentissage),
    /// Écrite, elle répond à côté de son original.
    Comparee,
}

pub type Dire<'a> = &'a (dyn Fn(Avancee<'_>) + Send + Sync);

/// Qui sait écrire une version d'un modèle : l'outil du moteur, sur le processeur ; la fabrique, sur les cartes.
pub trait Ecrivain: Send + Sync {
    /// Écrit le modèle ; arrêté si on l'annule. Rend ce qu'il change aux réponses de son original, compté pour de vrai ; rien quand il n'a
    /// pas pu l'être.
    fn ecrire<'a>(
        &'a self,
        demande: &'a AEcrire<'a>,
        annulation: &'a Annulation,
        dire: Dire<'a>,
    ) -> BoxFuture<'a, Result<Jugee, Probleme>>;
}

/// Ce qui ne montre à un programme qu'une carte : les variables du module `axolithe_machine::affectation`, vides sur un ordinateur d'une carte.
pub type Carte = Vec<(String, String)>;

/// Le dossier du moteur devant ses bibliothèques, et la carte qu'il voit ; rien : elles lui sont cachées.
fn variables(moteur: &Path, carte: Option<&Carte>) -> Vec<(String, OsString)> {
    let mut variables = environnement::natif(moteur, i64::from(carte.is_some()), &super::lire_variable);
    match carte {
        Some(montree) => montree
            .iter()
            .for_each(|(nom, valeur)| environnement::poser(&mut variables, nom, valeur)),
        None => environnement::sans_carte(&mut variables),
    }
    variables
}

fn commande(programme: &Path, moteur: &Path, carte: Option<&Carte>) -> Commande {
    let depart = Commande::new(programme).priorite_basse();
    variables(moteur, carte)
        .into_iter()
        .fold(depart, |commande, (nom, valeur)| commande.variable(nom, valeur))
}

/// Ce qu'il faut dire à l'outil pour qu'il arrondisse encore un original déjà en 8 bits.
fn permission(original: &Original) -> Option<&'static str> {
    original.en_huit().then_some("--allow-requantize")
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

/// La place d'un contexte : sur la carte, comme le lancement la lira (`Mesure`) ; sinon « Host 8023 2228 638 », en Mio, au processeur.
fn lire_compte(sortie: &str, contexte: u32) -> Option<Compte> {
    const MIO: u64 = 1 << 20;
    if let Some(mesure) = Mesure::lire(sortie) {
        return Some(Compte {
            contexte,
            octets: mesure.contexte as u64,
            calcul: mesure.calcul as u64,
            sur_carte: true,
            ..Compte::default()
        });
    }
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
            ..Compte::default()
        });
        compte.octets += sienne * MIO;
        compte.calcul = compte.calcul.max(calcul * MIO);
    }
    trouve
}

/// Des octets, tels que l'outil les demande : en Mio, un au moins.
fn en_mio(octets: u64) -> String {
    (octets >> 20).max(1).to_string()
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

    /// Le dossier du moteur, avec ses bibliothèques.
    pub fn dossier(&self) -> PathBuf {
        self.moteur.parent().unwrap_or(Path::new("")).to_path_buf()
    }

    /// Ce moteur tel qu'il est : mis à jour, il est redemandé.
    pub fn marque(&self) -> String {
        let infos = std::fs::metadata(&self.ecrire);
        let taille = infos.map_or(0, |infos| infos.len());
        format!("{}|{taille}", self.ecrire.display())
    }

    /// Les tenseurs de ce modèle, et ceux que le moteur sait arrondir.
    pub async fn decrire(&self, modele: &Path) -> Result<Original, Probleme> {
        let commande = commande(&self.ecrire, &self.moteur, None)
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

    /// Le type qu'il donnerait à chaque tenseur dans ce mélange, sans rien écrire. Rien quand il ne le dit pas.
    pub async fn melange(&self, modele: &Path, nom: &str) -> BTreeMap<String, String> {
        let commande = commande(&self.ecrire, &self.moteur, None)
            .argument("--dry-run")
            .argument(modele)
            .argument(nom);
        let reponse = commande::repondre(commande, DELAI, LISTE).await;
        let dit = reponse.filter(|reponse| reponse.code == Some(0));
        let types = dit.map(|reponse| types_choisis(&reponse.sortie)).unwrap_or_default();
        types.into_iter().collect()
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

    /// La place que prend chaque contexte sur cette carte, en 8 bits comme Axolithe l'ouvre. `table` : il a une table lue sur le disque. Ceux
    /// que le moteur ne sait pas compter n'y sont pas. Le second : il a répondu pour tous, même par un refus ; sinon ils se redemandent.
    pub async fn compter(
        &self,
        modele: &Path,
        contextes: &[u32],
        table: bool,
        carte: Option<&Carte>,
    ) -> (Vec<Compte>, bool) {
        let (mut comptes, mut repondu) = (Vec::new(), true);
        for contexte in contextes {
            let lu = (modele, *contexte, table);
            // Un moteur qui refuse les 8 bits pour ce modèle l'ouvrira en 16.
            let compte = match self.compter_un(lu, &HUIT_BITS, carte).await {
                Some(None) => {
                    let compte = self.compter_un::<&str>(lu, &[], carte).await;
                    compte.map(|compte| compte.map(|compte| Compte { seize: true, ..compte }))
                }
                huit => huit,
            };
            repondu &= compte.is_some();
            comptes.extend(compte.flatten());
        }
        (comptes, repondu)
    }

    /// Rien : il n'a pas répondu à temps, ou n'a pas pu se lancer.
    async fn compter_un<A: AsRef<OsStr>>(
        &self,
        (modele, contexte, table): (&Path, u32, bool),
        genre: &[A],
        carte: Option<&Carte>,
    ) -> Option<Option<Compte>> {
        let contexte_dit = contexte.to_string();
        let mut commande = commande(&self.compter, &self.moteur, carte)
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

    /// Ce que le moteur prend pour lire nos textes avec ce modèle, ses poids à part : la place des tokens lus ensemble, et celle du
    /// calcul, pour la plus gourmande de ses deux façons de lire. Rien : il n'a pas pu le dire.
    pub async fn travail(&self, modele: &Path, table: bool) -> Option<u64> {
        let mut travail = None;
        for lot in [textes::LECTURE, textes::SONDE] {
            let compte = self
                .compter_un((modele, lot.lus, table), &lot.arguments(), None)
                .await??;
            travail = travail.max(Some(compte.octets + compte.calcul));
        }
        travail
    }

    /// Ce moteur sait-il étudier un modèle ?
    pub async fn sait_etudier(&self) -> bool {
        let aide = sonde::aide(&self.lecteur(), &variables(&self.moteur, None)).await;
        aide.is_some_and(|aide| aide.connait("--dkl-probe"))
    }

    /// Ce que ce moteur sait faire de ce qui devine les mots : il s'ouvrira avec lui, comme au lancement.
    pub async fn aide(&self) -> Option<Arc<Aide>> {
        sonde::aide(&self.moteur, &variables(&self.moteur, None)).await
    }

    /// Celui qui fait lire nos textes au modèle ; un vieux moteur ne l'a pas.
    fn lecteur(&self) -> PathBuf {
        self.moteur
            .with_file_name(format!("llama-imatrix{}", std::env::consts::EXE_SUFFIX))
    }

    /// Lui, sur ce modèle et ces textes, lus par lots ; les cartes lui sont montrées.
    fn imatrix(&self, modele: &Path, textes: &Path, lot: Lot) -> Commande {
        let variables = environnement::natif(&self.moteur, 1, &super::lire_variable).into_iter();
        variables
            .fold(Commande::new(self.lecteur()), |commande, (nom, valeur)| {
                commande.variable(nom, valeur)
            })
            .argument("-m")
            .argument(modele)
            .argument("-f")
            .argument(textes)
            .arguments(["-c", &recette().morceau.to_string(), "--offline"])
            .arguments(lot.arguments())
    }

    /// `llama-quantize` choisit le type de chaque tenseur pour un fichier de cette taille, sans rien écrire que ses notes. Ce qu'il n'a pas
    /// encore jugé se juge à cette `cadence` ; sans elle, il n'a plus rien à lire du modèle que son en-tête.
    fn viser(
        &self,
        (modele, original): (&Path, &Original),
        chantier: &Chantier,
        taille: u64,
        note: &str,
        cadence: Option<Cadence>,
    ) -> Commande {
        let depart = commande(&self.ecrire, &self.moteur, None).arguments(permission(original));
        let depart = match cadence {
            Some(Cadence { en_place, .. }) => depart
                .lit_en_place(en_place)
                .arguments(["--max-buffer-size", &en_mio(en_place)]),
            None => depart,
        };
        let commande = depart
            .argument("--dry-run")
            .argument("--imatrix")
            .argument(chantier.importance())
            .arguments(["--target-size", &taille.to_string(), "--target-scoring", note])
            .argument("--state-file")
            .argument(chantier.etat())
            .argument(modele)
            .argument("Q8_0");
        cadence.map_or(commande.clone(), |cadence| commande.argument(cadence.fils.to_string()))
    }

    /// L'écriture d'une version par l'outil du moteur, tout au processeur.
    async fn quantifier(&self, demande: &AEcrire<'_>, annulation: &Annulation, dire: Dire<'_>) -> Result<(), Probleme> {
        let mut liste = String::new();
        for (nom, genre) in &demande.types {
            let _ = writeln!(liste, "{}={genre}", motif(nom));
        }
        if let Some(dossier) = demande.liste.parent() {
            std::fs::create_dir_all(dossier).map_err(Probleme::interne)?;
        }
        std::fs::write(demande.liste, liste).map_err(Probleme::interne)?;
        let place = ecriture(demande.tenseurs, axolithe_machine::direct::memoire_vive().1);
        let commande = commande(&self.ecrire, &self.moteur, None).arguments(permission(demande.tenseurs));
        let mut commande = commande.lit_en_place(place.en_place);
        if let Some(importance) = demande.importance {
            commande = commande.argument("--imatrix").argument(importance);
        }
        let commande = commande
            .argument("--tensor-type-file")
            .argument(demande.liste)
            .arguments(["--max-buffer-size", &en_mio(place.tampon)]);
        let marquer = |commande: Commande, (cle, valeur): &(&str, String)| {
            commande.arguments(["--override-kv", &format!("{cle}={valeur}")])
        };
        let commande = demande.marques.iter().fold(commande, marquer);
        let commande = commande
            .argument(demande.original)
            .argument(demande.sortie)
            .argument(demande.ensemble.nom);
        let lire = |ligne: &str| {
            if let Some((nom, genre)) = ecrit(ligne) {
                dire(Avancee::Ecrit(&nom, &genre));
            }
        };
        let Fin::Ratee(mots) = suivre(commande, annulation, lire).await? else {
            return Ok(());
        };
        let nom = demande.original.file_name().unwrap_or_default().to_string_lossy();
        Err(Probleme::new(Code::ConversionRatee).avec("fichier", nom).cause(mots))
    }

    /// De quoi comparer une version à son original, dont voici les `reponses`. Les textes se posent à côté de `ici`.
    pub async fn a_comparer(&self, ici: &Path, reponses: PathBuf) -> Result<Comparaison, Probleme> {
        let texts = Textes::poser(&ici.with_file_name("juges.txt"), textes::juges()).await?;
        Ok(Comparaison {
            engine: self.dossier(),
            length: recette().morceau,
            juges: Juges {
                texts,
                answers: reponses,
            },
        })
    }

    /// Ce que répond un outil qui n'écrit rien ; rien s'il a échoué, ou n'a pas répondu à temps.
    async fn repondre(&self, commande: Commande) -> Option<String> {
        let reponse = commande::repondre(commande, DELAI, LISTE).await?;
        (reponse.code == Some(0)).then_some(reponse.sortie)
    }
}

impl Ecrivain for Atelier {
    fn ecrire<'a>(
        &'a self,
        demande: &'a AEcrire<'a>,
        annulation: &'a Annulation,
        dire: Dire<'a>,
    ) -> BoxFuture<'a, Result<Jugee, Probleme>> {
        let ecrit = self.quantifier(demande, annulation, dire);
        ecrit.map(|ecrit| ecrit.map(|()| Jugee::default())).boxed()
    }
}

#[cfg(test)]
mod essais;
