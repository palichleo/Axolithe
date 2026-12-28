//! Le coffre d'un parcours : ouvert avant que rien n'y soit écrit, et vidé de ce qu'il y a posé quand il est annulé.

use axolithe_core::Probleme;
use axolithe_core::coffre::ChoixCoffre;

use super::Parcours;
use crate::configuration::Axolithe;
use crate::trousseau::Trousseau;

impl Parcours {
    /// Ce qu'il tenait déjà se note à sa première ouverture.
    pub(super) async fn trousseau(&self) -> Result<&Trousseau, Probleme> {
        let (choix, donnees) = (self.coffre, self.choix.emplacements.donnees.clone());
        // Une installation d'essai ne retire jamais rien du coffre du système (`entretien`, `son_coffre`).
        let d_essai = choix == ChoixCoffre::Systeme && self.choix.emplacements.configuration_redirigee;
        self.trousseau
            .get_or_try_init(|| async move {
                tokio::task::spawn_blocking(move || {
                    let coffre = choix.ouvrir(&donnees);
                    if d_essai {
                        Trousseau::intouchable(coffre)
                    } else {
                        Trousseau::de(coffre)
                    }
                })
                .await
                .map_err(Probleme::interne)
            })
            .await
    }

    /// Ce coffre-ci, tel qu'il est : les essais y posent ce qu'un autre Axolithe aurait mis.
    #[cfg(test)]
    pub(super) fn avec_ce_coffre(&self, coffre: std::sync::Arc<dyn axolithe_core::coffre::Coffre>) {
        assert!(self.trousseau.set(Trousseau::de(coffre)).is_ok());
    }

    /// Les clés et les comptes posés pendant cette installation : retirés (ceux d'avant elle restent).
    pub(super) async fn oublier_ses_cles(&self, axolithe: Option<&Axolithe>) -> Result<(), Probleme> {
        let Some(trousseau) = self.trousseau.get().cloned() else {
            return Ok(());
        };
        // (Repris d'une ancienne version, le compte est une copie du sien : le révoquer la déconnecterait aussi.)
        if let Some(axolithe) = axolithe
            && trousseau.chatgpt_libre
            && self.choix.ancien.is_none()
        {
            axolithe.deconnecter_chatgpt().await;
        }
        let donnees = self.choix.emplacements.donnees.clone();
        tokio::task::spawn_blocking(move || trousseau.retirer_les_siennes(&donnees))
            .await
            .map_err(Probleme::interne)?
    }
}
