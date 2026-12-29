use std::time::Duration;

use super::etapes::{Prevision, lire_essai, lire_tenseur, version_legere};
use super::*;

const GO: u64 = 1 << 30;

/// Quatre couches d'un Gio chacune en 16 bits, et leur table.
fn original() -> Original {
    let lignes: Vec<String> = (1..=5)
        .map(|rang| {
            let nom = if rang == 1 {
                "token_embd.weight".into()
            } else {
                format!("blk.{}.a.weight", rang - 2)
            };
            format!("[{rang}/5] {nom} - [ 8192, 65536, 1, 1], type = bf16, size = 1024.00 MiB -> 544.00 MiB (q8_0)")
        })
        .collect();
    Original::lire(&lignes.join("\n")).unwrap()
}

fn moyens(cartes: &[u64], vive: u64) -> Moyens {
    Moyens {
        cartes: cartes.iter().map(|carte| carte * GO).collect(),
        vive: vive * GO,
        travail: 2 * GO,
        fabrique: false,
    }
}

fn travaux(facon: &dyn Facon) -> Vec<Travail> {
    facon.etapes(false).iter().map(|etape| etape.travail()).collect()
}

#[test]
fn la_facon_depend_de_ce_qui_tient_ici() {
    let original = original();
    let dite = |cartes: &[u64], vive| {
        let facon = par_l_outil(&original, &moyens(cartes, vive)).unwrap();
        (facon.mesuree(), travaux(facon))
    };
    let sondee = (true, vec![Travail::Texts, Travail::Parts, Travail::Weights]);
    let legere = (
        false,
        vec![Travail::Light, Travail::Texts, Travail::Weights, Travail::Sizes],
    );
    // Cinq Gio, deux pour calculer, un peu de marge : une carte de 8 Go, ou deux petites, ou la mémoire vive sans carte.
    assert_eq!(dite(&[8], 16), sondee);
    assert_eq!(dite(&[4, 4], 16), sondee);
    assert_eq!(dite(&[], 16), sondee);
    assert_eq!(
        dite(&[6], 64),
        legere,
        "la mémoire vive n'aide pas une carte trop petite"
    );
    assert_eq!(dite(&[], 8), legere);
}

#[test]
fn les_cartes_etudient_un_modele_plus_gros_qu_elles() {
    let original = original();
    let savent = |cartes: &[u64]| Moyens {
        fabrique: true,
        ..moyens(cartes, 64)
    };
    let par_elles = vec![Travail::Light, Travail::Texts];
    // Une carte de 6 Go ne tient pas l'original : une version de lui y tient, et chaque partie est mesurée quand même.
    let facon = par_les_cartes(&original, &savent(&[6])).unwrap();
    assert_eq!((facon.mesuree(), travaux(facon)), (true, par_elles));
    assert!(!facon.d_un_fichier(), "elles lisent aussi un modèle livré en dossier");
    // Pour comparer deux réponses, elles gardent douze octets par mot du vocabulaire et par token : la version légère leur laisse la place.
    let siens = facon.moyens(&original, &savent(&[6]));
    assert_eq!(siens.travail, 2 * GO + 12 * 512 * 65_536);
    let passe = |cartes: &[u64], fichier: bool| facon.passe(&original, &savent(cartes), fichier);
    assert!((1..=siens.place()).contains(&passe(&[6], true).lecteur));
    // Une carte de 24 Go porte l'original : un fichier du moteur s'y lit tel quel ; d'un dossier, sa copie s'écrit, dans ses 16 bits.
    assert_eq!(
        (passe(&[24], true).lecteur, passe(&[24], false).lecteur),
        (0, original.octets())
    );
    assert_eq!(passe(&[6], false), passe(&[6], true));
    // Ce qu'entendent ses matrices, lui, ne dépend pas de la carte : une moitié et un seizième du carré de chacune, en 16 bits.
    assert_eq!(passe(&[24], true).entendu, 5 * 8192 * 8192 * 9 / 8);
    // Rien de lui ne tient sur une carte de 2 Go, ou elles ne savent pas : l'outil du moteur, au processeur.
    for (cartes, sait) in [(&[2][..], true), (&[24][..], false)] {
        let moyens = Moyens {
            fabrique: sait,
            ..savent(cartes)
        };
        assert!(par_les_cartes(&original, &moyens).is_none());
        assert!(par_l_outil(&original, &moyens).unwrap().d_un_fichier());
    }
}

