//! Un client pour le serveur d'un essai, qui garde sa connexion d'une demande à la suivante. Avec une connexion neuve à chaque
//! fois, un essai qui regarde un état cinquante fois par seconde en laissait des milliers derrière lui, et Windows n'en avait plus
//! à donner à aucun programme (erreur 10055).

use std::io;
use std::net::SocketAddr;
use std::sync::{Mutex, PoisonError};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::AU_PLUS;

/// Une réponse entière.
#[derive(Debug)]
pub struct Reponse {
    pub statut: u16,
    pub corps: Vec<u8>,
}

#[derive(Debug)]
pub struct Client {
    adresse: SocketAddr,
    jeton: String,
    /// La dernière connexion, quand personne ne s'en sert.
    libre: Mutex<Option<TcpStream>>,
}

impl Client {
    pub fn nouveau(adresse: SocketAddr, jeton: &str) -> Client {
        Client {
            adresse,
            jeton: jeton.to_string(),
            libre: Mutex::new(None),
        }
    }

    /// `ligne` : « GET /api/… ». Le corps, en JSON, peut être vide.
    pub async fn demander(&self, ligne: &str, corps: &str) -> io::Result<Reponse> {
        let demande = format!(
            "{ligne} HTTP/1.1\r\nContent-Length: {}\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\n\r\n{corps}",
            corps.len(),
            self.adresse.port(),
            self.jeton
        );
        // Le serveur a pu fermer celle qu'on gardait : une neuve la remplace.
        if let Some(gardee) = self.prendre()
            && let Some(reponse) = self.parler(gardee, &demande).await?
        {
            return Ok(reponse);
        }
        let neuve = TcpStream::connect(self.adresse).await?;
        let reponse = self.parler(neuve, &demande).await?;
        reponse.ok_or_else(|| io::ErrorKind::ConnectionReset.into())
    }

    fn prendre(&self) -> Option<TcpStream> {
        self.libre.lock().unwrap_or_else(PoisonError::into_inner).take()
    }

    /// Envoie la demande et lit sa réponse ; la connexion est gardée quand le serveur la laisse ouverte. Rien : elle était fermée, et
    /// le serveur n'a rien lu.
    async fn parler(&self, mut flux: TcpStream, demande: &str) -> io::Result<Option<Reponse>> {
        let echange = async {
            let mut octets = Vec::new();
            if flux.write_all(demande.as_bytes()).await.is_err() {
                return Ok(None);
            }
            let fin = loop {
                if let Some(fin) = octets.windows(4).position(|quatre| quatre == b"\r\n\r\n") {
                    break fin;
                }
                match flux.read_buf(&mut octets).await {
                    Ok(0) | Err(_) if octets.is_empty() => return Ok(None),
                    Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                    Ok(_) => {}
                    Err(erreur) => return Err(erreur),
                }
            };
            let tete = String::from_utf8_lossy(&octets[..fin]).to_ascii_lowercase();
            let champ = |nom: &str| {
                tete.lines()
                    .find_map(|ligne| Some(ligne.strip_prefix(nom)?.strip_prefix(':')?.trim().to_string()))
            };
            let statut = tete.split(' ').nth(1).and_then(|dit| dit.parse().ok());
            let (Some(statut), None) = (statut, champ("transfer-encoding")) else {
                return Err(io::Error::new(io::ErrorKind::InvalidData, tete));
            };
            let mut corps = octets.split_off(fin + 4);
            let longueur = champ("content-length").and_then(|dite| dite.parse::<usize>().ok());
            if let Some(longueur) = longueur {
                let deja = corps.len().min(longueur);
                corps.resize(longueur, 0);
                flux.read_exact(&mut corps[deja..]).await?;
            } else {
                flux.read_to_end(&mut corps).await?;
            }
            let gardee = longueur.is_some() && champ("connection").as_deref() != Some("close");
            Ok(Some((Reponse { statut, corps }, gardee)))
        };
        let lu = tokio::time::timeout(AU_PLUS, echange).await??;
        Ok(lu.map(|(reponse, gardee)| {
            if gardee {
                *self.libre.lock().unwrap_or_else(PoisonError::into_inner) = Some(flux);
            }
            reponse
        }))
    }
}
