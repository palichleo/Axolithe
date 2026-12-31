//! Les LoRA du modèle de chat : chargés avec lui, réglés sans le rouvrir, et ce qu'il a lu avec eux ne revient pas sans eux.

use axolithe_engines::llama::retenues::Retenues;
use axolithe_models::loras_llm::{Force, Lora, Loras};

use super::*;

pub fn essais() -> Vec<(&'static str, Futur)> {
    vec![
        ("les_lora_partent_avec_le_modele_et_se_reglent_sans_le_rouvrir", || {
            les_lora_partent_avec_le_modele_et_se_reglent_sans_le_rouvrir().boxed()
        }),
        ("ce_qui_est_lu_avec_un_lora_ne_revient_pas_sans_lui", || {
            ce_qui_est_lu_avec_un_lora_ne_revient_pas_sans_lui().boxed()
        }),
        ("un_moteur_qui_refuse_les_lora_ne_repond_pas_sans_eux", || {
            un_moteur_qui_refuse_les_lora_ne_repond_pas_sans_eux().boxed()
        }),
        ("le_poids_des_lora_compte_dans_le_choix_des_cartes", || {
            le_poids_des_lora_compte_dans_le_choix_des_cartes().boxed()
        }),
    ]
}

/// Un GGUF de ces textes, ces nombres et ces tenseurs en 32 bits, avec la place de leurs poids (des zéros).
fn fichier(
    lieu: &Lieu,
    nom: &str,
    textes: &[(&str, &str)],
    nombres: &[(&str, u32)],
    tenseurs: &[(&str, &[u64])],
) -> String {
    fn mots(valeur: &str) -> Vec<u8> {
        [&(valeur.len() as u64).to_le_bytes()[..], valeur.as_bytes()].concat()
    }
    let paires = (textes.len() + nombres.len()) as u64;
    let mut octets = [
        &b"GGUF\x03\0\0\0"[..],
        &(tenseurs.len() as u64).to_le_bytes(),
        &paires.to_le_bytes(),
    ]
    .concat();
    for (cle, valeur) in textes {
        octets.extend([mots(cle), 8u32.to_le_bytes().to_vec(), mots(valeur)].concat());
    }
    for (cle, valeur) in nombres {
        octets.extend([mots(cle), 4u32.to_le_bytes().to_vec(), valeur.to_le_bytes().to_vec()].concat());
    }
    let mut position = 0u64;
    for (tenseur, forme) in tenseurs {
        octets.extend(mots(tenseur));
        octets.extend((forme.len() as u32).to_le_bytes());
        octets.extend(forme.iter().flat_map(|cote| cote.to_le_bytes()));
        octets.extend(0u32.to_le_bytes());
        octets.extend(position.to_le_bytes());
        position += (forme.iter().product::<u64>() * 4).div_ceil(32) * 32;
    }
    octets.resize(octets.len().div_ceil(32) * 32 + position as usize, 0);
    let chemin = lieu.dossier.join(nom);
    std::fs::write(&chemin, octets).unwrap();
    chemin.to_string_lossy().into_owned()
}

/// Un LoRA qui corrige `cible` par ces deux moitiés, dit fait pour cette architecture.
fn lora_de(lieu: &Lieu, nom: &str, architecture: &str, cible: &str, a: &[u64], b: &[u64]) -> String {
    let textes = [
        ("general.architecture", architecture),
        ("general.type", "adapter"),
        ("adapter.type", "lora"),
    ];
    let (moitie_a, moitie_b) = (format!("{cible}.lora_a"), format!("{cible}.lora_b"));
    fichier(lieu, nom, &textes, &[], &[(&moitie_a, a), (&moitie_b, b)])
}

/// Un LoRA de rang 1 pour l'attention de la quatrième couche du Qwen 4 des essais.
fn lora(lieu: &Lieu, nom: &str, architecture: &str) -> String {
    lora_de(lieu, nom, architecture, "blk.3.attn_k.weight", &[1], &[1])
}

