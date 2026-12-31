//! Le même mot, dans les copies de la base : brutes, compressées, sur un autre disque, d'un format d'avant, et arrêté au milieu.

use super::*;
use crate::copies::essais::{Lieu, UNE, au_calme, jusqu_a};
use crate::copies::{self, Geste, Rate};

const JOUR: u64 = 24 * 3600;

/// La seconde conversation de `Lieu`, jamais effacée.
const RESTE: &str = "Le jardin du voisin";

impl Monde {
    /// Une copie de chaque sorte, chacune de son jour : avant un format, avant deux mises à jour, et celle d'un jour, compressée.
    pub(super) fn copier_partout(&self) {
        let brute = |nom: &str, jours: u64| {
            let chemin = self.donnees().join(nom);
            fs::create_dir_all(chemin.parent().unwrap()).unwrap();
            self.sql(&format!("VACUUM INTO '{}'", chemin.display()));
            let quand = std::time::SystemTime::now() - std::time::Duration::from_secs(jours * JOUR);
            let fichier = fs::File::options().write(true).open(&chemin).unwrap();
            fichier.set_modified(quand).unwrap();
        };
        brute("sauvegardes/avant-0.7.300/axolithe.sqlite", 4);
        let maintenant = crate::instants::maintenant_ms();
        copies::entretenir(
            self.donnees(),
            &self.donnees().join("axolithe.sqlite"),
            &au_calme(),
            maintenant,
        )
        .unwrap();
        assert_eq!(self.dans_les_copies(&self.donnees().join("sauvegardes")).len(), 2);
        // Deux de plus, pas encore rangées.
        brute("axolithe.sqlite.format-16.sauvegarde", 12);
        brute("sauvegardes/avant-0.7.348/axolithe.sqlite", 0);
    }

    /// Chaque copie compressée de `dossier` rouverte : combien de conversations elle tient. Toutes ont celle du voisin.
    pub(super) fn dans_les_copies(&self, dossier: &Path) -> Vec<i64> {
        let entrees = fs::read_dir(dossier).unwrap().flatten().map(|entree| entree.path());
        entrees
            .filter(|chemin| chemin.extension().is_some_and(|fin| fin == "gz"))
            .map(|chemin| {
                let ici = tempfile::tempdir().unwrap();
                fs::write(ici.path().join("a.sqlite"), deplie(&chemin)).unwrap();
                let base = rusqlite::Connection::open(ici.path().join("a.sqlite")).unwrap();
                let ok: String = base
                    .query_row("PRAGMA integrity_check", [], |ligne| ligne.get(0))
                    .unwrap();
                assert_eq!(ok, "ok");
                let voisin = "SELECT count(*) FROM messages WHERE conversation = ?1";
                assert_eq!(
                    base.query_row(voisin, [AUTRE], |ligne| ligne.get::<_, i64>(0)).unwrap(),
                    1
                );
                base.query_row("SELECT count(*) FROM conversations", [], |ligne| ligne.get(0))
                    .unwrap()
            })
            .collect()
    }
}

/// La conversation `UNE` de ces données, qui porte le mot, supprimée définitivement.
fn supprimer(lieu: &Lieu) {
    let vers = lieu.donnees().join("output");
    let dossiers = Dossiers {
        historique: &lieu.donnees().join("history"),
        sorties: &vers,
        donnees: lieu.donnees(),
    };
    let pourquoi = Pourquoi {
        raison: "user",
        evenement: "effacée",
        onglet: "",
    };
    let mut connexion = lieu.base().tenir();
    conversations::mettre_a_la_corbeille(&connexion, UNE, Raison::Utilisateur, "").unwrap();
    let session = prises::Session::default();
    let suites = corbeille::effacer_conversation(&mut connexion, &session, &dossiers, UNE, &pourquoi, false);
    assert!(suites.unwrap().is_some());
}

