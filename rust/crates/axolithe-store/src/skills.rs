//! Ce que l'utilisateur a décidé de ses skills (réglage `skills`) : le contenu de ceux qu'il a lus et acceptés, par leur empreinte
//! (`lus`), et les dossiers de ceux qu'il a éteints (`eteints`). Un contenu accepté l'est où qu'il soit rangé ; changé, il ne l'est
//! plus.

use axolithe_core::Probleme;
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::reglages::{Cle, ecrire_dans, lire_dans};

/// Les empreintes gardées ; au-delà, les plus anciennes partent, et leur skill se relit.
const LUS_MAX: usize = 1_000;

fn textes(garde: Option<&Value>, cle: &str) -> Vec<String> {
    let textes = garde.and_then(|garde| garde[cle].as_array()).into_iter().flatten();
    textes.filter_map(|texte| texte.as_str().map(str::to_owned)).collect()
}

/// L'utilisateur a-t-il accepté le contenu de cette empreinte ?
pub fn est_lu(connexion: &Connection, empreinte: &str) -> Result<bool, Probleme> {
    let garde = lire_dans(connexion, Cle::Skills)?;
    Ok(textes(garde.as_ref(), "lus").iter().any(|lue| lue == empreinte))
}

/// Il l'accepte.
pub fn noter_lu(connexion: &Connection, empreinte: &str) -> Result<(), Probleme> {
    let garde = lire_dans(connexion, Cle::Skills)?;
    let mut lus = textes(garde.as_ref(), "lus");
    if lus.iter().any(|lue| lue == empreinte) {
        return Ok(());
    }
    lus.push(empreinte.to_owned());
    lus.drain(..lus.len().saturating_sub(LUS_MAX));
    changer(connexion, garde, "lus", &lus)
}

/// Les dossiers des skills éteints.
pub fn eteints(connexion: &Connection) -> Result<Vec<String>, Probleme> {
    Ok(textes(lire_dans(connexion, Cle::Skills)?.as_ref(), "eteints"))
}

/// Éteint le skill de `dossier`, ou le rallume.
pub fn eteindre(connexion: &Connection, dossier: &str, eteint: bool) -> Result<(), Probleme> {
    let garde = lire_dans(connexion, Cle::Skills)?;
    let mut eteints = textes(garde.as_ref(), "eteints");
    eteints.retain(|autre| autre != dossier);
    if eteint {
        eteints.push(dossier.to_owned());
    }
    changer(connexion, garde, "eteints", &eteints)
}

fn changer(connexion: &Connection, garde: Option<Value>, cle: &str, textes: &[String]) -> Result<(), Probleme> {
    let mut garde = garde.filter(Value::is_object).unwrap_or_else(|| json!({}));
    garde[cle] = json!(textes);
    ecrire_dans(connexion, Cle::Skills, Some(&garde))
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn ce_qui_est_lu_et_ce_qui_est_eteint_se_gardent_a_part() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("axolithe.sqlite");
        drop(crate::Base::ouvrir(&chemin).unwrap());
        let connexion = Connection::open(chemin).unwrap();
        assert!(!est_lu(&connexion, "un").unwrap());
        noter_lu(&connexion, "un").unwrap();
        noter_lu(&connexion, "un").unwrap();
        eteindre(&connexion, "/skills/a", true).unwrap();
        eteindre(&connexion, "/skills/a", true).unwrap();
        assert!(est_lu(&connexion, "un").unwrap() && !est_lu(&connexion, "deux").unwrap());
        assert_eq!(eteints(&connexion).unwrap(), ["/skills/a"]);
        eteindre(&connexion, "/skills/a", false).unwrap();
        assert!(eteints(&connexion).unwrap().is_empty());
        for n in 0..LUS_MAX {
            noter_lu(&connexion, &n.to_string()).unwrap();
        }
        // Le plus ancien laisse sa place.
        assert!(!est_lu(&connexion, "un").unwrap() && est_lu(&connexion, "0").unwrap());
    }
}