fn ligne(chemin: &str, parts: u16, on: bool) -> Lora {
    Lora {
        path: chemin.to_string(),
        strength: Force::choisi(parts),
        on,
    }
}

/// Ce que le faux a noté de ses LoRA.
fn notes(lieu: &Lieu) -> Vec<Value> {
    let journal = std::fs::read_to_string(lieu.dossier.join("loras.jsonl")).unwrap_or_default();
    journal
        .lines()
        .map(|ligne| serde_json::from_str(ligne).unwrap())
        .collect()
}

fn forces(toutes: &[f64]) -> Value {
    let forces: Vec<Value> = toutes
        .iter()
        .enumerate()
        .map(|(id, force)| json!({ "id": id, "scale": force }))
        .collect();
    json!({ "forces": forces })
}

async fn les_lora_partent_avec_le_modele_et_se_reglent_sans_le_rouvrir() {
    let lieu = Lieu::new("lora", json!({}));
    let modele = qwen4(&lieu.dossier);
    let a = lora(&lieu, "un, a.gguf", "qwen4exp");
    let b = lora(&lieu, "b.gguf", "qwen4exp");
    let autre = lora(&lieu, "autre.gguf", "llama");
    let parti = lieu.dossier.join("parti.gguf").to_string_lossy().into_owned();
    let tu = lieu.dossier.join("tu.gguf").to_string_lossy().into_owned();
    let moteur = lieu.moteur_avec(carte_de_12_go());
    let mut lancement = lieu.lancement();
    lancement.modele = modele.to_string_lossy().into_owned();
    lancement.couches_gpu = 999;
    lancement.options.loras = Loras(vec![
        ligne(&a, 100, true),
        ligne(&autre, 100, true),
        ligne(&b, 50, false),
        ligne(&parti, 100, true),
        ligne(&tu, 100, false),
    ]);
    moteur.demarrer(lancement).await.unwrap();
    pret(&moteur).await;
    // Ceux qui vont au modèle, le coupé compris ; les autres, allumés, sont dits.
    let lance = &lieu.lancements()[0];
    assert_eq!(valeur_de(lance, "--lora"), Some(format!("\"{a}\",\"{b}\"")));
    let avis = moteur.etat().notice;
    for dit in [
        "« autre.gguf » est fait pour un autre modèle (llama). Le modèle est lancé sans ce LoRA.",
        "« parti.gguf » est introuvable. Le modèle est lancé sans ce LoRA.",
    ] {
        assert!(avis.contains(dit), "{avis}");
    }
    assert!(!avis.contains("tu.gguf"), "{avis}");
    // Les forces posées, puis un jeton à sa place, avant d'être prêt.
    let jeton = json!({ "jeton": 0 });
    assert_eq!(notes(&lieu), [forces(&[1.0, 0.0]), jeton.clone()]);
    // Une autre force et l'interrupteur ; les mêmes ne font rien ; retiré, il est mis à 0.
    let allumes = Loras(vec![ligne(&a, 150, true), ligne(&b, 50, true)]);
    assert!(moteur.regler_les_loras(&allumes).await);
    assert!(moteur.regler_les_loras(&allumes).await);
    assert!(moteur.regler_les_loras(&Loras(vec![ligne(&b, 50, true)])).await);
    assert_eq!(
        notes(&lieu)[2..],
        [forces(&[1.5, 0.5]), jeton.clone(), forces(&[0.0, 0.5]), jeton]
    );
    // Un fichier qu'il n'a pas chargé : à rouvrir.
    let neuf = lora(&lieu, "neuf.gguf", "qwen4exp");
    assert!(!moteur.regler_les_loras(&Loras(vec![ligne(&neuf, 100, true)])).await);
    assert_eq!((notes(&lieu).len(), lieu.lancements().len()), (6, 1));
    moteur.arreter().await;
    assert!(moteur.regler_les_loras(&Loras::default()).await, "fermé : rien à faire");
    plus_rien(&lieu);
}

