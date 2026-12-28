//! L'attente de l'ouverture du modèle sur une version de llama.cpp à l'essai.

use std::time::Duration;

use tokio::time::Instant;

/// Plus long que le plus long chargement qui avance (45 minutes, `llama/patience.rs`) : le moteur s'arrête de lui-même quand il
/// n'avance plus, et ce n'est pas à l'essai d'une version d'en juger avant lui.
const AU_PLUS: Duration = Duration::from_secs(50 * 60);

/// Attend que le modèle ne soit plus en chargement.
pub(super) async fn attendre(en_chargement: impl Fn() -> bool) {
    let fin = Instant::now() + AU_PLUS;
    while en_chargement() && Instant::now() < fin {
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Un gros modèle sur un disque dur met plus de cinq minutes et demie à s'ouvrir : la nouvelle version n'est pas en panne.
    #[tokio::test(start_paused = true)]
    async fn un_chargement_long_est_attendu() {
        let debut = Instant::now();
        let vingt_minutes = Duration::from_secs(20 * 60);
        attendre(|| debut.elapsed() < vingt_minutes).await;
        assert!(debut.elapsed() >= vingt_minutes, "{:?}", debut.elapsed());
    }
}
