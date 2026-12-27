//! Des dossiers comme on en télécharge : de vrais safetensors, tout petits, aux valeurs tirées d'une graine.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::*;

/// Un poids à écrire : son nom, sa forme, son type, et la graine de ses valeurs.
type AEcrire = (String, Vec<u64>, &'static str, u64);

fn valeur(graine: u64, rang: u64) -> f32 {
    let melange = (graine * 1_000_003 + rang).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    (melange >> 40) as f32 / 16_777_216.0 - 0.5
}

fn demi_de(valeur: f32) -> u16 {
    let bits = valeur.to_bits();
    let (signe, exposant, reste) = (bits >> 16 & 0x8000, (bits >> 23 & 255) as i32 - 112, bits >> 13 & 1023);
    let corps = if exposant <= 0 {
        0
    } else {
        (exposant as u32) << 10 | reste
    };
    (signe | corps) as u16
}

fn ecrire(chemin: &Path, poids: &[AEcrire]) {
    let (mut entete, mut corps) = (Map::new(), Vec::new());
    for (nom, forme, genre, graine) in poids {
        let debut = corps.len();
        for rang in 0..forme.iter().product() {
            let sienne = valeur(*graine, rang);
            match *genre {
                "F32" => corps.extend(sienne.to_le_bytes()),
                "BF16" => corps.extend(&sienne.to_le_bytes()[2..]),
                "F16" => corps.extend(demi_de(sienne).to_le_bytes()),
                _ => corps.push(sienne.to_bits() as u8),
            }
        }
        let place = [debut, corps.len()];
        entete.insert(
            nom.clone(),
            json!({ "dtype": genre, "shape": forme, "data_offsets": place }),
        );
    }
    let texte = Value::Object(entete).to_string().into_bytes();
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    let octets = [&(texte.len() as u64).to_le_bytes()[..], &texte, &corps].concat();
    fs::write(chemin, octets).unwrap();
}

/// Une table des mots, `couches` couches, une sortie. `graine` : un autre modèle du même genre.
fn modele(couches: u64, genre: &'static str, graine: u64) -> Vec<AEcrire> {
    let mut poids = vec![("model.embed.weight".to_string(), vec![900, 64], genre, graine)];
    for couche in 0..couches {
        for (rang, partie) in ["attn.q", "attn.k", "mlp.up"].iter().enumerate() {
            let nom = format!("model.layers.{couche}.{partie}.weight");
            poids.push((nom, vec![64, 64], genre, graine + 10 * couche + rang as u64 + 1));
        }
    }
    poids.push(("model.norm.weight".to_string(), vec![64], genre, graine + 9_000));
    poids
}

/// `poids` en `nombre` morceaux, nommés comme Hugging Face les nomme.
fn couper(dossier: &Path, poids: &[AEcrire], nombre: usize, tige: &str) -> Vec<PathBuf> {
    let large = poids.len().div_ceil(nombre);
    let mut morceaux: Vec<PathBuf> = Vec::new();
    for rang in 0..nombre {
        let chemin = dossier.join(format!("{tige}-{:05}-of-{nombre:05}.safetensors", rang + 1));
        let siens = poids.get(rang * large..).unwrap_or_default();
        ecrire(&chemin, &siens[..siens.len().min(large)]);
        morceaux.push(chemin);
    }
    morceaux
}

fn indexer(dossier: &Path, nom: &str, morceaux: &[PathBuf]) {
    let table: Map<String, Value> = morceaux
        .iter()
        .flat_map(|chemin| {
            let tenseurs = fichiers::entete(chemin).unwrap().tenseurs;
            tenseurs
                .into_iter()
                .map(move |(poids, _)| (poids, json!(nom_de(chemin))))
        })
        .collect();
    fs::write(
        dossier.join(nom),
        json!({ "metadata": {}, "weight_map": table }).to_string(),
    )
    .unwrap();
}

/// Ce que `dans` trouve : chaque nom, et ses fichiers depuis `dossier`.
fn trouves(dossier: &Path) -> Vec<(String, Vec<String>)> {
    let depuis = |chemin: &PathBuf| {
        chemin
            .strip_prefix(dossier)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/")
    };
    dans(dossier)
        .into_iter()
        .map(|modele| (modele.nom, modele.fichiers.iter().map(depuis).collect()))
        .collect()
}

#[test]
fn trente_trois_morceaux_font_un_seul_modele_donne_par_n_importe_lequel() {
    let racine = tempfile::tempdir().unwrap();
    for (nom, avec_index) in [("Grand-Modele-27B", true), ("Sans-Index · 33 morceaux", false)] {
        let ici = racine.path().join(nom.trim_end_matches(" · 33 morceaux"));
        let entier = modele(32, "BF16", 7);
        let morceaux = couper(&ici, &entier, 33, "model");
        if avec_index {
            indexer(&ici, "model.safetensors.index.json", &morceaux);
        }
        let tout: u64 = morceaux.iter().map(|un| fs::metadata(un).unwrap().len()).sum();
        for morceau in [&morceaux[0], &morceaux[16], &morceaux[32]] {
            let lu = de(morceau);
            assert_eq!((lu.nom.as_str(), lu.fichiers.len(), lu.octets), (nom, 33, tout));
            assert_eq!((lu.poids.len(), lu.defaut.clone()), (entier.len(), None));
            assert_eq!(lu.premier(), morceaux[0]);
        }
        let deja = dans(&ici);
        assert_eq!((deja.len(), deja[0].fichiers.len()), (1, 33));
        // Décrit comme s'il tenait dans un seul fichier.
        let seul = racine.path().join("seul.safetensors");
        ecrire(&seul, &entier);
        let (coupe, seul) = (deja[0].decrire(true).unwrap(), fichiers::decrire(&seul, true).unwrap());
        assert_eq!(coupe, seul);
    }
}

#[test]
fn un_morceau_absent_coupe_illisible_ou_en_double_est_nomme() {
    let racine = tempfile::tempdir().unwrap();
    let faire = |nom: &str, avec_index: bool| {
        let ici = racine.path().join(nom);
        let morceaux = couper(&ici, &modele(6, "BF16", 3), 4, "model");
        if avec_index {
            indexer(&ici, "model.safetensors.index.json", &morceaux);
        }
        morceaux
    };
    let nom = |rang: usize| format!("model-{rang:05}-of-00004.safetensors");
    for avec_index in [true, false] {
        let absent = faire(&format!("absent-{avec_index}"), avec_index);
        fs::remove_file(&absent[2]).unwrap();
        assert_eq!(de(&absent[0]).defaut, Some(Defaut::Absents(vec![nom(3)])));
        fs::remove_file(&absent[1]).unwrap();
        let lu = de(&absent[3]);
        assert_eq!(lu.defaut, Some(Defaut::Absents(vec![nom(2), nom(3)])));
        let suite = if avec_index { "" } else { " · 4 morceaux" };
        assert_eq!(lu.nom, format!("absent-{avec_index}{suite}"));
        assert_eq!(
            lu.defaut.unwrap().probleme().texte(),
            "Il manque 2 fichiers, dont model-00002-of-00004.safetensors."
        );
        let coupe = faire(&format!("coupe-{avec_index}"), avec_index);
        let entier = fs::read(&coupe[1]).unwrap();
        fs::write(&coupe[1], &entier[..entier.len() - 100]).unwrap();
        assert_eq!(de(&coupe[0]).defaut, Some(Defaut::Taille(nom(2))));
        // Ce que laisse un dépôt copié sans ses gros fichiers.
        fs::write(&coupe[1], "version https://git-lfs.github.com/spec/v1\n").unwrap();
        assert_eq!(de(&coupe[0]).defaut, Some(Defaut::Illisible(nom(2))));
        let double = faire(&format!("double-{avec_index}"), avec_index);
        fs::copy(&double[0], &double[1]).unwrap();
        let attendu = Defaut::Double {
            poids: "model.embed.weight".into(),
            fichiers: [nom(1), nom(2)],
        };
        assert_eq!(de(&double[0]).defaut, Some(attendu));
    }
    // Le bon nom, mais le morceau d'une autre version : il lui manque ce que l'index annonce.
    let autre = faire("autre-version", true);
    ecrire(&autre[3], &[("model.rien.weight".into(), vec![64, 64], "BF16", 1)]);
    let Some(Defaut::PoidsAbsent { fichier, .. }) = de(&autre[0]).defaut else {
        panic!("{:?}", de(&autre[0]).defaut)
    };
    assert_eq!(fichier, nom(4));
}

#[test]
fn sans_index_ni_numero_les_couches_qui_se_suivent_font_un_modele() {
    let racine = tempfile::tempdir().unwrap();
    let ici = racine.path().join("Coupe-A-La-Main");
    let tout = modele(6, "BF16", 5);
    let couche = |nom: &str| numerotee(nom).map(|(_, numero, _)| numero);
    let part = |garde: &dyn Fn(Option<usize>) -> bool| -> Vec<AEcrire> {
        tout.iter().filter(|(nom, ..)| garde(couche(nom))).cloned().collect()
    };
    ecrire(
        &ici.join("debut.safetensors"),
        &part(&|couche| couche.is_some_and(|n| n < 2)),
    );
    ecrire(
        &ici.join("milieu.safetensors"),
        &part(&|couche| couche.is_some_and(|n| n == 2)),
    );
    ecrire(
        &ici.join("fin.safetensors"),
        &part(&|couche| couche.is_some_and(|n| n > 2)),
    );
    ecrire(&ici.join("reste.safetensors"), &part(&|couche| couche.is_none()));
    // Un autre modèle, posé dans le même dossier : ses couches n'ont pas les mêmes parties.
    let autre: Vec<AEcrire> = (0..6)
        .map(|n| (format!("blocks.{n}.wq"), vec![64, 64], "BF16", n))
        .collect();
    ecrire(&ici.join("autre.safetensors"), &autre);
    let noms = ["debut", "fin", "milieu", "reste"].map(|nom| format!("{nom}.safetensors"));
    let attendu = vec![
        ("autre".to_string(), vec!["autre.safetensors".to_string()]),
        ("Coupe-A-La-Main".to_string(), noms.to_vec()),
    ];
    assert_eq!(trouves(&ici), attendu);
    for nom in &noms {
        assert_eq!(de(&ici.join(nom)).poids.len(), tout.len(), "{nom}");
    }
    // Il manque des couches : rien ne dit que ces fichiers vont ensemble.
    fs::remove_file(ici.join("milieu.safetensors")).unwrap();
    assert_eq!(trouves(&ici).len(), 4);
}

/// Le dossier des modèles de création : des modèles qui n'ont rien à voir, deux versions du même, un LoRA.
#[test]
fn des_modeles_differents_dans_un_meme_dossier_restent_differents() {
    let racine = tempfile::tempdir().unwrap();
    let ici = racine.path();
    ecrire(&ici.join("un.safetensors"), &modele(4, "BF16", 1));
    ecrire(&ici.join("deux.safetensors"), &modele(6, "BF16", 2_000));
    ecrire(&ici.join("un-int8.safetensors"), &modele(4, "I8", 1));
    let lora: Vec<AEcrire> = (0..4)
        .map(|n| (format!("model.layers.{n}.attn.q.lora_A.weight"), vec![8, 64], "BF16", n))
        .collect();
    ecrire(&ici.join("lora.safetensors"), &lora);
    fs::write(ici.join("notes.json"), "{}").unwrap();
    let noms: Vec<String> = trouves(ici).into_iter().map(|(nom, _)| nom).collect();
    assert_eq!(noms, ["deux", "lora", "un-int8", "un"]);
}

#[test]
fn deux_copies_du_meme_modele_n_en_font_qu_un_le_plus_complet() {
    let racine = tempfile::tempdir().unwrap();
    let ici = racine.path().join("Officiel");
    let tout = modele(4, "BF16", 11);
    let morceaux = couper(&ici, &tout, 3, "model");
    indexer(&ici, "model.safetensors.index.json", &morceaux);
    // Celle de l'auteur : d'autres noms, d'un seul tenant, avec la sortie écrite à part de l'entrée.
    let sienne: Vec<AEcrire> = tout
        .iter()
        .map(|(nom, forme, genre, graine)| {
            let nom = nom
                .replace("model.", "")
                .replace("attn.", "attention.w")
                .replace("embed", "tok");
            (nom, forme.clone(), *genre, *graine)
        })
        .collect();
    ecrire(&ici.join("original/consolidated.00.safetensors"), &sienne);
    ecrire(&ici.join("consolidated.safetensors"), &sienne);
    // La même en 16 bits d'une autre sorte, et une version réduite, qui n'est pas une copie.
    let demi: Vec<AEcrire> = tout.iter().cloned().map(|(n, f, _, g)| (n, f, "F16", g)).collect();
    ecrire(&ici.join("model.fp16.safetensors"), &demi);
    fs::write(ici.join("pytorch_model.bin"), b"PK").unwrap();
    let noms = |ici: &Path| trouves(ici).into_iter().map(|(_, noms)| noms).collect::<Vec<_>>();
    let coupee: Vec<String> = morceaux.iter().map(|un| nom_de(un)).collect();
    assert_eq!(noms(&ici), [coupee]);
    // En 32 bits, elle est plus complète.
    let entiere: Vec<AEcrire> = tout.iter().cloned().map(|(n, f, _, g)| (n, f, "F32", g)).collect();
    ecrire(&ici.join("original/model.safetensors"), &entiere);
    assert_eq!(noms(&ici), [["original/model.safetensors".to_string()]]);
    fs::remove_file(ici.join("original/model.safetensors")).unwrap();
    // Un morceau parti : la copie entière le remplace, et le morceau perdu ne se montre pas.
    fs::remove_file(&morceaux[1]).unwrap();
    let restes = noms(&ici);
    assert_eq!((restes.len(), restes[0].len()), (1, 1), "{restes:?}");
    // Mêmes noms, mêmes formes, d'autres valeurs : les deux moitiés d'un modèle de vidéo.
    let moe = racine.path().join("Video");
    ecrire(&moe.join("bruit_fort/m.safetensors"), &modele(4, "BF16", 50));
    ecrire(&moe.join("bruit_faible/m.safetensors"), &modele(4, "BF16", 6_000));
    assert_eq!(noms(&moe).len(), 2);
}

#[test]
fn un_depot_de_creation_donne_chacune_de_ses_parties() {
    let racine = tempfile::tempdir().unwrap();
    let ici = racine.path().join("Belle-Image-2");
    let description =
        json!({ "_class_name": "Rien", "transformer": ["x", "Y"], "text_encoder": ["x", "Z"], "vae": ["x", "V"] });
    fs::create_dir_all(&ici).unwrap();
    fs::write(ici.join("model_index.json"), description.to_string()).unwrap();
    let corps = "diffusion_pytorch_model";
    let morceaux = couper(&ici.join("transformer"), &modele(8, "BF16", 1), 5, corps);
    indexer(
        &ici.join("transformer"),
        &format!("{corps}.safetensors.index.json"),
        &morceaux,
    );
    let texte = couper(&ici.join("text_encoder"), &modele(5, "BF16", 3_000), 2, "model");
    indexer(&ici.join("text_encoder"), "model.safetensors.index.json", &texte);
    let vae: Vec<AEcrire> = (0..3)
        .map(|n| (format!("decoder.{n}.conv"), vec![32, 32, 3, 3], "F32", n))
        .collect();
    ecrire(&ici.join(format!("vae/{corps}.safetensors")), &vae);
    fs::write(ici.join("vae/config.json"), "{}").unwrap();
    let vus: Vec<(String, usize)> = trouves(&ici)
        .into_iter()
        .map(|(nom, siens)| (nom, siens.len()))
        .collect();
    let attendu = [("text_encoder", 2), ("transformer", 5), ("vae", 1)];
    assert_eq!(
        vus,
        attendu.map(|(nom, siens)| (format!("Belle-Image-2 · {nom}"), siens))
    );
}

#[test]
fn le_nom_d_un_depot_range_par_l_outil_de_hugging_face() {
    let racine = tempfile::tempdir().unwrap();
    let empreinte = "0a1b2c3d4e5f60718293a4b5c6d7e8f901234567";
    let ici = racine.path().join("models--Qui--Son-Nom-4B/snapshots").join(empreinte);
    let morceaux = couper(&ici, &modele(3, "BF16", 1), 2, "model.safetensors");
    indexer(&ici, "model.safetensors.index.json", &morceaux);
    assert_eq!(de(&morceaux[1]).nom, "Son-Nom-4B");
    // D'un seul tenant, avec sa description : son fichier s'appelle comme celui de tout le monde.
    let seul = racine.path().join("Tout-Petit/model.safetensors");
    ecrire(&seul, &modele(3, "BF16", 1));
    assert_eq!(de(&seul).nom, "model");
    fs::write(seul.with_file_name("config.json"), "{}").unwrap();
    assert_eq!(de(&seul).nom, "Tout-Petit");
}

#[test]
fn un_index_ne_fait_sortir_personne_de_son_dossier() {
    let racine = tempfile::tempdir().unwrap();
    ecrire(&racine.path().join("prive.safetensors"), &modele(3, "BF16", 1));
    let ici = racine.path().join("depot");
    ecrire(&ici.join("a.safetensors"), &modele(3, "BF16", 1));
    let table = json!({ "weight_map": { "x": "../prive.safetensors", "model.embed.weight": "a.safetensors" } });
    fs::write(ici.join("m.safetensors.index.json"), table.to_string()).unwrap();
    assert_eq!(trouves(&ici), [("m".to_string(), vec!["a.safetensors".to_string()])]);
}

/// Un modèle retrouve ses versions à son nom : il ne dépend que de ses propres fichiers.
#[test]
fn un_voisin_qui_arrive_ne_change_le_nom_de_personne() {
    let racine = tempfile::tempdir().unwrap();
    let ici = racine.path().join("Rangement");
    fs::create_dir_all(&ici).unwrap();
    fs::write(ici.join("config.json"), "{}").unwrap();
    let mut noms: Vec<(PathBuf, String)> = Vec::new();
    let arrives: [&dyn Fn() -> PathBuf; 7] = [
        &|| couper(&ici, &modele(4, "BF16", 1), 2, "modele-A")[0].clone(),
        &|| couper(&ici, &modele(4, "BF16", 2_000), 2, "modele-B")[1].clone(),
        &|| {
            let morceaux = couper(&ici, &modele(4, "BF16", 3_000), 2, "model");
            indexer(&ici, "model.safetensors.index.json", &morceaux);
            morceaux[0].clone()
        },
        &|| couper(&ici, &modele(4, "BF16", 4_000), 3, "model")[0].clone(),
        &|| couper(&ici, &modele(4, "BF16", 5_000), 2, "model.fp16")[0].clone(),
        &|| {
            ecrire(&ici.join("consolidated.safetensors"), &modele(4, "BF16", 6_000));
            ici.join("consolidated.safetensors")
        },
        &|| {
            fs::write(ici.join("Rangement-8Go.gguf"), b"GGUF").unwrap();
            ici.join("Rangement-8Go.gguf")
        },
    ];
    for arrive in arrives {
        let chemin = arrive();
        let nom = de(&chemin).nom;
        noms.push((chemin, nom));
        for (chemin, nom) in &noms {
            assert_eq!(&de(chemin).nom, nom);
            assert_eq!(&identite(chemin).1, nom);
        }
    }
    let dits: Vec<&str> = noms.iter().map(|(_, nom)| nom.as_str()).collect();
    let attendus = [
        "modele-A",
        "modele-B",
        "Rangement",
        "Rangement · 3 morceaux",
        "Rangement · fp16 · 2 morceaux",
        "Rangement · consolidated",
        "Rangement-8Go",
    ];
    assert_eq!(dits, attendus);
    let mut tous: Vec<String> = dans(&ici).into_iter().map(|modele| modele.nom).collect();
    tous.sort();
    let mut voulus = attendus.map(str::to_string).to_vec();
    voulus.sort();
    assert_eq!(tous, voulus);
}

#[test]
fn des_fichiers_nommes_un_par_un_font_un_modele() {
    let racine = tempfile::tempdir().unwrap();
    let corps = racine.path().join("corps.safetensors");
    let lien = racine.path().join("ailleurs/liens.safetensors");
    ecrire(&corps, &modele(3, "BF16", 1));
    ecrire(&lien, &[("lien.0.weight".into(), vec![64, 64], "F32", 4)]);
    let lu = avec(&[corps.clone(), lien.clone()]);
    assert_eq!(
        (lu.poids.len(), lu.defaut.clone(), lu.nom.as_str()),
        (12, None, "corps")
    );
    let sien = lu.poids.iter().find(|un| un.nom == "lien.0.weight").unwrap();
    assert_eq!((sien.piece, lu.fichiers[sien.piece].as_path()), (1, lien.as_path()));
    let Some(Defaut::Double { poids, .. }) = avec(&[corps.clone(), corps]).defaut else {
        panic!("le même poids deux fois")
    };
    assert_eq!(poids, "model.embed.weight");
}