/// La conversation d'une création et le début commun gardés sur le disque : lus avec un LoRA, ils ne reviennent ni sans lui ni
/// à une autre force, et ceux d'avant lui ne reviennent pas avec lui.
async fn ce_qui_est_lu_avec_un_lora_ne_revient_pas_sans_lui() {
    let gabarit = json!({ "gabarit": { "pense": true }, "decoupe": true });
    let (lieu, moteur, sans) = modele_qui_a_lu("lora-reprise", 5_000, gabarit).await;
    moteur.arreter().await;
    let a = lora(&lieu, "a.gguf", "qwen4exp");
    let avec = |parts: u16| {
        let mut lancement = sans.clone();
        lancement.options.loras = Loras(vec![ligne(&a, parts, true)]);
        lancement
    };
    let ouvrir = async |lancement: Lancement| {
        moteur.demarrer(lancement).await.unwrap();
        pret(&moteur).await;
        attendre_vu("la vitesse de lecture lue", || match dites(&moteur, LU) {
            1 => Ok(()),
            _ => Err(format!("{:?}", moteur.journal())),
        })
        .await;
    };
    ouvrir(avec(100)).await;
    moteur.quitter_la_carte(Ok(ELLE), Raison::Creation).await;
    assert!(gardees(&lieu).1, "gardée : {:?}", moteur.journal());
    ouvrir(avec(100)).await;
    assert_eq!(dites(&moteur, REPRISE), 1);
    // La place a fait son jeton, les forces posées, avant qu'on la lui rende : sinon le moteur l'efface à la demande suivante.
    let fin = notes(&lieu).split_off(notes(&lieu).len() - 3);
    assert_eq!(
        fin,
        [
            forces(&[1.0]),
            json!({ "jeton": 0 }),
            json!({ "reprise": 0, "fait": true })
        ]
    );
    for (gardee_avec, rouverte) in [
        (avec(100), avec(50)),
        (avec(100), sans.clone()),
        (sans.clone(), avec(100)),
    ] {
        moteur.arreter().await;
        ouvrir(gardee_avec).await;
        moteur.quitter_la_carte(Ok(ELLE), Raison::Creation).await;
        assert!(gardees(&lieu).1);
        ouvrir(rouverte).await;
        assert_eq!(dites(&moteur, REPRISE), 0, "{:?}", moteur.journal());
    }
    // Le début commun, de même.
    let corps = json!({
        "messages": [{ "role": "system", "content": "Axolithe".repeat(100) }, { "role": "user", "content": "Bonjour" }],
        "tools": [{ "name": "outil", "description": "a".repeat(6000) }],
    });
    let pour = Pour {
        conversation: true,
        historique: false,
    };
    let actions = || -> Vec<String> { gardees(&lieu).0.into_iter().map(|(action, _)| action).collect() };
    moteur.arreter().await;
    ouvrir(avec(100)).await;
    let arret = axolithe_core::Annulation::new();
    moteur.preparer_la_place(Case::default(), &corps, pour, &arret).await;
    moteur.arreter().await;
    ouvrir(avec(100)).await;
    moteur.debut_voulu().await;
    let avant = actions().len();
    moteur.lire_le_debut(0).await;
    assert_eq!(actions()[avant..], ["save", "erase"]);
    attendre_vu("le début a son nom", || {
        let gardes = std::fs::read_dir(lieu.dossier.join("gardee")).unwrap();
        let noms: Vec<String> = gardes
            .map(|entree| entree.unwrap().file_name().into_string().unwrap())
            .collect();
        match noms.iter().any(|nom| nom.starts_with("debut-")) {
            true => Ok(()),
            false => Err(format!("{noms:?}")),
        }
    })
    .await;
    for (lancement, rendu) in [(sans.clone(), false), (avec(50), false), (avec(100), true)] {
        moteur.arreter().await;
        let avant = actions().len();
        // Le début d'avant est retrouvé à son nom, vérifié pendant l'ouverture.
        ouvrir(lancement).await;
        assert_eq!(
            actions()[avant..].contains(&"restore".to_string()),
            rendu,
            "{:?}",
            actions()
        );
    }
    moteur.arreter().await;
    plus_rien(&lieu);
}

