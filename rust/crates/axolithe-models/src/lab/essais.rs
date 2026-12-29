//! Le Lab : des fichiers en-tête seul (leur corps creux), et les familles livrées.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::prevision::Taille;
use super::*;

const GO: u64 = 1 << 30;

fn manifestes() -> Map<String, Value> {
    let racine = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    crate::familles::lire(&racine.join("runner/families"))
        .unwrap()
        .manifestes
}

fn poids(chemin: &Path, tenseurs: &[(&str, [u64; 2])], genre: &str) {
    let largeur = if genre == "I8" { 1 } else { 2 };
    let (mut entete, mut place) = (Map::new(), 0);
    for (cle, forme) in tenseurs {
        let taille = forme.iter().product::<u64>() * largeur;
        entete.insert(
            (*cle).into(),
            json!({ "dtype": genre, "shape": forme, "data_offsets": [place, place + taille] }),
        );
        place += taille;
    }
    let texte = Value::Object(entete).to_string().into_bytes();
    let mut octets = (texte.len() as u64).to_le_bytes().to_vec();
    octets.extend(texte);
    let mut fichier = fs::File::create(chemin).unwrap();
    fichier.write_all(&octets).unwrap();
    fichier.set_len(octets.len() as u64 + place).unwrap();
}

/// Un Krea 2 en miniature : ses blocs, et ce qui reste en 16 bits.
const KREA: [(&str, [u64; 2]); 5] = [
    ("first.weight", [6144, 64]),
    ("blocks.0.attn.wq.weight", [6144, 6144]),
    ("blocks.0.mlp.up.weight", [512, 256]),
    ("blocks.1.mlp.up.weight", [512, 256]),
    ("blocks.2.mlp.up.weight", [512, 256]),
];

/// Un GGUF d'un modèle de chat, en-tête seul.
fn chat(chemin: &Path) {
    gguf(chemin, Some("llama"), 12);
}

/// Un GGUF, en-tête seul, de cette architecture ; `genre` : le type de son tenseur (12 : Q4_K, 1 : F16).
fn gguf(chemin: &Path, architecture: Option<&str>, genre: u32) {
    let mot = |octets: &mut Vec<u8>, texte: &str| {
        octets.extend((texte.len() as u64).to_le_bytes());
        octets.extend(texte.as_bytes());
    };
    let mut octets = b"GGUF".to_vec();
    octets.extend(3u32.to_le_bytes());
    octets.extend(1u64.to_le_bytes());
    octets.extend(1u64.to_le_bytes());
    mot(&mut octets, "general.architecture");
    octets.extend(8u32.to_le_bytes());
    mot(&mut octets, architecture.unwrap_or("inconnue"));
    mot(
        &mut octets,
        if architecture.is_some() {
            "token_embd.weight"
        } else {
            "bloc.0.weight"
        },
    );
    octets.extend(1u32.to_le_bytes());
    octets.extend(256u64.to_le_bytes());
    octets.extend(genre.to_le_bytes());
    octets.extend(0u64.to_le_bytes());
    fs::write(chemin, octets).unwrap();
}

#[test]
fn un_original_en_16_bits_dit_son_genre_ses_bits_et_ce_que_sa_conversion_ecrirait() {
    let dossier = tempfile::tempdir().unwrap();
    let chemin = dossier.path().join("krea2_turbo_bf16.safetensors");
    poids(&chemin, &KREA, "BF16");
    let fiche = fiche(&chemin, &manifestes(), None).unwrap();
    let taille = fs::metadata(&chemin).unwrap().len();
    assert_eq!(
        (fiche.kind.as_deref(), fiche.family.as_deref(), fiche.bits.as_deref()),
        (Some("image"), Some("krea2"), Some("BF16"))
    );
    assert_eq!((fiche.method, fiche.bytes), (Some(Methode::Int8), taille));
    assert_eq!(fiche.precision.as_deref(), Some("16\u{a0}bits"));
    assert_eq!(
        (fiche.name.as_str(), fiche.version.as_deref(), fiche.size),
        ("Krea 2", Some("Turbo"), taille)
    );
    assert!(fiche.sert && fiche.original == taille && fiche.travail.is_some());
    assert!(fiche.converted_bytes.unwrap() < taille && fiche.converted_bytes == fiche.loaded_bytes);
    assert!(fiche.why.is_none() && fiche.converted.is_none());
}

