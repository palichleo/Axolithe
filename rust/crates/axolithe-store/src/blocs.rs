//! Les blocs ajoutés (`axolithe_core::blocs`), dans le réglage `blocs` : `["studio"]`. C'est la seule réponse à « ce bloc est-il là ? ».
//! Une base d'avant les blocs ne l'a pas : à sa première ouverture, elle reçoit ceux qu'elle avait toujours eus.

use std::collections::BTreeSet;

use axolithe_core::{Probleme, blocs};
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::reglages::{Cle, ecrire_dans, lire_dans};

/// Ceux qui sont là.
pub fn presents(connexion: &Connection) -> Result<BTreeSet<String>, Probleme> {
    let gardes = lire_dans(connexion, Cle::Blocs)?;
    let noms = gardes.as_ref().and_then(Value::as_array).into_iter().flatten();
    Ok(noms.filter_map(|nom| nom.as_str().map(str::to_string)).collect())
}

/// Ajoute le bloc `id`, ou le retire.
pub fn mettre(connexion: &Connection, id: &str, present: bool) -> Result<(), Probleme> {
    let mut la = presents(connexion)?;
    if present {
        la.insert(id.to_string());
    } else {
        la.remove(id);
    }
    ecrire_dans(connexion, Cle::Blocs, Some(&json!(la)))
}

/// Ceux d'une installation d'avant : une base, ou un ancien dossier repris, qui ne parle pas encore de blocs.
pub(crate) fn mettre_ceux_d_avant(connexion: &Connection) -> Result<(), Probleme> {
    let la: Vec<&str> = blocs::fiches()
        .iter()
        .filter(|fiche| fiche.davant)
        .map(|fiche| fiche.id.as_str())
        .collect();
    ecrire_dans(connexion, Cle::Blocs, Some(&json!(la)))
}

/// À l'ouverture de la base : `neuve`, elle n'en a aucun ; d'avant les blocs, elle a les siens. Dit une seule fois.
pub(crate) fn a_l_ouverture(connexion: &Connection, neuve: bool) -> Result<(), Probleme> {
    if lire_dans(connexion, Cle::Blocs)?.is_some() {
        Ok(())
    } else if neuve {
        ecrire_dans(connexion, Cle::Blocs, Some(&json!([])))
    } else {
        mettre_ceux_d_avant(connexion)
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::Base;

    #[test]
    fn une_base_neuve_n_a_aucun_bloc_celle_d_avant_garde_le_sien_et_le_choix_reste() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        let la = || presents(&Base::ouvrir(&chemin).unwrap().tenir()).unwrap();
        assert!(la().is_empty() && la().is_empty());
        // Une version d'avant l'a écrite : rien n'y parle de blocs.
        let sans = Base::ouvrir(&chemin).unwrap();
        ecrire_dans(&sans.tenir(), Cle::Blocs, None).unwrap();
        drop(sans);
        assert_eq!(la(), BTreeSet::from(["studio".to_string()]));
        mettre(&Base::ouvrir(&chemin).unwrap().tenir(), "studio", false).unwrap();
        assert!(la().is_empty());
        mettre(&Base::ouvrir(&chemin).unwrap().tenir(), "studio", true).unwrap();
        assert_eq!(la().len(), 1);
    }
}
