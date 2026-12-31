//! Des LoRA inventés, tels que leurs auteurs les publient, pour un modèle dense, un à experts, et un dont la table des mots est
//! corrigée ; et le GGUF qu'on en prépare, écrit ici comme le convertisseur l'écrirait.

use std::path::{Path, PathBuf};

use axolithe_core::disque::Place;
use serde_json::json;

use super::super::description::{Page, Rangements, descriptions};
use super::super::essais::{fichier, poser};
use super::super::{Atelier, Chantier, trouver};
use super::*;
use crate::gguf::lecteur::fabrique::{Paire, paire_texte, u32};

/// Un nom de tenseur, et sa forme telle que PyTorch la dit.
type Tenseurs<'a> = &'a [(&'a str, &'a [u64])];

/// Un LoRA : son nom, ses tenseurs, ses réglages ; pourquoi il est refusé (rien : il est bon), et ce que la raison nomme.
type Cas<'a> = (&'a str, Vec<(&'a str, &'a [u64])>, Value, Option<Code>, &'a str);

fn safetensors(tenseurs: Tenseurs) -> Vec<u8> {
    let (mut entete, mut place) = (Map::new(), 0);
    for (nom, forme) in tenseurs {
        let fin = place + forme.iter().product::<u64>() * 2;
        let dit = json!({ "dtype": "BF16", "shape": forme, "data_offsets": [place, fin] });
        entete.insert((*nom).to_string(), dit);
        place = fin;
    }
    let texte = Value::Object(entete).to_string();
    let mut octets = [&(texte.len() as u64).to_le_bytes()[..], texte.as_bytes()].concat();
    octets.resize(octets.len() + place as usize, 1);
    octets
}

/// Un LoRA publié dans un dossier à son nom.
fn publier(dans: &Path, nom: &str, tenseurs: Tenseurs, reglages: Value) -> Livre {
    let dossier = dans.join(nom);
    fs::create_dir_all(&dossier).unwrap();
    let mut siens = json!({ "peft_type": "LORA", "r": 2, "lora_alpha": 4, "bias": "none", "modules_to_save": null,
        "use_dora": false, "init_lora_weights": true, "base_model_name_or_path": "quelqu-un/Petit-1B" });
    siens
        .as_object_mut()
        .unwrap()
        .extend(reglages.as_object().unwrap().clone());
    poser(&dossier, REGLAGES, siens.to_string().as_bytes());
    poser(&dossier, POIDS, &safetensors(tenseurs));
    Livre::de(&dossier.join(REGLAGES)).unwrap()
}

const Q_A: &str = "base_model.model.model.layers.0.self_attn.q_proj.lora_A.weight";
const Q_B: &str = "base_model.model.model.layers.0.self_attn.q_proj.lora_B.weight";
const DENSE: Tenseurs = &[(Q_A, &[2, 16]), (Q_B, &[16, 2])];
const EXPERT: Tenseurs = &[
    (
        "base_model.model.model.layers.0.mlp.experts.1.up_proj.lora_A.weight",
        &[2, 16],
    ),
    (
        "base_model.model.model.layers.0.mlp.experts.1.up_proj.lora_B.weight",
        &[8, 2],
    ),
];
const TABLE: Tenseurs = &[
    ("base_model.model.model.embed_tokens.lora_embedding_A", &[2, 100]),
    ("base_model.model.model.embed_tokens.lora_embedding_B", &[16, 2]),
    ("base_model.model.model.embed_tokens.base_layer.weight", &[100, 16]),
];

fn nombre(cle: &str, valeur: u32) -> Paire {
    (cle.to_string(), 4, u32(valeur))
}

fn modele(dans: &Path, architecture: &str, largeur: u32) -> PathBuf {
    fs::create_dir_all(dans).unwrap();
    let paires = [
        paire_texte("general.architecture", architecture),
        nombre(&format!("{architecture}.embedding_length"), largeur),
        nombre(&format!("{architecture}.block_count"), 1),
    ];
    let cote = u64::from(largeur);
    let tenseurs: [(&str, &[u64]); 1] = [("blk.0.attn_q.weight", &[cote, cote])];
    poser(
        dans,
        &format!("{architecture}-{largeur}.gguf"),
        &fichier(&paires, &tenseurs),
    )
}