/// Quelle que soit son architecture : seul llama.cpp dit s'il sait l'ouvrir.
#[test]
fn tout_gguf_en_16_bits_se_convertit_tous_ses_morceaux_comptes() {
    let dossier = tempfile::tempdir().unwrap();
    for (tige, architecture) in [("m-BF16", Some("llama")), ("neuf", None)] {
        let ici = |rang: u32| dossier.path().join(format!("{tige}-0000{rang}-of-00002.gguf"));
        gguf(&ici(1), architecture, 1);
        fs::write(ici(2), vec![0; 1000]).unwrap();
        let fiche = fiche(&ici(1), &manifestes(), None).unwrap();
        assert_eq!(
            (fiche.kind.as_deref(), fiche.method),
            (Some("llm"), Some(Methode::Gguf))
        );
        assert_eq!((fiche.pieces, fiche.context_max), (Some(2), Some(crate::contexte::MAX)));
        assert_eq!(fiche.bytes, fs::metadata(ici(1)).unwrap().len() + 1000);
        assert_eq!(fiche.name, tige.trim_end_matches("-BF16"));
        assert!(fiche.why.is_none() && fiche.converted.is_none() && fiche.runs);
    }
}

/// Un modèle d'image en morceaux, comme son auteur le publie : une ligne, un nom, un poids, et sa conversion en un seul fichier.
#[test]
fn un_modele_de_creation_en_morceaux_se_convertit_en_entier() {
    let racine = tempfile::tempdir().unwrap();
    let ici = racine.path().join("Belle-Image").join("transformer");
    fs::create_dir_all(&ici).unwrap();
    fs::write(
        ici.with_file_name("model_index.json"),
        "{\"transformer\": [\"x\", \"Y\"]}",
    )
    .unwrap();
    let morceaux = [1, 2, 3].map(|rang| ici.join(format!("diffusion_pytorch_model-0000{rang}-of-00003.safetensors")));
    poids(&morceaux[0], &KREA[..2], "BF16");
    poids(&morceaux[1], &KREA[2..4], "BF16");
    poids(&morceaux[2], &KREA[4..], "BF16");
    let rang = |place: usize| nom_de(&morceaux[[0, 0, 1, 1, 2][place]]);
    let annonces: Map<String, Value> = (0..5)
        .map(|place| (KREA[place].0.to_string(), json!(rang(place))))
        .collect();
    let index = json!({ "weight_map": annonces }).to_string();
    fs::write(ici.join("diffusion_pytorch_model.safetensors.index.json"), index).unwrap();
    let entier = racine.path().join("entier.safetensors");
    poids(&entier, &KREA, "BF16");
    let manifestes = manifestes();
    let (coupe, seul) = (
        fiche(&morceaux[1], &manifestes, None).unwrap(),
        fiche(&entier, &manifestes, None).unwrap(),
    );
    let tout: u64 = morceaux.iter().map(|un| fs::metadata(un).unwrap().len()).sum();
    assert_eq!(
        (coupe.path.as_str(), coupe.bytes),
        (&*morceaux[0].to_string_lossy(), tout)
    );
    assert_eq!((coupe.pieces, coupe.family.as_deref()), (Some(3), Some("krea2")));
    assert_eq!(
        (coupe.method, coupe.converted_bytes),
        (Some(Methode::Int8), seul.converted_bytes)
    );
    // (Le moteur lit ses morceaux : il sert aussi tel quel.)
    assert_eq!((coupe.version.as_deref(), coupe.sert), (Some("Belle Image"), true));
    assert_eq!(couches(&morceaux[2]), couches(&entier));
    let convertie = ici.join("Belle-Image-transformer-int8.safetensors");
    assert!(morceaux.iter().all(|morceau| cible(morceau) == convertie));
    // Son dossier le donne aussi, une fois.
    let du_dossier = du_dossier(&racine.path().join("Belle-Image"), &manifestes).unwrap();
    assert_eq!(du_dossier, [coupe]);
    // Converti, ses morceaux partent tous ensemble.
    let effacer = || crate::conversion::effacer_originaux(&morceaux[..1]);
    assert_eq!(effacer().unwrap_err().code, Code::ConversionOriginalGarde);
    // Un fichier de ce nom n'est pas une preuve.
    fs::write(&convertie, b"rien").unwrap();
    assert_eq!(effacer().unwrap_err().code, Code::ConversionPasSaVersion);
    // Une version qui porte l'empreinte de cet original, entière.
    poids(&convertie, &KREA, "I8");
    let marquer = |empreinte: &str| {
        let octets = fs::read(&convertie).unwrap();
        let long = u64::from_le_bytes(octets[..8].try_into().unwrap()) as usize;
        let mut entete: Value = serde_json::from_slice(&octets[8..8 + long]).unwrap();
        entete["__metadata__"] = json!({ "converted_from": nom_de(&morceaux[0]), "converted_print": empreinte });
        let texte = entete.to_string().into_bytes();
        let neufs = [&(texte.len() as u64).to_le_bytes()[..], &texte, &octets[8 + long..]].concat();
        fs::write(&convertie, neufs).unwrap();
    };
    marquer("celle d'un autre");
    assert_eq!(effacer().unwrap_err().code, Code::ConversionPasSaVersion);
    marquer(&crate::origine::empreinte(&morceaux).unwrap());
    assert_eq!(effacer().unwrap_err().code, Code::ConversionPasSaVersion);
    marquer(&crate::origine::preuve(&morceaux).unwrap());
    assert_eq!(effacer().unwrap(), tout);
    assert!(!morceaux.iter().any(|morceau| morceau.exists()) && convertie.exists());
    // Il en manque un : dit, et jamais converti à moitié.
    poids(&morceaux[0], &KREA[..2], "BF16");
    let perdu = fiche(&morceaux[0], &manifestes, None).unwrap();
    assert_eq!(
        (perdu.method, perdu.why.unwrap().title.as_str()),
        (
            None,
            "Il manque 2 fichiers, dont diffusion_pytorch_model-00002-of-00003.safetensors"
        )
    );
}