/// Des données où `UNE` porte le mot depuis trois jours.
fn trois_jours() -> Lieu {
    let lieu = Lieu::new();
    lieu.ecrire(AUTRE, RESTE);
    for jour in 0..3 {
        lieu.ecrire(UNE, &mot(&format!("jour {jour}")));
        lieu.passer(1);
        lieu.soigner().unwrap();
    }
    assert_eq!(lieu.ages(), [1, 3]);
    lieu
}

fn rattraper(lieu: &Lieu) -> bool {
    copies::rattraper(lieu.donnees(), lieu.maintenant(), &|| true)
}

#[test]
fn sur_un_disque_debranche_le_mot_part_des_qu_il_revient() {
    let lieu = trois_jours();
    let ailleurs = tempfile::tempdir().unwrap();
    let (disque, tiroir) = (ailleurs.path().join("E"), ailleurs.path().join("tiroir"));
    fs::create_dir(&disque).unwrap();
    copies::choisir(lieu.donnees(), Some(&disque)).unwrap();
    lieu.soigner().unwrap();
    assert_eq!(ce_qui_reste(&disque).len(), 2, "elles y sont, avec le mot");

    fs::rename(&disque, &tiroir).unwrap();
    supprimer(&lieu);
    assert!(rattraper(&lieu), "il en reste sur le disque absent");
    assert_eq!(ce_qui_reste(lieu.donnees()), Vec::<PathBuf>::new());
    // Des jours passent, d'autres choses s'effacent : la liste attend, même après un redémarrage.
    lieu.passer(2);
    lieu.soigner().unwrap();
    assert!(rattraper(&lieu));
    // Revenir à une copie ne l'oublie pas non plus.
    assert_eq!(ce_qui_reste(&tiroir).len(), 2);

    fs::rename(&tiroir, &disque).unwrap();
    assert!(!rattraper(&lieu));
    assert_eq!(ce_qui_reste(ailleurs.path()), Vec::<PathBuf>::new());
    assert_eq!(ce_qui_reste(lieu.donnees()), Vec::<PathBuf>::new());
    let gardees = crate::copies::essais::noms(&disque);
    assert_eq!(gardees.len(), 2, "les copies, elles, restent");
    for nom in gardees {
        assert_eq!(lieu.dans(&disque, &nom), [RESTE]);
    }
}

#[test]
fn le_meme_disque_sous_une_autre_lettre_perd_le_mot_aussi() {
    let lieu = trois_jours();
    let ailleurs = tempfile::tempdir().unwrap();
    let (e, f) = (ailleurs.path().join("E"), ailleurs.path().join("F"));
    fs::create_dir(&e).unwrap();
    copies::choisir(lieu.donnees(), Some(&e)).unwrap();
    lieu.soigner().unwrap();
    fs::rename(&e, &f).unwrap();
    supprimer(&lieu);
    assert!(rattraper(&lieu));
    copies::choisir(lieu.donnees(), Some(&f)).unwrap();
    assert!(!rattraper(&lieu));
    assert_eq!(ce_qui_reste(ailleurs.path()), Vec::<PathBuf>::new());
    assert_eq!(lieu.ages(), [1, 3], "et elles restent");
}

#[test]
fn arrete_au_milieu_le_lancement_suivant_finit() {
    let lieu = trois_jours();
    supprimer(&lieu);
    let (ici, avant) = (lieu.donnees().join("sauvegardes"), tempfile::tempdir().unwrap());
    let remettre = |de: &Path, vers: &Path| {
        let _ = fs::remove_dir_all(vers);
        fs::create_dir_all(vers).unwrap();
        for entree in fs::read_dir(de).unwrap().flatten() {
            fs::copy(entree.path(), vers.join(entree.file_name())).unwrap();
        }
    };
    remettre(&ici, avant.path());
    for n in 0.. {
        remettre(avant.path(), &ici);
        let continuer = jusqu_a(n);
        let reste = copies::rattraper(lieu.donnees(), lieu.maintenant(), &continuer);
        // Tué là, avec ce que son travail laisse sur le disque.
        for nom in crate::copies::essais::noms(&ici) {
            assert!(lieu.dans(&ici, &nom).contains(&RESTE.to_owned()), "arrêté au pas {n}");
        }
        fs::create_dir_all(ici.join("en-travail")).unwrap();
        fs::write(ici.join("en-travail/axolithe.sqlite"), MOT).unwrap();
        assert!(!rattraper(&lieu));
        assert_eq!(ce_qui_reste(lieu.donnees()), Vec::<PathBuf>::new(), "arrêté au pas {n}");
        assert_eq!(lieu.ages(), [1, 3], "arrêté au pas {n}");
        if !reste {
            assert!(n > 5);
            break;
        }
    }
}

