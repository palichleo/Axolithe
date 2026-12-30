//! `qwen.json` : ce que le vrai moteur dit et choisit d'un vrai modèle (Qwen3.5-4B), pour que notre partage lui soit comparé.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;

use serde::Deserialize;
use serde_json::json;

use super::notes::Arrondi;
use super::notes::recette::recette;
use super::prevision::Conseil;
use super::types::du_nom;
use super::*;
use crate::faits::GenreDevineur;
use crate::gguf::nature::essais::dflash;
use crate::origine::{Marque, Signature};
use crate::placement::Memoire;
use crate::placement::carte::Avec;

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

type Melanges = BTreeMap<String, Melange>;

static AUCUN: Melanges = BTreeMap::new();

fn jeu() -> (Jeu, Original, Notes) {
    let jeu: Jeu = serde_json::from_str(include_str!("qwen.json")).unwrap();
    let original = Original::lire(&jeu.lignes.join("\n")).unwrap();
    let mesures = jeu.mesures.iter().map(|(nom, siennes)| {
        let siennes = jeu.types.iter().zip(siennes);
        let siennes = siennes.filter_map(|(genre, ecart)| Some((genre.clone(), (*ecart)?)));
        (nom.clone(), siennes.collect())
    });
    let notes = Notes {
        mesuree: true,
        mesures: mesures.collect(),
        ..Notes::default()
    };
    (jeu, original, notes)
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
    // Ce que le moteur choisit à une taille : un tenseur qu'il garde y est aussi, à son type.
    let dit = "[   1/   2] a.weight   - [ 64, 8, 1, 1], type =   bf16, size = 1.00 MiB -> 0.50 MiB (iq4_xs)\r\n\
               [   2/   2] b.weight   - [ 64, 8, 1, 1], type =   bf16, size = 1.00 MiB\nrien";
    let ecrits = [
        "[  39/ 378] blk.3.attn_k.weight - [  2560,   1024,      1,      1], type =   bf16, converting to    q4_K size = 5.00 MiB -> 1.41 MiB",
        "[  40/ 378] blk.3.attn_k_norm.weight - [   256,      1,      1,      1], type =    f32, size = 0.00 MiB",
        "[   2/ 378] token_embd.weight - [  2560, 248320,      1,      1], type =   bf16, ",
        "llama_model_quantize: quantize time = 1.2 ms",
    ];
    let dits = ecrits.map(original::ecrit);
    let un = |nom: &str, genre: &str| Some((nom.to_string(), genre.to_string()));
    let attendus = [
        un("blk.3.attn_k.weight", "q4_K"),
        un("blk.3.attn_k_norm.weight", "f32"),
        None,
        None,
    ];
    assert_eq!(dits, attendus);
    let choisis = original::types_choisis(dit);
    assert_eq!(
        (choisis["a.weight"].as_str(), choisis["b.weight"].as_str()),
        ("iq4_xs", "bf16")
    );
    assert_eq!(choisis.len(), 2);
    // Un type né après nous : son poids est celui que le moteur dit.
    assert_eq!(sorte(" -> 0.50 MiB (tout_neuf)"), Some(Sort::Impose(MIO / 2)));
}