async fn un_moteur_qui_refuse_les_lora_ne_repond_pas_sans_eux() {
    let lieu = Lieu::new("lora-refus", json!({ "refuseLoras": true }));
    let mut lancement = lieu.lancement();
    lancement.modele = qwen4(&lieu.dossier).to_string_lossy().into_owned();
    lancement.options.loras = Loras(vec![ligne(&lora(&lieu, "a.gguf", "qwen4exp"), 100, true)]);
    let moteur = lieu.moteur();
    moteur.demarrer(lancement).await.unwrap();
    let etat = attendre_etat(&moteur, |etat| etat != EtatModele::Loading).await;
    assert_eq!(etat, EtatModele::Error);
    assert_eq!(
        moteur.erreur(),
        "Le moteur n’applique pas vos LoRA : le modèle est fermé. Coupez-les pour l’ouvrir sans eux."
    );
    moteur.arreter().await;
    plus_rien(&lieu);
}

/// Le choix des cartes d'avant l'ouverture compte leur poids, sur le compte que son moteur a déjà fait : un gros LoRA demande
/// plus de carte, et une carte qui tenait le modèle tout juste ne le tient plus avec lui.
async fn le_poids_des_lora_compte_dans_le_choix_des_cartes() {
    let lieu = Lieu::new("lora-cartes", json!({ "mesure": { "q8_0": ["CUDA0 4000 200 100"] } })).avec_fit_params();
    let modele = fichier(
        &lieu,
        "dense.gguf",
        &[
            ("general.architecture", "llama"),
            ("tokenizer.ggml.model", "gpt2"),
            ("tokenizer.chat_template", "{{ messages }}"),
        ],
        &[("llama.block_count", 4), ("llama.embedding_length", 1024)],
        &[("blk.0.attn_q.weight", &[1024, 1024])],
    );
    // 8 Mio de poids.
    let gros = lora_de(
        &lieu,
        "gros.gguf",
        "llama",
        "blk.0.attn_q.weight",
        &[1024, 1024],
        &[1024, 1024],
    );
    let mut options = systeme();
    options.lire_carte = Arc::new(|_| Box::pin(async { carte_de(24_576.0) }));
    options.sondes = Arc::new(Retenues::new(
        Arc::new(axolithe_engines::llama::choix::Systeme),
        Some(lieu.dossier.join("moteur-reponses.json")),
    ));
    let moteur = Moteur::new(options);
    let mut lancement = lieu.lancement();
    lancement.modele = modele.clone();
    lancement.couches_gpu = 999;
    moteur.demarrer(lancement).await.unwrap();
    pret(&moteur).await;
    moteur.arreter().await;
    let sans = ConfigLlm {
        engine_path: lieu.moteur.to_string_lossy().into_owned(),
        model_path: modele,
        context_size: 8192,
        ..ConfigLlm::default()
    };
    let mut avec = sans.clone();
    avec.options.loras = Loras(vec![ligne(&gros, 100, true)]);
    let tient = |config: &ConfigLlm, mio: f64| {
        let carte = Memoire {
            totale: mio * MIO,
            libre: mio * MIO,
        };
        let groupes = moteur.cartes_qui_suffisent(config, &[(RTX3090.to_string(), carte)]);
        !groupes.unwrap().is_empty()
    };
    // La plus petite carte qui le tient sans eux.
    let (mut trop_petite, mut assez) = (4_000.0, 12_000.0);
    assert!(!tient(&sans, trop_petite) && tient(&sans, assez));
    while assez - trop_petite > 1.0 {
        let milieu = f64::midpoint(trop_petite, assez).floor();
        if tient(&sans, milieu) {
            assez = milieu;
        } else {
            trop_petite = milieu;
        }
    }
    assert!(!tient(&avec, assez), "{assez}");
    assert!(tient(&avec, assez + 16.0), "{assez}");
    plus_rien(&lieu);
}
