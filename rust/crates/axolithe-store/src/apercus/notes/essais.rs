use std::fs;

use super::*;
use crate::apercus::{Ecran, Origine, garder, oublier};

const ICI: &str = "11111111-1111-4111-8111-111111111111";

fn note(id: u32, mots: &str) -> Note {
    Note {
        id,
        page: None,
        rang: 2,
        balise: "h1".into(),
        texte: "Un".into(),
        mots: mots.into(),
        point: Some((0.5, 0.25)),
        envoyee: false,
    }
}

#[test]
fn les_notes_vivent_avec_leur_version_et_la_suivent() {
    let temp = tempfile::tempdir().unwrap();
    let (historique, page) = (temp.path().join("history"), temp.path().join("a.html"));
    let montrer = |contenu: &str| {
        fs::write(&page, contenu).unwrap();
        let ecran = Ecran {
            largeur: 1280,
            hauteur: 800,
        };
        garder(
            &historique,
            ICI,
            &page,
            contenu.as_bytes(),
            &[],
            ecran,
            Origine::Montree,
        )
        .unwrap()
    };
    montrer("<h1>Un</h1>");
    montrer("<h1>Deux</h1>");
    assert_eq!(lire(&historique, ICI, 1).unwrap(), []);
    assert!(lire(&historique, ICI, 9).is_err());
    changer(&historique, ICI, 1, |notes| {
        notes.extend([note(1, "plus grand"), note(2, "en vert")])
    })
    .unwrap();
    changer(&historique, ICI, 1, |notes| notes[0].envoyee = true).unwrap();
    changer(&historique, ICI, 2, |notes| notes.push(note(1, "déjà là"))).unwrap();
    assert_eq!(combien(&historique, ICI, 1), (2, 1));
    // Celles qui attendent vont à la version suivante, à la suite ; les parties restent.
    reporter(&historique, ICI, 1, 2).unwrap();
    let dites = |numero| -> Vec<(u32, String)> {
        let notes = lire(&historique, ICI, numero).unwrap();
        notes.into_iter().map(|note| (note.id, note.mots)).collect()
    };
    assert_eq!(dites(1), [(1, "plus grand".into())]);
    assert_eq!(dites(2), [(1, "déjà là".into()), (2, "en vert".into())]);
    // Toutes effacées, leur fichier part ; la version retirée les emporte.
    changer(&historique, ICI, 1, Vec::clear).unwrap();
    let dossier = crate::conversations::dossier(&historique, ICI).join("apercus");
    assert!(!dossier.join("1.notes").exists() && dossier.join("2.notes").is_file());
    assert!(oublier(&historique, ICI, &|_| true).unwrap());
    assert!(!dossier.join("2.notes").exists());
}
