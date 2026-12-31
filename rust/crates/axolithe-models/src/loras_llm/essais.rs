//! Des modèles et des LoRA inventés : trois architectures, dense, à experts et à table des mots corrigée.

use std::path::{Path, PathBuf};

use axolithe_core::Code;
use serde_json::json;

use super::*;
use crate::gguf::lecteur::fabrique::{Paire, Tenseur, gguf, paire_texte, u32, u64};
use crate::reglages::Options;

/// Un GGUF avec ces tenseurs, en 32 bits, et leurs poids (des zéros).
pub(super) fn fichier(paires: &[Paire], tenseurs: &[(&str, &[u64])]) -> Vec<u8> {
    let mut position = 0;
    let decrits: Vec<Tenseur> = tenseurs
        .iter()
        .map(|(nom, forme)| {
            let ici = position;
            position += (forme.iter().product::<u64>() * 4).div_ceil(32) * 32;
            ((*nom).to_string(), forme.to_vec(), 0, ici)
        })
        .collect();
    let mut octets = gguf(3, paires, &decrits);
    let donnees = (octets.len() as u64).div_ceil(32) * 32;
    octets.resize((donnees + position) as usize, 0);
    octets
}

fn modele(architecture: &str, tenseurs: &[(&str, &[u64])]) -> Vec<u8> {
    fichier(&[paire_texte("general.architecture", architecture)], tenseurs)
}

fn lora(architecture: &str, tenseurs: &[(&str, &[u64])]) -> Vec<u8> {
    let paires = [
        paire_texte("general.architecture", architecture),
        paire_texte("general.type", "adapter"),
        paire_texte("adapter.type", "lora"),
    ];
    fichier(&paires, tenseurs)
}

/// Les noms et les dimensions de tenseurs inventés.
type Tenseurs = &'static [(&'static str, &'static [u64])];

/// Dense, à experts (4 par couche), et la table des mots (100 mots) corrigée aussi ; largeur 16.
const MODELES: [(&str, Tenseurs); 3] = [
    (
        "llama",
        &[("blk.0.attn_q.weight", &[16, 16]), ("output.weight", &[16, 100])],
    ),
    ("qwen35moe", &[("blk.0.ffn_up_exps.weight", &[16, 32, 4])]),
    ("muse", &[("token_embd.weight", &[16, 100])]),
];

/// Un bon LoRA de rang 2 pour chacun, et les tenseurs qu'il corrige.
const BONS: [Tenseurs; 3] = [
    &[
        ("blk.0.attn_q.weight.lora_a", &[16, 2]),
        ("blk.0.attn_q.weight.lora_b", &[2, 16]),
        ("output.weight.lora_a", &[16, 2]),
        ("output.weight.lora_b", &[2, 100]),
        ("blk.0.attn_norm.weight", &[16]),
    ],
    &[
        ("blk.0.ffn_up_exps.weight.lora_a", &[16, 2, 4]),
        ("blk.0.ffn_up_exps.weight.lora_b", &[2, 32, 4]),
    ],
    &[
        ("token_embd.weight.lora_a", &[2, 100]),
        ("token_embd.weight.lora_b", &[2, 16]),
    ],
];

pub(super) fn poser(dossier: &Path, nom: &str, octets: &[u8]) -> PathBuf {
    let chemin = dossier.join(nom);
    std::fs::write(&chemin, octets).unwrap();
    chemin
}

#[test]
fn un_lora_va_au_modele_dont_il_corrige_des_tenseurs_aux_bonnes_tailles() {
    let dossier = tempfile::tempdir().unwrap();
    for (rang, ((architecture, tenseurs), bon)) in MODELES.iter().zip(BONS).enumerate() {
        let base = poser(dossier.path(), &format!("{rang}.gguf"), &modele(architecture, tenseurs));
        let bon = poser(dossier.path(), &format!("{rang}-lora.gguf"), &lora(architecture, bon));
        let ajouts = Base::lire(&base).unwrap().accepte(&bon).unwrap();
        let corriges: Vec<&str> = ajouts.keys().map(String::as_str).collect();
        let attendus: Vec<&str> = tenseurs.iter().map(|(nom, _)| *nom).collect();
        assert_eq!(corriges, attendus, "{architecture}");
        // Ses deux moitiés, en 32 bits, chacune arrondie à 32 octets.
        if *architecture == "qwen35moe" {
            assert_eq!(ajouts["blk.0.ffn_up_exps.weight"], 16 * 2 * 4 * 4 + 2 * 32 * 4 * 4);
        }
    }
}

