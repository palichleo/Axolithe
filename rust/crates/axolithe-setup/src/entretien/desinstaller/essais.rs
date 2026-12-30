use super::*;
use crate::essais_communs::{installe, lier_dossier, tenir};

/// Des clés plein le coffre, comme après une vraie vie.
fn garni(cles: impl IntoIterator<Item = NomDeCle>) -> axolithe_core::coffre::CoffreEnMemoire {
    let coffre = axolithe_core::coffre::CoffreEnMemoire::default();
    cles.into_iter().for_each(|cle| coffre.ecrire(cle, "secret").unwrap());
    coffre
}

/// Une image et un fichier du programme ouverts ailleurs : tout le reste part, eux deux sont dits, et désinstaller de nouveau
/// finit. (Une image ouverte gardait toutes les autres, et Axolithe se disait « pas installé » la fois d'après.)
#[tokio::test]
async fn ce_qui_est_ouvert_ailleurs_se_dit_et_se_relance() {
    let ici = crate::essais_communs::tempdir().unwrap();
    let (disposition, choix, _) = installe(ici.path(), &ici.path().join("r"), |_| {}).await;
    let e = &choix.emplacements;
    let (image, licence) = (
        e.donnees.join("output/voyage/b.png"),
        disposition.version("0.7.0").join("licences/seule.txt"),
    );
    // (Chacun seul dans son dossier : sous Linux et Mac, c'est le dossier entier que `tenir` retient.)
    for tenu in [&image, &licence] {
        fs::create_dir_all(tenu.parent().unwrap()).unwrap();
        fs::write(tenu, b"tenu").unwrap();
    }
    for autre in ["output/a.png", "output/z.png"] {
        fs::write(e.donnees.join(autre), b"png").unwrap();
    }
    let (Some(une), Some(autre)) = (tenir(&image), tenir(&licence)) else {
        return;
    };
    let fait = desinstaller(&disposition, true, true).unwrap();
    let restes: Vec<&Path> = fait
        .restes
        .iter()
        .filter_map(|r| r.split(" : ").next().map(Path::new))
        .collect();
    assert_eq!(restes, [image.as_path(), licence.as_path()]);
    // Ce qui vient après un fichier tenu part aussi.
    assert!(!e.donnees.join("output/a.png").exists() && !e.donnees.join("output/z.png").exists());
    assert!(disposition.installation().is_some() && disposition.installeur().is_file());
    drop((une, autre));
    let fait = desinstaller(&disposition, true, true).unwrap();
    assert!(fait.restes.is_empty(), "{:?}", fait.restes);
    assert!(!e.programme.exists() && !e.donnees.exists() && !e.configuration.exists());
}

/// Les conversations parties, plus aucune clé ne reste au coffre ; gardées, ou si le coffre refuse, tout reste.
#[tokio::test]
async fn les_cles_et_les_comptes_partent_avec_les_conversations() {
    use axolithe_core::coffre::CoffreEnMemoire;
    struct Ferme(CoffreEnMemoire);
    impl Coffre for Ferme {
        fn lire(&self, cle: NomDeCle) -> Result<Option<String>, Probleme> {
            self.0.lire(cle)
        }
        fn ecrire(&self, cle: NomDeCle, valeur: &str) -> Result<(), Probleme> {
            self.0.ecrire(cle, valeur)
        }
        fn effacer(&self, _: NomDeCle) -> Result<(), Probleme> {
            Err(Probleme::new(Code::CoffreRefuse))
        }
    }
    let ici = crate::essais_communs::tempdir().unwrap();
    let (disposition, choix, _) = installe(ici.path(), &ici.path().join("r"), |_| {}).await;
    let donnees = &choix.emplacements.donnees;
    let sienne = uuid::Uuid::from_u128(7);
    let base = donnees.join("axolithe.sqlite");
    let ouverte = axolithe_store::Base::ouvrir(&base).unwrap();
    let connexions = serde_json::json!({ "connections": [{ "id": sienne.to_string(), "preset": "mistral" }] });
    axolithe_store::reglages::ecrire(&ouverte, axolithe_store::reglages::Cle::Distants, &connexions)
        .await
        .unwrap();
    drop(ouverte);
    let cles = || NomDeCle::COMMUNES.into_iter().chain([NomDeCle::Connexion(sienne)]);
    let pleines = |coffre: &dyn Coffre| cles().filter(|cle| coffre.lire(*cle).unwrap().is_some()).count();
    let installation = disposition.installation().unwrap();
    assert!(
        son_coffre(&installation).is_none(),
        "un essai ne touche jamais le vrai coffre"
    );
    // Refusées : dites, et la base qui les nomme reste pour la fois suivante.
    let ferme = Ferme(garni(cles()));
    let fait = retirer_tout(&disposition, &installation, (true, true), Some(&ferme), |_, _| {});
    assert!(fait.restes[0].starts_with(CLES_ET_COMPTES), "{:?}", fait.restes);
    assert!(base.is_file() && disposition.installation().is_some());
    let coffre = garni(cles());
    let fait = retirer_tout(&disposition, &installation, (true, true), Some(&coffre), |_, _| {});
    assert!(fait.restes.is_empty(), "{:?}", fait.restes);
    assert_eq!(pleines(&coffre), 0);
    assert!(!donnees.exists());
}

