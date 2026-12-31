//! Le moteur Python des créations (runner/), piloté d'ici, et son environnement privé.
//!
//! - `moteur` : le processus et son protocole (lib/generation-worker.mjs), `protocole` : les lignes échangées.
//! - `environnement` : uv, son Python, les bibliothèques (lib/python-environment.mjs).
//! - `suivie` : la même préparation, son avancée dite à qui la demande.
//! - `fabrique` : un modèle de chat étudié et réécrit par les cartes (runner/factory), dans une commande à part.
//! - `lora` : un LoRA publié pour un LLM, préparé pour llama.cpp (runner/lora_to_gguf.py), de même.
//! - `service` : ce que le reste d'Axolithe en voit (`MoteurPython` : préparer, créer, annuler, libérer, état).
//! - `materiel` : ce qui rend la création locale possible ici ou non ; `progression`, `echec` : la barre et les
//!   échecs dits à l'utilisateur. Les versions pour les Paramètres : `axolithe_machine::composants`.

mod chrono;
pub mod echec;
pub mod environnement;
pub mod etat;
mod eveil;
pub mod fabrique;
pub mod lora;
pub mod materiel;
pub mod moteur;
pub mod progression;
pub mod protocole;
pub mod service;
mod suivie;

pub use service::{MoteurPython, OptionsMoteurPython, ReglagesMoteur};
