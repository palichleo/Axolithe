//! Axolithe, les extensions : le client MCP (Model Context Protocol). Une extension est un programme lancé sur cet ordinateur,
//! qui parle sur son entrée et sa sortie, ou un service à une adresse (HTTP). Elle donne des outils ; ses autres possibilités
//! (ressources, consignes) ne sont pas demandées.
//!
//! - `configuration` : ce que l'utilisateur colle (`mcpServers`), et ce qui en est secret.
//! - `outils` : ce qu'une extension dit de ses outils et ce qu'elle rend, tenu et nettoyé : des données, jamais des ordres.
//! - `client` : une extension ouverte. Il parle les deux époques du protocole : sans poignée de main (2026-07-28), et avec
//!   (2025-11-25 et avant), reconnues comme la spécification le dit.
//! - `gerance` : toutes celles qui sont ouvertes, lancées quand on s'en sert, refermées quand on ne s'en sert plus.
//! - `erreur` : ce qui n'a pas marché, avec ce que le modèle en lit.
//!
//! Cette crate ne demande aucun accord et n'en connaît aucun : qui l'appelle l'a déjà. Une extension est un programme d'ailleurs :
//! rien de ce qu'elle dit d'elle-même n'est cru ici, rien de ce qu'elle fait (se taire, inonder, mourir) ne bloque qui l'appelle.
//!
//! Laissé de côté exprès : le transport de 2024 (HTTP+SSE, déprécié), reprendre un flux coupé (retiré du protocole en 2026), la
//! connexion par le navigateur (OAuth).

mod client;
pub mod configuration;
mod erreur;
mod flux;
mod gerance;
mod lances;
mod message;
mod outils;
mod reseau;
mod tuyau;

pub use client::{Client, Connue, Delais};
pub use configuration::{Configuration, Lien, Secrets};
pub use erreur::Erreur;
pub use gerance::{Extensions, Fait, Vue};
pub use lances::fichiers_lances;
pub use outils::{Fichier, Outil, Resultat};
