//! Une extension qui est un programme de cet ordinateur : un message par ligne, sur son entrée et sa sortie.
//!
//! - Elle est lancée comme une commande de l'agent (`Commande::de_l_agent`) : le serveur d'Axolithe ne lui répond pas. Elle ne reçoit
//!   de l'environnement que ce qu'il faut pour tourner, et ce que sa configuration lui donne.
//! - Un fil lit tout ce qu'elle écrit, un autre lui écrit : elle peut inonder, ou ne plus lire, sans rien bloquer d'autre.
//! - Une demande lâchée (arrêtée, trop longue, abandonnée par qui l'attendait) lui est dite annulée.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axolithe_core::Annulation;
use axolithe_machine::processus::{self, Commande, Enfant, Lignes};
use axolithe_machine::programme;
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{ChildStderr, ChildStdin, ChildStdout};
use tokio::sync::{Notify, mpsc, oneshot};
use tokio::time::Instant;

use crate::message::{self, Recu, Refus};
use crate::{Erreur, Secrets};

/// Le plus grand message lu : une image de plusieurs mégaoctets y tient, en base64.
pub(crate) const MESSAGE_MAX: usize = 16 * 1024 * 1024;
/// Ce qui se garde de ses erreurs, pour les montrer.
const ERREURS_GARDEES: usize = 16 * 1024;
/// Elle est lue à ce débit au plus : au-delà, elle attend.
const PAR_PAUSE: usize = 4 * 1024 * 1024;
const PAUSE: Duration = Duration::from_millis(200);
/// Sourde à la fin de son entrée, elle a encore ce temps sous Linux et Mac, où un signal le lui dit ; puis elle est coupée.
const DERNIER_DELAI: Duration = Duration::from_millis(300);
/// Les messages qui attendent d'être écrits, au plus.
const A_ECRIRE: usize = 64;

/// Ce qu'une demande attend.
struct Attente {
    fin: oneshot::Sender<Result<Value, Fin>>,
    avancee: Arc<Notify>,
}

/// Comment une demande finit sans sa réponse, ou avec un refus.
#[derive(Debug)]
pub(crate) enum Fin {
    Refusee(Refus),
    TropGros,
}

type Attentes = Arc<Mutex<HashMap<i64, Attente>>>;

fn tenir<T>(verrou: &Mutex<T>) -> MutexGuard<'_, T> {
    verrou.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Une réponse, ou un refus que l'appelant peut avoir à lire de près.
pub(crate) type Repondu = Result<Value, Refus>;

pub(crate) struct Tuyau {
    /// Rien : fermée.
    entree: Mutex<Option<mpsc::Sender<String>>>,
    attentes: Attentes,
    suivant: AtomicI64,
    enfant: tokio::sync::Mutex<Enfant>,
    /// Donné quand elle n'écrit plus rien : elle s'est arrêtée.
    finie: Annulation,
    erreurs: Arc<Mutex<String>>,
    /// Donné quand elle n'écrit plus d'erreurs.
    erreurs_finies: Annulation,
}

/// Le temps donné à une demande : entre deux nouvelles, et en tout.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Temps {
    pub silence: Duration,
    pub total: Duration,
}

/// La demande `id`, oubliée quand ceci est lâché, et dite annulée si elle n'avait pas fini.
struct EnCours<'a> {
    tuyau: &'a Tuyau,
    id: i64,
    /// Elle peut s'annuler (`initialize`, non : la spécification l'interdit).
    annulable: bool,
}

impl Drop for EnCours<'_> {
    fn drop(&mut self) {
        let restait = tenir(&self.tuyau.attentes).remove(&self.id).is_some();
        if restait && self.annulable && !self.tuyau.finie.est_annulee() {
            self.tuyau.dire(&message::abandon(self.id));
        }
    }
}

impl Tuyau {
    /// Lance le programme `quoi`.
    pub async fn lancer(
        quoi: PathBuf,
        arguments: Vec<String>,
        dossier: PathBuf,
        secrets: &Secrets,
    ) -> Result<Tuyau, Erreur> {
        let mut commande = Commande::new(quoi)
            .arguments(arguments)
            .dossier(dossier)
            .environnement_reduit()
            .avec_entree()
            .de_l_agent();
        // Un script lancé par `npx` cherche `node` là où `npx` a été trouvé.
        commande = commande.variable("PATH", programme::chemins());
        for (nom, valeur) in &secrets.variables {
            commande = commande.variable(nom, valeur);
        }
        let mut enfant = processus::lancer(commande)
            .await
            .map_err(|erreur| Erreur::PasLance(erreur.to_string()))?;
        let (Some(entree), Some(sortie), Some(erreurs)) = (enfant.entree(), enfant.sortie(), enfant.erreurs()) else {
            return Err(Erreur::PasLance("no pipe to talk to it".into()));
        };
        let (envoi, a_ecrire) = mpsc::channel(A_ECRIRE);
        let tuyau = Tuyau {
            entree: Mutex::new(Some(envoi.clone())),
            attentes: Attentes::default(),
            suivant: AtomicI64::new(1),
            enfant: tokio::sync::Mutex::new(enfant),
            finie: Annulation::new(),
            erreurs: Arc::default(),
            erreurs_finies: Annulation::new(),
        };
        tokio::spawn(ecrire(entree, a_ecrire));
        let finies = tuyau.erreurs_finies.clone();
        tokio::spawn(garder_les_erreurs(erreurs, tuyau.erreurs.clone(), finies));
        // Le lecteur ne tient pas l'entrée ouverte : fermée, elle l'est pour de bon.
        tokio::spawn(lire(
            sortie,
            tuyau.attentes.clone(),
            envoi.downgrade(),
            tuyau.finie.clone(),
        ));
        Ok(tuyau)
    }