/// Des créations déplacées à la main sur un autre disque, derrière un lien : ni suivi ni retiré, et la désinstallation finit.
/// (Il se disait resté, et l'installation ne pouvait plus jamais partir.)
#[tokio::test]
async fn un_dossier_derriere_un_lien_reste_et_n_arrete_rien() {
    let ici = crate::essais_communs::tempdir().unwrap();
    let (disposition, choix, _) = installe(ici.path(), &ici.path().join("r"), |_| {}).await;
    let e = &choix.emplacements;
    let ailleurs = ici.path().join("Autre disque");
    fs::create_dir_all(&ailleurs).unwrap();
    fs::write(ailleurs.join("a.png"), b"png").unwrap();
    assert!(lier_dossier(&ailleurs, &e.donnees.join("output")));
    let fait = desinstaller(&disposition, true, true).unwrap();
    assert!(fait.restes.is_empty(), "{:?}", fait.restes);
    assert_eq!(fait.laisses, [e.donnees.join("output").display().to_string()]);
    assert!(!e.programme.exists());
    assert!(ailleurs.join("a.png").is_file() && e.donnees.join("output").join("a.png").is_file());
}

/// Un fichier que Windows tient à sa façon (un point d'analyse qui ne mène pas ailleurs, comme OneDrive) n'est pas un
/// lien : coché, il part. (Il restait, et l'écran disait « désinstallé ».)
#[cfg(windows)]
#[tokio::test]
async fn un_fichier_que_windows_tient_a_sa_facon_part() {
    let ici = crate::essais_communs::tempdir().unwrap();
    let (disposition, choix, _) = installe(ici.path(), &ici.path().join("r"), |_| {}).await;
    let e = &choix.emplacements;
    let tenu = e.donnees.join("media-secret");
    fs::write(&tenu, b"secret").unwrap();
    assert!(crate::essais_communs::poser_un_point_d_analyse(&tenu));
    let fait = desinstaller(&disposition, true, true).unwrap();
    assert!(
        fait.restes.is_empty() && fait.laisses.is_empty(),
        "{:?} {:?}",
        fait.restes,
        fait.laisses
    );
    assert!(tenu.symlink_metadata().is_err() && !e.donnees.exists());
}

/// Un dossier à la personne, déjà garni des mêmes noms qu'Axolithe : ce qui y était avant lui reste, case cochée ou non ;
/// ce qu'il y a mis part.
#[tokio::test]
async fn ce_qui_etait_la_avant_axolithe_reste() {
    for coche in [false, true] {
        let ici = crate::essais_communs::tempdir().unwrap();
        let (disposition, choix, _) = installe(ici.path(), &ici.path().join("r"), |choix| {
            let donnees = &choix.emplacements.donnees;
            for perso in ["tmp", "output"] {
                fs::create_dir_all(donnees.join(perso)).unwrap();
                fs::write(donnees.join(perso).join("a_moi.txt"), b"a moi").unwrap();
            }
        })
        .await;
        let donnees = &choix.emplacements.donnees;
        fs::create_dir_all(donnees.join("engines")).unwrap();
        fs::write(donnees.join("engines").join("moteur"), b"m").unwrap();
        let fait = desinstaller(&disposition, coche, coche).unwrap();
        assert!(fait.restes.is_empty(), "{:?}", fait.restes);
        assert!(!donnees.join("engines").exists());
        assert!(donnees.join("tmp/a_moi.txt").is_file() && donnees.join("output/a_moi.txt").is_file());
        // Dit seulement quand on a demandé à effacer.
        let laisses: Vec<String> = ["output", "tmp"]
            .iter()
            .map(|nom| donnees.join(nom).display().to_string())
            .collect();
        let mut dits = fait.laisses.clone();
        dits.sort();
        assert_eq!(dits, if coche { laisses } else { Vec::new() });
    }
}

