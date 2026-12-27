//! `qwen.json` : ce que le vrai moteur dit et choisit d'un vrai modèle (Qwen3.5-4B), pour que notre partage lui soit comparé.

use std::collections::{HashMap, HashSet};
use std::fs;

use serde::Deserialize;

use super::partage::Mesures;
use super::prevision::Conseil;
use super::types::du_nom;
use super::*;

const GO: u64 = 1 << 30;
const MIO: u64 = 1 << 20;

/// Le poids du vrai fichier.
const QWEN: u64 = 8_424_390_976;
/// Le moteur se garde quelques kilo-octets de plus que l'en-tête du fichier : la même réserve à chaque taille (de 7 136 à 8 384
/// octets donnent ses choix partout ; pourquoi, pas trouvé).
const RESERVE: u64 = 8_000;

#[derive(Deserialize)]
struct Jeu {
    types: Vec<String>,
    lignes: Vec<String>,
    mesures: HashMap<String, Vec<Option<f64>>>,
    /// Par taille demandée au moteur, en octets : le type de chaque tenseur mesuré, dans l'ordre des lignes.
    choix: HashMap<String, String>,
}

fn jeu() -> (Jeu, Original, Mesures) {
    let jeu: Jeu = serde_json::from_str(include_str!("qwen.json")).unwrap();
    let original = Original::lire(&jeu.lignes.join("\n")).unwrap();
    let mesures = jeu.mesures.iter().map(|(nom, siennes)| {
        let siennes = jeu.types.iter().zip(siennes);
        let siennes = siennes.filter_map(|(genre, ecart)| Some((genre.clone(), (*ecart)?)));
        (nom.clone(), siennes.collect())
    });
    let mesures = mesures.collect();
    (jeu, original, mesures)
}

#[test]
fn l_original_se_lit_dans_ce_que_dit_le_moteur() {
    let (jeu, original, _) = jeu();
    assert_eq!(original.tenseurs.len(), 378);
    let libres = original.tenseurs.iter().filter(|un| un.sort == Sort::Libre).count();
    assert_eq!(libres, jeu.mesures.len());
    // Ses tenseurs, puis son en-tête (son vocabulaire).
    let entete = QWEN - original.octets();
    assert!((MIO..32 * MIO).contains(&entete), "{entete}");
    let couches = original.couches();
    assert_eq!(couches.nombre, 32);
    assert!(couches.parties.contains(&"ffn_up".to_string()) && !couches.parties.contains(&"ssm_a".to_string()));
    // Une sortie coupée ne fait pas un modèle plus léger.
    assert_eq!(Original::lire(&jeu.lignes[..377].join("\n")), None);
    let sorte = |vers: &str| {
        let ligne = format!("[1/1] blk.0.x.weight - [ 64, 8, 1, 1], type = bf16, size = 1.00 MiB{vers}");
        Original::lire(&ligne).map(|original| original.tenseurs[0].sort.clone())
    };
    assert_eq!(sorte(""), Some(Sort::Garde));
    assert_eq!(sorte(" -> 1.00 MiB (f16)"), Some(Sort::Garde));
    assert_eq!(sorte(" -> 1.00 MiB (q4_0)"), Some(Sort::Impose(288)));
    // Un type né après nous : son poids est celui que le moteur dit.
    assert_eq!(sorte(" -> 0.50 MiB (tout_neuf)"), Some(Sort::Impose(MIO / 2)));
}

/// Aucune architecture ni aucun nom n'est connu d'avance : ce qui se répète fait les couches.
#[test]
fn un_modele_jamais_vu_se_lit_et_se_partage_comme_un_autre() {
    let ligne = |rang: usize, nom: &str, forme: &str, genre: &str, suite: &str| {
        format!("[{rang}/6] {nom} - [ {forme}], type = {genre}, size = 2.00 MiB{suite}")
    };
    let huit = " -> 1.06 MiB (q8_0)";
    let lignes = [
        ligne(1, "etage.0.melange.grand", "1024, 1024, 1, 1", "bf16", huit),
        ligne(2, "etage.1.melange.grand", "1024, 1024, 1, 1", "bf16", huit),
        ligne(3, "etage.1.table", "1024, 512, 1, 1", "i32", ""),
        ligne(4, "tete.0.petit", "1024, 64, 1, 1", "f16", " -> 0.07 MiB (q8_0)"),
        ligne(5, "etage.1.deja", "1024, 1024, 1, 1", "q4_K", huit),
        ligne(6, "etage.1.futur", "1024, 1024, 1, 1", "zz9_k", huit),
    ];
    let original = Original::lire(&lignes.join("\n")).unwrap();
    let couches = original.couches();
    assert_eq!(
        (couches.nombre, couches.parties.as_slice()),
        (2, &["melange.grand".to_string()][..])
    );
    assert_eq!(couches.place("etage.1.melange.grand"), Some((1, "melange.grand")));
    assert_eq!((couches.place("tete.0.petit"), couches.place("sortie")), (None, None));
    let partage = Partage::new(original.clone(), None);
    let plan = partage.pour(58 * MIO / 10);
    // Ce qui est déjà arrondi, ou d'un type inconnu, est recopié tel quel.
    let types = types_a_ecrire(&original, &plan);
    let types: Vec<&str> = types.iter().map(|(_, genre)| genre.as_str()).collect();
    assert_eq!(types, ["q4_K", "q4_K", "i32", "q4_K", "q4_K", "zz9_k"]);
    assert!(plan.tient && partage.entier().carte == original.tenseurs.iter().map(|un| un.octets).sum::<u64>());
}

