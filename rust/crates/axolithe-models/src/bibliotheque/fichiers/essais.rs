use serde_json::json;

use super::*;
use crate::bibliotheque::identifiant;
use crate::gguf::nature::essais::{dflash as un_dflash, modele, projecteur};

struct Lieu {
    dossier: tempfile::TempDir,
}

impl Lieu {
    fn new() -> Self {
        Lieu {
            dossier: tempfile::tempdir().unwrap(),
        }
    }

    fn poser(&self, nom: &str, octets: &[u8]) -> PathBuf {
        let chemin = self.dossier.path().join(nom);
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        fs::write(&chemin, octets).unwrap();
        chemin
    }

    fn llm(&self, modele: &str, vision: &str) -> Llm {
        let ecrit = |nom: &str| match nom {
            "" => String::new(),
            _ => self.dossier.path().join(nom).to_string_lossy().into_owned(),
        };
        let (model_path, projector_path) = (ecrit(modele), ecrit(vision));
        Llm {
            id: identifiant(&model_path, &projector_path),
            name: modele.trim_end_matches(".gguf").to_string(),
            model_path,
            projector_path,
        }
    }
}

/// Le nom de chacun, son rôle, et pourquoi il reste.
fn dits(fichiers: &[Fichier]) -> serde_json::Value {
    fichiers
        .iter()
        .map(|fichier| json!([fichier.name, fichier.role, fichier.keep, fichier.used_by]))
        .collect()
}

#[test]
fn le_modele_part_avec_son_dflash_et_la_vision_qui_sert_a_un_autre_reste() {
    let lieu = Lieu::new();
    let q4 = lieu.poser("Muse-INT4.gguf", &modele("muse", 4096));
    let vision = lieu.poser("mmproj-Muse.gguf", &projecteur(4096, 27));
    let devine = lieu.poser("dflash-Muse-INT4.gguf", &un_dflash(4096, &[2, 14]));
    // (D'une autre largeur : le DFLASH n'est pas pour lui.)
    lieu.poser("Muse-Q8.gguf", &modele("muse", 2048));
    let (sien, autre) = (
        lieu.llm("Muse-INT4.gguf", "mmproj-Muse.gguf"),
        lieu.llm("Muse-Q8.gguf", "mmproj-Muse.gguf"),
    );
    let fichiers = lister(&sien, &Dflash::Auto, &[(autre, Dflash::Auto)], &[]);
    assert_eq!(
        dits(&fichiers),
        json!([
            ["Muse-INT4.gguf", "model", "", []],
            ["mmproj-Muse.gguf", "vision", "shared", ["Muse-Q8"]],
            ["dflash-Muse-INT4.gguf", "dflash", "", []],
        ])
    );
    let octets = |chemin: &Path| fs::metadata(chemin).unwrap().len();
    let rendue = octets(&q4) + octets(&devine);
    assert_eq!(place(&fichiers), rendue);
    let bilan = effacer(&fichiers).unwrap();
    assert_eq!((bilan.freed, bilan.removed.len(), bilan.left.len()), (rendue, 2, 0));
    assert!(!q4.exists() && !devine.exists() && vision.exists());
    assert!(lieu.dossier.path().join("Muse-Q8.gguf").exists());
}

/// Le DFLASH du dossier des devineurs sert à deux LLM : il reste tant que le second est là.
#[test]
fn un_devineur_du_dossier_ne_part_qu_avec_le_dernier_qui_s_en_sert() {
    let lieu = Lieu::new();
    lieu.poser("a.gguf", &modele("muse", 4096));
    lieu.poser("b.gguf", &modele("muse", 4096));
    lieu.poser("mtp_dflash/devine.gguf", &un_dflash(4096, &[2, 14]));
    let devineurs = [lieu.dossier.path().join("mtp_dflash")];
    let (a, b) = (lieu.llm("a.gguf", ""), lieu.llm("b.gguf", ""));
    let fichiers = lister(&a, &Dflash::Auto, &[(b.clone(), Dflash::Auto)], &devineurs);
    assert_eq!(
        dits(&fichiers),
        json!([["a.gguf", "model", "", []], ["devine.gguf", "dflash", "shared", ["b"]]])
    );
    effacer(&fichiers).unwrap();
    let fichiers = lister(&b, &Dflash::Auto, &[], &devineurs);
    assert_eq!(
        dits(&fichiers),
        json!([["b.gguf", "model", "", []], ["devine.gguf", "dflash", "", []]])
    );
}

