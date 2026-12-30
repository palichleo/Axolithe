use std::collections::BTreeSet;

use super::paliers::Palier;
use super::recette::{Recette, recette};
use super::*;
use crate::lab::chat::types::du_nom;
use crate::lab::chat::{Original, Partage};

/// Un état comme `llama-quantize` l'écrit : un tenseur, ses types, l'erreur de chacun.
fn etat_de(tenseurs: &[(&str, &[(u32, f64)])]) -> Vec<u8> {
    let mut octets = 0x444B_4C2D_5631_u64.to_le_bytes().to_vec();
    octets.extend(7u64.to_le_bytes());
    octets.extend((tenseurs.len() as u64).to_le_bytes());
    for (nom, types) in tenseurs {
        octets.extend((nom.len() as u32).to_le_bytes());
        octets.extend(nom.as_bytes());
        octets.extend((types.len() as u64).to_le_bytes());
        octets.extend([0; 20]);
        for (genre, erreur) in *types {
            octets.extend(genre.to_le_bytes());
            octets.extend([0; 12]);
            octets.extend(erreur.to_le_bytes());
        }
    }
    octets
}

#[test]
fn les_notes_disent_ce_que_la_reponse_perd_a_chaque_type() {
    let octets = etat_de(&[
        ("blk.0.a.weight", &[(10, 40.0), (8, 0.5), (30, 0.0)]),
        ("blk.0.b.weight", &[(10, 3.0)]),
        ("blk.0.c.weight", &[(8, 1.0)]),
    ]);
    let essai = |tenseur: &str, ecart| Essai {
        tenseur: tenseur.into(),
        genre: "q2_K".into(),
        ecart,
    };
    // Le second n'a pas été essayé, le troisième pas au type de l'essai : ils n'ont pas de mesure.
    let essais = [essai("blk.0.a.weight", 0.008), essai("blk.0.c.weight", 0.1)];
    let mesures = etat::mesures(etat::lire(&octets).unwrap(), &essais);
    assert_eq!(mesures.len(), 1);
    let siennes = &mesures["blk.0.a.weight"];
    let sienne = |nom: &str| {
        siennes
            .iter()
            .find(|(genre, _)| genre.eq_ignore_ascii_case(nom))
            .unwrap()
            .1
    };
    assert!((sienne("q2_K") - 0.008).abs() < 1e-12 && (sienne("q8_0") - 0.0001).abs() < 1e-12);
    assert_eq!(sienne("bf16"), 0.0);
    assert!((change(0.0032) - 4.0).abs() < 1e-9);
    // Un état coupé, d'une autre forme, ou qui annonce plus qu'il ne tient, ne vaut rien.
    assert_eq!(etat::lire(&octets[..octets.len() - 1]), None);
    assert_eq!(etat::lire(&[0; 40]), None);
    let mut menteur = octets;
    menteur[16..24].copy_from_slice(&u64::MAX.to_le_bytes());
    assert_eq!(etat::lire(&menteur), None);
}

/// Ce que le moteur choisit de taille en taille redonne, à chacune de ces tailles, exactement son choix.
#[test]
fn les_paliers_du_moteur_redonnent_ses_choix() {
    let lignes: Vec<String> = ["a", "b", "c"]
        .iter()
        .zip(1..)
        .map(|(nom, rang)| {
            format!(
                "[{rang}/3] blk.0.{nom}.weight - [ 256, 1024, 1, 1], type = bf16, size = 0.50 MiB -> 0.27 MiB (q8_0)"
            )
        })
        .collect();
    let original = Original::lire(&lignes.join("\n")).unwrap();
    let palier = |types: [&str; 3]| -> Palier {
        let noms = ["a", "b", "c"].map(|nom| format!("blk.0.{nom}.weight"));
        noms.into_iter().zip(types.map(str::to_string)).collect()
    };
    let choix = [
        ["q2_K", "q2_K", "q2_K"],
        // (Repris au palier suivant : il ne compte pas encore.)
        ["q2_K", "q4_K", "q3_K"],
        ["q4_K", "q2_K", "q3_K"],
        ["q4_K", "q4_K", "q6_K"],
        ["q8_0", "q6_K", "q6_K"],
    ];
    let paliers: Vec<Palier> = choix.map(palier).to_vec();
    let notes = Notes {
        mesures: paliers::mesures(&original, &paliers),
        ..Notes::default()
    };
    let partage = Partage::new(original, Some(&notes));
    assert!(partage.etudiee() && !partage.mesuree());
    let octets = |nom: &str| du_nom(nom).unwrap().octets(256 * 1024, 256).unwrap();
    for types in [choix[0], choix[2], choix[3], choix[4]] {
        let plan = partage.pour(types.map(octets).iter().sum());
        assert_eq!(plan.types.iter().map(|genre| genre.nom).collect::<Vec<_>>(), types);
        assert!(
            plan.ecart > 0.0 && plan.ecart < 0.4,
            "une perte de poids, pas une divergence"
        );
    }
    // Entre deux, ce qui reste de place sert.
    let plan = partage.pour(choix[3].map(octets).iter().sum::<u64>() + octets("q6_K") - octets("q4_K"));
    assert_eq!(plan.types[1].nom, "q6_K");
}

