//! Revenir à une copie, et arrêté n'importe où.

use super::*;
use crate::reglages::{Cle, ecrire_dans, lire_dans};

/// Hier « avant », aujourd'hui « après » et une conversation de plus ; un réglage changé depuis.
fn deux_jours() -> Lieu {
    let lieu = Lieu::new();
    lieu.ecrire(UNE, "avant");
    ecrire_dans(&lieu.base().tenir(), Cle::Consignes, Some(&json!("d'hier"))).unwrap();
    let sql = |quoi: &str| lieu.base().tenir().execute_batch(quoi).unwrap();
    sql(
        "INSERT INTO accords (projet, genre, commande, retenu_le) VALUES ('inbox', 'commande', 'npm test', 'x');
         INSERT INTO compteurs_prises VALUES ('inbox', 3);",
    );
    lieu.passer(1);
    lieu.soigner().unwrap();
    sql(
        "DELETE FROM accords; UPDATE compteurs_prises SET dernier = 7; INSERT INTO depenses_cloud (id, json) VALUES ('a', '{}');",
    );
    lieu.ecrire(UNE, "après");
    lieu.ecrire(DEUX, "nouvelle");
    ecrire_dans(&lieu.base().tenir(), Cle::Consignes, Some(&json!("d'aujourd'hui"))).unwrap();
    lieu
}

impl Lieu {
    fn rouvrir(&mut self) {
        self.base = None;
        finir_au_lancement(self.donnees()).unwrap();
        self.base = Some(Base::ouvrir(&self.chemin()).unwrap());
    }

    fn dit(&self) -> Vec<String> {
        mots(&self.base().tenir())
    }

    fn revenir(&mut self, rang: usize) {
        let nom = self.voir().copies[rang].nom.clone();
        preparer(self.donnees(), &nom, self.maintenant(), &|| true).unwrap();
        self.rouvrir();
    }
}

#[test]
fn ce_qui_a_ete_ecrit_depuis_est_garde_et_se_retrouve() {
    let mut lieu = deux_jours();
    lieu.revenir(0);
    assert_eq!(lieu.dit(), ["avant"]);
    let consignes = lire_dans(&lieu.base().tenir(), Cle::Consignes).unwrap();
    assert_eq!(
        consignes,
        Some(json!("d'aujourd'hui")),
        "un réglage ne change pas en silence"
    );
    let compte = |quoi: &str| {
        let connexion = lieu.base().tenir();
        connexion.query_row(quoi, [], |ligne| ligne.get::<_, i64>(0)).unwrap()
    };
    assert_eq!(
        compte("SELECT count(*) FROM accords"),
        0,
        "une autorisation retirée ne revient pas"
    );
    assert_eq!(compte("SELECT count(*) FROM depenses_cloud"), 1, "une dépense non plus");
    let dernier = "SELECT dernier FROM compteurs_prises WHERE projet = 'inbox'";
    assert_eq!(compte(dernier), 7, "un numéro ne se redonne pas");
    assert_eq!(gardees_a_cote(lieu.donnees()), [DEUX], "ses pièces jointes restent");
    lieu.soigner().unwrap();
    let vue = lieu.voir();
    assert_eq!(
        vue.copies.iter().map(|copie| copie.retour).collect::<Vec<_>>(),
        [true, false]
    );
    assert_eq!(gardees_a_cote(lieu.donnees()), [DEUX]);
    assert_eq!(lieu.noms().len(), 2, "{:?}", lieu.noms());
    // Et retour : rien n'a été perdu.
    lieu.revenir(0);
    assert_eq!(lieu.dit(), ["après", "nouvelle"]);
    assert_eq!(gardees_a_cote(lieu.donnees()), Vec::<String>::new());
    lieu.rouvrir();
    assert_eq!(lieu.dit(), ["après", "nouvelle"], "une fois seulement");
}