#[test]
fn notre_partage_est_celui_du_moteur_a_chaque_taille() {
    let (jeu, original, mesures) = jeu();
    let entete = QWEN - original.octets() + RESERVE;
    let mesures_de = |nom: &str| jeu.mesures.contains_key(nom);
    let partage = Partage::new(original.clone(), Some(&mesures));
    assert_eq!(jeu.choix.len(), 12);
    for (taille, siens) in &jeu.choix {
        let plan = partage.pour(taille.parse::<u64>().unwrap() - entete);
        let notres = original
            .tenseurs
            .iter()
            .zip(&plan.types)
            .filter(|(un, _)| mesures_de(&un.nom));
        let siens = siens
            .split(' ')
            .map(|rang| jeu.types[rang.parse::<usize>().unwrap()].as_str());
        let autres: Vec<_> = notres
            .zip(siens)
            .filter(|((_, notre), sien)| notre.nom != *sien)
            .map(|((un, notre), sien)| (un.nom.as_str(), notre.nom, sien))
            .collect();
        assert!(plan.tient && autres.is_empty(), "{taille} : {autres:?}");
    }
}

#[test]
fn plus_de_place_ne_rend_jamais_un_modele_moins_fidele() {
    let (_, original, mesures) = jeu();
    for mesures in [Some(&mesures), None] {
        let partage = Partage::new(original.clone(), mesures);
        let plans: Vec<Plan> = (1..=36).map(|quart| partage.pour(quart * GO / 4)).collect();
        for deux in plans.windows(2) {
            assert!(deux[1].ecart <= deux[0].ecart && deux[1].octets >= deux[0].octets);
        }
        // Rien ne tient dans 256 Mio : le plus léger, dit trop gros. Tout tient dans 9 Gio : l'original.
        assert!(!plans[0].tient && plans[8].tient);
        assert_eq!(plans[35].octets, original.octets());
        assert_eq!(partage.entier().octets, original.octets());
    }
    // Sans mesure, la même précision partout.
    let plan = Partage::new(original.clone(), None).pour(3 * GO);
    let libres = original
        .tenseurs
        .iter()
        .zip(&plan.types)
        .filter(|(un, _)| un.sort == Sort::Libre);
    assert_eq!(
        libres.map(|(_, genre)| genre.nom).collect::<HashSet<_>>(),
        HashSet::from(["q5_K"])
    );
}

#[test]
fn ce_qui_s_ecrit_est_ce_qui_est_prevu() {
    let (_, original, mesures) = jeu();
    let partage = Partage::new(original.clone(), Some(&mesures));
    let nommes = [(1, "IQ2_XXS"), (2, "IQ4_XS"), (3, "Q6_K"), (5, "Q8_0")];
    for (go, nom) in nommes {
        let plan = partage.pour(go * GO);
        assert_eq!(ensemble(&original, &plan), nom, "{go}");
        assert_eq!(types_a_ecrire(&original, &plan).len(), original.tenseurs.len());
    }
}

#[test]
fn des_lignes_qui_n_entrent_pas_dans_un_bloc_prennent_le_type_du_moteur() {
    let nom = |type_: &str, ligne: u64| du_nom(type_).unwrap().pour(ligne).map(|genre| genre.nom);
    assert_eq!(nom("q4_k", 256), Some("q4_K"));
    assert_eq!(
        (nom("Q4_K", 96), nom("q6_K", 96), nom("iq2_xs", 96)),
        (Some("q5_0"), Some("q8_0"), Some("iq4_nl"))
    );
    assert_eq!(
        (nom("q4_K", 40), nom("q8_0", 40), nom("bf16", 40)),
        (None, None, Some("bf16"))
    );
    assert_eq!(du_nom("q4_K").unwrap().octets(512, 256), Some(288));
}