/// Deux versions d'un modèle côte à côte, un seul DFLASH, au nom de l'une : l'autre s'en sert aussi. Il part avec la dernière.
#[test]
fn un_dflash_entre_deux_versions_ne_part_qu_avec_la_derniere() {
    let lieu = Lieu::new();
    for nom in ["Muse-INT4.gguf", "Muse-Q8.gguf"] {
        lieu.poser(nom, &modele("muse", 4096));
    }
    let vision = lieu.poser("mmproj-Muse.gguf", &projecteur(4096, 27));
    let devine = lieu.poser("dflash-Muse-INT4.gguf", &un_dflash(4096, &[2, 14]));
    let llm = |nom: &str| lieu.llm(nom, "mmproj-Muse.gguf");
    let (int4, q8) = (llm("Muse-INT4.gguf"), llm("Muse-Q8.gguf"));
    let fichiers = lister(&int4, &Dflash::Auto, &[(q8.clone(), Dflash::Auto)], &[]);
    assert_eq!(
        dits(&fichiers),
        json!([
            ["Muse-INT4.gguf", "model", "", []],
            ["mmproj-Muse.gguf", "vision", "shared", ["Muse-Q8"]],
            ["dflash-Muse-INT4.gguf", "dflash", "shared", ["Muse-Q8"]],
        ])
    );
    assert_eq!(place(&fichiers), fichiers[0].bytes);
    assert_eq!(effacer(&fichiers).unwrap().removed.len(), 1);
    assert!(vision.exists() && devine.exists());
    let bilan = effacer(&lister(&q8, &Dflash::Auto, &[], &[])).unwrap();
    assert_eq!(bilan.removed.len(), 3);
    assert!(!vision.exists() && !devine.exists());
}

#[test]
fn un_dflash_choisi_ailleurs_par_un_autre_reste_aussi() {
    let lieu = Lieu::new();
    lieu.poser("a.gguf", &modele("muse", 4096));
    lieu.poser("loin/b.gguf", &modele("muse", 4096));
    let devine = lieu.poser("dflash.gguf", &un_dflash(4096, &[2]));
    // Le même fichier, écrit autrement.
    let choisi = Dflash::Choisi(
        lieu.dossier
            .path()
            .join("loin/../dflash.gguf")
            .to_string_lossy()
            .into_owned(),
    );
    let autre = [(lieu.llm("loin/b.gguf", ""), choisi)];
    let fichiers = lister(&lieu.llm("a.gguf", ""), &Dflash::Auto, &autre, &[]);
    assert_eq!(fichiers[1].keep, Garde::Shared);
    effacer(&fichiers).unwrap();
    assert!(devine.exists());
}

#[test]
fn un_modele_decoupe_part_avec_tous_ses_morceaux() {
    let lieu = Lieu::new();
    let morceaux = [1, 2, 3].map(|rang| lieu.poser(&format!("m-0000{rang}-of-00003.gguf"), &[0; 100]));
    fs::remove_file(&morceaux[1]).unwrap();
    let voisin = lieu.poser("m-00001-of-00002.gguf", b"autre");
    let fichiers = lister(&lieu.llm("m-00001-of-00003.gguf", ""), &Dflash::Auto, &[], &[]);
    let gardes: Vec<Garde> = fichiers.iter().map(|fichier| fichier.keep).collect();
    assert_eq!(gardes, [Garde::Aucune, Garde::Missing, Garde::Aucune]);
    assert_eq!(place(&fichiers), 200);
    assert_eq!(effacer(&fichiers).unwrap().freed, 200);
    assert!(!morceaux[0].exists() && !morceaux[2].exists() && voisin.exists());
}

