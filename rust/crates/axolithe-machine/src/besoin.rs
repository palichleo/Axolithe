//! Un autre programme a-t-il besoin de la carte où nos moteurs tiennent un modèle ? Aucun nom de jeu : ce que le système
//! dit de l'écran et de la carte, et rien d'autre. Au moindre doute, non : manquer un jeu gêne moins que ranger un
//! modèle pour rien.
//!
//! - `regle` : la règle, sans rien lire.
//! - `siens` : ce qui est à Axolithe parmi les programmes qui tournent.
//! - `suivi` : ce qui dure assez pour compter, et quand regarder de nouveau.
//! - `windows`, `linux` : la lecture. Ailleurs (Mac), rien ne se lit, et la réponse est toujours non.

mod regle;
mod siens;
mod suivi;

#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(test)]
mod essais;

pub use regle::{Avis, Programme, Raison, Vue, juger};
pub use siens::{Programmes, Siens};
pub use suivi::{PAS, Suivi};

/// L'écran et la carte se lisent-ils sur ce système ?
pub const SE_LIT: bool = cfg!(any(windows, target_os = "linux"));

/// L'écran et la carte, maintenant. `siens` n'est demandé que si un programme peut avoir besoin de la carte.
#[cfg(windows)]
pub async fn regarder(siens: impl FnOnce() -> Siens + Send + 'static) -> Vue {
    // (La lecture dort entre deux relevés : à part des fils qui servent la page.)
    tokio::task::spawn_blocking(move || windows::regarder(siens))
        .await
        .unwrap_or(Vue::Illisible)
}

#[cfg(target_os = "linux")]
pub async fn regarder(siens: impl FnOnce() -> Siens + Send + 'static) -> Vue {
    linux::regarder(&crate::commande::lire_systeme(), siens).await
}

#[cfg(not(any(windows, target_os = "linux")))]
pub async fn regarder(_siens: impl FnOnce() -> Siens + Send + 'static) -> Vue {
    Vue::Illisible
}