/// Un modèle de langage dont les noms ne disent rien, en deux morceaux : sa table est dans le premier, ses couches dans les deux.
fn langage(dossier: &Path, table: [u64; 2]) -> [PathBuf; 2] {
    let ici = [1, 2].map(|rang| dossier.join(format!("grand-0000{rang}-of-00002.safetensors")));
    poids(
        &ici[0],
        &[("zorg", table), ("e.0.k", [128, 128]), ("e.1.k", [128, 128])],
        "BF16",
    );
    poids(&ici[1], &[("e.2.k", [128, 128]), ("e.2.v", [512, 128])], "BF16");
    ici
}

#[test]
fn un_modele_de_langage_se_reconnait_a_sa_forme_et_se_lit_en_entier() {
    let dit = |dossier: &Path, chemin: &Path| {
        let fiche = fiche(chemin, &manifestes(), None).unwrap();
        assert!(fiche.path.starts_with(&*dossier.to_string_lossy()));
        (fiche.kind, fiche.pieces, fiche.file, fiche.bytes)
    };
    // Sans rien à côté : sa table a plus de lignes que tout le reste. Chaque morceau dit la même chose.
    let dossier = tempfile::tempdir().unwrap();
    let siens = langage(dossier.path(), [20_000, 128]);
    let tout: u64 = siens.iter().map(|un| fs::metadata(un).unwrap().len()).sum();
    let attendu = (
        Some("llm".into()),
        Some(2),
        "grand-00001-of-00002.safetensors".to_string(),
        tout,
    );
    for morceau in &siens {
        assert_eq!(dit(dossier.path(), morceau), attendu);
    }
    // Un petit vocabulaire ne se voit pas seul ; le `config.json` le dit, même dans une de ses parties.
    let petit = tempfile::tempdir().unwrap();
    let siens = langage(petit.path(), [900, 128]);
    assert_eq!(dit(petit.path(), &siens[1]).0, None);
    let config = json!({ "texte": { "vocab_size": 900 } });
    fs::write(petit.path().join("config.json"), config.to_string()).unwrap();
    assert_eq!(dit(petit.path(), &siens[1]).0.as_deref(), Some("llm"));
    // Un `config.json` sans vocabulaire : ce n'en est pas un, si grande que soit sa table.
    let autre = tempfile::tempdir().unwrap();
    let siens = langage(autre.path(), [20_000, 128]);
    fs::write(autre.path().join("config.json"), "{\"patch_size\": 2}").unwrap();
    assert_eq!(dit(autre.path(), &siens[0]).0, None);
    // Une matrice qui règle les couches d'un modèle d'image est aussi grande, mais elle a son biais.
    let image = tempfile::tempdir().unwrap();
    let chemin = image.path().join("image.safetensors");
    let couches = [("e.0.k", [128, 128]), ("e.1.k", [128, 128]), ("e.2.k", [128, 128])];
    let [un, deux, trois] = couches;
    let entete = |biais: u64| {
        let modulation = [("m.weight", [20_000, 128]), un, deux, trois];
        poids(&chemin, &modulation, "BF16");
        let mut octets = fs::read(&chemin).unwrap();
        let longueur = u64::from_le_bytes(octets[..8].try_into().unwrap()) as usize;
        let mut lue: Value = serde_json::from_slice(&octets[8..8 + longueur]).unwrap();
        lue["m.bias"] = json!({ "dtype": "BF16", "shape": [biais], "data_offsets": [0, 0] });
        let texte = lue.to_string().into_bytes();
        octets.splice(
            ..8 + longueur,
            [&(texte.len() as u64).to_le_bytes()[..], &texte].concat(),
        );
        fs::write(&chemin, octets).unwrap();
        dit(image.path(), &chemin).0
    };
    assert_eq!(entete(20_000), None);
    assert_eq!(entete(3).as_deref(), Some("llm"));
    // Des morceaux aux noms sans suite : leur index les réunit.
    let index = tempfile::tempdir().unwrap();
    let siens = langage(index.path(), [20_000, 128]);
    let noms = ["a.safetensors", "b.safetensors"].map(|nom| index.path().join(nom));
    for (de, vers) in siens.iter().zip(&noms) {
        fs::rename(de, vers).unwrap();
    }
    let carte = json!({ "weight_map": { "zorg": "a.safetensors", "e.2.k": "b.safetensors" } });
    fs::write(index.path().join("m.safetensors.index.json"), carte.to_string()).unwrap();
    assert_eq!(dit(index.path(), &noms[1]).1, Some(2));
}