/// Ce que le convertisseur écrit dans un chantier.
fn ecrire(chantier: &Chantier, architecture: &str, cote: u64) {
    let paires = [
        paire_texte("general.architecture", architecture),
        paire_texte("general.type", "adapter"),
        paire_texte("adapter.type", "lora"),
        paire_texte(origine::ORIGINAL, &chantier.preuve),
        paire_texte(SOURCE, &chantier.source),
    ];
    let tenseurs: [(&str, &[u64]); 2] = [
        ("blk.0.attn_q.weight.lora_a", &[cote, 2]),
        ("blk.0.attn_q.weight.lora_b", &[2, cote]),
    ];
    fs::write(&chantier.passage, fichier(&paires, &tenseurs)).unwrap();
}

fn large(_: &Path) -> std::io::Result<Place> {
    Ok(Place {
        libre: 1 << 40,
        totale: 1 << 40,
    })
}

#[test]
fn un_lora_publie_se_reconnait_a_ses_fichiers_et_porte_le_nom_de_son_dossier() {
    let ici = tempfile::tempdir().unwrap();
    for (nom, tenseurs, octets) in [
        ("Ton poli", DENSE, 2 * (2 * 16) * 4),
        ("expert", EXPERT, (2 * 16 + 8 * 2) * 4),
        ("mots", TABLE, (2 * 100 + 16 * 2) * 4),
    ] {
        let livre = publier(ici.path(), nom, tenseurs, json!({}));
        assert_eq!(livre.nom, nom);
        assert_eq!(Livre::de(&livre.poids), Some(livre.clone()));
        assert_eq!(livre.lire().unwrap().octets, octets, "{nom}");
    }
    let nomme = Livre::de(&ici.path().join("style-v2.safetensors")).unwrap();
    assert_eq!(nomme.nom, "style-v2");
    assert_eq!(Livre::de(&ici.path().join("un.gguf")), None);
}

#[test]
fn ce_que_llama_cpp_n_applique_pas_se_refuse_avec_sa_raison() {
    let ici = tempfile::tempdir().unwrap();
    let avec = |de_plus: &'static str, forme: &'static [u64]| [DENSE, &[(de_plus, forme)]].concat();
    let rien = || json!({});
    let cas: [Cas; 17] = [
        (
            "dora",
            DENSE.to_vec(),
            json!({ "use_dora": true }),
            Some(Code::LlmLoraGenre),
            "DoRA",
        ),
        (
            "dora-aux-noms",
            avec(
                "base_model.model.model.layers.0.self_attn.q_proj.lora_magnitude_vector",
                &[16],
            ),
            rien(),
            Some(Code::LlmLoraGenre),
            "DoRA",
        ),
        (
            "ia3",
            DENSE.to_vec(),
            json!({ "peft_type": "IA3" }),
            Some(Code::LlmLoraGenre),
            "IA3",
        ),
        (
            "loha",
            DENSE.to_vec(),
            json!({ "peft_type": "LOHA" }),
            Some(Code::LlmLoraGenre),
            "LOHA",
        ),
        (
            "pissa",
            DENSE.to_vec(),
            json!({ "init_lora_weights": "pissa_niter_16" }),
            Some(Code::LlmLoraGenre),
            "pissa",
        ),
        (
            "alora",
            DENSE.to_vec(),
            json!({ "alora_invocation_tokens": [7, 9] }),
            Some(Code::LlmLoraAlora),
            "aLoRA",
        ),
        (
            "biais",
            DENSE.to_vec(),
            json!({ "bias": "lora_only" }),
            Some(Code::LlmLoraRemplace),
            "bias",
        ),
        (
            "biais-aux-noms",
            avec("base_model.model.model.layers.0.self_attn.q_proj.lora_B.bias", &[16]),
            rien(),
            Some(Code::LlmLoraRemplace),
            "lora_B.bias",
        ),
        (
            "entier",
            DENSE.to_vec(),
            json!({ "modules_to_save": ["lm_head"] }),
            Some(Code::LlmLoraRemplace),
            "lm_head",
        ),
        (
            "entier-aux-noms",
            avec("base_model.model.lm_head.weight", &[100, 16]),
            rien(),
            Some(Code::LlmLoraRemplace),
            "lm_head",
        ),
        (
            "couches",
            DENSE.to_vec(),
            json!({ "layer_replication": [[0, 4], [2, 5]] }),
            Some(Code::LlmLoraRemplace),
            "layer_replication",
        ),
        (
            "seul",
            vec![(Q_A, &[2, 16])],
            rien(),
            Some(Code::LlmLoraIncomplet),
            "q_proj",
        ),
        (
            "rangs",
            vec![(Q_A, &[2, 16]), (Q_B, &[16, 3])],
            rien(),
            Some(Code::LlmLoraIncomplet),
            "q_proj",
        ),
        (
            "vide",
            vec![("base_model.model.model.norm.weight", &[16])],
            rien(),
            Some(Code::LlmLoraVide),
            "vide",
        ),
        // Rien de ce qui est éteint, absent ou sans effet n'empêche.
        (
            "bon",
            DENSE.to_vec(),
            json!({ "init_lora_weights": "gaussian", "use_rslora": true, "alpha_pattern": { "q_proj": 8 } }),
            None,
            "",
        ),
        (
            "bon-aussi",
            avec("base_model.model.model.norm.weight", &[16]),
            json!({ "layer_replication": null, "trainable_token_indices": [] }),
            None,
            "",
        ),
        (
            "bon-encore",
            vec![
                (
                    "base_model.model.model.layers.0.self_attn.q_proj.lora_A.default.weight",
                    &[2, 16],
                ),
                (
                    "base_model.model.model.layers.0.self_attn.q_proj.lora_B.default.weight",
                    &[16, 2],
                ),
            ],
            rien(),
            None,
            "",
        ),
    ];
    for (nom, tenseurs, reglages, code, dit) in cas {
        let lu = publier(ici.path(), nom, &tenseurs, reglages).lire();
        let Some(code) = code else {
            assert!(lu.is_ok(), "{nom} : {}", lu.unwrap_err().texte());
            continue;
        };
        let refus = lu.unwrap_err();
        assert_eq!(refus.code, code, "{nom}");
        assert!(
            refus.texte().contains(dit) && refus.texte().contains(nom),
            "{}",
            refus.texte()
        );
    }
}

