//! Un `cles.json` qui ne se lit plus est gardé à côté avant qu'un neuf ne le remplace.

use std::io;
use std::path::Path;

use super::{ABIME, ecrire_entier, restreindre};

/// Met `chemin` de côté, à la suite d'un autre déjà là : rien de ce qu'on peut encore y lire ne se perd.
pub(super) fn mettre(chemin: &Path) -> io::Result<()> {
    let cote = chemin.with_file_name(ABIME);
    let mut garde = match std::fs::read(&cote) {
        Ok(avant) => [avant.as_slice(), b"\n"].concat(),
        Err(erreur) if erreur.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(erreur) => return Err(erreur),
    };
    garde.extend(std::fs::read(chemin)?);
    ecrire_entier(&cote, &garde)?;
    restreindre(&cote)?;
    tracing::warn!("cles.json abîmé, gardé tel quel dans {ABIME} : collez de nouveau les clés qui manquent");
    Ok(())
}

#[cfg(test)]
mod essais {
    use super::super::{Coffre, CoffreFichier, FICHIER, NomDeCle};
    use super::*;

    /// Une accolade perdue, et la clé suivante enregistrée ne doit pas emporter les autres.
    #[test]
    fn un_fichier_de_cles_abime_est_mis_de_cote_avant_d_etre_reecrit() {
        let temp = tempfile::tempdir().unwrap();
        let (chemin, cote) = (temp.path().join(FICHIER), temp.path().join(ABIME));
        let coffre = CoffreFichier::new(chemin.clone());
        for (cle, valeur) in [
            (NomDeCle::OpenRouter, "sk-une"),
            (NomDeCle::Runware, "rw-deux"),
            (NomDeCle::Exa, "ex-trois"),
        ] {
            coffre.ecrire(cle, valeur).unwrap();
        }
        let abime = std::fs::read_to_string(&chemin).unwrap().replacen('{', "", 1);
        std::fs::write(&chemin, &abime).unwrap();
        assert_eq!(coffre.lire(NomDeCle::OpenRouter).unwrap(), None);
        assert!(!cote.exists(), "lire ne touche à rien");
        coffre.ecrire(NomDeCle::Claude, "cl-neuve").unwrap();
        assert_eq!(std::fs::read_to_string(&cote).unwrap(), abime);
        assert_eq!(coffre.lire(NomDeCle::Claude).unwrap().as_deref(), Some("cl-neuve"));
        // Abîmé une seconde fois : le premier gardé ne part pas pour autant.
        std::fs::write(&chemin, "pas du json").unwrap();
        coffre.ecrire(NomDeCle::Claude, "cl-autre").unwrap();
        assert_eq!(std::fs::read_to_string(&cote).unwrap(), format!("{abime}\npas du json"));
        // Les outils du modèle ne l'ouvrent pas plus que le fichier.
        let dossiers = crate::chemins::Dossiers::depuis(temp.path().to_path_buf(), None, temp.path().to_path_buf());
        assert!(dossiers.secrets().contains(&dossiers.donnees.join(ABIME)));
    }
}
