use std::path::PathBuf;
use std::sync::Arc;

use axolithe_models::faits::GenreDevineur;
use serde_json::json;

use super::super::arguments::cle_placee;
use super::super::constats::{Constats, Note};
use super::super::devineur::cle_dflash;
use super::super::options::Options as Monde;
use super::*;

const MOTEUR: &str = "b200/llama-server";

struct Banc {
    moteur: Arc<Moteur>,
    modele: String,
    dflash: String,
    dossier: tempfile::TempDir,
}

/// Un modèle, un fichier DFLASH à côté, et un moteur qui n'a encore rien vu.
fn banc(mtp_essaye: bool) -> Banc {
    let dossier = tempfile::tempdir().unwrap();
    let poser = |nom: &str, octets: Vec<u8>| {
        let chemin: PathBuf = dossier.path().join(nom);
        std::fs::write(&chemin, octets).unwrap();
        chemin.to_string_lossy().into_owned()
    };
    Banc {
        moteur: Moteur::new(Monde {
            constats: Arc::new(Constats::new(None)),
            mtp_essaye,
            ..Monde::systeme()
        }),
        modele: poser("m.gguf", vec![1; 100]),
        dflash: poser("dflash-m.gguf", vec![2; 40]),
        dossier,
    }
}

impl Banc {
    fn constats(&self) -> &Constats {
        &self.moteur.options.constats
    }

    /// Ses deux clés à ce contexte, avec ce moteur, sur ces cartes.
    fn cles(&self, genre: GenreDevineur, contexte: u32, moteur: &str, cartes: Option<&[String]>) -> (String, String) {
        let placee = cle_placee(&self.modele, "", contexte, TOUTES_LES_COUCHES, cartes);
        let dflash = (genre == GenreDevineur::Dflash).then(|| self.cle_dflash(moteur));
        cles(
            &placee,
            octets(Path::new(&self.modele)) as f64,
            moteur,
            dflash.as_deref(),
        )
    }

    fn cle_dflash(&self, moteur: &str) -> String {
        cle_dflash(&self.dflash, octets(Path::new(&self.dflash)), moteur)
    }

    /// `nombre` réponses à cette vitesse, d'un seul lancement.
    fn ecrire(&self, cle: &str, nombre: usize, par_s: f64) {
        for rang in 0..nombre {
            let passage = [1000.0, 1.0, 400.0, 400.0 / par_s];
            self.constats().garder(
                cle,
                Note::Reponse {
                    premiere: rang == 0,
                    passage,
                },
            );
        }
    }

    fn moment(&self, contexte: u32) -> Moment<'_> {
        Moment {
            modele: &self.modele,
            projecteur: "",
            contexte,
            couches_gpu: TOUTES_LES_COUCHES,
            moteur: MOTEUR,
            mtp: Mtp::Auto,
            cartes: Some(None),
        }
    }

    /// L'état, la vitesse avec, la vitesse sans.
    fn dit(&self, genre: GenreDevineur, moment: &Moment<'_>) -> Value {
        let devineur = self.juge(genre, moment);
        json!([devineur.state, devineur.with, devineur.without])
    }

    fn juge(&self, genre: GenreDevineur, moment: &Moment<'_>) -> Devineur {
        let mut devineur = Devineur {
            kind: genre,
            path: match genre {
                GenreDevineur::Dflash => self.dflash.clone(),
                GenreDevineur::Mtp => String::new(),
            },
            found: String::new(),
            state: EtatDevineur::Untried,
            auto: genre == GenreDevineur::Dflash,
            with: None,
            without: None,
        };
        self.moteur.juger(moment, &mut devineur);
        devineur
    }
}

