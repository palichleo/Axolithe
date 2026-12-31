//! Les copies, une vie entière : faites, gardées, remises, sur un autre disque. Ce qui s'y efface : `effacement/mot_rare/copies.rs`.

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::json;

use super::*;
use crate::conversations::{self, Options};
use crate::{Base, instants};

mod ailleurs;
mod mesure;
mod retour;

pub(crate) const JOUR: i64 = 24 * 3600 * 1000;

pub(crate) const UNE: &str = "11111111-2222-4333-8444-000000000001";
pub(crate) const DEUX: &str = "11111111-2222-4333-8444-000000000002";

/// Rien ne travaille, et le disque est grand.
pub(crate) fn au_calme() -> Moyens<'static> {
    Moyens {
        continuer: &|| true,
        libre: &|_| None,
    }
}

/// Des données, à une date : `jours` après aujourd'hui.
pub(crate) struct Lieu {
    pub base: Option<Base>,
    pub dossier: tempfile::TempDir,
    jours: Cell<i64>,
}

impl Lieu {
    pub fn new() -> Lieu {
        let dossier = tempfile::tempdir().unwrap();
        let base = Base::ouvrir(&dossier.path().join("axolithe.sqlite")).unwrap();
        Lieu {
            base: Some(base),
            dossier,
            jours: Cell::new(0),
        }
    }

    pub fn donnees(&self) -> &Path {
        self.dossier.path()
    }

    pub fn chemin(&self) -> PathBuf {
        self.donnees().join("axolithe.sqlite")
    }

    pub fn base(&self) -> &Base {
        self.base.as_ref().unwrap()
    }

    pub fn maintenant(&self) -> i64 {
        instants::maintenant_ms() + self.jours.get() * JOUR
    }

    pub fn passer(&self, jours: i64) {
        self.jours.set(self.jours.get() + jours);
    }

    /// Une conversation où l'on écrit aujourd'hui.
    pub fn ecrire(&self, id: &str, texte: &str) {
        let mut connexion = self.base().tenir();
        let entree = json!({"id": id, "messages": [{"role": "user", "content": texte}]});
        let sans_revision = |connexion: &Connection| {
            conversations::resume_de(connexion, id)
                .unwrap()
                .map(|r| r["revision"].clone())
        };
        let mut entree = entree.as_object().unwrap().clone();
        if let Some(revision) = sans_revision(&connexion) {
            entree.insert("revision".into(), revision);
        }
        conversations::enregistrer(
            &mut connexion,
            &self.donnees().join("history"),
            &entree,
            &Options::default(),
        )
        .unwrap();
        connexion
            .execute(
                "UPDATE conversations SET modifie_le = ?2 WHERE id = ?1",
                [id, &instants::iso(self.maintenant())],
            )
            .unwrap();
    }

    pub fn soigner(&self) -> Result<bool, Rate> {
        entretenir(self.donnees(), &self.chemin(), &au_calme(), self.maintenant())
    }

    pub fn voir(&self) -> Vue {
        voir(self.donnees()).unwrap()
    }

    /// Les âges des copies où l'on peut revenir.
    pub fn ages(&self) -> Vec<i32> {
        let aujourd_hui = lieu::jour_de_ms(self.maintenant());
        let jour = |vue: &vue::UneVue| vue.jour.parse::<jiff::civil::Date>().unwrap();
        self.voir()
            .copies
            .iter()
            .map(|vue| (aujourd_hui - jour(vue)).get_days())
            .collect()
    }

    /// Ce que dit `UNE` dans la copie `nom`.
    pub fn dans(&self, dossier: &Path, nom: &str) -> Vec<String> {
        let ici = tempfile::tempdir().unwrap();
        let base = ici.path().join("a.sqlite");
        fichier::deplier(&dossier.join(nom), &base, &|| true).unwrap();
        mots(&Connection::open(base).unwrap())
    }

    pub fn noms(&self) -> Vec<String> {
        noms(&sauvegardes(self.donnees()))
    }
}

pub(crate) fn mots(connexion: &Connection) -> Vec<String> {
    let mut requete = connexion
        .prepare("SELECT json_extract(json, '$.content') FROM messages ORDER BY conversation, rang")
        .unwrap();
    let mots = requete.query_map([], |ligne| ligne.get(0)).unwrap();
    mots.map(Result::unwrap).collect()
}

pub(crate) fn noms(dossier: &Path) -> Vec<String> {
    let entrees = fs::read_dir(dossier).into_iter().flatten().flatten();
    let mut noms: Vec<String> = entrees
        .map(|entree| entree.file_name().to_string_lossy().into_owned())
        .filter(|nom| nom != "copies.json")
        .collect();
    noms.sort();
    noms
}