#[test]
fn effacee_pendant_que_la_copie_se_fait_elle_n_y_est_pas() {
    let lieu = Lieu::new();
    lieu.ecrire(AUTRE, RESTE);
    lieu.ecrire(UNE, &mot("jour"));
    let pas = std::cell::Cell::new(0);
    let continuer = || {
        pas.set(pas.get() + 1);
        // La base est lue, la copie se compresse.
        if pas.get() == 3 {
            supprimer(&lieu);
        }
        true
    };
    let moyens = copies::Moyens {
        continuer: &continuer,
        libre: &|_| None,
    };
    let base = lieu.donnees().join("axolithe.sqlite");
    let faite = copies::entretenir(lieu.donnees(), &base, &moyens, lieu.maintenant());
    assert!(matches!(faite, Err(Rate::Arretee)), "{faite:?}");
    assert_eq!(ce_qui_reste(lieu.donnees()), Vec::<PathBuf>::new());
    lieu.soigner().unwrap();
    assert_eq!(lieu.ages(), [0]);
    assert_eq!(ce_qui_reste(lieu.donnees()), Vec::<PathBuf>::new());
}

#[test]
fn celle_d_une_version_a_l_essai_attend_puis_perd_le_mot_des_qu_elle_est_confirmee() {
    let lieu = trois_jours();
    let essai = copies::avant(lieu.donnees(), axolithe_core::VERSION);
    fs::create_dir_all(&essai).unwrap();
    let vers = essai.join("axolithe.sqlite");
    lieu.base()
        .tenir()
        .execute("VACUUM INTO ?1", [vers.to_string_lossy()])
        .unwrap();
    let dire = |etat: &str| {
        let statut = json!({"state": etat, "version": axolithe_core::VERSION, "error": "", "pid": null});
        fs::write(lieu.donnees().join(copies::STATUT), statut.to_string()).unwrap();
    };
    dire("restarting");
    supprimer(&lieu);
    assert!(rattraper(&lieu));
    assert_eq!(
        ce_qui_reste(lieu.donnees()),
        [vers],
        "la version d'avant peut encore revenir"
    );
    dire("done");
    assert!(!rattraper(&lieu));
    assert_eq!(ce_qui_reste(lieu.donnees()), Vec::<PathBuf>::new());
}

#[test]
fn une_copie_abimee_part_tout_entiere() {
    let lieu = trois_jours();
    let ici = lieu.donnees().join("sauvegardes");
    let abimee = ici.join(&lieu.voir().copies[0].nom);
    let octets = fs::read(&abimee).unwrap();
    fs::write(&abimee, &octets[..octets.len() - 40]).unwrap();
    supprimer(&lieu);
    assert!(!rattraper(&lieu));
    assert_eq!((abimee.exists(), lieu.ages()), (false, vec![3]));
    assert_eq!(ce_qui_reste(lieu.donnees()), Vec::<PathBuf>::new());
}