#[test]
fn la_version_legere_est_la_plus_fine_qui_tienne() {
    let original = original();
    let passe = |carte| {
        let moyens = moyens(&[carte], 64);
        let passe = par_l_outil(&original, &moyens).unwrap().passe(&original, &moyens, true);
        assert_eq!(passe.entendu, 0);
        passe.lecteur
    };
    assert_eq!(passe(8), 0);
    // 3,5 Go de poids tiennent : 8 bits partout. Un demi : le plus léger, 2 bits.
    assert_eq!(passe(6), 5 * 544 * (GO >> 10));
    assert_eq!(passe(3), 5 * (1u64 << 29) / 256 * 84);
}

#[test]
fn a_deux_cartes_une_seule_lit_des_qu_elle_porte_quatre_bits() {
    let original = original();
    let passe = |cartes: &[u64]| {
        let moyens = Moyens {
            fabrique: true,
            ..moyens(cartes, 64)
        };
        version_legere(&original, &moyens)
    };
    let genres = |cartes: &[u64]| passe(cartes).types[0].nom;
    // Seule, une carte de 4 Go porte 4 bits ; avec une autre, elles en porteraient 8 : elle lit quand même seule.
    assert_eq!(
        (genres(&[4]), genres(&[4, 3]), genres(&[3, 4])),
        ("q4_K", "q4_K", "q4_K")
    );
    // Aucune ne le porte seule à ce point : les deux ensemble.
    assert_eq!((genres(&[3, 3]), passe(&[3, 3]).tient), ("q8_0", true));
    // L'original y tient : c'est lui qui lit, même coupé entre les deux.
    assert_eq!(passe(&[6, 6]).octets, original.octets());
}

#[test]
fn seules_les_etapes_qui_ouvrent_le_modele_prennent_les_cartes() {
    for facon in FACONS {
        for etape in facon.etapes(false) {
            // (La fabrique écrit aussi la version légère sur elles.)
            let ouvre = matches!(etape.travail(), Travail::Texts | Travail::Parts) || !facon.d_un_fichier();
            assert_eq!(etape.cartes(), ouvre, "{:?}", etape.travail());
            assert!(etape.duree() > 0.0);
        }
    }
}

#[test]
fn ce_que_dit_le_moteur_se_lit() {
    let ligne = "3.43.660.930 I probe_tensors: [ 198] blk.8.ssm_out.weight                     q2_K   1.417149e-03 ±1.335599e-04";
    let essai = lire_essai(ligne).unwrap();
    assert_eq!(
        (essai.tenseur.as_str(), essai.genre.as_str()),
        ("blk.8.ssm_out.weight", "q2_K")
    );
    assert!((essai.ecart - 1.417149e-3).abs() < 1e-12);
    for autre in [
        "0.07.437.626 I probe_tensors: the error floor is 1.395593e-08 ±2.372585e-07 over 3060 tokens",
        "6.09.430.419 I probe_tensors: 201 tensors probed, the error floor is unchanged",
        "",
    ] {
        assert_eq!(lire_essai(autre), None);
    }
    let lu =
        lire_tenseur("\ttarget_bpw_type: - processing tensor       blk.0.ffn_down.weight \t(    23592960 elements)");
    assert_eq!(
        (lu, lire_tenseur("target_bpw_type: tensor quantization mix:")),
        (Some("blk.0.ffn_down.weight"), None)
    );
    let mut prevision = Prevision::default();
    let prevu = [
        "0.05.903.565 I compute_imatrix: computing over 97 chunks, n_ctx=512, batch_size=2048, n_seq=4",
        "0.08.044.442 I compute_imatrix: 2.00 seconds per pass - ETA 0.09.913.873 W compute_tensor_statistics: no",
    ]
    .map(|ligne| prevision.lire(ligne));
    assert_eq!(prevu, [None, Some(Duration::from_secs(50))]);
    assert_eq!(
        prevision.lire("0.05.903.279 I compute_imatrix: tokenization took 33.406 ms"),
        None
    );
}