/// Une table lue sur le disque et un tenseur que personne n'a mesuré.
#[test]
fn la_table_du_disque_ne_prend_rien_a_la_carte_et_l_inconnu_reste_en_8_bits() {
    let lignes = "[1/3] per_layer_token_embd.weight - [ 256, 4096, 1, 1], type = bf16, size = 2.00 MiB -> 1.06 MiB (q8_0)\n\
                  [2/3] blk.0.a.weight - [ 256, 1024, 1, 1], type = bf16, size = 0.50 MiB -> 0.27 MiB (q8_0)\n\
                  [3/3] blk.0.b.weight - [ 256, 1024, 1, 1], type = bf16, size = 0.50 MiB -> 0.27 MiB (q8_0)";
    let original = Original::lire(lignes).unwrap();
    let siennes = vec![
        ("q2_K".to_string(), 0.5),
        ("q8_0".to_string(), 0.001),
        ("bf16".to_string(), 0.0),
    ];
    let mesures = HashMap::from([("blk.0.a.weight".to_string(), siennes)]);
    let plan = Partage::new(original, Some(&mesures)).pour(400_000);
    let noms: Vec<_> = plan.types.iter().map(|genre| genre.nom).collect();
    assert_eq!(noms, ["q8_0", "q2_K", "q8_0"]);
    assert_eq!(plan.carte, 86_016 + 278_528);
    assert_eq!(plan.octets, plan.carte + 4 * 278_528);
}

fn comptes(contextes: &[u32]) -> Vec<Compte> {
    let compter = |contexte: &u32| Compte {
        contexte: *contexte,
        octets: u64::from(*contexte) * 17_800,
        calcul: 640 * MIO,
    };
    contextes.iter().map(compter).collect()
}

#[test]
fn chaque_taille_et_chaque_contexte_sont_prevus_d_un_coup() {
    let (_, original, mesures) = jeu();
    let chemin = std::env::temp_dir().join("Qwen3.5-4B-BF16.gguf");
    let faite = "Qwen3.5-4B-8Go-128K.gguf".to_string();
    let versions = [Version {
        chemin: chemin.with_file_name(&faite),
        marque: marque(8, CONTEXTE, true),
    }];
    let tous = contextes(262_144);
    let demande = |go: Option<u64>, contexte: u32| Demande {
        sert: true,
        carte: Some(8188 * MIO),
        go,
        contexte,
        max: 262_144,
        contextes: tous.clone(),
        comptes: comptes(&tous),
        projecteur: 0,
        versions: &versions,
    };
    let etudie = Partage::new(original.clone(), Some(&mesures));
    let grille = prevoir(&etudie, &demande(None, CONTEXTE));
    let dits: Vec<(u32, bool)> = grille
        .contexts
        .iter()
        .map(|un| (un.tokens / 1024, un.available))
        .collect();
    assert_eq!(
        dits,
        [
            (32, true),
            (64, true),
            (128, true),
            (256, true),
            (512, false),
            (1024, false)
        ]
    );
    assert_eq!(
        grille.contexts[4].why.as_deref(),
        Some("Ce modèle s’arrête à 256\u{a0}K.")
    );
    assert_eq!(grille.grid.len(), 4);
    assert!(
        grille
            .grid
            .iter()
            .all(|bloc| bloc.sizes.len() == 43 && bloc.sizes[0].go == 6)
    );

    // « 8 » est la carte elle-même, qui a un peu moins : la glissière et « Automatique » disent la même chose.
    let choisi = grille.forecast.unwrap();
    assert_eq!((choisi.go, choisi.card), (8, 8188 * MIO));
    assert_eq!(grille.grid[2].sizes[2].prevu, choisi.prevu);
    let prevu = &choisi.prevu;
    assert!(prevu.fits && !prevu.already && prevu.basis == "measured" && prevu.ram == 0);
    assert!(prevu.made.as_deref().unwrap().ends_with(&faite));
    assert!(prevu.bytes + choisi.context_bytes.unwrap() + choisi.work_bytes + choisi.keep <= choisi.card + MIO);
    assert!((97..100).contains(&prevu.same.unwrap()), "{:?}", prevu.same);
    assert_eq!((prevu.bits.len(), choisi.cells.len()), (32, 32));
    assert!(prevu.bits.iter().all(|bits| (4.0..=16.0).contains(bits)));
    let dessin = grille.layers.unwrap();
    assert_eq!((dessin.count, dessin.cells.len()), (32, 32));
    for (bits, octets) in choisi.cells.iter().flatten().zip(dessin.cells.iter().flatten()) {
        assert_eq!(*bits == 0, *octets == 0);
    }
    // Les couches se suivent dans le fichier écrit, et la dernière le finit.
    assert!(choisi.written.windows(2).all(|deux| deux[0] < deux[1]));
    let fin = choisi.written.last().unwrap();
    assert!(
        *fin <= prevu.bytes && prevu.bytes - fin < 64 * MIO,
        "{fin} sur {}",
        prevu.bytes
    );
    let dans: u64 = dessin.cells.iter().flatten().sum();
    assert!(dans + dessin.rest.bytes <= original.octets());

    // Une grande carte : l'original y tient tel quel. Ce qui s'écrirait est en 8 bits partout, et moins fidèle que lui.
    let grande = &grille.grid[2].sizes.last().unwrap().prevu;
    assert!(grande.already && grande.fits && grande.bits.iter().all(|bits| *bits == 8.5));
    assert!(
        grande.bytes < original.octets() && grande.height < 1.0 && grande.same == Some(98),
        "{grande:?}"
    );

    // Pas étudié : la même précision partout, sans nombre de tokens, et la version d'avant l'analyse n'est pas la même.
    let estime = prevoir(&Partage::new(original, None), &demande(Some(8), CONTEXTE))
        .forecast
        .unwrap()
        .prevu;
    assert_eq!((estime.basis, estime.same, estime.made), ("estimate", None, None));
    assert!(estime.height > 0.5 && estime.height < 1.0);
}

