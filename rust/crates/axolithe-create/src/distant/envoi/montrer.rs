//! Ce que « Créer » enverrait, lu avant l'accord.

use axolithe_core::{Code, Probleme};

use crate::distant::Distant;
use crate::distant::modele::Fichier;

impl Distant {
    /// L'image de rang `rang` que « Créer » enverra pour la proposition `requete` : les octets mêmes qui partiront, pas ce que le
    /// modèle en dit.
    pub async fn image_a_envoyer(&self, requete: &str, rang: usize) -> Result<Fichier, Probleme> {
        let proposition = self.proposition(requete);
        let proposition = proposition.ok_or_else(|| Probleme::new(Code::CloudAppelExpire))?;
        let fichiers = self.fichiers(&proposition).await?;
        let image = fichiers.into_iter().flat_map(|(_, lus)| lus).nth(rang);
        image.ok_or_else(|| Probleme::new(Code::CloudImageIntrouvable))
    }
}