#[test]
fn ce_qui_ne_se_convertit_pas_dit_pourquoi() {
    let dossier = tempfile::tempdir().unwrap();
    let ici = |nom: &str| dossier.path().join(nom);
    poids(&ici("deja.safetensors"), &KREA, "I8");
    chat(&ici("chat.gguf"));
    poids(
        &ici("llm.safetensors"),
        &[
            ("t", [20_000, 64]),
            ("l.0.q", [64, 64]),
            ("l.1.q", [64, 64]),
            ("l.2.q", [64, 64]),
        ],
        "BF16",
    );
    poids(&ici("autre.safetensors"), &[("x.weight", [64, 64])], "BF16");
    fs::write(ici("casse.safetensors"), b"rien").unwrap();
    gguf(&ici("gguf.gguf"), None, 12);
    let manifestes = manifestes();
    for (nom, genre, pourquoi) in [
        ("deja.safetensors", Some("image"), "déjà en 8\u{a0}bits"),
        ("chat.gguf", Some("llm"), "déjà en 4\u{a0}bits"),
        ("gguf.gguf", Some("llm"), "déjà en 4\u{a0}bits"),
        ("autre.safetensors", None, "rien à convertir dans autre"),
        ("casse.safetensors", None, "ne se lit pas"),
    ] {
        let fiche = fiche(&ici(nom), &manifestes, None).unwrap();
        assert_eq!((fiche.kind.as_deref(), fiche.method), (genre, None), "{nom}");
        let why = fiche.why.unwrap();
        assert!(why.title.contains(pourquoi), "{nom} : {why:?}");
        // Un titre et sa suite : pas de point au premier, une phrase entière dessous.
        assert!(!why.title.ends_with('.') && why.said.ends_with('.'), "{nom} : {why:?}");
    }
    // Un modèle de chat en safetensors se convertit : son convertisseur dira, une fois choisi, s'il le connaît.
    let llm = || fiche(&ici("llm.safetensors"), &manifestes, None).unwrap();
    assert_eq!(llm().method, None, "des poids seuls sont une partie d'un autre modèle");
    fs::write(ici("config.json"), "{\"vocab_size\": 20000}").unwrap();
    fs::write(ici("tokenizer.json"), "{}").unwrap();
    let llm = llm();
    assert_eq!((llm.kind.as_deref(), llm.method), (Some("llm"), Some(Methode::Gguf)));
    // Ni un autre genre de fichier, ni un chemin relatif, ni un fichier absent : un fichier qui est bien là n'est pas dit absent.
    for nom in ["agrandisseur.pth", "poids.bin", "notes.txt", "sans-extension"] {
        fs::write(ici(nom), b"a").unwrap();
    }
    for (chemin, code) in [
        (ici("agrandisseur.pth"), Code::LabFormat),
        (ici("poids.bin"), Code::LabFormat),
        (ici("notes.txt"), Code::LabFormat),
        (ici("sans-extension"), Code::LabFormat),
        (ici("absent.pth"), Code::VersionAbsente),
        (ici("absent.safetensors"), Code::VersionAbsente),
        (PathBuf::from("a.safetensors"), Code::VersionAbsente),
    ] {
        let refus = super::fiche(&chemin, &manifestes, None).unwrap_err();
        assert_eq!(refus.code, code, "{}", chemin.display());
        let nom = chemin.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(
            refus.texte().contains(&nom),
            code == Code::LabFormat,
            "{}",
            refus.texte()
        );
    }
}