/// Un modèle qui ne se trouve qu'en 8 bits est un original aussi : l'outil, à qui l'on demande 8 bits, dit seulement qu'il les a déjà.
#[test]
fn un_original_en_8_bits_s_arrondit_encore() {
    let est = |format: &str, genres: &[&str]| {
        let kinds: Vec<_> = genres.iter().map(|genre| json!([genre, 1])).collect();
        super::original(&json!({ "format": format, "kinds": kinds }))
    };
    assert!(est("GGUF BF16", &["BF16", "F32"]) && est("GGUF Q8", &["Q8_0", "BF16", "F32"]));
    assert!(!est("GGUF Q6", &["Q6_K", "Q8_0", "F32"]) && !est("INT8", &["I8"]));
    // Une grande table en 8 bits, et le modèle en 4 : ce n'en est pas un.
    assert!(!est("GGUF Q8", &["Q8_0", "Q4_K", "F32"]));
    let dit = "[ 1/ 3] blk.0.a.weight - [ 1024, 1024, 1, 1], type = q8_0, size = 1.06 MiB\n\
               [ 2/ 3] blk.0.a_norm.weight - [ 1024, 1, 1, 1], type = f32, size = 0.00 MiB\n\
               [ 3/ 3] blk.0.b.weight - [ 1024, 1024, 1, 1], type = q6_K, size = 0.82 MiB";
    let original = Original::lire(dit).unwrap();
    let sortes: Vec<&Sort> = original.tenseurs.iter().map(|un| &un.sort).collect();
    assert_eq!(sortes, [&Sort::Libre, &Sort::Garde, &Sort::Garde]);
    assert!(original.en_huit());
    // Rien n'y est au-dessus de 8 bits : la version la plus fidèle est lui-même.
    let partage = Partage::new(original.clone(), None);
    assert_eq!(partage.entier().octets, partage.huit().octets);
    // (La carte porte aussi les 0,82 Mio de ce qui ne s'arrondit pas.)
    let plus_leger = partage.pour(MIO * 145 / 100);
    assert_eq!(types_a_ecrire(&original, &plus_leger)[0].1, "q4_K");
    assert_eq!(tige(Path::new("d/Grand-30B-Q8_0.gguf")), "Grand-30B");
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
    // Le fichier dit d'abord le mélange connu qu'il vaut.
    let vaut = ensemble(&original, &partage.pour(3 * GO), Some("Q4_K_M"));
    assert_eq!((vaut.nom, vaut.numero), ("Q4_K_M", 15));
    for (go, nom) in nommes {
        let plan = partage.pour(go * GO);
        assert_eq!(ensemble(&original, &plan, None).nom, nom, "{go}");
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

/// Les versions qu'une étude lit d'un coup couvrent toute l'échelle, de la plus légère à la plus fidèle.
#[test]
fn quelques_versions_couvrent_toute_l_echelle_a_pas_egaux_de_ce_qu_elles_perdent() {
    let (_, original, mesures) = jeu();
    let partage = Partage::new(original, Some(&mesures));
    let versions = partage.quelques_unes(5);
    assert_eq!((versions.len(), &versions[0]), (5, &partage.pour(0)));
    assert_eq!(&versions[4], partage.huit());
    let pas: Vec<f64> = versions.windows(2).map(|deux| deux[0].ecart / deux[1].ecart).collect();
    let (moindre, plus) = pas.iter().fold((f64::MAX, 0.0), |(moindre, plus): (f64, f64), un| {
        (moindre.min(*un), plus.max(*un))
    });
    assert!(moindre > 1.5 && plus / moindre < 1.2, "{pas:?}");
    // Rien à départager : une seule.
    let sans = Notes {
        mesuree: true,
        ..Notes::default()
    };
    assert_eq!(
        Partage::new(partage.original().clone(), Some(&sans))
            .quelques_unes(5)
            .len(),
        1
    );
}

/// Une table lue sur le disque prend ses bits d'après ce que perd le reste ; un tenseur que personne n'a mesuré garde 8 bits.
#[test]
fn la_table_du_disque_ne_prend_rien_a_la_carte_et_l_inconnu_reste_en_8_bits() {
    let lignes = "[1/3] per_layer_token_embd.weight - [ 256, 4096, 1, 1], type = bf16, size = 2.00 MiB -> 1.06 MiB (q8_0)\n\
                  [2/3] blk.0.a.weight - [ 256, 1024, 1, 1], type = bf16, size = 0.50 MiB -> 0.27 MiB (q8_0)\n\
                  [3/3] blk.0.b.weight - [ 256, 1024, 1, 1], type = bf16, size = 0.50 MiB -> 0.27 MiB (q8_0)";
    let original = Original::lire(lignes).unwrap();
    let siennes_de_a = [("q2_K", 0.5), ("q8_0", 0.001), ("bf16", 0.0)];
    let table = [("q2_K", 0.4), ("q4_K", 0.04), ("q6_K", 0.0004), ("q8_0", 0.00002)];
    let siennes = |types: &[(&str, f64)]| -> Vec<(String, f64)> {
        types
            .iter()
            .map(|(genre, perdu)| ((*genre).to_string(), *perdu))
            .collect()
    };
    let mesures = Notes {
        mesuree: true,
        mesures: HashMap::from([
            ("blk.0.a.weight".to_string(), siennes(&siennes_de_a)),
            ("per_layer_token_embd.weight".to_string(), siennes(&table)),
        ]),
        ..Notes::default()
    };
    let partage = Partage::new(original, Some(&mesures));
    let ecrits = |plan: &Plan| -> Vec<&str> { plan.types.iter().map(|genre| genre.nom).collect() };
    // Le reste perd beaucoup : une table en 4 bits n'y ajoute pas un dixième. Il ne perd presque rien : elle garde ce qu'il lui faut.
    let plan = partage.pour(400_000);
    assert_eq!(ecrits(&plan), ["q4_K", "q2_K", "q8_0"]);
    assert_eq!(plan.carte, 86_016 + 278_528);
    assert_eq!(plan.octets, plan.carte + 4 * 147_456);
    assert!((plan.ecart - 0.54).abs() < 1e-12, "{}", plan.ecart);
    assert_eq!(ecrits(&partage.pour(600_000)), ["q8_0", "q8_0", "q8_0"]);
}

/// Une carte où aucun autre programme ne tient de place.
fn seule(octets: u64) -> [Memoire; 1] {
    let totale = octets as f64;
    [Memoire { totale, libre: totale }]
}

fn comptes(contextes: &[u32]) -> Vec<Compte> {
    let compter = |contexte: &u32| Compte {
        contexte: *contexte,
        octets: u64::from(*contexte) * 17_800,
        calcul: 384 * MIO,
        tete: 0,
        ..Compte::default()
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
        octets: u64::MAX,
        surs: None,
        appris: None,
        sans: None,
    }];
    let tous = contextes(262_144);
    let cartes = seule(8188 * MIO);
    let demande = |go: Option<u64>, contexte: u32| Demande {
        sert: true,
        cartes: &cartes,
        go,
        contexte,
        max: 262_144,
        contextes: tous.clone(),
        comptes: comptes(&tous),
        projecteur: 0,
        devineur: None,
        devine: true,
        versions: &versions,
        commencees: &[],
        notes: Some(&mesures),
        arrondi: Arrondi::Simple,
        connus: &AUCUN,
        suivie: None,
        outil: None,
        sans: &|_| String::new(),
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
    let demande = Demande {
        notes: None,
        ..demande(Some(8), CONTEXTE)
    };
    let estime = prevoir(&Partage::new(original, None), &demande).forecast.unwrap().prevu;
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
            cartes: &seule(carte * GO),
            go,
            contexte,
            max: 262_144,
            contextes: tous.clone(),
            comptes: comptes(&tous),
            projecteur: 0,
            devineur: None,
            devine: true,
            versions: &[],
            commencees: &[],
            notes: None,
            arrondi: Arrondi::Simple,
            connus: &AUCUN,
            suivie: None,
            outil: None,
            sans: &|_| String::new(),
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
        cartes: &seule(4 * GO),
        go: None,
        contexte: 32_768,
        max: 262_144,
        contextes: tous.clone(),
        comptes: comptes(&tous),
        projecteur: 0,
        devineur: None,
        devine: true,
        versions: &[],
        commencees: &[],
        notes: None,
        arrondi: Arrondi::Simple,
        connus: &AUCUN,
        suivie: None,
        outil: None,
        sans: &|_| String::new(),
    };
    assert_eq!(prevoir(&partage, &demande).grid[0].sizes[0].go, 4);
}

#[test]
fn sans_carte_ou_sans_compte_rien_n_est_invente() {
    let (_, original, _) = jeu();
    let demande = |comptes: Vec<Compte>| Demande {
        sert: true,
        cartes: &[],
        go: None,
        contexte: CONTEXTE,
        max: CONTEXTE,
        contextes: vec![32_768, CONTEXTE],
        comptes,
        projecteur: 0,
        devineur: None,
        devine: true,
        versions: &[],
        commencees: &[],
        notes: None,
        arrondi: Arrondi::Simple,
        connus: &AUCUN,
        suivie: None,
        outil: None,
        sans: &|_| String::new(),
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
    // (Ni celle qui s'écrit encore, ni ce que les cartes notent à côté pour la reprendre.)
    for reste in ["", ".part", ".part.head", ".part.journal", ".passage"] {
        let nom = format!("Grand-4B-8Go-32K.gguf.conversion{reste}");
        fs::write(dossier.join(nom), b"commencee").unwrap();
    }
    assert_eq!(lu.etat(), apres);
}

/// La tête qui devine les mots suivants tient en 4 bits, étudiée ou non : elle devine aussi bien, et le modèle garde les bits.
#[test]
fn la_tete_qui_devine_tient_en_4_bits() {
    let lignes: Vec<String> = (1..=4)
        .map(|rang| {
            let couche = rang - 1;
            format!(
                "[{rang}/4] blk.{couche}.a.weight - [ 256, 4096, 1, 1], type = bf16, size = 2.00 MiB -> 1.06 MiB (q8_0)"
            )
        })
        .collect();
    let original = Original::lire(&lignes.join("\n")).unwrap();
    let original = original.avec_sa_tete(|nom| nom.starts_with("blk.3."));
    let siennes = || vec![("q2_K".to_string(), 0.5), ("bf16".to_string(), 0.0)];
    let notes = Notes {
        mesuree: true,
        mesures: (0..4)
            .map(|couche| (format!("blk.{couche}.a.weight"), siennes()))
            .collect(),
        ..Notes::default()
    };
    for notes in [None, Some(&notes)] {
        let partage = Partage::new(original.clone(), notes);
        let plan = partage.pour(0);
        let ecrits = types_a_ecrire(&original, &plan);
        assert_eq!((ecrits[0].1.as_str(), ecrits[3].1.as_str()), ("q2_K", "q4_K"));
        let quatre = du_nom("q4_K").unwrap().octets(256 * 4096, 256).unwrap();
        let deux = du_nom("q2_K").unwrap().octets(256 * 4096, 256).unwrap();
        // (Elle est dans le fichier, et sa place sur la carte se compte avec ce qu'il lui faut pour deviner.)
        assert_eq!((plan.carte, plan.octets), (3 * deux, 3 * deux + quatre));
        assert_eq!(partage.entier().carte, 3 * 2 * 256 * 4096);
    }
}

fn marque(go: u64, contexte: u32, etudiee: bool) -> Marque {
    Marque {
        original: "empreinte".into(),
        go,
        contexte,
        etudiee,
        devine: true,
        autres: Some(0),
        recette: None,
    }
}

#[test]
fn une_version_s_ecrit_sous_le_nom_de_ce_pour_quoi_elle_est_faite() {
    let nom = |original: &str, go, contexte, etudiee| {
        let faite = cible(&Path::new("d").join(original), &marque(go, contexte, etudiee));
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
    // Sans la place de ce qui devine ses mots, c'est une autre version : coupée, elle ne reprend pas l'autre.
    let sans = Marque {
        devine: false,
        ..marque(8, 32_768, true)
    };
    assert_eq!(
        cible(Path::new("m.gguf"), &sans),
        Path::new("m-8Go-32K-sans-devineur.gguf")
    );
    assert_eq!(contextes(40_960)[..2], [32_768, 40_960]);
}

/// Des gigaoctets : ils attendent une version un lancement, pas deux ; ou jusqu'à ce que la place manque.
#[test]
fn ce_qu_entend_un_modele_attend_une_version_un_lancement() {
    let dossier = tempfile::tempdir().unwrap();
    let carnet = Carnet::new(dossier.path().to_path_buf());
    // Comme une étude finie : ce qu'elle a entendu reste où elle l'a écrit, sa dernière ligne dit qu'il est entier.
    let etudier = |cle: &str, entier: bool| {
        let chantier = Chantier::ouvrir(&carnet.dossier(cle), &carnet.dossier(cle), cle, "b1").unwrap();
        fs::write(chantier.entendu(), b"gros").unwrap();
        let lignes = format!("{{\"about\": {{\"groups\": {{}}}}}}\n{{\"about\": {{\"whole\": {entier}}}}}\n");
        fs::write(chantier.entendu().with_extension("entendu.lines"), lignes).unwrap();
        chantier.garder(&carnet.gardes(cle)).unwrap();
        carnet.noter(cle, &Notes::default()).unwrap();
        chantier.entendu()
    };
    let gros = etudier("un", true);
    assert_eq!(carnet.entendu("un"), Some(gros.clone()));
    carnet.vieillir();
    assert!(carnet.entendu("un").is_some());
    // Étudié de nouveau entre-temps : l'attente recommence.
    etudier("un", true);
    carnet.vieillir();
    assert!(carnet.entendu("un").is_some());
    carnet.vieillir();
    assert!(carnet.entendu("un").is_none() && !gros.exists());
    // Coupé, il ne sert à rien, et s'efface comme les autres.
    let coupe = etudier("un", false);
    assert_eq!(carnet.entendu("un"), None);
    etudier("autre", true);
    // La place manque : celui dont une version se sert reste, comme celui pour qui on la demande.
    let tenu = carnet.tenir("autre");
    let tenus = [carnet.tenir("un"), carnet.tenir("un")];
    assert!(!carnet.rendre_la_place(None));
    drop(tenus);
    assert!(carnet.rendre_la_place(None) && !coupe.exists());
    drop(tenu);
    assert!(!carnet.rendre_la_place(Some("autre")) && carnet.entendu("autre").is_some());
    carnet.effacer_l_entendu("autre");
    assert!(carnet.entendu("autre").is_none());
}

/// Le vrai compte des tokens d'une version ne se refait qu'en la refaisant : son disque débranché, sa fiche reste.
#[test]
fn la_fiche_d_une_version_attend_que_son_disque_revienne() {
    let dossier = tempfile::tempdir().unwrap();
    let ici = |nom: &str| dossier.path().join(nom);
    let carnet = Carnet::new(ici("lab"));
    fs::create_dir(ici("amovible")).unwrap();
    let version = ici("amovible").join("m-TRESSE-8.8GB.gguf");
    fs::write(&version, b"une version").unwrap();
    let fiche = fiche::Fiche::de(&fiche::Ecrite {
        version: &version,
        octets: 11,
        marque: &marque(8, 32_768, true),
        moteur: "b1",
        arrondi: Arrondi::Fin,
        types: &[],
        notes: None,
        trouve: None,
        ordinaire: &Melange::new(),
    });
    carnet.ficher("cle", &fiche).unwrap();
    fs::rename(ici("amovible"), ici("range")).unwrap();
    carnet.oublier_les_parties();
    fs::rename(ici("range"), ici("amovible")).unwrap();
    assert_eq!(carnet.fiche("cle", &version), Some(fiche));
    // Elle n'y est plus, et son disque si : la fiche part.
    fs::remove_file(&version).unwrap();
    carnet.oublier_les_parties();
    fs::write(&version, b"une version").unwrap();
    assert_eq!(carnet.fiche("cle", &version), None);
}

/// Une couche qui n'est qu'un devineur n'est pas une couche du modèle : elle ne se compte ni ne se dessine, et ses poids sont à part, comme
/// ceux de la table des mots.
#[test]
fn le_devineur_n_est_pas_une_couche() {
    let noms = [
        "token_embd",
        "blk.0.attn_q",
        "blk.0.ffn_up",
        "blk.1.attn_q",
        "blk.1.ffn_up",
        "blk.2.attn_q",
        "blk.2.nextn.eh_proj",
    ];
    let ligne = |(rang, nom): (usize, &&str)| {
        let (rang, tous) = (rang + 1, noms.len() + 1);
        format!("[{rang}/{tous}] {nom}.weight - [ 256, 1024, 1, 1], type = bf16, size = 0.50 MiB -> 0.27 MiB (q8_0)")
    };
    let mut lignes: Vec<String> = noms.iter().enumerate().map(ligne).collect();
    // (Ce qui ne s'arrondit pas chez lui ne fait pas de lui une couche.)
    lignes.push("[8/8] blk.2.nextn.hnorm.weight - [ 256, 1, 1, 1], type = f32, size = 0.001 MiB".into());
    let original = Original::lire(&lignes.join("\n")).unwrap();
    let demi_mio = MIO / 2;
    let dessine = |original: &Original| {
        let comptes = comptes(&[32_768]);
        let demande = Demande {
            sert: true,
            cartes: &seule(2 * GO),
            go: None,
            contexte: 32_768,
            max: 262_144,
            contextes: vec![32_768],
            comptes,
            projecteur: 0,
            devineur: None,
            devine: true,
            versions: &[],
            commencees: &[],
            notes: None,
            arrondi: Arrondi::Simple,
            connus: &AUCUN,
            suivie: None,
            outil: None,
            sans: &|_| String::new(),
        };
        let grille = prevoir(&Partage::new(original.clone(), None), &demande);
        let dessin = grille.layers.unwrap();
        let types = grille.grid[0].sizes[0].prevu.types.len();
        (
            dessin.count,
            dessin.parts.len(),
            dessin.cells.len(),
            types,
            dessin.rest.bytes,
        )
    };
    // Rien ne dit que la dernière devine : trois couches.
    assert_eq!(dessine(&original), (3, 3, 3, 9, demi_mio));
    let avec_sa_tete = original.avec_sa_tete(|nom| nom.starts_with("blk.2."));
    assert_eq!(dessine(&avec_sa_tete), (2, 2, 2, 4, 3 * demi_mio + 1024));
    let couches = avec_sa_tete.couches();
    assert_eq!(couches.place("blk.1.ffn_up.weight"), Some((1, "ffn_up")));
    assert_eq!(couches.place("blk.2.attn_q.weight"), None);
}

/// Ce que porte la carte, à côté de ce que pèse le fichier : la table que le moteur lit sur le disque n'y est pas. C'est à lui que deux
/// versions se comparent.
#[test]
fn chaque_taille_et_chaque_melange_disent_ce_que_la_carte_en_porte() {
    let ligne = |rang: usize, nom: &str, lignes: u64| {
        let mio = lignes as f64 / 2048.0;
        format!("[{rang}/3] {nom}.weight - [ 256, {lignes}, 1, 1], type = bf16, size = {mio:.2} MiB -> 0.01 MiB (q8_0)")
    };
    let lire = |table: &str| {
        let lignes = [
            ligne(1, table, 65_536),
            ligne(2, "blk.0.a", 8192),
            ligne(3, "blk.1.a", 8192),
        ];
        Original::lire(&lignes.join("\n")).unwrap()
    };
    let prix = |fois: f64| {
        [("q2_K", 0.4), ("q4_K", 0.04), ("q8_0", 0.0001)]
            .map(|(nom, perd)| (nom.to_string(), perd * fois))
            .to_vec()
    };
    let grille = |table: &str| {
        let original = lire(table);
        let noms = [
            "blk.0.a.weight".to_string(),
            "blk.1.a.weight".to_string(),
            format!("{table}.weight"),
        ];
        let notes = Notes {
            mesuree: true,
            mesures: noms.iter().map(|nom| (nom.clone(), prix(1.0))).collect(),
            ..Notes::default()
        };
        // Un mélange de l'outil : la table en 2 bits, le reste en 8. Aussi fidèle que les nôtres, plus lourd sur la carte, plus léger au total.
        let melange = |genres: [&str; 3]| -> Melange { noms.iter().cloned().zip(genres.map(str::to_string)).collect() };
        let connus = Melanges::from([
            ("Q8_0".to_string(), melange(["q8_0", "q8_0", "q8_0"])),
            ("Q4_K_M".to_string(), melange(["q8_0", "q8_0", "q2_K"])),
        ]);
        let demande = Demande {
            sert: true,
            cartes: &seule(GO),
            go: None,
            contexte: 32_768,
            max: 262_144,
            contextes: vec![32_768],
            comptes: vec![Compte {
                contexte: 32_768,
                octets: 0,
                calcul: 0,
                tete: 0,
                ..Compte::default()
            }],
            projecteur: 0,
            devineur: None,
            devine: true,
            versions: &[],
            commencees: &[],
            notes: Some(&notes),
            arrondi: Arrondi::Simple,
            connus: &connus,
            suivie: None,
            outil: None,
            sans: &|_| String::new(),
        };
        serde_json::to_value(prevoir(&Partage::new(original, Some(&notes)), &demande)).unwrap()
    };
    let huit = |lignes: u64| du_nom("q8_0").unwrap().octets(256 * lignes, 256).unwrap();
    for (table, a_part) in [("per_layer_token_embd", true), ("token_embd", false)] {
        let grille = grille(table);
        let toutes = grille["known"]["versions"].as_array().unwrap().iter();
        let toutes = toutes.chain(grille["grid"][0]["sizes"].as_array().unwrap());
        for une in toutes {
            let (bytes, card) = (une["bytes"].as_u64().unwrap(), une["card"].as_u64().unwrap());
            assert_eq!(card < bytes, a_part, "{table} : {une}");
        }
        let fidele = &grille["known"]["versions"][0];
        let attendu = if a_part {
            2 * huit(8192)
        } else {
            2 * huit(8192) + huit(65_536)
        };
        assert_eq!(
            (&fidele["name"], &fidele["card"]),
            (&"Q8_0".into(), &attendu.into()),
            "{fidele}"
        );
        // La carte dont il est question, elle, garde son nom.
        assert_eq!(grille["forecast"]["card"], GO, "{}", grille["forecast"]);
    }
}

/// Une version « vaut » un mélange quand elle est aussi fidèle que lui en prenant moins à la carte ; ce que pèse son fichier n'y est pour
/// rien : la table que le moteur lit sur le disque peut être plus fine que la sienne.
#[test]
fn valoir_un_melange_se_decide_sur_ce_que_la_carte_porte() {
    let noms = ["per_layer_token_embd.weight", "blk.0.a.weight", "blk.1.a.weight"];
    let lignes: Vec<String> = noms
        .iter()
        .zip([65_536_u64, 8192, 8192])
        .enumerate()
        .map(|(rang, (nom, lignes))| {
            let mio = lignes as f64 / 2048.0;
            format!(
                "[{}/3] {nom} - [ 256, {lignes}, 1, 1], type = bf16, size = {mio:.2} MiB -> 0.01 MiB (q8_0)",
                rang + 1
            )
        })
        .collect();
    let original = Original::lire(&lignes.join("\n")).unwrap();
    let prix = |genres: [(&str, f64); 2]| genres.map(|(genre, perd)| (genre.to_string(), perd)).to_vec();
    let notes = Notes {
        mesuree: true,
        mesures: HashMap::from([
            (noms[0].to_string(), prix([("q2_K", 0.0021), ("q8_0", 0.0)])),
            (noms[1].to_string(), prix([("q4_K", 0.0102), ("q8_0", 0.01)])),
            (noms[2].to_string(), prix([("q4_K", 0.0102), ("q8_0", 0.01)])),
        ]),
        ..Notes::default()
    };
    let melange = noms.iter().map(|nom| (*nom).to_string());
    let melange: Melange = melange.zip(["q2_K", "q8_0", "q8_0"].map(str::to_string)).collect();
    let connus = Melanges::from([("Q8_0".to_string(), melange)]);
    let demande = Demande {
        sert: true,
        cartes: &seule(GO),
        go: Some(1),
        contexte: 32_768,
        max: 262_144,
        contextes: vec![32_768],
        // Il reste à la carte de quoi porter les deux matrices en 4 bits, pas en 8.
        comptes: vec![Compte {
            contexte: 32_768,
            octets: GO - marge(GO) - 3 * MIO,
            calcul: 0,
            tete: 0,
            ..Compte::default()
        }],
        projecteur: 0,
        devineur: None,
        devine: true,
        versions: &[],
        commencees: &[],
        notes: Some(&notes),
        arrondi: Arrondi::Simple,
        connus: &connus,
        suivie: None,
        outil: None,
        sans: &|_| String::new(),
    };
    let grille = prevoir(&Partage::new(original, Some(&notes)), &demande);
    let sienne = grille.grid[0].sizes.iter().find(|taille| taille.go == 1).unwrap();
    let connu = &grille.known.as_ref().unwrap().versions[0];
    assert!(
        sienne.prevu.bytes > connu.bytes && sienne.card < connu.card,
        "{sienne:?} {connu:?}"
    );
    assert_eq!(sienne.prevu.equals.as_deref(), Some("Q8_0"));
}

/// Ce qui devine les mots suivants prend sa place avant les poids, lue dans ses fichiers : celle du petit modèle posé à part, sinon celle de la
/// tête du modèle. Qui n'en veut pas la rend aux poids, et cela fait une autre version.
#[test]
fn ce_qui_devine_a_sa_place_et_la_rend_aux_poids_sans_lui() {
    let lignes: Vec<String> = (1..=3)
        .map(|rang| {
            let couche = rang - 1;
            format!(
                "[{rang}/3] blk.{couche}.a.weight - [ 256, 8192, 1, 1], type = bf16, size = 4.00 MiB -> 2.12 MiB (q8_0)"
            )
        })
        .collect();
    let sans_tete = Original::lire(&lignes.join("\n")).unwrap();
    let original = sans_tete.clone().avec_sa_tete(|nom| nom.starts_with("blk.2."));
    let pese = |genre: &str| du_nom(genre).unwrap().octets(256 * 8192, 256).unwrap();
    // Il reste six Mio aux poids et à ce qui devine.
    let compte = |contexte, tete| Compte {
        contexte,
        octets: GO - marge(GO) - 6 * MIO,
        calcul: 0,
        tete,
        ..Compte::default()
    };
    let etude = |original: &Original| Etude {
        original: original.clone(),
        comptes: vec![compte(32_768, MIO), compte(65_536, 2 * MIO)],
        ..Etude::default()
    };
    let tete = Devineur::de(&etude(&original), None).unwrap();
    assert_eq!(tete.genre, GenreDevineur::Mtp);
    assert_eq!(
        [32_768, 65_536].map(|contexte| tete.prend(contexte)),
        [pese("q4_K") + MIO, pese("q4_K") + 2 * MIO]
    );
    assert_eq!(Devineur::de(&etude(&sans_tete), None), None);
    // Posé à part, il passe devant ; coupé, il ne s'ouvrirait pas.
    let dossier = tempfile::tempdir().unwrap();
    let a_part = dossier.path().join("dflash-m.gguf");
    let octets = dflash(4096, &[2, 14]);
    fs::write(&a_part, &octets).unwrap();
    let petit = Devineur::de(&etude(&original), Some(&a_part)).unwrap();
    let siens = crate::gguf::dflash::octets(&a_part, 65_536, 1).unwrap() as u64;
    assert_eq!((petit.genre, petit.prend(65_536)), (GenreDevineur::Dflash, siens));
    let coupe = dossier.path().join("dflash-coupe.gguf");
    fs::write(&coupe, &octets[..octets.len() - 64]).unwrap();
    assert_eq!(Devineur::de(&etude(&original), Some(&coupe)), Some(tete.clone()));

    let prix = || vec![("q4_K".to_string(), 0.01), ("q8_0".to_string(), 0.0)];
    let notes = Notes {
        mesuree: true,
        mesures: (0..2)
            .map(|couche| (format!("blk.{couche}.a.weight"), prix()))
            .collect(),
        ..Notes::default()
    };
    let sans = Version {
        chemin: "sans.gguf".into(),
        marque: Marque {
            devine: false,
            ..marque(1, 32_768, true)
        },
        octets: u64::MAX,
        surs: None,
        appris: None,
        sans: None,
    };
    let prevue = |devine: bool| {
        let demande = Demande {
            sert: true,
            cartes: &seule(GO),
            go: None,
            contexte: 32_768,
            max: 262_144,
            contextes: vec![32_768],
            comptes: etude(&original).comptes,
            projecteur: 0,
            devineur: Some(&tete),
            devine,
            versions: std::slice::from_ref(&sans),
            commencees: &[],
            notes: Some(&notes),
            arrondi: Arrondi::Simple,
            connus: &AUCUN,
            suivie: None,
            outil: None,
            sans: &|_| String::new(),
        };
        let grille = prevoir(&Partage::new(original.clone(), Some(&notes)), &demande);
        assert_eq!(grille.guess.unwrap().on, devine);
        assert_eq!(grille.contexts[0].guess, Some(pese("q4_K") + MIO));
        let sienne = grille.grid[0].sizes.iter().find(|taille| taille.go == 1).unwrap();
        // Elle est toujours dans le fichier, en 4 bits, et jamais dans ce que la carte porte du modèle.
        assert_eq!((sienne.prevu.bytes, sienne.table), (sienne.card + pese("q4_K"), 0));
        (sienne.card, sienne.prevu.made.is_some())
    };
    // Avec elle, l'une des deux couches descend à 4 bits.
    assert_eq!(prevue(true), (pese("q4_K") + pese("q8_0"), false));
    assert_eq!(prevue(false), (2 * pese("q8_0"), true));
}

/// Ce qui n'est pas pour un modèle, sur une carte où rien d'autre ne tient de place.
fn marge(carte: u64) -> u64 {
    let [carte] = seule(carte);
    (carte.totale - carte.aux_couches(1.0, Avec::default())) as u64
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
        forme: 5,
        max: 262_144,
        travail: Some(1104 * MIO),
        seize: None,
        moteur: "b1".into(),
        original: Original::default(),
        entete: Default::default(),
        comptes: comptes(&[32_768]),
        connus: BTreeMap::from([(
            "Q4_K_M".to_string(),
            Melange::from([("a.weight".into(), "q4_K".into())]),
        )]),
    };
    carnet.retenir(&a, &etude).unwrap();
    assert_eq!(carnet.etude(&a, "b1"), Some(etude));
    // Un moteur mis à jour est redemandé.
    assert_eq!(carnet.etude(&a, "b2"), None);
    // Ce qu'une étude a appris, lui, tient d'un moteur à l'autre ; sans l'importance, il ne sert à rien.
    let notes = Notes {
        mesuree: true,
        ..Notes::default()
    };
    carnet.noter(&a, &notes).unwrap();
    assert_eq!(carnet.notes(&a), None);
    fs::write(carnet.importance(&a), b"importance").unwrap();
    carnet.nettoyer();
    assert_eq!(carnet.notes(&a), Some(notes));
    carnet.oublier(&a);
    assert_eq!((carnet.notes(&a), carnet.etude(&a, "b1")), (None, None));
}

/// La page glisse d'une taille à l'autre sans rien redemander : chaque taille dit ses types, et sa place parmi les mélanges connus.
#[test]
fn chaque_taille_dit_ses_types_et_ou_elle_se_range() {
    let suivie = recette().signature();
    let (_, original, notes) = jeu();
    let tous_a = |genre: &str| -> Melange {
        let libres = original.tenseurs.iter().filter(|un| un.sort == Sort::Libre);
        libres.map(|un| (un.nom.clone(), genre.to_string())).collect()
    };
    let connus: Melanges = [
        ("Q8_0", "q8_0"),
        ("Q5_K_M", "q5_K"),
        ("Q3_K_M", "q3_K"),
        ("Q2_K", "q2_K"),
    ]
    .map(|(nom, genre)| (nom.to_string(), tous_a(genre)))
    .into();
    let contextes = vec![32_768];
    let faite = |recette: Option<&Signature>| Version {
        chemin: "faite.gguf".into(),
        marque: Marque {
            recette: recette.cloned(),
            ..marque(2, 32_768, true)
        },
        octets: u64::MAX,
        surs: None,
        appris: None,
        sans: None,
    };
    let cartes = seule(2 * GO);
    let demande = |notes, connus, versions| Demande {
        sert: true,
        cartes: &cartes,
        go: None,
        contexte: 32_768,
        max: 262_144,
        contextes: contextes.clone(),
        comptes: comptes(&contextes),
        projecteur: 0,
        devineur: None,
        devine: true,
        versions,
        commencees: &[],
        notes,
        arrondi: Arrondi::Simple,
        connus,
        suivie: Some(&suivie),
        outil: None,
        sans: &|_| String::new(),
    };
    let mut grille = prevoir(
        &Partage::new(original.clone(), Some(&notes)),
        &demande(Some(&notes), &connus, &[]),
    );
    let dessin = grille.layers.clone().unwrap();
    let cases = dessin.count * dessin.parts.len();
    assert_eq!(
        (dessin.weights.len(), dessin.changed.as_ref().unwrap().len()),
        (dessin.count, dessin.count)
    );
    // (Une case sans poids n'a pas de type, et n'y change rien.)
    let vides = |rang: usize| dessin.weights[rang / dessin.parts.len()][rang % dessin.parts.len()] == 0;
    for taille in &grille.grid[0].sizes {
        let types = &taille.prevu.types;
        assert_eq!(types.len(), cases);
        for (rang, signe) in types.chars().enumerate() {
            let genre = signe.to_digit(36).map(|genre| grille.types[genre as usize].name);
            assert_eq!(genre.is_none(), vides(rang), "{types}");
        }
    }
    // Du plus fidèle au moins fidèle ; et plus la carte est grande, moins il y en a au-dessus d'elle.
    let connues: Vec<&str> = grille
        .known
        .as_ref()
        .unwrap()
        .versions
        .iter()
        .map(|un| un.name.as_str())
        .collect();
    // (Le plus léger ne sert qu'au nom d'un fichier.)
    assert_eq!(connues, ["Q8_0", "Q5_K_M", "Q3_K_M"]);
    let rangs: Vec<usize> = grille.grid[0]
        .sizes
        .iter()
        .filter_map(|taille| taille.prevu.rank)
        .collect();
    assert_eq!(rangs.len(), grille.grid[0].sizes.len());
    assert!(rangs[0] >= 2 && rangs.last() == Some(&0), "{rangs:?}");
    assert!(rangs.is_sorted_by(|un, autre| un >= autre), "{rangs:?}");
    let (premiere, derniere) = (
        &grille.grid[0].sizes[0].prevu,
        &grille.grid[0].sizes.last().unwrap().prevu,
    );
    assert_eq!([&premiere.name, &derniere.name], [&Some(suivie.nom.clone()); 2]);
    // (Tout en 8 bits : autant qu'un Q8_0, et pas nettement mieux.)
    assert!(derniere.said.as_ref().unwrap().contains("Q5_K_M"), "{derniere:?}");
    // Le nom du fichier peut en dire un de plus que la page.
    let partage = Partage::new(original.clone(), Some(&notes));
    let vaut = |go: u64| {
        let demande = Demande {
            go: Some(go),
            ..demande(Some(&notes), &connus, &[])
        };
        prevoir(&partage, &demande).vaut
    };
    let valent: Vec<Option<String>> = (1..=8).map(vaut).collect();
    assert_eq!((&valent[0], valent[7].as_deref()), (&None, Some("Q8_0")), "{valent:?}");
    assert!(valent.contains(&Some("Q2_K".to_string())), "{valent:?}");
    // Déjà faite d'après une autre recette, elle garde le nom qu'elle porte, et rien ne dit ce qu'elle vaut ; sans recette, elle ne tient
    // pas lieu de celle qui en suivrait une.
    let autre = Signature {
        nom: "AUTRE".into(),
        numero: 0,
    };
    let faites = [faite(None), faite(Some(&autre)), faite(Some(&suivie))];
    let avec = |versions| {
        let partage = Partage::new(original.clone(), Some(&notes));
        let grille = prevoir(&partage, &demande(Some(&notes), &connus, versions));
        let taille = grille.grid[0].sizes[0].prevu.clone();
        (taille.name.unwrap(), taille.made.is_some(), taille.said.unwrap())
    };
    let (nom, deja, bulle) = avec(&faites[..2]);
    assert_eq!((nom.as_str(), deja), ("AUTRE", true));
    assert!(!bulle.contains("fidèle"), "{bulle}");
    assert_eq!([avec(&faites[..1]).1, avec(&faites).1], [false, true]);
    assert_eq!(avec(&faites).0, suivie.nom);
    grille.completer(|octets| (Some(octets / GO), octets.saturating_sub(3 * GO)));
    assert_eq!(
        grille.grid[0].sizes[0].prevu.seconds,
        Some(grille.grid[0].sizes[0].prevu.bytes / GO)
    );
    // Jamais étudié : ni rang, ni nom, ni lumière.
    let grille = prevoir(&Partage::new(original.clone(), None), &demande(None, &connus, &[]));
    let sans = &grille.grid[0].sizes[0].prevu;
    assert_eq!((grille.known, sans.rank, &sans.name), (None, None, &None));
    assert_eq!(grille.layers.unwrap().changed, None);
}