#[test]
fn une_copie_d_un_format_d_avant_prend_celui_d_aujourd_hui_et_perd_le_mot() {
    let lieu = Lieu::new();
    lieu.ecrire(AUTRE, RESTE);
    lieu.ecrire(UNE, &mot("jour"));
    // La base d'un Axolithe de décembre, avec les mêmes conversations, et les versions d'un message modifié qu'il gardait.
    let ancienne = crate::copies::avant_le_format(&lieu.donnees().join("axolithe.sqlite"), 12);
    let base = Base::ouvrir_avec(&ancienne, &crate::MIGRATIONS[..12]).unwrap();
    let texte = mot("jour");
    base.tenir()
        .execute_batch(&format!(
            "INSERT INTO conversations (id, projet, titre, titre_montre, cree_le, modifie_le) VALUES
                ('{UNE}', 'inbox', '{texte}', '{texte}', '2026-12-20T10:00:00.000Z', '2026-12-20T10:00:00.000Z'),
                ('{AUTRE}', 'inbox', '{RESTE}', '{RESTE}', '2026-12-20T10:00:00.000Z', '2026-12-20T10:00:00.000Z');
             INSERT INTO messages (conversation, rang, json) VALUES
                ('{UNE}', 0, json_object('role', 'user', 'content', '{texte}')),
                ('{AUTRE}', 0, json_object('role', 'user', 'content', '{RESTE}'));
             INSERT INTO versions_conversation (conversation, garde_le, json)
                VALUES ('{UNE}', '2026-12-20T10:00:00.000Z', '{texte}');",
        ))
        .unwrap();
    drop(base);
    lieu.passer(3);
    supprimer(&lieu);
    assert!(!rattraper(&lieu));
    assert_eq!(ce_qui_reste(lieu.donnees()), Vec::<PathBuf>::new());
    let nom = lieu.voir().copies[0].nom.clone();
    assert_eq!(lieu.dans(&lieu.donnees().join("sauvegardes"), &nom), [RESTE]);
}