#[test]
fn les_tailles_demandees_vont_de_la_plus_petite_a_la_plus_grande() {
    let tailles = paliers::tailles(1_000, 8_000, 3);
    assert_eq!((tailles.len(), tailles[0]), (4, 1_000));
    assert!(tailles[3] >= 8_000 && tailles.windows(2).all(|deux| deux[0] < deux[1]));
}

#[test]
fn les_textes_suffisent_a_la_sonde() {
    // (Au moins deux signes par token dans toutes ces langues, et le moteur refuse un texte trop court.)
    let tous = textes::tous();
    let recette = recette();
    assert!(tous.len() > 2 * 6 * recette.morceau * textes::RELUS);
    assert!(!tous.contains('\r') && !tous.contains('\u{c}'));
    // Ceux de chaque sorte, à part, sont les mêmes : aucun ne manque.
    let sortes = textes::sortes();
    // Ceux qui jugent une version n'ont pas été lus pendant l'étude : aucun de leurs passages n'y est.
    for (sorte, juges) in textes::juges() {
        let signes: Vec<char> = juges.chars().collect();
        let mut passages = signes.chunks(80).map(|passage| passage.iter().collect::<String>());
        assert!(
            signes.len() > 100 * 80 && !passages.any(|passage| tous.contains(&passage)),
            "{sorte}"
        );
    }
    let noms: BTreeSet<&str> = sortes.iter().map(|(sorte, _)| *sorte).collect();
    assert_eq!(noms, recette.parts.keys().map(String::as_str).collect());
    assert!((recette.parts.values().sum::<f64>() - 1.0).abs() < 1e-9);
    // Chaque sorte est d'une famille, et d'une seule.
    let mut des_familles: Vec<&String> = recette.familles.values().flat_map(|famille| &famille.sortes).collect();
    des_familles.sort();
    assert!(des_familles.into_iter().eq(recette.parts.keys()));
    assert!(sortes.iter().all(|(_, texte)| texte.len() > 2 * recette.morceau));
    let separateurs = 2 * (textes::nombre() - 1);
    let les_leurs = 2 * (textes::nombre() - sortes.len());
    let somme: usize = sortes.iter().map(|(_, texte)| texte.len()).sum();
    assert_eq!(tous.len() - separateurs, somme - les_leurs);
}