/// Un autre Axolithe était là à son arrivée : les clés communes, qui lui servent aussi, restent (sinon une copie d'essai
/// désinstallée viderait les clés du vrai).
#[tokio::test]
async fn avec_un_autre_axolithe_les_cles_communes_restent() {
    let ici = crate::essais_communs::tempdir().unwrap();
    let (_, vrai, _) = installe(ici.path(), &ici.path().join("vrai"), |_| {}).await;
    let (copie, _, _) = installe(ici.path(), &ici.path().join("copie"), |choix| {
        choix.emplacements.configuration = vrai.emplacements.configuration.clone();
    })
    .await;
    let installation = copie.installation().unwrap();
    let coffre = garni(NomDeCle::COMMUNES);
    let fait = retirer_tout(&copie, &installation, (true, true), Some(&coffre), |_, _| {});
    assert!(fait.restes.is_empty(), "{:?}", fait.restes);
    for cle in NomDeCle::COMMUNES {
        assert!(coffre.lire(cle).unwrap().is_some(), "{}", cle.nom());
    }
    assert_eq!(fait.laisses, ["Les clés qu’un autre Axolithe utilise aussi"]);
}

/// Le disque des conversations débranché : coché, rien ne part et ça se dit ; non coché, où elles sont est noté pour la
/// prochaine fois.
#[tokio::test]
async fn un_disque_debranche_ne_fait_rien_partir() {
    let ici = crate::essais_communs::tempdir().unwrap();
    let disque = ici.path().join("Disque");
    let (disposition, choix, _) = installe(ici.path(), &ici.path().join("r"), |choix| {
        choix.emplacements.donnees = disque.join("Conversations");
    })
    .await;
    let e = &choix.emplacements;
    fs::write(e.donnees.join("axolithe.sqlite"), b"base").unwrap();
    let debranche = ici.path().join("Debranche");
    fs::rename(&disque, &debranche).unwrap();
    let refus = desinstaller(&disposition, true, false).unwrap_err();
    assert_eq!(refus.code, Code::InstallationDossierAbsent);
    assert!(disposition.installation().is_some() && disposition.version("0.7.0").is_dir());
    let fait = desinstaller(&disposition, false, false).unwrap();
    assert!(fait.restes.is_empty(), "{:?}", fait.restes);
    fs::rename(&debranche, &disque).unwrap();
    assert_eq!(souvenirs::gardes(&e.configuration).unwrap().donnees, e.donnees);
}

/// L'installeur tenu par un autre programme : le registre et `dossiers.json` restent avec lui, et un installeur retrouve
/// tout ; lâché, désinstaller de nouveau finit.
#[cfg(windows)]
#[tokio::test]
async fn l_installeur_tenu_garde_ce_qui_le_designe() {
    let ici = crate::essais_communs::tempdir().unwrap();
    let (disposition, choix, _) = installe(ici.path(), &ici.path().join("r"), |_| {}).await;
    let installation = disposition.installation().unwrap();
    let cle = installation.integration.registre.clone().unwrap();
    let dossiers = choix.emplacements.configuration.join("dossiers.json");
    let tenu = tenir(&disposition.installeur()).unwrap();
    let fait = desinstaller(&disposition, false, false).unwrap();
    assert_eq!(fait.restes.len(), 1, "{:?}", fait.restes);
    assert!(dossiers.is_file() && integration::installee_selon(&cle).is_some());
    drop(tenu);
    let fait = desinstaller(&disposition, false, false).unwrap();
    assert!(fait.restes.is_empty(), "{:?}", fait.restes);
    assert!(!dossiers.exists() && integration::installee_selon(&cle).is_none());
}