/// Un cache de Hugging Face (un lien vers `blobs/`), et un fichier qui a un second nom : rien ne part.
#[test]
fn un_lien_reste_et_ce_qu_il_designe_aussi() {
    let lieu = Lieu::new();
    let blob = lieu.poser("blobs/abc", &modele("muse", 4096));
    fs::create_dir_all(lieu.dossier.path().join("snapshots")).unwrap();
    let lien = lieu.dossier.path().join("snapshots/m.gguf");
    let second = lieu.dossier.path().join("second.gguf");
    fs::hard_link(&blob, &second).unwrap();
    let mut essayes = vec![("second.gguf", second)];
    #[cfg(unix)]
    let symbolique = std::os::unix::fs::symlink(&blob, &lien);
    #[cfg(windows)]
    let symbolique = std::os::windows::fs::symlink_file(&blob, &lien);
    // (Windows ne laisse pas toujours en faire.)
    if symbolique.is_ok() {
        essayes.push(("snapshots/m.gguf", lien));
    }
    for (nom, chemin) in essayes {
        let fichiers = lister(&lieu.llm(nom, ""), &Dflash::Auto, &[], &[]);
        assert_eq!((fichiers[0].keep, place(&fichiers)), (Garde::Link, 0), "{nom}");
        assert_eq!(effacer(&fichiers).unwrap(), Bilan::default());
        assert!(chemin.exists() && blob.exists());
    }
}

#[test]
fn un_fichier_change_depuis_n_est_pas_efface() {
    let lieu = Lieu::new();
    let (chemin, vision) = (lieu.poser("m.gguf", &[0; 10]), lieu.poser("v.gguf", &[0; 10]));
    let fichiers = lister(&lieu.llm("m.gguf", "v.gguf"), &Dflash::Auto, &[], &[]);
    fs::write(&chemin, [0; 11]).unwrap();
    assert_eq!(effacer(&fichiers).unwrap_err().code, Code::ModeleFichiersChanges);
    assert!(chemin.exists() && vision.exists());
    // Ni un dossier mis à sa place.
    fs::remove_file(&chemin).unwrap();
    fs::create_dir(&chemin).unwrap();
    assert!(effacer(&fichiers).is_err());
    assert!(chemin.is_dir() && vision.exists());
}

/// Le modèle résiste : rien ne part. Un autre résiste après lui : ce qui est fait et ce qui reste est dit.
#[cfg(windows)]
#[test]
fn un_fichier_qui_resiste_est_dit() {
    use std::os::windows::fs::OpenOptionsExt;
    let tenir = |chemin: &Path| fs::OpenOptions::new().read(true).share_mode(1).open(chemin).unwrap();
    let lieu = Lieu::new();
    let (chemin, vision) = (lieu.poser("m.gguf", &[0; 10]), lieu.poser("v.gguf", &[0; 20]));
    let lister = || lister(&lieu.llm("m.gguf", "v.gguf"), &Dflash::Auto, &[], &[]);
    let tenu = tenir(&chemin);
    assert_eq!(effacer(&lister()).unwrap_err().code, Code::ModeleFichierOuvert);
    assert!(chemin.exists() && vision.exists());
    drop(tenu);
    let protege = |oui: bool| {
        let mut droits = fs::metadata(&chemin).unwrap().permissions();
        droits.set_readonly(oui);
        fs::set_permissions(&chemin, droits).unwrap();
    };
    protege(true);
    assert_eq!(effacer(&lister()).unwrap_err().code, Code::ModeleFichierProtege);
    assert!(chemin.exists() && vision.exists());
    protege(false);
    let tenu = tenir(&vision);
    let bilan = effacer(&lister()).unwrap();
    assert_eq!((bilan.freed, bilan.removed.len()), (10, 1));
    assert_eq!(
        json!(bilan.left),
        json!([{ "path": vision.to_string_lossy(), "name": "v.gguf",
            "error": "v.gguf est ouvert dans un autre programme : il n’est pas supprimé." }])
    );
    assert!(!chemin.exists() && vision.exists());
    drop(tenu);
}