#[test]
fn les_cles_d_un_lancement_se_relisent() {
    let placee = cle_placee("C:\\m.gguf", "", 32_768, 999, Some(&["GPU-a".to_string()]));
    let dflash = cle_dflash("C:\\d.gguf", 12, "b1");
    for sien in [None, Some(dflash.as_str())] {
        let (sans, avec) = cles(&placee, 15e9, "b1", sien);
        let (sans, avec) = (lire(&sans).unwrap(), lire(&avec).unwrap());
        assert_eq!(
            (sans.placee.as_str(), sans.fichiers, sans.moteur.as_str()),
            (placee.as_str(), 15e9, "b1")
        );
        assert_eq!(
            (avec.placee, avec.fichiers, avec.moteur),
            (sans.placee, sans.fichiers, sans.moteur)
        );
        assert_eq!(sans.devinait, None);
        assert_eq!(avec.devinait, Some(sien.map(str::to_string)));
    }
    // Celles des versions d'avant sont les mêmes : ce qu'elles ont mesuré sert encore.
    let (sans, avec) = cles("p", 2.5, "b1", None);
    assert_eq!(sans, r#"["p",2.5,"b1",{}]"#);
    assert_eq!(avec, r#"["p",2.5,"b1",{"mtp":"always"}]"#);
    // Les autres clés du même fichier ne sont pas des lancements.
    for autre in [
        dflash.as_str(),
        &super::super::places::cle(&sans),
        r#"["lecture","m",1.0,"b1"]"#,
        "a",
    ] {
        let lue = lire(autre);
        assert!(lue.is_none_or(|lue| lue.placee == "lecture"), "{autre}");
    }
}

#[test]
fn les_vitesses_sont_celles_du_reglage_du_moment_sinon_les_plus_recentes() {
    let banc = banc(false);
    let genre = GenreDevineur::Dflash;
    assert_eq!(banc.dit(genre, &banc.moment(65_536)), json!(["untried", null, null]));
    let (sans, avec) = banc.cles(genre, 32_768, MOTEUR, None);
    banc.ecrire(&sans, 8, 36.0);
    banc.ecrire(&avec, 8, 84.0);
    // Le contexte a changé depuis : les plus récentes.
    assert_eq!(banc.dit(genre, &banc.moment(65_536)), json!(["used", 84.0, 36.0]));
    let (_, avec) = banc.cles(genre, 65_536, MOTEUR, None);
    banc.ecrire(&avec, 7, 70.0);
    // Trop peu de réponses à ce contexte pour qu'il parle.
    assert_eq!(banc.dit(genre, &banc.moment(65_536)), json!(["used", 84.0, 36.0]));
    banc.ecrire(&avec, 1, 70.0);
    assert_eq!(banc.dit(genre, &banc.moment(65_536)), json!(["used", 70.0, null]));
    assert_eq!(banc.dit(genre, &banc.moment(32_768)), json!(["used", 84.0, 36.0]));
    // D'autres cartes, un autre moteur : ce ne sont pas ceux du moment.
    let deux = ["a".to_string(), "b".to_string()];
    let (_, ailleurs) = banc.cles(genre, 32_768, MOTEUR, Some(&deux));
    banc.ecrire(&ailleurs, 8, 50.0);
    assert_eq!(banc.dit(genre, &banc.moment(32_768))[1], 84.0);
    let sur_deux = Moment {
        cartes: Some(Some(deux.to_vec())),
        ..banc.moment(32_768)
    };
    assert_eq!(banc.dit(genre, &sur_deux)[1], 50.0);
    // Le fichier du modèle n'est plus celui qui a été mesuré.
    std::fs::write(&banc.modele, vec![1; 109]).unwrap();
    assert_eq!(banc.dit(genre, &banc.moment(32_768)), json!(["untried", null, null]));
    drop(banc.dossier);
}

#[test]
fn un_fichier_dflash_dit_pourquoi_il_est_mis_de_cote() {
    let genre = GenreDevineur::Dflash;
    let avec_deux = |plus: f64| {
        let banc = banc(false);
        let (sans, avec) = banc.cles(genre, 32_768, MOTEUR, None);
        banc.ecrire(&sans, 8, 50.0);
        banc.ecrire(&avec, 8, plus);
        (banc, avec)
    };
    let (lent, _) = avec_deux(30.0);
    assert_eq!(lent.dit(genre, &lent.moment(32_768)), json!(["slower", 30.0, 50.0]));
    let toujours = Moment {
        mtp: Mtp::Always,
        ..lent.moment(32_768)
    };
    assert_eq!(lent.dit(genre, &toujours)[0], "used");
    let coupe = Moment {
        mtp: Mtp::Never,
        ..lent.moment(32_768)
    };
    assert_eq!(lent.dit(genre, &coupe), json!(["off", 30.0, 50.0]));
    // Il a fait tomber ce moteur, à un autre réglage ; un autre moteur ne l'a pas encore eu.
    let (tombe, _) = avec_deux(80.0);
    tombe.constats().retirer(&tombe.cle_dflash(MOTEUR));
    assert_eq!(tombe.dit(genre, &tombe.moment(32_768))[0], "refused");
    let (_, neuf) = tombe.cles(genre, 32_768, "b300/llama-server", None);
    tombe.ecrire(&neuf, 8, 90.0);
    let mis_a_jour = Moment {
        moteur: "b300/llama-server",
        ..tombe.moment(32_768)
    };
    assert_eq!(tombe.dit(genre, &mis_a_jour)[0], "used");
    // Ce moteur ne le connaît pas.
    let inconnu = banc(false);
    let cle = inconnu.cle_dflash(MOTEUR);
    inconnu.constats().changer(&cle, |constat| constat.inconnu = true);
    assert_eq!(inconnu.dit(genre, &inconnu.moment(32_768))[0], "refused");
    // Il ne tient pas, ou des couches sont choisies.
    let (serre, avec) = avec_deux(80.0);
    let a_la_main = Moment {
        couches_gpu: 20,
        ..serre.moment(32_768)
    };
    assert_eq!(serre.dit(genre, &a_la_main)[0], "noRoom");
    serre.constats().changer(&avec, |constat| constat.sans_place = true);
    assert_eq!(serre.dit(genre, &serre.moment(32_768))[0], "noRoom");
    // Personne n'a mesuré la carte : rien ne dit qu'il n'y tient pas.
    serre.constats().changer(&avec, |constat| constat.non_mesure = true);
    assert_eq!(serre.dit(genre, &serre.moment(32_768))[0], "unmeasured");
}

/// La tête MTP n'est pas essayée d'elle-même aujourd'hui : ne pas dire qu'elle le sera bientôt.
#[test]
fn une_tete_mtp_dit_qu_axolithe_ne_l_essaie_pas() {
    let genre = GenreDevineur::Mtp;
    for (essayee, attendu) in [(false, "paused"), (true, "untried")] {
        let banc = banc(essayee);
        let (sans, avec) = banc.cles(genre, 32_768, MOTEUR, None);
        banc.ecrire(&sans, 8, 50.0);
        assert_eq!(banc.dit(genre, &banc.moment(32_768)), json!([attendu, null, 50.0]));
        // « Toujours », choisi avant : suivi, et ses vitesses se disent.
        let toujours = Moment {
            mtp: Mtp::Always,
            ..banc.moment(32_768)
        };
        assert_eq!(banc.dit(genre, &toujours)[0], "untried");
        banc.ecrire(&avec, 8, 62.0);
        assert_eq!(banc.dit(genre, &toujours), json!(["used", 62.0, 50.0]));
        // « Automatique » s'en sert-il ? La même réponse, quel que soit le choix ; un fichier DFLASH : toujours.
        for mtp in [Mtp::Auto, Mtp::Always, Mtp::Never] {
            let moment = Moment {
                mtp,
                ..banc.moment(32_768)
            };
            assert_eq!(banc.juge(genre, &moment).auto, essayee, "{mtp:?}");
            assert!(banc.juge(GenreDevineur::Dflash, &moment).auto, "{mtp:?}");
        }
    }
}