#[test]
fn un_lora_a_qui_il_manque_un_fichier_dit_lequel() {
    let ici = tempfile::tempdir().unwrap();
    let livre = publier(ici.path(), "dense", DENSE, json!({}));
    let dit = |livre: &Livre| {
        let refus = livre.lire().unwrap_err();
        (refus.code, refus.texte())
    };
    let entier = fs::read(&livre.poids).unwrap();
    fs::write(&livre.poids, &entier[..entier.len() - 8]).unwrap();
    assert_eq!(dit(&livre).0, Code::LlmLoraAbime);
    fs::remove_file(&livre.poids).unwrap();
    let (code, texte) = dit(&livre);
    assert!(code == Code::LlmLoraSansFichier && texte.contains(POIDS), "{texte}");
    fs::write(livre.poids.with_file_name(ANCIENS_POIDS), b"PK").unwrap();
    assert_eq!(dit(&Livre::de(&livre.reglages()).unwrap()).0, Code::LlmLoraAncien);
    fs::write(&livre.poids, entier).unwrap();
    fs::remove_file(livre.reglages()).unwrap();
    let (code, texte) = dit(&livre);
    assert!(code == Code::LlmLoraSansFichier && texte.contains(REGLAGES), "{texte}");
}

#[test]
fn prepare_une_fois_il_sert_tant_que_l_original_ne_change_pas() {
    let ici = tempfile::tempdir().unwrap();
    let atelier = Atelier::new(&ici.path().join("donnees"));
    let choisi = modele(&ici.path().join("modeles"), "muse", 16);
    let base = Base::lire(&choisi).unwrap();
    // Posé dans le dossier du modèle, avec un GGUF de l'auteur qui porte déjà son nom.
    let livre = publier(&ici.path().join("modeles"), "Ton poli", DENSE, json!({}));
    let de_l_auteur = poser(livre.dossier(), "Ton poli.gguf", b"GGUF autre chose");
    let vus = || trouver(&choisi, &[], &atelier);
    assert_eq!(vus(), [livre.poids.as_path()]);

    let octets = livre.lire().unwrap().octets;
    let preparer = || {
        let chantier = atelier.commencer(&livre, octets, &large).unwrap();
        ecrire(&chantier, "muse", 16);
        chantier.finir(&base).unwrap()
    };
    let pret = preparer();
    assert_eq!(pret, livre.dossier().join("Ton poli-2.gguf"));
    assert_eq!(livre.pret(&atelier.secours), Some(pret.clone()));
    assert_eq!(vus(), [pret.as_path()]);
    assert_eq!(Livre::d_ou_vient(&pret), Some(livre.clone()));
    assert_eq!(fs::read(de_l_auteur).unwrap(), b"GGUF autre chose");

    // Sa force changée dans ses réglages : ce n'est plus le même. Refait, il prend la même place.
    let texte = fs::read_to_string(livre.reglages()).unwrap();
    fs::write(livre.reglages(), texte.replace("\"lora_alpha\":4", "\"lora_alpha\":32")).unwrap();
    assert!(!livre.est_a_jour(&pret));
    assert_eq!(vus(), [livre.poids.as_path()]);
    assert_eq!(preparer(), pret);
    assert!(livre.est_a_jour(&pret));

    // L'original parti, le GGUF sert encore, comme n'importe quel autre.
    fs::remove_file(&livre.poids).unwrap();
    fs::remove_file(livre.reglages()).unwrap();
    assert_eq!(Livre::d_ou_vient(&pret), None);
    assert!(base.accepte(&pret).is_ok());
}