#[test]
fn une_copie_par_jour_ou_l_on_s_en_sert_et_trois_en_tout() {
    let lieu = Lieu::new();
    assert!(!lieu.soigner().unwrap(), "rien n'est encore écrit");
    lieu.ecrire(UNE, "lundi");
    assert!(lieu.soigner().unwrap(), "sans aucune copie, tout de suite");
    lieu.ecrire(UNE, "lundi soir");
    assert!(!lieu.soigner().unwrap(), "une par jour");
    lieu.passer(1);
    assert!(lieu.soigner().unwrap());
    let nom = lieu.voir().copies[0].nom.clone();
    assert_eq!(
        lieu.dans(&sauvegardes(lieu.donnees()), &nom),
        ["lundi soir"],
        "le jour entier"
    );
    assert_eq!(lieu.voir().copies.len(), 1, "la même, refaite");
    // Rien de neuf : rien ne se recopie, des jours durant.
    for _ in 0..3 {
        lieu.passer(1);
        assert!(!lieu.soigner().unwrap());
    }
    assert_eq!(lieu.ages(), [4]);
    // Servi chaque jour pendant deux mois : trois au plus, la dernière, une de la semaine, une du mois.
    for n in 0..60 {
        // Un jour sur deux, le premier calme n'arrive qu'après le travail du matin.
        lieu.ecrire(UNE, &format!("jour {n}"));
        lieu.passer(1);
        if n % 2 == 0 {
            lieu.ecrire(UNE, &format!("matin {n}"));
        }
        assert!(lieu.soigner().unwrap(), "jour {n}");
        let ages = lieu.ages();
        assert!(
            ages.len() <= 3 && ages[0] == n % 2 && ages.iter().all(|age| *age <= 30),
            "jour {n} : {ages:?}"
        );
        assert_eq!(lieu.noms().len(), ages.len(), "rien d'autre sur le disque");
    }
    assert_eq!(lieu.ages().len(), 3);
}

#[test]
fn celles_d_avant_une_mise_a_jour_ou_un_format_suivent_la_meme_regle() {
    let lieu = Lieu::new();
    lieu.ecrire(UNE, "bonjour");
    let brute = |place: PathBuf, jours: i64| {
        fs::create_dir_all(place.parent().unwrap()).unwrap();
        lieu.base()
            .tenir()
            .execute("VACUUM INTO ?1", [place.to_string_lossy()])
            .unwrap();
        let quand = std::time::SystemTime::now() - std::time::Duration::from_millis((jours * JOUR).unsigned_abs());
        fs::File::options()
            .write(true)
            .open(&place)
            .unwrap()
            .set_modified(quand)
            .unwrap();
    };
    for (format, jours) in [(10, 45), (11, 29), (12, 21), (13, 9), (14, 6), (15, 6), (16, 3)] {
        brute(avant_le_format(&lieu.chemin(), format), jours);
    }
    brute(avant(lieu.donnees(), "0.7.1").join("axolithe.sqlite"), 2);
    brute(avant(lieu.donnees(), axolithe_core::VERSION).join("axolithe.sqlite"), 0);
    // Celle qu'une version à l'essai demande encore ne bouge pas.
    let dire = |etat: &str| {
        let statut = json!({"state": etat, "version": axolithe_core::VERSION, "error": "", "pid": null});
        fs::write(lieu.donnees().join(STATUT), statut.to_string()).unwrap();
    };
    dire("restarting");
    assert!(a_l_essai(lieu.donnees()));
    lieu.soigner().unwrap();
    let essai = format!("avant-{}", axolithe_core::VERSION);
    assert_eq!(lieu.noms().iter().filter(|nom| **nom == essai).count(), 1);
    assert_eq!(lieu.ages(), [0, 6, 29]);
    assert_eq!(
        noms(lieu.donnees()).iter().filter(|nom| nom.contains("format")).count(),
        0
    );
    // Confirmée, elle entre dans la règle : celle du jour est déjà là, elle part.
    dire("done");
    lieu.soigner().unwrap();
    assert_eq!((lieu.noms().len(), lieu.ages()), (3, vec![0, 6, 29]));
    assert_eq!(
        lieu.dans(&sauvegardes(lieu.donnees()), &lieu.voir().copies[2].nom),
        ["bonjour"]
    );
}

/// `continuer` qui dit non à la `n`-ième question.
pub(crate) fn jusqu_a(n: usize) -> impl Fn() -> bool {
    let compte = Cell::new(0);
    move || {
        compte.set(compte.get() + 1);
        compte.get() <= n
    }
}

#[test]
fn arretee_par_un_travail_a_n_importe_quel_moment_elle_ne_laisse_rien_puis_se_fait() {
    let lieu = Lieu::new();
    lieu.ecrire(UNE, "bonjour");
    for n in 0.. {
        let continuer = jusqu_a(n);
        let moyens = Moyens {
            continuer: &continuer,
            libre: &|_| None,
        };
        match entretenir(lieu.donnees(), &lieu.chemin(), &moyens, lieu.maintenant()) {
            Ok(faite) => {
                assert!(faite && n > 3, "faite au bout de {n}");
                break;
            }
            Err(Rate::Arretee) => assert!(lieu.noms().is_empty(), "au pas {n} : {:?}", lieu.noms()),
            Err(rate) => panic!("{rate}"),
        }
    }
    assert_eq!(lieu.ages(), [0]);
}

