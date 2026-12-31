//! Des versions retirées : celles d'une réponse qui n'est plus là, et celle d'une séance de retouche remplacée.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::PoisonError;

use axolithe_core::Probleme;

use super::{GARDE, Origine, Version, copies, dossier, images, liste, nom_de_l_image, nom_du_voisin, notes, versions};

/// Retire les versions gardées aux instants qui répondent à `entre` : celles d'une réponse qui n'est plus là. Ce que l'utilisateur
/// avait lui-même fait du fichier (`Remplacee`, `Retouchee`) reste. Faux : un fichier est tenu, à reprendre plus tard.
pub(crate) fn oublier(historique: &Path, conversation: &str, entre: &dyn Fn(&str) -> bool) -> Result<bool, Probleme> {
    let _seul = GARDE.lock().unwrap_or_else(PoisonError::into_inner);
    let a_lui = |version: &Version| matches!(version.origine, Origine::Remplacee | Origine::Retouchee);
    let (partent, restent): (Vec<Version>, Vec<Version>) = liste(historique, conversation)?
        .into_iter()
        .partition(|version| !a_lui(version) && entre(&version.cree_le));
    retirer(historique, conversation, &partent, &restent)
}

/// Retire `partent` des versions de la conversation, dont `restent` sont les autres. Faux : un fichier est tenu.
pub(super) fn retirer(
    historique: &Path,
    conversation: &str,
    partent: &[Version],
    restent: &[Version],
) -> Result<bool, Probleme> {
    let Some(derniere) = partent.iter().chain(restent).map(|version| version.numero).max() else {
        return Ok(true);
    };
    if partent.is_empty() {
        return Ok(true);
    }
    let dossier = dossier(historique, conversation)?;
    let numeros = partent.iter().map(|version| version.numero).collect();
    if let Err(erreur) = copies::detacher(&dossier, &numeros, restent) {
        tracing::warn!("versions d'une maquette pas encore retirées : {erreur}");
        return Ok(false);
    }
    versions::retenir_le_dernier(&dossier, derniere)?;
    let images = images(historique, conversation)?;
    let gardes: BTreeSet<&String> = restent.iter().flat_map(|version| version.voisins.values()).collect();
    let retire = |nom: String| match fs::remove_file(dossier.join(nom)) {
        Ok(()) => true,
        Err(erreur) => erreur.kind() == io::ErrorKind::NotFound,
    };
    let mut fait = true;
    for version in partent {
        let siennes = images.iter().filter(|(numero, _)| *numero == version.numero);
        let mut noms: Vec<String> = siennes.map(|(numero, ecran)| nom_de_l_image(*numero, *ecran)).collect();
        noms.extend(copies::noms(version.numero));
        noms.push(notes::nom(version.numero));
        let seuls = version.voisins.values().filter(|voisin| !gardes.contains(voisin));
        noms.extend(seuls.map(|voisin| nom_du_voisin(voisin)));
        // Sa fiche en dernier : sans elle, plus rien ne dirait ce qui reste à retirer.
        let mut sans_le_reste = true;
        for nom in noms {
            sans_le_reste &= retire(nom);
        }
        fait &= sans_le_reste && retire(format!("{}.json", version.numero));
    }
    Ok(fait)
}