#[test]
fn un_lora_qui_ne_va_pas_dit_pourquoi_et_nomme_la_partie_en_cause() {
    let dossier = tempfile::tempdir().unwrap();
    let (architecture, tenseurs) = MODELES[1];
    let base = poser(dossier.path(), "m.gguf", &modele(architecture, tenseurs));
    let experts = |a: &[u64], b: &[u64]| {
        lora(
            architecture,
            &[
                ("blk.0.ffn_up_exps.weight.lora_a", a),
                ("blk.0.ffn_up_exps.weight.lora_b", b),
            ],
        )
    };
    let bon = experts(&[16, 2, 4], &[2, 32, 4]);
    let paire = |cible: &str| {
        let (a, b) = (format!("{cible}.lora_a"), format!("{cible}.lora_b"));
        lora(architecture, &[(&a, &[16, 2]), (&b, &[2, 16])])
    };
    // Un aLoRA : ses mots d'appel, une liste de numéros, dans son en-tête.
    let alora = {
        let mots = [u32(4), u64(2), u32(7), u32(9)].concat();
        let paires = [
            paire_texte("general.architecture", architecture),
            paire_texte("general.type", "adapter"),
            paire_texte("adapter.type", "lora"),
            ("adapter.alora.invocation_tokens".to_string(), 9, mots),
        ];
        fichier(
            &paires,
            &[
                ("blk.0.ffn_up_exps.weight.lora_a", &[16, 2, 4]),
                ("blk.0.ffn_up_exps.weight.lora_b", &[2, 32, 4]),
            ],
        )
    };
    let cas: [(&str, Vec<u8>, Code, Option<&str>); 12] = [
        ("alora", alora, Code::LlmLoraAlora, None),
        (
            "absent",
            paire("blk.9.attn_q.weight"),
            Code::LlmLoraTenseurAbsent,
            Some("blk.9.attn_q.weight"),
        ),
        (
            "entree",
            experts(&[8, 2, 4], &[2, 32, 4]),
            Code::LlmLoraTaille,
            Some("blk.0.ffn_up_exps.weight"),
        ),
        (
            "rang",
            experts(&[16, 2, 4], &[3, 32, 4]),
            Code::LlmLoraTaille,
            Some("blk.0.ffn_up_exps.weight"),
        ),
        (
            "experts",
            experts(&[16, 2, 2], &[2, 32, 2]),
            Code::LlmLoraTaille,
            Some("blk.0.ffn_up_exps.weight"),
        ),
        ("autre", lora("llama", BONS[0]), Code::LlmLoraAutreModele, None),
        ("vide", lora(architecture, &[]), Code::LlmLoraVide, None),
        (
            "seul",
            lora(architecture, &[("blk.0.ffn_up_exps.weight.lora_a", &[16, 2, 4])]),
            Code::LlmLoraIncomplet,
            Some("blk.0.ffn_up_exps.weight"),
        ),
        (
            "suite",
            lora(architecture, &[("blk.0.attn_q.dora", &[16])]),
            Code::LlmLoraIncomplet,
            Some("blk.0.attn_q.dora"),
        ),
        ("modele", modele(architecture, tenseurs), Code::LlmLoraAttendu, None),
        ("autre-chose", b"rien d'un GGUF".to_vec(), Code::LlmLoraAttendu, None),
        ("coupe", bon[..bon.len() - 32].to_vec(), Code::LlmLoraAbime, None),
    ];
    let base = Base::lire(&base).unwrap();
    assert!(base.accepte(&poser(dossier.path(), "bon.gguf", &bon)).is_ok());
    for (nom, octets, code, tenseur) in cas {
        let refus = base
            .accepte(&poser(dossier.path(), &format!("{nom}.gguf"), &octets))
            .unwrap_err();
        assert_eq!(refus.code, code, "{nom}");
        if let Some(tenseur) = tenseur {
            assert!(refus.texte().contains(tenseur), "{nom} : {}", refus.texte());
        }
    }
    let parti = base.accepte(&dossier.path().join("parti.gguf")).unwrap_err();
    assert_eq!(parti.code, Code::LlmLoraAbsent);
}

