//! La page que le modèle a écrite sans la montrer (27/12) : un petit modèle finit souvent sa réponse là, et l'utilisateur ne voit
//! rien. Axolithe la montre alors lui-même, une seule, la dernière, si elle s'ouvre telle quelle (`apercu::seule`). Le modèle
//! n'en lit rien.

use std::path::{Path, PathBuf};

use axolithe_core::Probleme;
use axolithe_outils::accord::{Contexte, Refus};
use axolithe_outils::apercu::seule;
use axolithe_outils::workspace::Workspace;
use axolithe_store::apercus;
use axolithe_store::etapes::Genre;

use super::Conduite;
use crate::changements::fichiers_laisses;

/// La page à montrer de la réponse `reponse`, si ce qu'elle contient n'a pas déjà été montré : une version de `montrees` (celles que
/// la réponse a montrées), ou dont une page d'Axolithe a pris l'image (celle d'un sous-agent).
fn a_montrer(
    historique: &Path,
    conversation: &str,
    reponse: &str,
    workspace: &Workspace,
    montrees: &[u64],
) -> Result<Option<PathBuf>, Probleme> {
    let changes = fichiers_laisses(historique, conversation, reponse)?;
    let Some(page) = seule::a_montrer(workspace, &changes) else {
        return Ok(None);
    };
    let Some(contenu) = apercus::fichier(&page.to_string_lossy()) else {
        return Ok(None);
    };
    let dite = workspace.afficher(page);
    let images = apercus::images(historique, conversation)?;
    let montree = apercus::liste(historique, conversation)?.iter().any(|version| {
        workspace.afficher(Path::new(&version.chemin)) == dite
            && version.a_ce_contenu(&contenu)
            && (montrees.contains(&version.numero.into()) || images.iter().any(|(numero, _)| *numero == version.numero))
    });
    Ok((!montree).then(|| page.to_owned()))
}

impl Conduite {
    /// La réponse est finie : sa dernière page, si elle ne l'a pas montrée. Rien de ce qui manque ici ne la fait échouer.
    pub(super) async fn montrer_quand_meme(&mut self) {
        let Some(boite) = self.agent.clone().filter(|_| self.famille.is_none()) else {
            return;
        };
        let etapes = self.donnees().etapes;
        let montrees: Vec<u64> = etapes
            .iter()
            .filter_map(|etape| etape["apercu"]["numero"].as_u64())
            .collect();
        let (historique, conversation, reponse, workspace) = (
            self.services.historique_dossier.clone(),
            self.vivant.conversation.clone(),
            self.vivant.id.clone(),
            boite.workspace.clone(),
        );
        let trouvee =
            tokio::task::spawn_blocking(move || a_montrer(&historique, &conversation, &reponse, &workspace, &montrees))
                .await;
        let page = match trouvee.map_err(Probleme::interne).and_then(|trouvee| trouvee) {
            Ok(Some(page)) => page,
            Ok(None) => return,
            Err(probleme) => return tracing::warn!("Page laissée sans la montrer : {probleme}"),
        };
        self.vivant
            .etape_commence(Genre::Montre, &boite.workspace.afficher(&page));
        let annulation = self.vivant.annulation.clone();
        let contexte = Contexte {
            accord: &Refus,
            annulation: &annulation,
            lanceur: None,
            messager: None,
            ecoute: None,
            temoin: None,
        };
        match seule::montrer(&boite, &page, &contexte).await {
            Ok(Some(sortie)) => {
                self.vivant
                    .etape_apercu(crate::agent::apercu(&sortie.detail, &sortie.rendu));
                self.vivant.etape_finie(Some(&sortie.detail));
            }
            Ok(None) | Err(_) => self.vivant.etape_oubliee(),
        }
    }
}
