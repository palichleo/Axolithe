//! Le Lab : des fichiers en-tête seul (leur corps creux), et les familles livrées.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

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
    mot(&mut octets, "llama");
    mot(&mut octets, "token_embd.weight");
    octets.extend(1u32.to_le_bytes());
    octets.extend(64u64.to_le_bytes());
    octets.extend(1u32.to_le_bytes());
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
    assert!(fiche.converted_bytes.unwrap() < taille && fiche.converted_bytes == fiche.loaded_bytes);
    assert!(fiche.why.is_none() && fiche.converted.is_none());
}

#[test]
fn ce_qui_ne_se_convertit_pas_dit_pourquoi() {
    let dossier = tempfile::tempdir().unwrap();
    let ici = |nom: &str| dossier.path().join(nom);
    poids(&ici("deja.safetensors"), &KREA, "I8");
    chat(&ici("chat.gguf"));
    poids(
        &ici("llm.safetensors"),
        &[("model.layers.0.self_attn.q_proj.weight", [64, 64])],
        "BF16",
    );
    poids(&ici("autre.safetensors"), &[("x.weight", [64, 64])], "BF16");
    fs::write(ici("casse.safetensors"), b"rien").unwrap();
    let manifestes = manifestes();
    for (nom, genre, pourquoi) in [
        ("deja.safetensors", Some("image"), "déjà en INT8"),
        ("chat.gguf", Some("llm"), "modèles de chat"),
        ("llm.safetensors", Some("llm"), "modèles de chat"),
        ("autre.safetensors", None, "reconnaît"),
        ("casse.safetensors", None, "reconnaît"),
    ] {
        let fiche = fiche(&ici(nom), &manifestes, None).unwrap();
        assert_eq!((fiche.kind.as_deref(), fiche.method), (genre, None), "{nom}");
        assert!(
            fiche.why.as_deref().unwrap().contains(pourquoi),
            "{nom} : {:?}",
            fiche.why
        );
    }
    // Ni un autre genre de fichier, ni un chemin relatif, ni un fichier absent.
    fs::write(ici("notes.txt"), b"a").unwrap();
    for chemin in [
        ici("notes.txt"),
        ici("absent.safetensors"),
        PathBuf::from("a.safetensors"),
    ] {
        assert!(
            super::fiche(&chemin, &manifestes, None).is_err(),
            "{}",
            chemin.display()
        );
    }
}

#[test]
fn la_prevision_dit_si_ca_tient_la_taille_qu_il_faut_le_temps_et_le_disque() {
    let fiche = Fiche {
        method: Some(Methode::Int8),
        converted_bytes: Some(20 * GO),
        loaded_bytes: Some(20 * GO),
        ..Fiche::default()
    };
    let disque = |libre| Some((libre, 0));
    // Une carte de 24 Go : il y tient, la place gardée par défaut.
    let tient = prevoir(
        &fiche,
        Some(24 * GO),
        None,
        Some(100.0 * 1024.0 * 1024.0),
        disque(100 * GO),
    );
    assert_eq!((tient.fits, tient.advised), (Some(true), None));
    assert_eq!(tient.keep, crate::placement::marge_de_carte((24 * GO) as f64) as u64);
    assert_eq!(
        (tient.bytes, tient.loaded, tient.card),
        (Some(20 * GO), Some(20 * GO), Some(24 * GO))
    );
    assert_eq!(tient.seconds, Some(205));
    let place = tient.disk.unwrap();
    assert_eq!((place.needed, place.free, place.enough), (22 * GO, 100 * GO, true));
    // 12 Go : trop petit, la taille conseillée dite en Go de carte ; la vitesse pas encore mesurée.
    let petit = prevoir(&fiche, Some(12 * GO), Some(2 * GO), None, disque(21 * GO));
    assert_eq!((petit.fits, petit.advised, petit.keep), (Some(false), Some(22), 2 * GO));
    assert_eq!(petit.seconds, None);
    assert!(!petit.disk.unwrap().enough);
    // Sans carte connue, rien n'est dit de la place.
    let sans = prevoir(&fiche, None, None, None, None);
    assert_eq!((sans.fits, sans.card, sans.bytes), (None, None, Some(20 * GO)));
}
