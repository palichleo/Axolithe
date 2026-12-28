//! Ce qu'une configuration d'extension lance sur cet ordinateur : son dossier, son programme, les fichiers qu'elle nomme.

use std::path::{Path, PathBuf};

use axolithe_machine::programme;

use crate::{Configuration, Lien};

/// Le dossier où tourne un programme : `dossier`, le sien, ou celui que sa configuration dit.
pub(crate) fn ou_il_tourne(sien: Option<&String>, dossier: &Path) -> PathBuf {
    sien.map_or_else(|| dossier.to_path_buf(), |sien| dossier.join(sien))
}

/// Les fichiers que lance cette configuration, tels qu'elle les nomme : le programme, et chaque argument (ou ce qui suit son « = »)
/// qui est un fichier depuis son dossier. Ce qu'ils chargent à leur tour n'y est pas, ni le contenu d'un dossier donné en argument.
pub fn fichiers_lances(configuration: &Configuration, dossier: &Path) -> Vec<PathBuf> {
    let Lien::Programme {
        commande,
        arguments,
        dossier: sien,
    } = &configuration.lien
    else {
        return Vec::new();
    };
    let dossier = ou_il_tourne(sien.as_ref(), dossier);
    // Une valeur qui manque : ses arguments se lisent tels qu'ils sont écrits.
    let arguments = configuration.arguments().unwrap_or_else(|_| arguments.clone());
    let nommes = arguments.iter().flat_map(|un| {
        let apres = un.split_once('=').map(|(_, apres)| apres);
        std::iter::once(un.as_str()).chain(apres)
    });
    let fichiers = nommes.filter(|nom| !nom.is_empty()).map(|nom| dossier.join(nom));
    programme::trouver(commande, &dossier)
        .into_iter()
        .chain(fichiers)
        .filter(|fichier| fichier.is_file())
        .collect()
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn les_fichiers_lances_sont_le_programme_et_les_arguments_qui_en_sont() {
        let temp = axolithe_essais::dossier().unwrap();
        let ici = temp.path();
        std::fs::create_dir_all(ici.join("sous")).unwrap();
        for nom in ["serveur.js", "reglages.json", "sous/outil.js", "seul.js"] {
            std::fs::write(ici.join(nom), "x").unwrap();
        }
        let colle = serde_json::json!({"mcpServers": {"a": {
            "command": "programme-qui-n-existe-pas",
            "cwd": "sous",
            "args": ["outil.js", "../serveur.js", "--reglages=${OU:-../reglages.json}", "--verbeux", "absent.js", "."],
        }}});
        let configuration = crate::configuration::lire(&colle.to_string()).unwrap().prises.remove(0);
        let mut lances: Vec<String> = fichiers_lances(&configuration, ici)
            .iter()
            .map(|fichier| fichier.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        lances.sort();
        assert_eq!(lances, ["outil.js", "reglages.json", "serveur.js"]);
    }
}