/// Une étude de la fabrique : huit couches de la même matrice, et la table des mots.
fn etude(note: impl Fn(usize) -> (f64, f64)) -> String {
    let mut lignes = vec![r#"{"mark": "un original"}"#.to_string()];
    for couche in 0..8 {
        let (fr, code) = note(couche);
        let nom = format!("blk.{couche}.ffn_up.weight");
        lignes.push(format!(
            r#"{{"sort": "errors", "tensor": "{nom}", "found": {{"q2_k": 40.0, "q4_k": 2.0}}}}"#
        ));
        lignes.push(format!(
            r#"{{"sort": "moves", "tensor": "{nom}", "found": {{"fr": {fr}, "code": {code}}}}}"#
        ));
    }
    lignes.push(r#"{"sort": "moves", "tensor": "token_embd.weight", "found": {"fr": 0.5, "code": 0.5}}"#.into());
    // (La dernière, coupée.)
    lignes.push(r#"{"sort": "errors", "tensor": "token_e"#.into());
    lignes.join("\n")
}

#[test]
fn les_cartes_disent_ce_que_la_reponse_perd_a_chaque_type() {
    let (mesures, sortes) = fabrique::Trouve::lire(&etude(|_| (0.001, 0.003))).prix(&BTreeMap::new());
    // (La table n'a pas ses énergies : elle n'a pas de prix.)
    assert_eq!((mesures.len(), sortes.len()), (8, 2));
    let prix = |mesures: &Mesures, couche: usize, genre: &str| {
        let siens = &mesures[&format!("blk.{couche}.ffn_up.weight")];
        siens.iter().find(|(nom, _)| nom == genre).unwrap().1
    };
    assert!((prix(&mesures, 3, "q2_k") - 0.08).abs() < 1e-12 && (prix(&mesures, 3, "q4_k") - 0.004).abs() < 1e-12);
    // Le code compte trois fois plus que le français : ce qu'il perd à cette matrice pèse plus lourd.
    let notes = Notes {
        mesuree: true,
        mesures,
        sortes,
        ..Notes::default()
    };
    let garder = |poids: &[(&str, f64)]| -> Mesures {
        let priorites: Priorites = poids
            .iter()
            .map(|(sorte, poids)| ((*sorte).to_string(), *poids))
            .collect();
        notes.prix(&priorites, Arrondi::Simple).into_owned()
    };
    let gardees = prix(&garder(&[("code", 3.0)]), 0, "q4_k");
    assert!((gardees - 2.0 * 0.0025).abs() < 1e-12, "{gardees}");
    // Rien à garder d'abord, ou des sortes que l'étude n'a pas jugées : les mêmes prix.
    assert_eq!(garder(&[]), notes.mesures);
    assert_eq!(garder(&[("json", 5.0)]), notes.mesures);
    assert_eq!(garder(&[("fr", 0.0), ("code", 0.0)]), notes.mesures);
    // Le code perd ici trois fois plus partout : sa part n'en grandit pas. Où il perd autant à toutes les matrices que le français, à côté
    // de ce que chacun perd en tout, les garder plus ou moins ne change rien.
    let parts = BTreeMap::from([("fr".to_string(), 0.9), ("code".to_string(), 0.1)]);
    let (mesures, sortes) = fabrique::Trouve::lire(&etude(|_| (0.001, 0.003))).prix(&parts);
    assert!((prix(&mesures, 0, "q4_k") - 2.0 * 0.0012).abs() < 1e-12);
    assert!(
        (sortes["code"].part - 0.1).abs() < 1e-12
            && (sortes["code"].tenseurs["blk.0.ffn_up.weight"] - 2.5).abs() < 1e-9
    );
    // Une matrice où le code perd beaucoup, une autre où c'est le français : chacun compte pour sa part de son propre total.
    let inegales = etude(|couche| if couche < 4 { (0.001, 0.03) } else { (0.002, 0.01) });
    let (mesures, _) = fabrique::Trouve::lire(&inegales).prix(&BTreeMap::new());
    // (Loin de la frontière : les voisines disent pareil. Le français perd 4 × 1 + 4 × 2 en tout, le code 4 × 30 + 4 × 10.)
    let rapport = prix(&mesures, 0, "q4_k") / prix(&mesures, 7, "q4_k");
    let attendu = (1.0 / 12.0 + 30.0 / 160.0) / (2.0 / 12.0 + 10.0 / 160.0);
    assert!((rapport / attendu - 1.0).abs() < 0.1, "{rapport} pour {attendu}");
}

/// Deux versions du même modèle se pèsent avec la même étude : la nôtre, et celle que donnerait l'outil du moteur.
#[test]
fn l_ecart_d_une_version_se_prevoit_pour_chaque_sorte_de_texte() {
    let gains = [(0.5, 0.8), (0.72, 0.8)].map(|(leger, fin)| {
        format!(r#"{{"sort": "gains", "tensor": "blk.1.ffn_up.weight", "found": {{"q2_k": {leger}, "q4_k": {fin}}}}}"#)
    });
    let lignes = format!("{}\n{}\n", gains.join("\n"), etude(|_| (0.001, 0.003)));
    let recette = Recette {
        numero: 7,
        ..Recette::default()
    };
    let notes = fabrique::Trouve::lire(&lignes).notes(&recette);
    assert_eq!((notes.recette, notes.mesuree), (7, true));
    assert!((notes.gains["q2_k"] - 0.6).abs() < 1e-12 && (notes.gains["q4_k"] - 0.8).abs() < 1e-12);
    let types = |genre: &'static str| (0..8).map(move |couche| (format!("blk.{couche}.ffn_up.weight"), genre));
    let ecarts = |genre: &'static str, arrondi: Arrondi| {
        let siens: Vec<_> = types(genre).collect();
        notes.ecarts(siens.iter().map(|(nom, genre)| (nom.as_str(), *genre)), arrondi)
    };
    // Huit matrices, deux unités d'énergie chacune en 4 bits ; le code y perd trois fois plus que le français.
    let simple = ecarts("Q4_K", Arrondi::Simple).unwrap();
    assert!((simple.all - 8.0 * 2.0 * 0.002).abs() < 1e-12, "{simple:?}");
    assert!((simple.kinds["fr"] - 0.016).abs() < 1e-12 && (simple.kinds["code"] - 0.048).abs() < 1e-12);
    let fin = ecarts("q4_K", Arrondi::Fin).unwrap();
    assert!((fin.all - 0.8 * simple.all).abs() < 1e-12);
    // Ce qui ne s'arrondit pas ne coûte rien ; un type que l'étude n'a pas jugé : on ne devine pas.
    assert_eq!(ecarts("bf16", Arrondi::Simple).unwrap().all, 0.0);
    assert_eq!(ecarts("q3_K", Arrondi::Simple), None);
    // Le partage compte le même gain.
    let prix = notes.prix(&Priorites::default(), Arrondi::Fin);
    let sienne = &prix["blk.3.ffn_up.weight"];
    let q2 = sienne.iter().find(|(nom, _)| nom == "q2_k").unwrap().1;
    assert!((q2 - 40.0 * 0.002 * 0.6).abs() < 1e-12, "{sienne:?}");
}

/// Celle qui pèse est mesurée à chacun de ses types : ses prix sont ceux-là, ses voisines gardent la leur.
#[test]
fn une_matrice_qui_pese_a_sa_propre_courbe() {
    let nom = "blk.4.ffn_up.weight";
    // Deux fois et demie plus forte à 2 bits que ce que ses petites erreurs annoncent. (« q4_k » : 2 unités d'énergie ; « q2_k » : 40.)
    let courbe = format!(
        r#"{{"sort": "curves", "tensor": "{nom}", "found": {{"q2_k": {{"fr": 0.0025, "code": 0.0025}}, "q4_k": {{"fr": 0.001, "code": 0.001}}}}}}"#
    );
    let simple = etude(|_| (0.001, 0.001));
    let prix = |lignes: &str| fabrique::Trouve::lire(lignes).prix(&BTreeMap::new());
    let (sans, avec) = (prix(&simple).0, prix(&format!("{simple}\n{courbe}")).0);
    let sien = |mesures: &Mesures, nom: &str, genre: &str| {
        let siens = mesures[nom].iter().find(|(sien, _)| sien == genre);
        siens.unwrap().1
    };
    let fois = |nom: &str, genre: &str| sien(&avec, nom, genre) / sien(&sans, nom, genre);
    assert!((fois(nom, "q2_k") / fois(nom, "q4_k") - 2.5).abs() < 1e-9);
    assert!((fois("blk.3.ffn_up.weight", "q2_k") - fois("blk.3.ffn_up.weight", "q4_k")).abs() < 1e-9);
    // (La perte de toutes ensemble reste en divergence : une autre matrice ne bouge pas.)
    assert!((fois("blk.3.ffn_up.weight", "q2_k") - 1.0).abs() < 1e-9);
    // Dites en parts, elles se ramènent à ce que toutes perdent ensemble.
    let niveau = r#"{"sort": "levels", "tensor": "", "found": {"fr": 3.0, "code": 3.0}}"#;
    let en_parts = prix(&format!("{simple}\n{niveau}")).0;
    assert!((sien(&en_parts, nom, "q4_k") / sien(&sans, nom, "q4_k") - 3.0).abs() < 1e-9);
}

/// La table qui attend sur le disque peut perdre plus que toutes les matrices ensemble, et pas aux mêmes textes : les autres gardent leurs
/// prix, et chaque sorte de texte sa part.
#[test]
fn une_table_a_part_a_ses_prix_et_ne_change_pas_ceux_des_autres() {
    let sans = etude(|_| (0.001, 0.003));
    let table = [
        r#"{"sort": "errors", "tensor": "table.weight", "found": {"q4_0": 100.0, "q8_0": 1.0}}"#,
        r#"{"sort": "moves", "tensor": "table.weight", "found": {"fr": 0.009, "code": 0.001}}"#,
        r#"{"sort": "apart", "tensor": "table.weight", "found": true}"#,
    ];
    let prix = |lignes: &str| fabrique::Trouve::lire(lignes).prix(&BTreeMap::new());
    let (avant, _) = prix(&sans);
    let (mut apres, _) = prix(&format!("{}\n{sans}", table.join("\n")));
    let sienne: BTreeMap<String, f64> = apres.remove("table.weight").unwrap().into_iter().collect();
    assert_eq!(apres, avant);
    // Le code perd trois fois plus partout : il compte autant que le français, ramené à ce que tous deux perdent ensemble.
    assert!(
        (sienne["q8_0"] - (0.009 * 2.0 + 0.001 * 2.0 / 3.0) / 2.0).abs() < 1e-12,
        "{sienne:?}"
    );
    assert!((sienne["q4_0"] - 100.0 * sienne["q8_0"]).abs() < 1e-9);
}

#[test]
fn une_note_s_appuie_sur_celles_des_couches_voisines() {
    // Une note deux fois trop forte à une couche : ses voisines la ramènent, et elle les tire à peine.
    let forte = |couche: usize| if couche == 4 { (0.002, 0.002) } else { (0.001, 0.001) };
    let (mesures, _) = fabrique::Trouve::lire(&etude(forte)).prix(&BTreeMap::new());
    let note = |couche: usize| {
        mesures[&format!("blk.{couche}.ffn_up.weight")]
            .iter()
            .map(|(_, prix)| prix)
            .sum::<f64>()
            / 42.0
    };
    assert!(note(4) > 0.0014 && note(4) < 0.0017, "{}", note(4));
    assert!(note(3) > 0.001 && note(3) < 0.0012, "{}", note(3));
    assert!((note(1) - 0.001).abs() < 1e-9, "{}", note(1));
}

/// Une note se trompe du simple au double, mais les matrices d'une couche servent à la même chose.
#[test]
fn a_quoi_sert_une_partie_se_lit_avec_sa_couche_et_ses_voisines() {
    let pieces = ["ffn_up", "ffn_down", "attn_q", "attn_v"];
    // Les huit premières couches servent au code, les huit suivantes un peu à tout, les huit dernières aux langues.
    let vraie = |couche: usize, sorte: &str| match (couche / 8, sorte) {
        (0, "code" | "donnees") | (2, "langues") => 2.0,
        _ => 1.0,
    };
    let (mut mesures, mut sortes) = (Mesures::new(), Sortes::new());
    let mut hasard = 7_u64;
    for (couche, piece) in (0..24).flat_map(|couche| pieces.map(|piece| (couche, piece))) {
        let nom = format!("blk.{couche}.{piece}.weight");
        mesures.insert(nom.clone(), vec![("q2_K".to_string(), 0.01)]);
        for sorte in ["fr", "en", "langues", "code", "donnees"] {
            hasard = hasard
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let bruit = 2f64.powf((hasard >> 33) as f64 / (1u64 << 31) as f64 * 2.0 - 1.0);
            let sienne = sortes.entry(sorte.to_string()).or_insert_with(Sorte::default);
            sienne.tenseurs.insert(nom.clone(), vraie(couche, sorte) * bruit);
        }
    }
    let ligne = |nom: &String| {
        let tous = mesures.len();
        format!("[1/{tous}] {nom} - [ 256, 1024, 1, 1], type = bf16, size = 0.50 MiB -> 0.27 MiB (q8_0)")
    };
    let lignes: Vec<String> = mesures.keys().map(ligne).collect();
    let couches = Original::lire(&lignes.join("\n")).unwrap().couches();
    let notes = Notes {
        mesuree: true,
        mesures,
        sortes,
        ..Notes::default()
    };
    let servent = familles::servent(&notes, &recette().familles, &couches);
    let juste = |couche: usize, attendue: Option<&str>| {
        let siennes = pieces.map(|piece| servent.get(&format!("blk.{couche}.{piece}.weight")).copied());
        siennes.iter().filter(|sienne| **sienne == attendue).count()
    };
    let comptees =
        |couches: std::ops::Range<usize>, attendue| couches.map(|couche| juste(couche, attendue)).sum::<usize>();
    // (Près de la frontière, les voisines servent à autre chose : elle ne se dit plus aussi nettement.)
    assert!(comptees(0..4, Some("code")) >= 15, "{servent:?}");
    assert!(comptees(20..24, Some("langues")) >= 15, "{servent:?}");
    // Une étude qui n'a pas jugé les textes à part n'en dit rien.
    let sans = Notes {
        sortes: Sortes::new(),
        ..notes
    };
    assert!(familles::servent(&sans, &recette().familles, &couches).is_empty());
}

/// Les types qu'arrondissent les cartes, et ce que pèse un bloc de chacun d'après gguf-py. Un type inconnu ici disparaîtrait du partage sans
/// un mot ; un poids faux ferait une version qui ne tient pas sur la carte.
#[test]
fn tout_type_de_la_fabrique_est_connu_avec_son_poids() {
    let lire = |chemin: &str| {
        let depot = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../runner");
        std::fs::read_to_string(depot.join(chemin)).unwrap()
    };
    let (types, tailles) = (
        lire("factory/rounding/types.py"),
        lire("llama_cpp/gguf-py/gguf/constants.py"),
    );
    let liste = |nom: &str| {
        let ligne = types
            .lines()
            .find_map(|ligne| ligne.strip_prefix(&format!("{nom} = (")));
        let noms = ligne.unwrap().split('\'').skip(1).step_by(2);
        noms.map(str::to_string).collect::<Vec<_>>()
    };
    // « 2 + QK_K // 4 »
    let octets = |somme: &str| -> u64 {
        let nombre = |mot: &str| if mot == "QK_K" { 256 } else { mot.parse().unwrap() };
        let terme = |terme: &str| match terme.split_whitespace().collect::<Vec<_>>()[..] {
            [un] => nombre(un),
            [un, "//", autre] => nombre(un) / nombre(autre),
            [un, "*", autre] => nombre(un) * nombre(autre),
            _ => panic!("{somme}"),
        };
        somme.split('+').map(terme).sum()
    };
    let grilles = liste("GRIDS");
    assert_eq!(grilles.len(), 3);
    for nom in [liste("WIDE"), liste("NARROW"), grilles].concat() {
        let debut = format!("GGMLQuantizationType.{}:", nom.to_uppercase());
        let ecrite = tailles
            .lines()
            .find_map(|ligne| ligne.trim().strip_prefix(&debut))
            .unwrap();
        let (bloc, somme) = ecrite.trim().trim_matches(['(', ')', ',']).split_once(',').unwrap();
        let bloc = bloc.parse().unwrap();
        let sien = du_nom(&nom).unwrap_or_else(|| panic!("{nom} n'est pas connu"));
        assert_eq!(sien.octets(bloc, bloc), Some(octets(somme)), "{nom}");
    }
}

/// Un type à grille essayé par l'étude se choisit comme un autre, avec ce qu'il gagne quand l'erreur se rattrape. Son nom perdu en route,
/// ou ce gain oublié, le partage garderait les anciens.
#[test]
fn le_partage_prend_un_type_a_grille_quand_il_vaut_son_poids() {
    let nom = "blk.0.ffn_up.weight";
    let lignes = [
        format!(
            r#"{{"sort": "errors", "tensor": "{nom}", "found": {{"iq2_s": 38.0, "q2_k": 40.0, "iq3_xxs": 20.0, "iq3_s": 11.0, "q3_k": 10.0, "q4_k": 2.0}}}}"#
        ),
        format!(r#"{{"sort": "moves", "tensor": "{nom}", "found": {{"fr": 0.001}}}}"#),
        format!(
            r#"{{"sort": "gains", "tensor": "{nom}", "found": {{"iq2_s": 0.6, "q2_k": 0.7, "iq3_xxs": 0.6, "iq3_s": 0.6, "q3_k": 0.7, "q4_k": 0.8}}}}"#
        ),
    ];
    let notes = fabrique::Trouve::lire(&lignes.join("\n")).notes(recette());
    let original = format!("[1/1] {nom} - [ 256, 4096, 1, 1], type = bf16, size = 2.00 MiB -> 1.06 MiB (q8_0)");
    let choisi = |arrondi: Arrondi, voulu: &str| {
        let original = Original::lire(&original).unwrap();
        let place = du_nom(voulu).unwrap().octets(256 * 4096, 256).unwrap();
        let partage = Partage::en_gardant(original, Some(&notes), (&Priorites::new(), arrondi));
        partage.pour(place).types[0].nom
    };
    // Q2_K pèse un peu plus que IQ2_S et perd plus : il ne se prend plus.
    assert_eq!(choisi(Arrondi::Fin, "q2_K"), "iq2_s");
    assert_eq!(choisi(Arrondi::Fin, "iq3_xxs"), "iq3_xxs");
    // Au même poids, le meilleur des deux : IQ3_S quand l'erreur se rattrape, Q3_K sinon.
    assert_eq!(choisi(Arrondi::Fin, "q3_K"), "iq3_s");
    assert_eq!(choisi(Arrondi::Simple, "q3_K"), "q3_K");
}
