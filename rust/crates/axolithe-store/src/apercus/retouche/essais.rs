use std::fs;

use super::*;
use crate::apercus::{Ecran, liste, oublier};

const ICI: &str = "11111111-1111-4111-8111-111111111111";
const BUREAU: Ecran = Ecran {
    largeur: 1280,
    hauteur: 800,
};

/// Le texte de la page remplacé, et celui de sa feuille.
fn remplace(de: &'static str, vers: &'static str) -> impl FnOnce(&mut Fichiers) -> Result<(), Probleme> {
    move |fichiers| {
        for contenu in fichiers.values_mut() {
            *contenu = String::from_utf8_lossy(contenu).replace(de, vers).into_bytes();
        }
        Ok(())
    }
}

#[test]
fn une_seance_de_retouche_garde_une_seule_version_et_ne_perd_rien() {
    let temp = tempfile::tempdir().unwrap();
    let (historique, site) = (temp.path().join("history"), temp.path().join("site"));
    fs::create_dir_all(&site).unwrap();
    let (page, feuille) = (site.join("a.html"), site.join("s.css"));
    fs::write(&page, "<h1>Un</h1>").unwrap();
    fs::write(&feuille, "h1{color:red}").unwrap();
    let voisins = [("s.css".to_string(), b"h1{color:red}".to_vec())];
    let montrer = |contenu: &str| {
        let origine = Origine::Montree;
        garder(&historique, ICI, &page, contenu.as_bytes(), &voisins, BUREAU, origine).unwrap()
    };
    montrer("<h1>Un</h1>");
    let dites = || -> Vec<(u32, u32, &'static str)> {
        let dite = |v: &Version| (v.numero, v.version, v.origine.nom());
        liste(&historique, ICI).unwrap().iter().map(dite).collect()
    };
    let lus = || {
        (
            fs::read_to_string(&page).unwrap(),
            fs::read_to_string(&feuille).unwrap(),
        )
    };
    let retouche = |seance, de, vers| retoucher(&historique, ICI, 1, seance, remplace(de, vers));

    // La première retouche écrit le fichier et ses voisins, et fait une version de plus.
    let premiere = retouche(None, "Un", "Deux").unwrap().unwrap();
    assert_eq!(
        (premiere.numero, premiere.version, premiere.origine),
        (2, 2, Origine::Retouchee)
    );
    assert_eq!(lus(), ("<h1>Deux</h1>".into(), "h1{color:red}".into()));
    // La suivante repart de la version ouverte et la remplace ; la feuille change aussi.
    let seconde = retouche(Some(2), "red", "blue").unwrap().unwrap();
    assert_eq!(dites(), [(1, 1, "montree"), (3, 2, "retouchee")]);
    assert_eq!(lus(), ("<h1>Un</h1>".into(), "h1{color:blue}".into()));
    // Renvoyée telle quelle : rien de neuf.
    assert_eq!(retouche(Some(3), "red", "blue").unwrap(), Some(seconde.clone()));
    assert_eq!(dites().len(), 2);
    // Tout annulé : le fichier d'avant, et plus de version.
    assert_eq!(retouche(Some(3), "absent", "x").unwrap(), None);
    assert_eq!(dites(), [(1, 1, "montree")]);
    assert_eq!(lus(), ("<h1>Un</h1>".into(), "h1{color:red}".into()));

    // Changé ailleurs entre-temps : refusé, rien d'écrasé.
    let version = retouche(None, "Un", "Trois").unwrap().unwrap();
    fs::write(&feuille, "h1{color:green}").unwrap();
    let refus = retouche(Some(version.numero), "Un", "Quatre").unwrap_err();
    assert_eq!(refus.code, Code::ApercuChangeEntreTemps);
    assert_eq!(lus().0, "<h1>Trois</h1>");
    assert_eq!(dites().len(), 2);
    fs::write(&feuille, "h1{color:red}").unwrap();

    // Une autre version que celle d'une retouche n'est jamais remplacée ; une séance pareille à celle d'avant a la sienne.
    fs::write(&page, "<h1>Un</h1>").unwrap();
    let autre = retouche(Some(1), "Un", "Trois").unwrap().unwrap();
    assert_ne!(autre.numero, version.numero);
    let numeros: Vec<u32> = dites().iter().map(|(numero, _, _)| *numero).collect();
    assert_eq!(numeros, [1, version.numero, autre.numero]);
    // Elle ne part pas avec la réponse de l'agent.
    assert!(oublier(&historique, ICI, &|_| true).unwrap());
    let origines: Vec<&str> = dites().iter().map(|(_, _, origine)| *origine).collect();
    assert_eq!(origines, ["retouchee", "retouchee"]);
}