/// Une ligne des réglages : sa force de 0 à 2, 1 au départ, son interrupteur ; un fichier n'y est qu'une fois.
#[test]
fn les_lora_d_un_llm_se_gardent_avec_leur_force() {
    let lire = |loras: serde_json::Value| {
        let objet = json!({ "loras": loras });
        Options::recevoir(objet.as_object().unwrap(), Options::default())
    };
    let lues = lire(json!([
        { "path": "\"C:\\m\\un, deux.gguf\"" },
        { "path": "/m/b.gguf", "strength": 0.455, "on": false },
        { "path": "/m/b.gguf", "strength": 2 },
    ]))
    .unwrap();
    assert_eq!(
        json!(lues),
        json!({ "loras": [
            { "path": "C:\\m\\un, deux.gguf", "strength": 1.0, "on": true },
            { "path": "/m/b.gguf", "strength": 0.46, "on": false },
        ] })
    );
    let forces: Vec<f64> = lues.loras.0.iter().map(Lora::force).collect();
    assert_eq!(forces, [1.0, 0.0]);
    assert_eq!(Options::relire(json!(lues).as_object().unwrap()), lues);
    // Absents, ils restent ; une liste vide les retire.
    let rien = json!({});
    assert_eq!(
        Options::recevoir(rien.as_object().unwrap(), lues.clone()),
        Ok(lues.clone())
    );
    let vide = json!({ "loras": [] });
    let retires = Options::recevoir(vide.as_object().unwrap(), lues).unwrap();
    assert_eq!(json!(retires), json!({}));
    for refus in [
        json!([{ "path": "relatif.gguf" }]),
        json!([{ "path": "/m/a.gguf", "strength": 2.01 }]),
        json!([{ "path": "/m/a.gguf", "strength": -0.1 }]),
        json!("/m/a.gguf"),
    ] {
        assert_eq!(lire(refus.clone()), Err("loras"), "{refus}");
    }
}

/// Ce qu'on propose : les LoRA à côté du modèle et ceux des dossiers `loras`, sous-dossiers compris ; ni les modèles, ni ceux
/// d'un sous-dossier du dossier du modèle.
#[test]
fn les_lora_des_dossiers_se_trouvent_a_leur_en_tete() {
    let dossier = tempfile::tempdir().unwrap();
    let (architecture, tenseurs) = MODELES[0];
    let poser_dans = |sous: &str, nom: &str, octets: &[u8]| {
        std::fs::create_dir_all(dossier.path().join(sous)).unwrap();
        poser(&dossier.path().join(sous), nom, octets)
    };
    let base = poser_dans("modele", "m.gguf", &modele(architecture, tenseurs));
    let a_cote = poser_dans("modele", "a-cote.gguf", &lora(architecture, BONS[0]));
    poser_dans("modele/plus", "plus-loin.gguf", &lora(architecture, BONS[0]));
    let range = poser_dans("loras/style", "range.gguf", &lora("autre", BONS[0]));
    poser_dans("loras", "un-modele.gguf", &modele(architecture, tenseurs));
    poser_dans("loras", "notes.txt", b"rien");
    let trouves = trouver(
        &base,
        &[dossier.path().join("loras"), dossier.path().join("absent")],
        &Atelier::new(&dossier.path().join("donnees")),
    );
    assert_eq!(trouves, [range, a_cote]);
}
