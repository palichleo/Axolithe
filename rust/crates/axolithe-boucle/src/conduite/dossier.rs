//! Ce que l'utilisateur change pendant qu'un tour travaille : le dossier du projet, ou ce qu'un fournisseur fait sans demander
//! (`Boucle::revoir`). Le tour le prend à son geste suivant, et la question à l'écran est jugée de nouveau (`Conduite::reponse_a`) :
//! elle s'en va s'il n'y a plus rien à demander.
//!
//! Le dossier choisi est tout de suite celui où il travaille : ses outils et ses consignes sont repris, tels qu'un message neuf les
//! recevrait. L'appel dont la question attendait se refait depuis le début (il n'avait encore rien fait : un outil demande avant
//! d'agir), et ses chemins relatifs partent de ce dossier. Rien n'est accordé pour autant : ce qu'il demande est jugé comme le reste.
//!
//! Ce que cela coûte : le modèle relit la conversation une fois, à sa réponse suivante au lieu du message suivant. Ses consignes disent
//! le dossier, et elles sont au début.

use axolithe_core::Probleme;
use axolithe_store::projets;

use super::{Boucle, Conduite};

impl Boucle {
    /// L'utilisateur vient de choisir le dossier de `projet`, ou (rien) ce qu'un fournisseur fait sans demander.
    pub async fn revoir(&self, projet: Option<&str>) {
        for vivant in self.vivants.lock().await.iter() {
            if projet.is_none_or(|projet| vivant.donnees().projet == projet) {
                vivant.a_revoir.send_replace(());
            }
        }
    }
}

impl Conduite {
    /// Le dossier du projet, tel qu'il est choisi maintenant.
    pub(super) async fn dossier_choisi(&self) -> Result<Option<String>, Probleme> {
        let projet = self.projet.clone();
        let base = &self.services.base;
        base.faire(move |connexion| projets::workspace(connexion, &projet))
            .await
    }

    /// Avant un geste : les outils du dossier que l'utilisateur vient de choisir, s'il l'a fait. Vrai : ils ont changé.
    pub(super) async fn suivre_le_dossier(&mut self) -> bool {
        if !self.a_revoir.has_changed().unwrap_or(false) {
            return false;
        }
        self.a_revoir.mark_unchanged();
        self.relire_le_dossier().await
    }

    /// Les outils du dossier choisi, s'il n'est plus celui du tour. Illisible, ou disparu : ceux d'avant restent.
    pub(super) async fn relire_le_dossier(&mut self) -> bool {
        match self.dossier_choisi().await {
            Ok(choisi) if choisi == self.dossier => return false,
            Ok(_) => {}
            Err(probleme) => {
                tracing::warn!("Dossier du projet non relu : {probleme}");
                return false;
            }
        }
        // Ce qu'il a fait jusqu'ici dans les dossiers de travail d'Axolithe reçoit sa fiche : il n'y revient pas.
        self.ranger_les_dossiers();
        let avant = (self.agent.take(), self.dossier.take());
        self.lire_l_agent().await;
        if self.agent.is_none() && avant.0.is_some() {
            (self.agent, self.dossier) = avant;
            return false;
        }
        true
    }
}
