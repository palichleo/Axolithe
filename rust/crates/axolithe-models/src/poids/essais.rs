use super::*;

struct Essai {
    racine: tempfile::TempDir,
}

impl Essai {
    fn nouveau() -> Self {
        let racine = tempfile::tempdir().unwrap();
        fs::create_dir_all(racine.path().join("models")).unwrap();
        Essai { racine }
    }

    fn dossier(&self) -> PathBuf {
        racine_de(&self.racine.path().join("models"))
    }

    fn poser(&self, chemin: &str, octets: usize) -> Piece {
        let entier = racine_de(self.racine.path()).join(chemin);
        fs::create_dir_all(entier.parent().unwrap()).unwrap();
        fs::write(&entier, vec![7_u8; octets]).unwrap();
        la(entier)
    }
}

fn la(chemin: PathBuf) -> Piece {
    Piece {
        chemin: Some(chemin),
        attendu: 0,
        requise: true,
        reprenable: true,
    }
}

fn version(cle: &str, pieces: &[&Piece]) -> Version {
    Version {
        cle: cle.into(),
        nom: format!("Le {cle}"),
        pieces: pieces.iter().map(|piece| (*piece).clone()).collect(),
    }
}

/// L'essai qui compte : deux versions qui partagent un fichier, l'une effacée, l'autre a encore tout.
#[test]
fn effacer_une_version_laisse_entiere_celle_qui_partage_un_fichier() {
    let essai = Essai::nouveau();
    let (un, deux) = (essai.poser("models/un.bin", 100), essai.poser("models/deux.bin", 40));
    let commun = essai.poser("models/commun.bin", 1000);
    let versions = [version("un", &[&un, &commun]), version("deux", &[&deux, &commun])];
    let pesee = peser(&versions, &essai.dossier());
    assert_eq!(pesee.total, 1140);
    assert_eq!((pesee.versions["un"].bytes, pesee.versions["un"].free), (1100, 100));
    let bilan = effacer(&versions, "un", &essai.dossier()).unwrap();
    assert_eq!((bilan.freed, bilan.left.len()), (100, 0));
    assert!(!un.chemin.unwrap().exists());
    assert!(deux.chemin.unwrap().exists() && commun.chemin.unwrap().exists());
}

#[test]
fn une_version_incomplete_ne_retient_rien_et_un_dossier_part_en_entier() {
    let essai = Essai::nouveau();
    let commun = essai.poser("models/commun.bin", 1000);
    essai.poser("models/tok/vocab.json", 10);
    essai.poser("models/tok/sous/merges.txt", 5);
    let tokenizer = la(essai.dossier().join("tok"));
    let manque = Piece {
        chemin: None,
        attendu: 300,
        requise: true,
        reprenable: true,
    };
    let versions = [
        version("un", &[&commun, &tokenizer]),
        version("deux", &[&commun, &manque]),
    ];
    let pesee = peser(&versions, &essai.dossier());
    assert_eq!(
        (pesee.versions["un"].free, pesee.versions["un"].keep.as_str()),
        (1015, "")
    );
    assert_eq!(
        (pesee.versions["deux"].bytes, pesee.versions["deux"].here),
        (1300, 1000)
    );
    effacer(&versions, "un", &essai.dossier()).unwrap();
    assert_eq!(fs::read_dir(essai.dossier()).unwrap().count(), 0);
}

/// Tout ce qui n'est pas à Axolithe reste, et la raison se dit.
#[test]
fn ce_qui_est_ailleurs_partage_ou_a_l_utilisateur_ne_s_efface_pas() {
    let essai = Essai::nouveau();
    let ici = essai.poser("models/ici.bin", 10);
    let ailleurs = essai.poser("comfy/ailleurs.bin", 10);
    let a_lui = Piece {
        reprenable: false,
        ..essai.poser("models/a-lui.bin", 10)
    };
    let versions = [
        version("loin", &[&ailleurs]),
        version("sien", &[&a_lui, &ici]),
        version("tout", &[&ici]),
    ];
    let pesee = peser(&versions, &essai.dossier());
    let raison = |cle: &str| pesee.versions[cle].keep.clone();
    assert!(raison("loin").contains("ailleurs.bin"), "{}", raison("loin"));
    assert!(raison("sien").contains("a-lui.bin"), "{}", raison("sien"));
    assert!(raison("tout").contains("Le sien"), "{}", raison("tout"));
    for cle in ["loin", "sien", "tout", "inconnu"] {
        assert!(effacer(&versions, cle, &essai.dossier()).is_err(), "{cle}");
    }
    for piece in [ici, ailleurs, a_lui] {
        assert!(piece.chemin.unwrap().exists());
    }
}

/// Un autre nom du même fichier, ou un lien dans un dossier : l'effacer ne rendrait rien, ou toucherait ce qu'il désigne.
#[test]
fn un_lien_ne_s_efface_pas() {
    let essai = Essai::nouveau();
    let fichier = essai.poser("models/un.bin", 10);
    fs::hard_link(fichier.chemin.as_ref().unwrap(), essai.racine.path().join("copie.bin")).unwrap();
    let versions = [version("un", &[&fichier])];
    assert!(peser(&versions, &essai.dossier()).versions["un"].keep.contains("lien"));
    assert!(effacer(&versions, "un", &essai.dossier()).is_err());
    assert!(fichier.chemin.unwrap().exists());
    #[cfg(unix)]
    {
        essai.poser("dehors/garde.bin", 10);
        essai.poser("models/dossier/un.bin", 10);
        let dehors = essai.racine.path().join("dehors");
        std::os::unix::fs::symlink(&dehors, essai.dossier().join("dossier/lien")).unwrap();
        let versions = [version("dossier", &[&la(essai.dossier().join("dossier"))])];
        assert!(effacer(&versions, "dossier", &essai.dossier()).is_err());
        assert!(dehors.join("garde.bin").exists());
    }
}

#[cfg(windows)]
#[test]
fn un_fichier_tenu_par_un_autre_programme_garde_toute_la_version() {
    let essai = Essai::nouveau();
    let (un, tenu) = (essai.poser("models/un.bin", 10), essai.poser("models/tenu.bin", 10));
    let _tenu = fs::File::open(tenu.chemin.as_ref().unwrap()).unwrap();
    let versions = [version("un", &[&un, &tenu])];
    assert!(effacer(&versions, "un", &essai.dossier()).is_err());
    assert!(un.chemin.unwrap().exists());
}
