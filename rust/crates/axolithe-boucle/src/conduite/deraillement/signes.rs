//! À quoi se reconnaît un moteur qui a déraillé.

use futures_util::FutureExt;
use futures_util::future::BoxFuture;

use super::Deraillement;
use crate::conduite::Modeles;
use axolithe_core::{Code, Probleme};

/// Une réponse qui n'est pas allée à sa fin, sans que l'utilisateur l'arrête.
pub(in crate::conduite) struct Coupee<'a> {
    pub probleme: &'a Probleme,
    /// Le motif qu'elle répétait sans fin (`en_rond.rs`).
    pub motif: Option<String>,
    pub modeles: &'a dyn Modeles,
}

/// Une façon de dérailler.
trait Signe: Sync {
    fn lire<'a>(&self, coupee: &'a Coupee<'a>) -> BoxFuture<'a, Option<Deraillement>>;
}

const SIGNES: [&dyn Signe; 2] = [&SansFin, &Tombe];

/// Le premier signe qui se lit ; rien : elle s'est arrêtée pour une autre raison.
pub(in crate::conduite) async fn constater(coupee: Coupee<'_>) -> Option<Deraillement> {
    for signe in SIGNES {
        if let Some(deraillement) = signe.lire(&coupee).await {
            return Some(deraillement);
        }
    }
    None
}

/// Le calcul est faux : le même motif, sans fin.
struct SansFin;

impl Signe for SansFin {
    fn lire<'a>(&self, coupee: &'a Coupee<'a>) -> BoxFuture<'a, Option<Deraillement>> {
        async { coupee.motif.clone().map(Deraillement::Motif) }.boxed()
    }
}

/// Le programme s'est arrêté, sa connexion coupée.
struct Tombe;

impl Signe for Tombe {
    fn lire<'a>(&self, coupee: &'a Coupee<'a>) -> BoxFuture<'a, Option<Deraillement>> {
        async {
            let coupure = [Code::BoucleConnexionCoupee, Code::BoucleConnexionInterrompue];
            if coupee.modeles.distant() || !coupure.contains(&coupee.probleme.code) {
                return None;
            }
            coupee.modeles.chute().await.map(Deraillement::Chute)
        }
        .boxed()
    }
}