#[test]
fn trop_petit_dit_quoi_changer() {
    let (_, original, mesures) = jeu();
    let tous = contextes(262_144);
    let partage = Partage::new(original, Some(&mesures));
    let conseil = |carte: u64, go: Option<u64>, contexte: u32| {
        let demande = Demande {
            sert: true,
            carte: Some(carte * GO),
            go,
            contexte,
            max: 262_144,
            contextes: tous.clone(),
            comptes: comptes(&tous),
            projecteur: 0,
            versions: &[],
        };
        let choisi = prevoir(&partage, &demande).forecast.unwrap();
        assert_eq!(choisi.advised.is_some(), !choisi.prevu.fits);
        assert_eq!(choisi.prevu.ram > 0, !choisi.prevu.fits);
        choisi.advised
    };
    // 256 K prennent 4,3 Go. Sur sa carte de 6 Go : 128 K y tiennent. À 6 Go choisis : il en faut 7.
    assert_eq!(conseil(6, None, 262_144), Some(Conseil::Context(131_072)));
    assert_eq!(conseil(12, Some(6), 262_144), Some(Conseil::Go(7)));
    assert_eq!(conseil(12, None, 262_144), None);
    // Une carte plus petite que la première taille de la glissière y est quand même.
    let demande = Demande {
        sert: true,
        carte: Some(4 * GO),
        go: None,
        contexte: 32_768,
        max: 262_144,
        contextes: tous.clone(),
        comptes: comptes(&tous),
        projecteur: 0,
        versions: &[],
    };
    assert_eq!(prevoir(&partage, &demande).grid[0].sizes[0].go, 4);
}

#[test]
fn sans_carte_ou_sans_compte_rien_n_est_invente() {
    let (_, original, _) = jeu();
    let demande = |comptes: Vec<Compte>| Demande {
        sert: true,
        carte: None,
        go: None,
        contexte: CONTEXTE,
        max: CONTEXTE,
        contextes: vec![32_768, CONTEXTE],
        comptes,
        projecteur: 0,
        versions: &[],
    };
    let partage = Partage::new(original, None);
    let grille = prevoir(&partage, &demande(comptes(&[32_768])));
    assert!(grille.forecast.is_none() && grille.plan.is_none());
    assert_eq!(grille.grid.len(), 1);
    assert!(!grille.contexts[1].available && grille.contexts[1].bytes.is_none());
}