#[test]
fn un_original_jamais_vu_se_convertit_et_rien_n_est_dit_de_ce_qu_axolithe_n_en_sait_pas() {
    let dossier = tempfile::tempdir().unwrap();
    let chemin = dossier.path().join("tout-neuf.safetensors");
    etage(&chemin, 6);
    let fiche = fiche(&chemin, &manifestes(), None).unwrap();
    assert_eq!(
        (fiche.name.as_str(), fiche.method, fiche.runs, fiche.kind.as_deref()),
        ("tout-neuf", Some(Methode::Int8), false, None)
    );
    // Ni « il tiendra », ni « il tient déjà », ni une taille conseillée : son poids et ses couches seulement.
    let prevue = prevoir(&fiche, couches(&chemin).as_ref(), Some(48 * GO), None, None, None).unwrap();
    assert!(prevue.bytes < fiche.bytes && prevue.advised.is_none());
    let place = prevue.place.unwrap();
    assert_eq!(
        (place.fits, place.already, place.ram, place.layers),
        (None, false, 0, None)
    );
    assert!(prevue.sizes.iter().all(|taille| taille.place.fits.is_none()));
}

#[test]
fn les_bits_se_disent_en_mots() {
    for (format, mots) in [
        ("BF16", Some("16")),
        ("FP32", Some("32")),
        ("FP8", Some("8")),
        ("W4A8", Some("4")),
        ("GGUF F16", Some("16")),
        ("GGUF Q4", Some("4")),
        ("GGUF IQ3_XXS", Some("3")),
        ("GGUF TQ1", None),
        ("GGUF", None),
        ("MXFP8", Some("8")),
        ("AUTRE", None),
    ] {
        assert_eq!(
            bits_du_format(format).map(en_mots),
            mots.map(|mots| format!("{mots}\u{a0}bits")),
            "{format}"
        );
    }
}

/// Un modèle de `couches` couches : deux grandes matrices et un biais chacune, une entrée, une seconde suite plus légère.
fn etage(chemin: &Path, couches: usize) {
    let mut tenseurs: Vec<(String, [u64; 2])> = vec![("entree.weight".into(), [512, 64])];
    for couche in 0..couches {
        tenseurs.push((format!("model.blocs.{couche}.attn.wq.weight"), [512, 512]));
        tenseurs.push((format!("model.blocs.{couche}.mlp.up.weight"), [1024, 512]));
        tenseurs.push((format!("model.blocs.{couche}.norme.weight"), [1, 512]));
    }
    for couche in 0..3 {
        tenseurs.push((format!("model.texte.{couche}.mlp.up.weight"), [256, 256]));
    }
    let tenseurs: Vec<(&str, [u64; 2])> = tenseurs.iter().map(|(nom, forme)| (nom.as_str(), *forme)).collect();
    poids(chemin, &tenseurs, "BF16");
}