#[test]
fn un_arret_brutal_laisse_des_morceaux_que_le_passage_suivant_efface() {
    let lieu = Lieu::new();
    lieu.ecrire(UNE, "bonjour");
    lieu.soigner().unwrap();
    let ici = sauvegardes(lieu.donnees());
    let nom = lieu.noms()[0].clone();
    fs::write(ici.join(format!("{nom}.tmp")), "à moitié").unwrap();
    fs::create_dir_all(ici.join("en-travail")).unwrap();
    fs::write(ici.join("en-travail/axolithe.sqlite"), "à moitié").unwrap();
    assert!(!rattraper(lieu.donnees(), lieu.maintenant(), &|| true));
    assert_eq!(lieu.noms(), [nom]);
}

#[test]
fn ecrire_n_attend_pas_la_copie_et_elle_tient_l_instant_ou_elle_a_commence() {
    let lieu = Lieu::new();
    // (Plus d'un pas de copie.)
    let long = "avant ".repeat(20_000);
    for n in 0..12 {
        lieu.ecrire(&format!("aaaaaaaa-0000-4000-8000-{n:012}"), &long);
    }
    let ecrits = Cell::new(0);
    let continuer = || {
        // À chaque pas de la copie, l'utilisateur écrit.
        ecrits.set(ecrits.get() + 1);
        lieu.ecrire(DEUX, &format!("pendant {}", ecrits.get()));
        true
    };
    let ici = tempfile::tempdir().unwrap();
    let copie = ici.path().join("a.sqlite");
    fichier::prendre(&lieu.chemin(), &copie, &continuer, |_| Ok(())).unwrap();
    assert!(ecrits.get() > 0);
    fichier::relire(&copie, &|| true).unwrap();
    assert!(mots(&Connection::open(copie).unwrap()) == vec![long; 12]);
}

#[test]
fn une_base_abimee_ne_fait_pas_une_copie_et_les_bonnes_restent() {
    let mut lieu = Lieu::new();
    lieu.ecrire(UNE, "bon");
    lieu.soigner().unwrap();
    let bonnes = lieu.noms();
    lieu.ecrire(DEUX, "abîmé");
    lieu.base()
        .tenir()
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
        .unwrap();
    lieu.base = None;
    // Une page du milieu perdue, comme un disque qui flanche. L'ouverture, elle, ne le voit pas.
    let mut octets = fs::read(lieu.chemin()).unwrap();
    let ici = octets
        .windows("abîmé".len())
        .position(|bout| bout == "abîmé".as_bytes())
        .unwrap()
        / 4096
        * 4096;
    octets[ici..ici + 4096].fill(0x5a);
    fs::write(lieu.chemin(), octets).unwrap();
    lieu.passer(40);
    assert!(matches!(lieu.soigner(), Err(Rate::Illisible(_))));
    assert_eq!(lieu.noms(), bonnes, "la seule bonne, même vieille");
    assert!(lieu.voir().ratee);
    assert!(!lieu.soigner().unwrap(), "pas deux fois le même jour");
    lieu.passer(1);
    assert!(lieu.soigner().is_err());
}

#[test]
fn sans_la_place_rien_ne_commence() {
    let lieu = Lieu::new();
    lieu.ecrire(UNE, "bonjour");
    let pese = fs::metadata(lieu.chemin()).unwrap().len();
    let essayer = |libre: u64| {
        let libre = move |_: &Path| Some(libre);
        let moyens = Moyens {
            continuer: &|| true,
            libre: &libre,
        };
        entretenir(lieu.donnees(), &lieu.chemin(), &moyens, lieu.maintenant())
    };
    assert!(matches!(essayer(pese), Err(Rate::Disque(_))));
    assert_eq!(lieu.noms(), Vec::<String>::new());
    lieu.passer(1);
    assert!(essayer(1 << 40).unwrap());
    assert!(!lieu.voir().ratee);
}

#[test]
fn ce_qui_est_copie_est_la_base_seule() {
    let lieu = Lieu::new();
    lieu.ecrire(UNE, "bonjour");
    for nom in ["history/a/original.png", "output/image/a.png", "output/video/a.mp4"] {
        let image = lieu.donnees().join(nom);
        fs::create_dir_all(image.parent().unwrap()).unwrap();
        fs::write(image, vec![7u8; 3 << 20]).unwrap();
    }
    lieu.soigner().unwrap();
    assert_eq!(lieu.noms().len(), 1);
    assert!(lieu.voir().octets < 1 << 20, "{}", lieu.voir().octets);
}

#[test]
fn un_registre_perdu_ou_illisible_ne_garde_rien_dans_le_doute() {
    let lieu = Lieu::new();
    lieu.ecrire(UNE, "bonjour");
    lieu.soigner().unwrap();
    let registre = sauvegardes(lieu.donnees()).join("copies.json");
    // Perdu : les copies des données se reconnaissent à leur nom.
    fs::remove_file(&registre).unwrap();
    assert_eq!(lieu.ages(), [0]);
    fs::write(&registre, "{").unwrap();
    assert!(!rattraper(lieu.donnees(), lieu.maintenant(), &|| true));
    assert_eq!(lieu.noms(), Vec::<String>::new());
    assert!(lieu.soigner().unwrap(), "une autre se fait aussitôt");
}