    /// Un identifiant neuf.
    pub fn numero(&self) -> i64 {
        self.suivant.fetch_add(1, Ordering::Relaxed)
    }

    /// Écrit `message` s'il reste de la place : une extension qui ne lit plus n'a pas à retenir qui lui parle.
    pub fn dire(&self, message: &Value) {
        if let Some(entree) = &*tenir(&self.entree) {
            let _ = entree.try_send(message.to_string());
        }
    }

    pub fn est_vivante(&self) -> bool {
        !self.finie.est_annulee()
    }

    /// La fin de ce qu'elle a écrit sur ses erreurs.
    pub fn erreurs(&self) -> String {
        tenir(&self.erreurs).clone()
    }

    /// Ce qu'elle a écrit avant de s'arrêter, lu jusqu'au bout.
    pub async fn derniers_mots(&self) -> String {
        let _ = tokio::time::timeout(Duration::from_secs(1), self.erreurs_finies.annulee()).await;
        self.erreurs()
    }

    /// Fait la demande `id` et attend sa réponse. `annulable` : l'abandonner se dit à l'extension.
    pub async fn demander(
        &self,
        id: i64,
        demande: &Value,
        annulable: bool,
        temps: Temps,
        annulation: &Annulation,
    ) -> Result<Repondu, Erreur> {
        let (fin, mut finie) = oneshot::channel();
        let avancee = Arc::new(Notify::new());
        tenir(&self.attentes).insert(
            id,
            Attente {
                fin,
                avancee: avancee.clone(),
            },
        );
        let _en_cours = EnCours {
            tuyau: self,
            id,
            annulable,
        };
        let debut = Instant::now();
        let au_plus = debut + temps.total;
        let entree = tenir(&self.entree).clone();
        let parti = async {
            match entree {
                Some(entree) => entree.send(demande.to_string()).await.is_ok(),
                None => false,
            }
        };
        tokio::select! {
            biased;
            () = annulation.annulee() => return Err(Erreur::Interrompu),
            parti = parti => if !parti { return Err(self.arretee(false).await) },
            () = tokio::time::sleep(temps.silence) => return Err(Erreur::Delai(debut.elapsed())),
        }
        let mut limite = au_plus.min(Instant::now() + temps.silence);
        loop {
            tokio::select! {
                biased;
                () = annulation.annulee() => return Err(Erreur::Interrompu),
                fin = &mut finie => return match fin {
                    Ok(Ok(resultat)) => Ok(Ok(resultat)),
                    Ok(Err(Fin::Refusee(refus))) => Ok(Err(refus)),
                    Ok(Err(Fin::TropGros)) => Err(Erreur::TropGros),
                    Err(_) => Err(self.arretee(true).await),
                },
                () = self.finie.annulee() => {
                    // Sa réponse a pu arriver juste avant sa fin.
                    match finie.try_recv() {
                        Ok(Ok(resultat)) => return Ok(Ok(resultat)),
                        Ok(Err(Fin::Refusee(refus))) => return Ok(Err(refus)),
                        Ok(Err(Fin::TropGros)) => return Err(Erreur::TropGros),
                        Err(_) => return Err(self.arretee(true).await),
                    }
                }
                () = avancee.notified() => limite = au_plus.min(Instant::now() + temps.silence),
                () = tokio::time::sleep_until(limite) => return Err(Erreur::Delai(debut.elapsed())),
            }
        }
    }

    /// Elle s'est arrêtée : son code, si le système le dit vite.
    async fn arretee(&self, partie: bool) -> Erreur {
        let code = tokio::time::timeout(Duration::from_secs(1), async {
            self.enfant.lock().await.attendre().await
        })
        .await;
        Erreur::Arretee {
            code: code.ok().and_then(Result::ok).and_then(|fin| fin.code()),
            partie,
        }
    }