#[test]
fn les_couches_se_trouvent_par_leur_forme_et_se_repartissent_comme_dans_le_moteur() {
    let dossier = tempfile::tempdir().unwrap();
    let chemin = dossier.path().join("jamais-vu.safetensors");
    etage(&chemin, 6);
    let couches = couches(&chemin).unwrap();
    let noms: Vec<(&str, u32)> = couches
        .parts
        .iter()
        .map(|partie| (partie.name.as_str(), partie.bits))
        .collect();
    assert_eq!((couches.count, noms), (6, vec![("attn.wq", 8), ("mlp.up", 8)]));
    assert_eq!(couches.bits, [8.0; 6]);
    assert_eq!(couches.cells, vec![vec![512 * 512 * 2, 1024 * 512 * 2]; 6]);
    assert_eq!(couches.weights, vec![vec![512 * 512, 1024 * 512]; 6]);
    // L'autre suite et l'entrée sont hors des couches ; rien ne se perd.
    assert_eq!(couches.rest.bytes, 512 * 64 * 2 + 3 * 256 * 256 * 2);
    let tout: u64 = convertis(&[&chemin]).unwrap().iter().map(|un| un.apres).sum();
    assert_eq!(couches.rest.converted + couches.converties.iter().sum::<u64>(), tout);
    // Écrites l'une après l'autre, l'entrée avant, l'autre suite après.
    let apres = |couches_: u64| 512 * 64 * 2 + couches_ * couches.converties[0];
    assert_eq!(couches.written, (1..=6).map(apres).collect::<Vec<_>>());
    // L'ordre de `spread` (runner/models/pool.py) : la place lue à l'envers en binaire.
    assert_eq!(couches.order, [0, 4, 2, 1, 5, 3]);
    let une = couches.converties[0];
    assert_eq!(couches.sur_la_carte(couches.rest.converted + 2 * une), 2);
    assert_eq!((couches.sur_la_carte(0), couches.sur_la_carte(tout)), (0, 6));
}

#[test]
fn un_fichier_sans_couches_ou_aux_numeros_sans_suite_n_en_montre_pas() {
    let dossier = tempfile::tempdir().unwrap();
    let chemin = dossier.path().join("plat.safetensors");
    poids(&chemin, &[("a.weight", [512, 512]), ("b.weight", [512, 512])], "BF16");
    assert_eq!(couches(&chemin), None);
    let loin: Vec<(String, [u64; 2])> = [1, 2, 4_000_000_000_usize]
        .iter()
        .map(|numero| (format!("blocs.{numero}.up.weight"), [512, 512]))
        .collect();
    let loin: Vec<(&str, [u64; 2])> = loin.iter().map(|(nom, forme)| (nom.as_str(), *forme)).collect();
    poids(&chemin, &loin, "BF16");
    assert!(couches(&chemin).is_none());
}

/// Un modèle de création de 38 Go qui en fait 20 converti, et prend de 3 à 5 Go à côté de lui.
fn video() -> Fiche {
    Fiche {
        method: Some(Methode::Int8),
        converted_bytes: Some(20 * GO),
        loaded_bytes: Some(20 * GO),
        original: 38 * GO,
        runs: true,
        sert: true,
        travail: Some(Travail {
            grand: 5 * GO,
            petit: 3 * GO,
        }),
        ..Fiche::default()
    }
}