#[test]
fn livre_en_dossier_un_modele_porte_son_nom_et_se_decrit() {
    let racine = tempfile::tempdir().unwrap();
    let dossier = racine.path().join("Grand-4B-BF16");
    fs::create_dir_all(&dossier).unwrap();
    let morceaux = [1, 2].map(|rang| dossier.join(format!("model-0000{rang}-of-00002.safetensors")));
    morceaux.iter().for_each(|un| fs::write(un, b"rien").unwrap());
    let index = r#"{"weight_map":{"a":"model-00001-of-00002.safetensors","b":"model-00002-of-00002.safetensors"}}"#;
    fs::write(dossier.join("model.safetensors.index.json"), index).unwrap();
    let lu = en_dossier(&morceaux[1]).unwrap();
    assert_eq!(
        (lu.dossier.as_path(), lu.morceaux.as_slice()),
        (dossier.as_path(), &morceaux[..])
    );
    assert_eq!(
        (tige(&morceaux[1]).as_str(), fichiers(&morceaux[1])),
        ("Grand-4B", morceaux.to_vec())
    );
    let vue = dossier.join("mmproj-Grand-4B-16bits.gguf");
    assert_eq!(vision(&morceaux[0], "la sienne"), vue);
    // Celle d'un autre original porte ce nom : elle n'est ni prise, ni remplacée.
    fs::write(&vue, b"GGUF").unwrap();
    assert_eq!(
        vision(&morceaux[0], "la sienne"),
        dossier.join("mmproj-Grand-4B-16bits-2.gguf")
    );
    fs::remove_file(&vue).unwrap();
    assert_eq!(en_dossier(&dossier.join("Grand-4B-BF16.gguf")), None);
    // Des poids sans rien qui dise comment s'en servir ; sa description et son vocabulaire, les deux.
    let etat = lu.etat();
    assert!(!decrit(&dossier));
    fs::write(dossier.join("config.json"), "{}").unwrap();
    assert!(!decrit(&dossier));
    fs::write(dossier.join("tokenizer.json"), "{}").unwrap();
    assert!(decrit(&dossier));
    // Ses petits fichiers ont changé, et une version écrite à côté n'y change rien.
    let apres = lu.etat();
    assert_ne!(etat, apres);
    fs::write(dossier.join("Grand-4B-8Go-128K.gguf"), b"GGUF").unwrap();
    assert_eq!(lu.etat(), apres);
}

fn marque(go: u64, contexte: u32, mesuree: bool) -> Marque {
    Marque {
        original: "empreinte".into(),
        go,
        contexte,
        mesuree,
    }
}

#[test]
fn une_version_se_nomme_d_apres_son_original_et_ce_pour_quoi_elle_est_faite() {
    let nom = |original: &str, go, contexte, mesuree| {
        let faite = cible(&Path::new("d").join(original), &marque(go, contexte, mesuree));
        faite.file_name().unwrap().to_string_lossy().into_owned()
    };
    assert_eq!(
        nom("Qwen3.5-4B-BF16.gguf", 24, 131_072, true),
        "Qwen3.5-4B-24Go-128K.gguf"
    );
    assert_eq!(
        nom("m-f16-00001-of-00003.gguf", 8, 1_048_576, false),
        "m-8Go-1M-estimation.gguf"
    );
    assert_eq!(nom("MonF16.gguf", 8, 32_768, true), "MonF16-8Go-32K.gguf");
    assert_eq!(nom("BF16.gguf", 8, 32_768, true), "BF16-8Go-32K.gguf");
    // Deux contextes voisins, dont un tombe entre deux K : deux noms.
    assert_ne!(nom("m.gguf", 8, 131_072, true), nom("m.gguf", 8, 131_100, true));
    assert_eq!(contextes(40_960)[..2], [32_768, 40_960]);
}

#[test]
fn un_original_renomme_garde_ses_notes_et_un_autre_ne_les_prend_pas() {
    let dossier = tempfile::tempdir().unwrap();
    let ici = |nom: &str| dossier.path().join(nom);
    let mut octets: Vec<u8> = (0..3 * MIO).map(|rang| (rang * 31 % 251) as u8).collect();
    fs::write(ici("a.gguf"), &octets).unwrap();
    octets[(5 * MIO / 2) as usize - 100] ^= 1;
    fs::write(ici("b.gguf"), &octets).unwrap();
    let carnet = Carnet::new(ici("notes"));
    let a = carnet.empreinte(&ici("a.gguf")).unwrap();
    // (Le milieu du dernier morceau lu avant 2,5 Mio.)
    assert_ne!(a, carnet.empreinte(&ici("b.gguf")).unwrap());
    fs::rename(ici("a.gguf"), ici("c.gguf")).unwrap();
    assert_eq!(a, Carnet::new(ici("notes")).empreinte(&ici("c.gguf")).unwrap());
    let etude = Etude {
        max: 262_144,
        seize: None,
        moteur: "b1".into(),
        original: Original::default(),
        comptes: comptes(&[32_768]),
    };
    carnet.retenir(&a, &etude).unwrap();
    assert_eq!(carnet.etude(&a, "b1"), Some(etude));
    // Un moteur mis à jour est redemandé.
    assert_eq!(carnet.etude(&a, "b2"), None);
}