#[test]
fn arrete_ou_rate_il_ne_laisse_rien_qui_passe_pour_bon() {
    let ici = tempfile::tempdir().unwrap();
    let atelier = Atelier::new(&ici.path().join("donnees"));
    let base = Base::lire(&modele(&ici.path().join("modeles"), "muse", 16)).unwrap();
    let livre = publier(ici.path(), "dense", DENSE, json!({}));
    let octets = livre.lire().unwrap().octets;
    let dedans = || {
        let mut noms: Vec<String> = fs::read_dir(livre.dossier())
            .unwrap()
            .map(|entree| entree.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        noms.sort();
        noms
    };
    let avant = dedans();
    // Arrêté au milieu.
    let chantier = atelier.commencer(&livre, octets, &large).unwrap();
    fs::write(&chantier.passage, b"GGUF").unwrap();
    assert!(chantier.ecrit() == 4 && livre.pret(&atelier.secours).is_none());
    drop(chantier);
    assert_eq!(dedans(), avant);
    // Fini, mais pas pour ce modèle : dit à son nom, pas à celui du fichier de passage.
    let chantier = atelier.commencer(&livre, octets, &large).unwrap();
    ecrire(&chantier, "muse", 8);
    let refus = chantier.finir(&base).unwrap_err();
    assert_eq!(refus.code, Code::LlmLoraTaille);
    assert!(refus.texte().starts_with("« dense »"), "{}", refus.texte());
    assert_eq!(dedans(), avant);
    // Axolithe coupé net : le lancement suivant efface ce qui restait.
    let chantier = atelier.commencer(&livre, octets, &large).unwrap();
    ecrire(&chantier, "muse", 16);
    std::mem::forget(chantier);
    assert_eq!(dedans().len(), avant.len() + 1);
    assert!(livre.pret(&atelier.secours).is_none());
    atelier.nettoyer();
    assert_eq!(dedans(), avant);
    // Pas la place : rien n'est commencé.
    let serre = move |_: &Path| {
        Ok(Place {
            libre: octets,
            totale: octets,
        })
    };
    let refus = atelier.commencer(&livre, octets, &serre).unwrap_err();
    assert_eq!(refus.code, Code::ConversionPlace);
    assert_eq!(dedans(), avant);
}

/// Un dossier qui ne s'écrit pas : il se range chez Axolithe, et se retrouve là.
#[cfg(unix)]
#[test]
fn d_un_dossier_qui_ne_s_ecrit_pas_il_se_range_chez_axolithe() {
    use std::os::unix::fs::PermissionsExt;
    let ici = tempfile::tempdir().unwrap();
    let atelier = Atelier::new(&ici.path().join("donnees"));
    let base = Base::lire(&modele(&ici.path().join("modeles"), "muse", 16)).unwrap();
    let livre = publier(ici.path(), "dense", DENSE, json!({}));
    let droits = |mode| fs::set_permissions(livre.dossier(), fs::Permissions::from_mode(mode)).unwrap();
    droits(0o555);
    // (L'administrateur écrit partout : rien à essayer.)
    if fs::write(livre.dossier().join("essai"), b"").is_ok() {
        return droits(0o755);
    }
    let chantier = atelier.commencer(&livre, 256, &large).unwrap();
    ecrire(&chantier, "muse", 16);
    let pret = chantier.finir(&base).unwrap();
    droits(0o755);
    assert!(pret.starts_with(&atelier.secours) && pret.ends_with("dense.gguf"));
    assert_eq!(livre.pret(&atelier.secours), Some(pret.clone()));
    assert_eq!(Livre::d_ou_vient(&pret), Some(livre));
}

#[test]
fn la_description_se_cherche_dans_l_ordre_et_sans_deviner() {
    let ici = tempfile::tempdir().unwrap();
    let atelier = Atelier::new(&ici.path().join("donnees"));
    let choisi = modele(&ici.path().join("choisi"), "muse", 16);
    let base = Base::lire(&choisi).unwrap();
    let decrire = |ou: &Path, largeur: u32| {
        fs::create_dir_all(ou).unwrap();
        // (Le nom de ce réglage est propre à chaque famille.)
        let dite = json!({ "architectures": ["X"], "text_config": { "n_embd": largeur } });
        poser(ou, "config.json", dite.to_string().as_bytes());
    };
    let livre = publier(ici.path(), "dense", DENSE, json!({}));
    let lu = livre.lire().unwrap();
    let dossiers = [ici.path().join("tous")];
    let ranges = Rangements {
        seuls: vec![ici.path().join("choisi")],
        entiers: dossiers.to_vec(),
    };
    let vues = |lu: &Lu| descriptions((&livre, lu), &base, &ranges, &atelier);
    assert_eq!(vues(&lu), Default::default());
    decrire(&dossiers[0].join("a/large"), 32);
    decrire(&dossiers[0].join("b/bon"), 16);
    // (Sous le dossier du modèle : pas lu.)
    decrire(&ici.path().join("choisi/plus/loin"), 16);
    decrire(&ici.path().join("choisi"), 16);
    let trouvees = vues(&lu);
    assert_eq!(trouvees.autres, [ici.path().join("choisi"), dossiers[0].join("b/bon")]);
    assert!(trouvees.siennes.is_empty());
    // Celle prise sur sa page, puis celle posée à côté de lui, passent devant.
    let page = Page::de(&lu).unwrap();
    assert_eq!((&*page.depot, &*page.revision), ("quelqu-un/Petit-1B", "main"));
    decrire(&page.dossier(&atelier), 16);
    decrire(livre.dossier(), 32);
    assert_eq!(
        vues(&lu).siennes,
        [livre.dossier().to_path_buf(), page.dossier(&atelier)]
    );
    // Le modèle de qui l'a fait, dans un dossier à lui : rien à télécharger.
    for chez_lui in [
        "/workspace/sortie/fusion",
        "C:\\modeles\\petit",
        "../ailleurs",
        "petit",
        "a/b/c",
        "a/..",
        "a/b?c",
    ] {
        let livre = publier(
            ici.path(),
            "local",
            DENSE,
            json!({ "base_model_name_or_path": chez_lui }),
        );
        assert_eq!(Page::de(&livre.lire().unwrap()), None, "{chez_lui}");
    }
    let ici_meme = ici.path().join("tous/a/large");
    let livre = publier(
        ici.path(),
        "chemin",
        DENSE,
        json!({ "base_model_name_or_path": ici_meme }),
    );
    let lu = livre.lire().unwrap();
    assert_eq!(
        descriptions((&livre, &lu), &base, &Rangements::default(), &atelier).siennes,
        [ici_meme]
    );
}

#[test]
fn un_lora_sans_une_matrice_a_la_largeur_du_modele_est_fait_pour_un_autre() {
    let ici = tempfile::tempdir().unwrap();
    let livre = publier(ici.path(), "dense", DENSE, json!({}));
    let lu = livre.lire().unwrap();
    let base = |largeur| Base::lire(&modele(ici.path(), "muse", largeur)).unwrap();
    assert!(livre.convient(&lu, &base(16)).is_ok());
    let refus = livre.convient(&lu, &base(32)).unwrap_err();
    assert_eq!(refus.code, Code::LlmLoraAutreModele);
    assert!(refus.texte().contains("Petit-1B"), "{}", refus.texte());
}