#[test]
fn la_prevision_dit_si_ca_tient_la_part_en_memoire_vive_et_la_taille_qu_il_faut() {
    let fiche = video();
    let sur = |go: u64| prevoir(&fiche, None, Some(go * GO), None, None, None).unwrap();
    // 32 Go : en entier, avec la place d'une création et sa marge.
    let entier = sur(32);
    let place = entier.place.unwrap();
    assert_eq!(
        (place.fits, place.ram, place.already, place.quality),
        (Some(true), 0, false, 3)
    );
    assert_eq!(entier.keep, crate::placement::marge_de_carte((32 * GO) as f64) as u64);
    assert_eq!(
        (entier.bytes, entier.loaded, entier.card),
        (20 * GO, 20 * GO, Some(32 * GO))
    );
    // 12 Go : une part attend en mémoire vive, même qualité.
    let aide = sur(12).place.unwrap();
    let marge = crate::placement::marge_de_carte((12 * GO) as f64) as u64;
    assert_eq!((aide.fits, aide.ram, aide.quality), (Some(true), 13 * GO + marge, 3));
    // 3 Go : le moteur refuserait ; la plus petite carte est dite.
    let petit = sur(3);
    let place = petit.place.unwrap();
    assert_eq!((place.fits, place.quality, petit.advised), (Some(false), 0, Some(4)));
    // 48 Go : l'original y tient déjà ; pas un GGUF, qui ne sert pas tel quel.
    assert!(sur(48).place.unwrap().already);
    let gguf = Fiche {
        sert: false,
        ..fiche.clone()
    };
    assert!(
        !prevoir(&gguf, None, Some(48 * GO), None, None, None)
            .unwrap()
            .place
            .unwrap()
            .already
    );
    // Une famille qui ne dit pas ce qu'elle prend : il tient en entier, ou rien n'est dit de plus.
    let muette = Fiche {
        travail: None,
        ..fiche.clone()
    };
    let sur = |go: u64| prevoir(&muette, None, Some(go * GO), Some(2 * GO), None, None).unwrap();
    assert_eq!(sur(24).place.unwrap().fits, Some(true));
    let ailleurs = sur(12);
    assert_eq!((ailleurs.advised, ailleurs.keep), (None, 2 * GO));
    let place = ailleurs.place.unwrap();
    assert_eq!((place.fits, place.ram, place.layers, place.quality), (None, 0, None, 3));
    // Un fichier qui ne se convertit pas ne prévoit rien.
    assert_eq!(prevoir(&Fiche::default(), None, Some(24 * GO), None, None, None), None);
}

#[test]
fn chaque_taille_de_la_glissiere_est_dite_d_un_coup() {
    let dossier = tempfile::tempdir().unwrap();
    let chemin = dossier.path().join("jamais-vu.safetensors");
    etage(&chemin, 6);
    let couches = couches(&chemin);
    let converti: u64 = convertis(&[&chemin]).unwrap().iter().map(|un| un.apres).sum();
    let fiche = Fiche {
        converted_bytes: Some(converti),
        loaded_bytes: Some(converti),
        converted: Some("faite.safetensors".into()),
        travail: Some(Travail {
            grand: 7 * GO,
            petit: 6 * GO,
        }),
        ..video()
    };
    let sizes = prevoir(&fiche, couches.as_ref(), Some(24 * GO), None, None, None)
        .unwrap()
        .sizes;
    assert_eq!(
        (sizes.first().unwrap().go, sizes.last().unwrap().go, sizes.len()),
        (6, 48, 43)
    );
    let a = |go: u64| -> &Place { &sizes.iter().find(|taille| taille.go == go).unwrap().place };
    // Trop petite, puis avec la mémoire vive (aucune couche gardée), puis en entier.
    assert_eq!((a(6).fits, a(6).layers), (Some(false), None));
    assert_eq!((a(7).ram, a(7).layers), (converti, Some(0)));
    assert_eq!((a(8).ram, a(8).layers), (0, Some(6)));
    assert!(
        sizes
            .iter()
            .all(|taille| taille.place.made.as_deref() == Some("faite.safetensors"))
    );
    assert!(
        sizes
            .windows(2)
            .all(|deux: &[Taille]| deux[0].place.quality <= deux[1].place.quality)
    );
    // Une carte plus grande que la glissière l'allonge jusqu'à elle.
    let grande = prevoir(&fiche, None, Some(96 * GO), None, None, None).unwrap();
    assert_eq!(grande.sizes.last().unwrap().go, 96);
}

#[test]
fn la_prevision_dit_le_temps_et_le_disque() {
    let sur = |vitesse, libre| prevoir(&video(), None, Some(24 * GO), None, vitesse, Some((libre, 0))).unwrap();
    let large = sur(Some(100.0 * 1024.0 * 1024.0), 100 * GO);
    assert_eq!(large.seconds, Some(205));
    let place = large.disk.unwrap();
    assert_eq!((place.needed, place.free, place.enough), (22 * GO, 100 * GO, true));
    // La vitesse pas encore mesurée, et un disque trop plein.
    let plein = sur(None, 21 * GO);
    assert!(plein.seconds.is_none() && !plein.disk.unwrap().enough);
    // Sans carte connue, rien n'est dit de la place ; les tailles le restent.
    let sans = prevoir(&video(), None, None, None, None, None).unwrap();
    assert_eq!(
        (sans.place, sans.card, sans.bytes, sans.sizes.len()),
        (None, None, 20 * GO, 43)
    );
}
