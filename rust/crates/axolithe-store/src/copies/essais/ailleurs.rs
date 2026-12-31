//! Un autre disque : un dossier de l'utilisateur, qu'on débranche (renommé) et qu'on rebranche.

use super::*;

struct Disque {
    dossier: tempfile::TempDir,
}

impl Disque {
    fn new() -> Disque {
        let dossier = tempfile::tempdir().unwrap();
        fs::create_dir(dossier.path().join("E")).unwrap();
        Disque { dossier }
    }

    fn la(&self) -> PathBuf {
        self.dossier.path().join("E")
    }

    fn debrancher(&self) {
        fs::rename(self.la(), self.dossier.path().join("tiroir")).unwrap();
    }

    fn brancher(&self) {
        fs::rename(self.dossier.path().join("tiroir"), self.la()).unwrap();
    }
}

#[test]
fn debranche_la_copie_se_fait_ici_se_dit_une_fois_et_rejoint_les_autres_au_retour() {
    let (lieu, disque) = (Lieu::new(), Disque::new());
    fs::write(disque.la().join("à moi.txt"), "à moi").unwrap();
    fs::write(
        disque.la().join("axolithe-abcdef01-2020-01-01.sqlite.gz"),
        "à un autre Axolithe",
    )
    .unwrap();
    let des_autres = noms(&disque.la());
    lieu.ecrire(UNE, "lundi");
    lieu.soigner().unwrap();
    choisir(lieu.donnees(), Some(&disque.la())).unwrap();
    lieu.soigner().unwrap();
    assert_eq!(
        (lieu.noms().len(), noms(&disque.la()).len()),
        (0, des_autres.len() + 1),
        "elle a déménagé"
    );
    assert_eq!((lieu.ages(), a_dire(lieu.donnees())), (vec![0], false));

    disque.debrancher();
    lieu.passer(3);
    lieu.ecrire(UNE, "jeudi");
    lieu.passer(1);
    assert!(a_dire(lieu.donnees()));
    assert!(!a_dire(lieu.donnees()), "une fois");
    assert!(lieu.soigner().unwrap());
    assert!(
        lieu.voir().absent && !disque.la().exists(),
        "rien n'est créé à la place du disque"
    );
    assert_eq!((lieu.noms().len(), lieu.ages()), (1, vec![1]));

    disque.brancher();
    lieu.soigner().unwrap();
    assert_eq!((lieu.noms().len(), lieu.ages()), (0, vec![1, 4]));
    assert!(!a_dire(lieu.donnees()));
    disque.debrancher();
    assert!(a_dire(lieu.donnees()), "débranché de nouveau, dit de nouveau");
    disque.brancher();

    // De retour dans les données : l'utilisateur retrouve son dossier comme il était.
    choisir(lieu.donnees(), None).unwrap();
    lieu.soigner().unwrap();
    assert_eq!((noms(&disque.la()), lieu.ages()), (des_autres, vec![1, 4]));
}

#[test]
fn un_dossier_ou_l_on_ne_peut_pas_ecrire_est_refuse_et_rien_ne_change() {
    let (lieu, disque) = (Lieu::new(), Disque::new());
    choisir(lieu.donnees(), Some(&disque.la())).unwrap();
    for refuse in [disque.dossier.path().join("absent"), PathBuf::from("relatif")] {
        let probleme = choisir(lieu.donnees(), Some(&refuse)).unwrap_err();
        assert_eq!(probleme.code, axolithe_core::Code::DossierDesCopiesRefuse);
    }
    assert_eq!(lieu.voir().ailleurs, Some(disque.la()));
    // Celui des données, choisi à la main : c'est ne rien choisir.
    fs::create_dir_all(sauvegardes(lieu.donnees())).unwrap();
    choisir(lieu.donnees(), Some(&sauvegardes(lieu.donnees()))).unwrap();
    assert_eq!(lieu.voir().ailleurs, None);
}

#[test]
fn les_conversations_parties_avec_axolithe_leurs_copies_d_ailleurs_aussi() {
    let (lieu, disque) = (Lieu::new(), Disque::new());
    lieu.ecrire(UNE, "bonjour");
    choisir(lieu.donnees(), Some(&disque.la())).unwrap();
    lieu.soigner().unwrap();
    fs::write(disque.la().join("à moi.txt"), "à moi").unwrap();
    disque.debrancher();
    assert_eq!(retirer_celles_d_ailleurs(lieu.donnees()), [disque.la()], "dit");
    disque.brancher();
    assert_eq!(retirer_celles_d_ailleurs(lieu.donnees()), Vec::<PathBuf>::new());
    assert_eq!(noms(&disque.la()), ["à moi.txt"]);
}