#[test]
fn coupe_n_importe_ou_le_lancement_suivant_a_l_une_ou_l_autre_base_entiere() {
    // Ce que chaque renommage laisse sur le disque, dans l'ordre : le serveur coupé juste après.
    let journal = |chemin: &Path| PathBuf::from(format!("{}-wal", chemin.display()));
    for coupe in ["préparation", "demande", "journal", "base", "arrivée", "rangement"] {
        let mut lieu = deux_jours();
        let ici = sauvegardes(lieu.donnees());
        let nom = lieu.voir().copies[0].nom.clone();
        preparer(lieu.donnees(), &nom, lieu.maintenant(), &|| true).unwrap();
        let demande: serde_json::Value = serde_json::from_slice(&fs::read(ici.join("retour.json")).unwrap()).unwrap();
        let garde = ici.join(demande["aside"].as_str().unwrap());
        // Un serveur planté : son journal est encore là, et tient le dernier message.
        let plante = tempfile::tempdir().unwrap();
        for chemin in [lieu.chemin(), journal(&lieu.chemin())] {
            fs::copy(&chemin, plante.path().join(chemin.file_name().unwrap())).unwrap();
        }
        lieu.base = None;
        for chemin in [lieu.chemin(), journal(&lieu.chemin())] {
            fs::copy(plante.path().join(chemin.file_name().unwrap()), &chemin).unwrap();
        }
        let rang = ["préparation", "demande", "journal", "base", "arrivée", "rangement"]
            .iter()
            .position(|un| *un == coupe)
            .unwrap();
        if rang == 0 {
            fs::remove_file(ici.join("retour.json")).unwrap();
        }
        if rang >= 2 {
            fs::create_dir_all(&garde).unwrap();
            fs::rename(journal(&lieu.chemin()), garde.join("axolithe.sqlite-wal")).unwrap();
        }
        if rang >= 3 {
            fs::rename(lieu.chemin(), garde.join("axolithe.sqlite")).unwrap();
        }
        if rang >= 4 {
            fs::rename(ici.join("retour/axolithe.sqlite"), lieu.chemin()).unwrap();
        }
        if rang >= 5 {
            fs::remove_file(ici.join(&nom)).unwrap();
        }
        lieu.rouvrir();
        if rang == 0 {
            assert_eq!(lieu.dit(), ["après", "nouvelle"], "{coupe} : rien n'était décidé");
            assert_eq!(lieu.noms(), [nom], "{coupe}");
            continue;
        }
        assert_eq!(lieu.dit(), ["avant"], "{coupe}");
        lieu.soigner().unwrap();
        lieu.revenir(0);
        assert_eq!(
            lieu.dit(),
            ["après", "nouvelle"],
            "{coupe} : la base d'avant est entière"
        );
    }
}

#[test]
fn une_copie_abimee_ou_partie_ne_change_rien() {
    let mut lieu = deux_jours();
    let nom = lieu.voir().copies[0].nom.clone();
    let copie = sauvegardes(lieu.donnees()).join(&nom);
    let octets = fs::read(&copie).unwrap();
    for abimee in [&octets[..octets.len() / 2], b"pas une copie", b""] {
        fs::write(&copie, abimee).unwrap();
        let probleme = preparer(lieu.donnees(), &nom, lieu.maintenant(), &|| true).unwrap_err();
        assert_eq!(probleme.code, axolithe_core::Code::CopiePasRemise);
    }
    for nom in ["../axolithe.sqlite", "axolithe-0-2020-01-01.sqlite.gz", ""] {
        let probleme = preparer(lieu.donnees(), nom, lieu.maintenant(), &|| true).unwrap_err();
        assert_eq!(probleme.code, axolithe_core::Code::CopieIntrouvable);
    }
    lieu.rouvrir();
    assert_eq!(lieu.dit(), ["après", "nouvelle"]);
    assert_eq!(lieu.noms(), [nom], "rien n'est laissé à côté");
}

#[test]
fn la_base_d_aujourd_hui_abimee_on_revient_quand_meme_et_elle_est_gardee() {
    let mut lieu = deux_jours();
    let nom = lieu.voir().copies[0].nom.clone();
    preparer(lieu.donnees(), &nom, lieu.maintenant(), &|| true).unwrap();
    lieu.base = None;
    fs::write(lieu.chemin(), "plus une base").unwrap();
    lieu.rouvrir();
    assert_eq!(lieu.dit(), ["avant"]);
    let gardee = lieu
        .noms()
        .into_iter()
        .find(|nom| nom.starts_with("avant-retour"))
        .unwrap();
    let gardee = sauvegardes(lieu.donnees()).join(gardee).join("axolithe.sqlite");
    assert_eq!(fs::read_to_string(gardee).unwrap(), "plus une base");
}