    /// Ferme son entrée, lui laisse `delai` pour finir, puis l'arrête avec tout ce qu'elle a lancé.
    pub async fn fermer(&self, delai: Duration) {
        tenir(&self.entree).take();
        let mut enfant = self.enfant.lock().await;
        // Son entrée fermée est le seul signe que toutes lisent : elle a le temps de le lire avant qu'un autre lui parvienne.
        if tokio::time::timeout(delai, enfant.attendre()).await.is_err()
            && let Err(erreur) = enfant.arreter(DERNIER_DELAI).await
        {
            tracing::warn!("Une extension ne s'arrête pas : {erreur}");
        }
        self.finie.annuler();
    }
}

/// Écrit chaque message sur une ligne, jusqu'à ce que plus personne n'en envoie : l'entrée se ferme alors.
async fn ecrire(mut entree: ChildStdin, mut a_ecrire: mpsc::Receiver<String>) {
    while let Some(mut ligne) = a_ecrire.recv().await {
        ligne.push('\n');
        if entree.write_all(ligne.as_bytes()).await.is_err() || entree.flush().await.is_err() {
            return;
        }
    }
}

/// Garde la fin de ce qui vient de `flux`.
async fn garder_les_erreurs(mut flux: ChildStderr, gardees: Arc<Mutex<String>>, finies: Annulation) {
    let mut morceau = vec![0; 8 * 1024];
    while let Ok(lus @ 1..) = flux.read(&mut morceau).await {
        let mut gardees = tenir(&gardees);
        gardees.push_str(&String::from_utf8_lossy(&morceau[..lus]));
        garder_la_fin(&mut gardees, ERREURS_GARDEES);
    }
    finies.annuler();
}

/// Les derniers `max` octets de `texte`, depuis le début d'une ligne : la fin d'une clé coupée ne se reconnaîtrait plus.
fn garder_la_fin(texte: &mut String, max: usize) {
    if texte.len() <= max {
        return;
    }
    let mut debut = texte.len() - max;
    while !texte.is_char_boundary(debut) {
        debut += 1;
    }
    let ligne = texte[debut..].find('\n').map(|ligne| debut + ligne + 1);
    texte.drain(..ligne.filter(|ligne| *ligne < texte.len()).unwrap_or(debut));
}

/// Lit tout ce qu'elle écrit, et le donne à qui l'attend ; `finie` est donné à la fin.
async fn lire(sortie: ChildStdout, attentes: Attentes, entree: mpsc::WeakSender<String>, finie: Annulation) {
    let mut lignes = Lignes::avec_limite(sortie, MESSAGE_MAX);
    let mut depuis_la_pause = 0;
    let mut debut = Instant::now();
    while let Ok(Some(ligne)) = lignes.suivante().await {
        depuis_la_pause += ligne.len() + 1;
        if depuis_la_pause >= PAR_PAUSE {
            tokio::time::sleep(PAUSE.saturating_sub(debut.elapsed())).await;
            (depuis_la_pause, debut) = (0, Instant::now());
        }
        if lignes.coupee() {
            // On ne sait plus à quelle demande elle répondait : aucune de celles qui attendent ne peut s'y fier.
            for (_, attente) in tenir(&attentes).drain() {
                let _ = attente.fin.send(Err(Fin::TropGros));
            }
            continue;
        }
        // Ce qui n'est pas du JSON est souvent ce que `npx` raconte avant elle.
        let Some(recu) = serde_json::from_str(&ligne).ok().and_then(message::lire) else {
            continue;
        };
        match recu {
            Recu::Reponse { id: Some(id), resultat } => {
                // Une réponse à une demande abandonnée n'attend plus personne.
                if let Some(attente) = tenir(&attentes).remove(&id) {
                    let _ = attente.fin.send(resultat.map_err(Fin::Refusee));
                }
            }
            Recu::Avancee(jeton) => {
                if let Some(attente) = tenir(&attentes).get(&jeton) {
                    attente.avancee.notify_one();
                }
            }
            Recu::Demande { id, methode } => {
                if let Some(entree) = entree.upgrade() {
                    let _ = entree.try_send(message::reponse_a(&id, &methode).to_string());
                }
            }
            Recu::Reponse { id: None, .. } | Recu::Avis => {}
        }
    }
    finie.annuler();
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn la_fin_gardee_commence_au_debut_d_une_ligne() {
        for max in [22, 14, 8] {
            let mut texte = "jeton é-secret-long\nprêt\n".to_owned();
            garder_la_fin(&mut texte, max);
            assert_eq!(texte, "prêt\n", "{max}");
        }
        // Une seule ligne, plus longue que la place : sa fin.
        let mut texte = "ab été".to_owned();
        garder_la_fin(&mut texte, 4);
        assert_eq!(texte, "té");
    }
}
