//! Lancer un outil (ceux du moteur, la fabrique) et suivre ce qu'il écrit : à mesure, pour qui le lit ; ses derniers mots, pour dire pourquoi il s'arrête.

use std::future::Future;
use std::time::Duration;

use axolithe_core::{Annulation, Code, Probleme};
use axolithe_machine::processus::{self, Commande, Enfant};
use futures_util::stream::{self, Stream, StreamExt};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

/// Ce qui est gardé de ses derniers mots.
const FIN: usize = 4000;
/// Le temps donné à un outil pour s'arrêter de lui-même : il finit de juger ce qu'il a commencé, et le note.
const REPIT: Duration = Duration::from_secs(60);
/// Entre deux regards sur ce qui avance sans rien dire.
const PAS: Duration = Duration::from_millis(500);

/// Comment un outil a fini.
pub enum Fin {
    Reussie,
    /// Ses derniers mots.
    Ratee(String),
}

/// Ce qu'il écrit, à mesure, et sur laquelle de ses deux sorties.
type Ecrits = (Sortie, Vec<u8>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sortie {
    Dite,
    Erreurs,
}

fn ecouter(enfant: &mut Enfant) -> mpsc::UnboundedReceiver<Ecrits> {
    async fn passer(sortie: Sortie, flux: Option<impl AsyncRead + Unpin>, envoyer: mpsc::UnboundedSender<Ecrits>) {
        let Some(mut flux) = flux else { return };
        let mut tampon = [0u8; 8192];
        while let Ok(lus @ 1..) = flux.read(&mut tampon).await {
            if envoyer.send((sortie, tampon[..lus].to_vec())).is_err() {
                return;
            }
        }
    }
    let (envoyer, recevoir) = mpsc::unbounded_channel();
    tokio::spawn(passer(Sortie::Dite, enfant.sortie(), envoyer.clone()));
    tokio::spawn(passer(Sortie::Erreurs, enfant.erreurs(), envoyer));
    recevoir
}

/// Les lignes que finissent ces octets, chaque sortie ayant la sienne en cours : un bout d'erreur ne se colle pas à ce que l'autre dit.
#[derive(Default)]
struct Lignes {
    dite: Vec<u8>,
    erreurs: Vec<u8>,
}

impl Lignes {
    fn suivre(&mut self, sortie: Sortie, lus: &[u8], mut lire: impl FnMut(&str)) {
        let ligne = match sortie {
            Sortie::Dite => &mut self.dite,
            Sortie::Erreurs => &mut self.erreurs,
        };
        ligne.extend_from_slice(lus);
        while let Some(fin) = ligne.iter().position(|octet| *octet == b'\n') {
            let entiere: Vec<u8> = ligne.drain(..=fin).collect();
            lire(String::from_utf8_lossy(&entiere).trim_end());
        }
    }
}

/// Lance l'outil et passe à `lire` chaque ligne qu'il écrit ; arrêté si on l'annule, aussitôt, ou en gardant son travail s'il sait le
/// faire (`Commande::s_interrompt`). Les gros fichiers qu'il lit ne prennent pas la mémoire des autres programmes.
pub async fn suivre(commande: Commande, annulation: &Annulation, lire: impl FnMut(&str)) -> Result<Fin, Probleme> {
    suivre_en_demandant(commande, annulation, stream::empty(), lire).await
}

/// De même, d'un outil à qui l'on demande quelque chose pendant qu'il travaille : chaque demande, une ligne, va sur son entrée
/// (`Commande::avec_entree`).
pub async fn suivre_en_demandant(
    commande: Commande,
    annulation: &Annulation,
    demandes: impl Stream<Item = String>,
    mut lire: impl FnMut(&str),
) -> Result<Fin, Probleme> {
    let garde = commande.est_interruptible();
    let mut enfant = processus::lancer(commande).await.map_err(Probleme::interne)?;
    let (mut sorties, mut entree) = (ecouter(&mut enfant), enfant.entree());
    tokio::pin!(demandes);
    let (mut gardes, mut lignes) = (Vec::new(), Lignes::default());
    let mut battement = tokio::time::interval(PAS * 4);
    loop {
        tokio::select! {
            _ = battement.tick() => enfant.rendre_les_fichiers(),
            lus = sorties.recv() => {
                let Some((sortie, lus)) = lus else { break };
                gardes.extend_from_slice(&lus);
                let trop = gardes.len().saturating_sub(FIN);
                gardes.drain(..trop);
                lignes.suivre(sortie, &lus, &mut lire);
            }
            Some(demande) = demandes.next() => {
                // (Il a fini avant de l'entendre : il n'y a plus rien à lui demander.)
                if let Some(entree) = &mut entree {
                    let _ = entree.write_all(format!("{demande}\n").as_bytes()).await;
                }
            }
            () = annulation.annulee() => {
                let _ = if garde { enfant.arreter_doucement(REPIT).await } else { enfant.tuer().await };
                return Err(Probleme::new(Code::OperationAnnulee));
            }
        }
    }
    let fin = enfant.attendre().await.map_err(Probleme::interne)?;
    if fin.success() {
        return Ok(Fin::Reussie);
    }
    Ok(Fin::Ratee(String::from_utf8_lossy(&gardes).into_owned()))
}

/// Mène ce travail à son bout, et regarde de temps en temps où il en est.
pub async fn en_regardant<T>(travail: impl Future<Output = T>, mut regarder: impl FnMut()) -> T {
    tokio::pin!(travail);
    loop {
        tokio::select! {
            fini = &mut travail => return fini,
            () = tokio::time::sleep(PAS) => regarder(),
        }
    }
}

/// La part écrite d'un fichier qui en pèsera `octets`.
pub fn part_ecrite(fichier: &std::path::Path, octets: u64) -> f64 {
    let ecrits = std::fs::metadata(fichier).map_or(0, |infos| infos.len());
    (ecrits as f64 / octets.max(1) as f64).min(1.0)
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn un_bout_d_erreur_ne_casse_pas_ce_qui_se_dit() {
        let (mut lignes, mut lues) = (Lignes::default(), Vec::new());
        for (sortie, octets) in [
            (Sortie::Dite, "{\"read\": "),
            (Sortie::Erreurs, "Traceback (most "),
            (Sortie::Dite, "[[1, 2]]}\r\n{\"short\": [\"memory\"]}\n"),
            (Sortie::Erreurs, "recent call last)\nMemoryError"),
        ] {
            lignes.suivre(sortie, octets.as_bytes(), |ligne| lues.push(ligne.to_string()));
        }
        assert_eq!(
            lues,
            [
                r#"{"read": [[1, 2]]}"#,
                r#"{"short": ["memory"]}"#,
                "Traceback (most recent call last)"
            ]
        );
    }
}