/// Ce qui n'est pas une conversation : le mot y est, il s'efface de la base comme le fait l'utilisateur, puis des copies.
#[tokio::test]
async fn chaque_autre_effacement_vide_aussi_les_copies() {
    let lieu = Lieu::new();
    lieu.ecrire(AUTRE, RESTE);
    let (base, donnees) = (lieu.base().clone(), lieu.donnees().to_owned());
    let session = prises::Session::default();
    const ID: &str = "cccccccc-0000-4000-8000-000000000001";
    const PROJET: &str = "dddddddd-0000-4000-8000-000000000001";
    let texte = mot("ici");
    let sql = |quoi: String| base.tenir().execute_batch(&quoi).unwrap();
    let mut essayes = 0;
    for quoi in [
        "prise",
        "bobine",
        "référence",
        "membre",
        "souvenir",
        "souvenirs",
        "projet",
    ] {
        match quoi {
            "prise" => {
                let fiche = json!({
                    "mediaType": "image", "id": PRISE, "conversationId": AUTRE, "workflowId": "m", "workflowName": "m", "prompt": texte,
                    "parameters": {}, "provider": "native", "createdAt": crate::instants::maintenant(),
                    "outputs": [{"source": {"filename": "a.png", "subfolder": "image", "type": "output"}, "take": 1}],
                });
                prises::mettre(&mut base.tenir(), &session, &fiche, true).unwrap();
            }
            "bobine" => sql(format!(
                "INSERT INTO bobines (id, modifie_le, corbeille_le, texte)
                 VALUES ('{ID}', '2026-12-01T00:00:00.000Z', '2026-12-01T00:00:00.000Z', '{{\"id\":\"{ID}\",\"name\":\"{texte}\"}}');"
            )),
            "référence" => sql(format!(
                "INSERT INTO references_projet (id, projet, numero, sha256, nom, mime, taille, cree_le, json)
                 VALUES ('{ID}', 'inbox', 1, 'x', '{texte}', 'image/png', 1, '2026-12-01T00:00:00.000Z', '{{}}');"
            )),
            "membre" => sql(format!(
                "INSERT INTO distribution (projet, rang, json)
                 VALUES ('inbox', 0, json_object('id', '{ID}', 'kind', 'character', 'name', '{texte}'));"
            )),
            "souvenir" | "souvenirs" => sql(format!(
                "INSERT INTO souvenirs (id, ou, texte, dit, le, oublie_le) VALUES
                    ('{ID}', 'partout', '{texte}', '', 'x', '2020-01-01T00:00:00.000Z');
                 INSERT INTO souvenirs (id, ou, texte, dit, le, remplace_par) VALUES ('avant', 'partout', '{texte}', '', 'x', '{ID}');"
            )),
            _ => sql(format!("INSERT INTO projets (id, nom, rang) VALUES ('{PROJET}', '{texte}', 9);")),
        }
        lieu.passer(2);
        lieu.ecrire(AUTRE, RESTE);
        lieu.passer(1);
        assert!(lieu.soigner().unwrap(), "{quoi}");
        assert!(
            !ce_qui_reste(&donnees.join("sauvegardes")).is_empty(),
            "{quoi} : la copie le tient"
        );
        let combien = lieu.ages().len();
        match quoi {
            "prise" => {
                let mise = prises::mettre_a_la_corbeille(&base.tenir(), AUTRE, PRISE, None, "inbox").unwrap();
                assert!(mise.is_some());
                let lot = prises::corbeille(&base.tenir(), None).unwrap()[0]["id"].clone();
                let dossiers = Dossiers {
                    historique: &donnees,
                    sorties: &donnees,
                    donnees: &donnees,
                };
                corbeille::effacer_prise(
                    &mut base.tenir(),
                    &session,
                    &dossiers,
                    Some(&json!(AUTRE)),
                    Some(&lot),
                    false,
                )
                .unwrap()
                .unwrap();
            }
            "bobine" => drop(crate::bobines::effacer(&base, ID).await.unwrap()),
            "référence" => crate::references::retirer(&base, &donnees, ID).await.unwrap(),
            "membre" => drop(crate::distribution::retirer(&base, "inbox", &json!(ID)).await.unwrap()),
            "souvenir" => assert_eq!(
                crate::souvenirs::gestes::purger(&mut base.tenir(), lieu.maintenant()).unwrap(),
                1
            ),
            "souvenirs" => drop(crate::souvenirs::gestes::tout_oublier(&mut base.tenir()).unwrap()),
            _ => drop(corbeille::supprimer_projet(&mut base.tenir(), &session, PROJET, "").unwrap()),
        }
        assert!(!rattraper(&lieu), "{quoi}");
        assert_eq!(ce_qui_reste(&donnees), Vec::<PathBuf>::new(), "{quoi}");
        assert_eq!(lieu.ages().len(), combien, "{quoi} : les copies restent");
        essayes += 1;
    }
    assert_eq!(essayes, 7);
    // Et ce que rien ne sait refaire : la copie part.
    copies::confier(&donnees, &[Geste::Tout]).unwrap();
    assert!(!rattraper(&lieu));
    assert_eq!(lieu.ages(), Vec::<i32>::new());
}

/// Un antivirus la lit sans la laisser changer. (Ailleurs que sous Windows, un fichier ouvert se remplace.)
#[cfg(windows)]
#[test]
fn une_copie_que_windows_tient_perd_le_mot_au_passage_suivant() {
    use std::os::windows::fs::OpenOptionsExt as _;
    const LIRE_SEULEMENT: u32 = 1;
    let lieu = trois_jours();
    let tenue = lieu.donnees().join("sauvegardes").join(&lieu.voir().copies[0].nom);
    supprimer(&lieu);
    let fichier = fs::File::options()
        .read(true)
        .share_mode(LIRE_SEULEMENT)
        .open(&tenue)
        .unwrap();
    assert!(rattraper(&lieu), "elle attend");
    assert_eq!(ce_qui_reste(lieu.donnees()), [tenue]);
    assert_eq!(lieu.ages(), [3], "et ne se propose pas d'ici là");
    drop(fichier);
    assert!(!rattraper(&lieu));
    assert_eq!(ce_qui_reste(lieu.donnees()), Vec::<PathBuf>::new());
}
