//! Les essais des versions d'un modèle (tests/model-versions.mjs) : de vrais fichiers, leur en-tête seul (le corps
//! est creux), et le vrai registre.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};

use super::*;
use crate::registre::Lieux;
use crate::workflows::fichiers_du_dossier;

fn racine() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn familles() -> Arc<Familles> {
    Arc::new(crate::familles::lire(&racine().join("runner/families")).unwrap())
}

fn livre(pipeline: &str) -> Workflow {
    let familles = familles();
    fichiers_du_dossier(&racine().join("runner/workflows"))
        .unwrap()
        .into_iter()
        .map(|(_, chemin)| verifier(&serde_json::from_slice(&fs::read(chemin).unwrap()).unwrap(), &familles).unwrap())
        .find(|w| w.pipeline() == pipeline)
        .unwrap()
}

const PROVIDED: &str = "ltx-2.5-22b-distilled-transformer-comfy-int8-convrot.safetensors";
const OWN: &str = "ltx25_essai_v1.1-int8-convrot.safetensors";
const OMNI: &str = "fasth3_omniref_8step_pruned_int8_convrot.safetensors";
const FAST: &str = "fastvideo_fasth3_8step_v2_pruned_int8_convrot.safetensors";
const FL2VA: &str = "minimax_h3_fl2va_pruned_int8_convrot.safetensors";
const REF2VA: &str = "MiniMax_H3_Ref2VA_pruned_int8_convrot.safetensors";

fn ltx() -> Vec<(&'static str, Vec<u64>)> {
    vec![
        ("adaln_single.linear.weight", vec![36864, 4096]),
        ("transformer_blocks.47.attn1.to_q.weight", vec![4096, 4096]),
        ("transformer_blocks.47.audio_attn1.to_q.weight", vec![2048, 2048]),
        ("audio_patchify_proj.weight", vec![2048, 128]),
        ("video_embeddings_connector.learnable_registers", vec![128, 4096]),
    ]
}

fn minimax(porte: bool) -> Vec<(&'static str, Vec<u64>)> {
    let mut tenseurs = vec![
        ("adaln_t_table", vec![1025, 8]),
        ("blocks.49.attn.qkv_proj.weight", vec![21504, 5376]),
        ("audio_patch_proj.weight", vec![5376, 32]),
        ("final_layer.video_out.weight", vec![96, 5376]),
    ];
    if porte {
        tenseurs.push(("blocks.0.attn.to_gate_compress.weight", vec![1, 5376]));
    }
    tenseurs
}

/// Un safetensors en-tête seul, de ce type de poids, son corps creux ; `titre` : `modelspec.title`.
fn poids(chemin: &Path, tenseurs: &[(&str, Vec<u64>)], genre: &str, titre: Option<&str>) {
    let largeur = if genre == "I8" || genre == "F8_E4M3" { 1 } else { 2 };
    let mut entete = Map::new();
    if let Some(titre) = titre {
        entete.insert("__metadata__".into(), json!({ "modelspec.title": titre }));
    }
    let mut place = 0;
    for (cle, forme) in tenseurs {
        let taille: u64 = forme.iter().product::<u64>() * largeur;
        entete.insert(
            (*cle).into(),
            json!({ "dtype": genre, "shape": forme, "data_offsets": [place, place + taille] }),
        );
        place += taille;
    }
    let texte = Value::Object(entete).to_string().into_bytes();
    let mut octets = (texte.len() as u64).to_le_bytes().to_vec();
    octets.extend(texte);
    let fichier = fs::File::create(chemin).unwrap();
    (&fichier).write_all(&octets).unwrap();
    fichier.set_len(octets.len() as u64 + place).unwrap();
}

/// Un GGUF en-tête seul, ses poids en Q8_0.
fn poids_gguf(chemin: &Path, tenseurs: &[(&str, Vec<u64>)]) {
    let mut octets = b"GGUF".to_vec();
    octets.extend(3u32.to_le_bytes());
    octets.extend((tenseurs.len() as u64).to_le_bytes());
    octets.extend(0u64.to_le_bytes());
    for (cle, forme) in tenseurs {
        octets.extend((cle.len() as u64).to_le_bytes());
        octets.extend(cle.as_bytes());
        octets.extend((forme.len() as u32).to_le_bytes());
        for taille in forme.iter().rev() {
            octets.extend(taille.to_le_bytes());
        }
        octets.extend(8u32.to_le_bytes());
        octets.extend(0u64.to_le_bytes());
    }
    fs::write(chemin, octets).unwrap();
}

struct DossierSeul(PathBuf);

impl Lieux for DossierSeul {
    fn racines(&self) -> Vec<PathBuf> {
        vec![self.0.clone()]
    }

    fn dossiers(&self, _famille: &str, sorte: &str) -> Vec<PathBuf> {
        if sorte == "model" || sorte == "referenceModel" {
            vec![self.0.clone()]
        } else {
            Vec::new()
        }
    }
}

struct Monde {
    _dossier: tempfile::TempDir,
    modeles: PathBuf,
    versions: VersionsDesModeles,
    garde: Arc<Mutex<Option<Value>>>,
}

fn monde() -> Monde {
    let dossier = tempfile::tempdir().unwrap();
    let modeles = dossier.path().join("diffusion_models");
    fs::create_dir_all(&modeles).unwrap();
    monde_dans(dossier, modeles)
}

fn monde_dans(dossier: tempfile::TempDir, modeles: PathBuf) -> Monde {
    let familles = familles();
    let registre = Arc::new(Registre::new(
        familles.clone(),
        Box::new(DossierSeul(modeles.clone())),
        Box::new(|| None),
        None,
        Box::new(|_| Ok(())),
    ));
    let garde = Arc::new(Mutex::new(None));
    let copie = garde.clone();
    let versions = VersionsDesModeles::new(
        familles,
        registre,
        None,
        Box::new(move |valeur: &Value| {
            *copie.lock().unwrap() = Some(valeur.clone());
            Ok(())
        }),
    );
    Monde {
        _dossier: dossier,
        modeles,
        versions,
        garde,
    }
}

fn bref(liste: &Value) -> Vec<(String, String, String, bool)> {
    liste["versions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            (
                v["file"].as_str().unwrap().to_string(),
                v["source"].as_str().unwrap().to_string(),
                v["how"].as_str().unwrap().to_string(),
                v["used"] == true,
            )
        })
        .collect()
}

/// Des modèles rangés sur un autre disque, derrière un lien : la version utilisée s'y reconnaît.
#[test]
fn la_version_utilisee_se_reconnait_derriere_un_lien() {
    let dossier = tempfile::tempdir().unwrap();
    let (ranges, modeles) = (dossier.path().join("ranges"), dossier.path().join("diffusion_models"));
    fs::create_dir_all(&ranges).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&ranges, &modeles).unwrap();
    // Une jonction : un lien symbolique demande un droit que Windows ne donne pas à tous.
    #[cfg(windows)]
    {
        let jonction = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .args([&modeles, &ranges])
            .output();
        assert!(jonction.unwrap().status.success());
    }
    let m = monde_dans(dossier, modeles);
    poids(&m.modeles.join(PROVIDED), &ltx(), "I8", None);
    assert_eq!(
        bref(&m.versions.liste(&livre("ltx25"), None).unwrap()),
        [(PROVIDED.into(), "provided".into(), "direct".into(), true)]
    );
}

/// Un dépôt entier posé dans le dossier des modèles : son modèle est coupé en trois, aux noms de diffusers.
#[test]
fn un_modele_en_morceaux_est_une_seule_version_et_sert_tel_quel() {
    let m = monde();
    let ici = m.modeles.join("Krea-2-Turbo").join("transformer");
    fs::create_dir_all(&ici).unwrap();
    let index = json!({ "transformer": ["diffusers", "Krea2Transformer2DModel"] });
    fs::write(
        m.modeles.join("Krea-2-Turbo").join("model_index.json"),
        index.to_string(),
    )
    .unwrap();
    let morceau = |rang: usize| ici.join(format!("diffusion_pytorch_model-0000{rang}-of-00003.safetensors"));
    let couche = |rang: usize| (format!("transformer_blocks.{rang}.attn.to_q.weight"), vec![6144, 6144]);
    let ecrire = |rang: usize, siens: Vec<(String, Vec<u64>)>| {
        let siens: Vec<(&str, Vec<u64>)> = siens.iter().map(|(nom, forme)| (nom.as_str(), forme.clone())).collect();
        poids(&morceau(rang), &siens, "BF16", None);
    };
    ecrire(1, vec![couche(0), couche(1)]);
    ecrire(2, vec![couche(2)]);
    let krea = livre("krea2");
    // Un morceau n'est pas encore là : rien à utiliser, et le fichier qui manque est nommé.
    assert_eq!(bref(&m.versions.liste(&krea, None).unwrap()), []);
    let choisir = |rang: usize| {
        m.versions.registre.enregistrer(&AEnregistrer {
            path: morceau(rang).to_string_lossy().into(),
            kind: "model".into(),
            family: "krea2".into(),
            ..AEnregistrer::default()
        })
    };
    let refus = choisir(2).unwrap_err().en_probleme().texte();
    assert_eq!(refus, "Il manque diffusion_pytorch_model-00003-of-00003.safetensors.");
    // Le dernier arrive, l'entrée du modèle dedans.
    ecrire(3, vec![("img_in.weight".into(), vec![6144, 64]), couche(3)]);
    let liste = m.versions.liste(&krea, None).unwrap();
    let version = &liste["versions"][0];
    assert_eq!(liste["versions"].as_array().unwrap().len(), 1, "{liste}");
    let octets: u64 = (1..=3).map(|rang| fs::metadata(morceau(rang)).unwrap().len()).sum();
    assert_eq!(
        (&version["pieces"], &version["how"], &version["bytes"]),
        (&json!(3), &json!("direct"), &json!(octets))
    );
    assert_eq!(version["name"], "Turbo", "le nom du dépôt, pas celui de ses fichiers");
    assert_eq!(version["path"], json!(morceau(1).to_string_lossy()));
    // N'importe quel morceau choisi donne le modèle entier, son premier d'abord.
    let choisi = choisir(2).unwrap();
    let premier = chemin_reel(&morceau(1)).unwrap();
    assert_eq!((&choisi.path, choisir(3).unwrap().id), (&premier, choisi.id.clone()));
    let inspection = choisi.inspection.unwrap();
    assert_eq!(
        (&inspection["bytes"], &inspection["pieces"][0]),
        (&json!(octets), &json!(premier.to_string_lossy()))
    );
    assert_eq!(inspection["pieces"].as_array().unwrap().len(), 3);
    let choisie = m.versions.utiliser(&krea, &morceau(1)).unwrap().unwrap();
    assert_eq!(choisie["versions"][0]["used"], true, "{choisie}");
    // Et il se convertit en un seul fichier.
    let pieces = m.versions.a_convertir(&krea, &morceau(1)).unwrap();
    assert_eq!(
        (pieces.len(), pieces[0].suite.as_slice()),
        (1, [morceau(2), morceau(3)].as_slice())
    );
    // Un morceau repart : la version aussi.
    fs::remove_file(morceau(2)).unwrap();
    assert_eq!(bref(&m.versions.liste(&krea, None).unwrap()), []);
    assert!(choisir(1).is_err());
}

/// diffusers range à part les couches qui relient le texte à la vidéo : le fichier d'Unsloth est entier avec elles.
#[test]
fn les_couches_de_liaison_de_ltx_se_trouvent_a_cote_du_modele() {
    let m = monde();
    let depot = m.modeles.join("LTX-2.5-FP8");
    let modele = depot.join("LTX-2.5-INT8.safetensors");
    let liaisons = |dossier: &str| {
        let ici = depot.join(dossier);
        fs::create_dir_all(&ici).unwrap();
        let nom = |rang: usize| ici.join(format!("diffusion_pytorch_model-0000{rang}-of-00002.safetensors"));
        poids(
            &nom(1),
            &[("video_connector.learnable_registers", vec![128, 4096])],
            "BF16",
            None,
        );
        poids(
            &nom(2),
            &[("audio_connector.learnable_registers", vec![128, 2048])],
            "BF16",
            None,
        );
        [nom(1), nom(2)]
    };
    fs::create_dir_all(&depot).unwrap();
    let sien = [
        ("time_embed.linear.weight", vec![36864, 4096]),
        ("transformer_blocks.47.attn1.to_q.weight", vec![4096, 4096]),
        ("transformer_blocks.47.audio_attn1.to_q.weight", vec![2048, 2048]),
        ("audio_proj_in.weight", vec![2048, 128]),
    ];
    poids(&modele, &sien, "I8", None);
    let choisir = || {
        m.versions.registre.enregistrer(&AEnregistrer {
            path: modele.to_string_lossy().into(),
            kind: "model".into(),
            family: "ltx25".into(),
            ..AEnregistrer::default()
        })
    };
    let refus = choisir().unwrap_err().en_probleme().texte();
    assert!(refus.contains("les couches qui relient le texte à la vidéo"), "{refus}");
    // Leur dossier arrive : les trois fichiers, le modèle d'abord.
    let siennes = liaisons("connectors");
    let inspection = choisir().unwrap().inspection.unwrap();
    let attendus: Vec<String> = [&modele, &siennes[0], &siennes[1]]
        .iter()
        .map(|un| chemin_reel(un).unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(inspection["pieces"], json!(attendus));
    assert_eq!(bref(&m.versions.liste(&livre("ltx25"), None).unwrap()).len(), 1);
    // De deux versions, rien ne dit laquelle va avec lui : aucune n'est prise.
    let autres = liaisons("connectors-v2");
    let mut change = fs::OpenOptions::new().write(true).open(&autres[0]).unwrap();
    std::io::Seek::seek(&mut change, std::io::SeekFrom::End(-1000)).unwrap();
    change.write_all(&[7; 1000]).unwrap();
    drop(change);
    fs::OpenOptions::new()
        .append(true)
        .open(&modele)
        .unwrap()
        .set_modified(std::time::SystemTime::now())
        .unwrap();
    assert!(choisir().is_err());
}

#[test]
fn la_version_livree_sert_une_version_choisie_est_gardee_et_son_fichier_parti_rend_la_livree() {
    let m = monde();
    let ltx25 = livre("ltx25");
    poids(&m.modeles.join(PROVIDED), &ltx(), "I8", None);
    poids(&m.modeles.join(OWN), &ltx(), "I8", None);
    // Rien de choisi : le workflow tel que livré.
    assert_eq!(m.versions.applique(&ltx25), ltx25);
    let liste = m.versions.liste(&ltx25, None).unwrap();
    assert_eq!(
        bref(&liste)[0],
        (PROVIDED.into(), "provided".into(), "direct".into(), true)
    );
    let siens = m.modeles.join(OWN);
    let choisie = m.versions.utiliser(&ltx25, &siens).unwrap().unwrap();
    assert_eq!(bref(&choisie)[0], (OWN.into(), "found".into(), "direct".into(), true));
    let garde = m.garde.lock().unwrap().clone().unwrap();
    assert_eq!(garde["used"]["ltx25"]["path"], json!(siens.to_string_lossy()));
    assert_eq!(garde["schemaVersion"], 1);
    assert!(garde.get("settings").is_none());
    let fait = m.versions.applique(&ltx25);
    assert_eq!(fait.composant("model").unwrap()["file"], OWN);
    assert_ne!(fait.empreinte(), ltx25.empreinte());
    // Son fichier parti : la livrée de nouveau ; revenu, il sert de nouveau.
    fs::rename(&siens, m.modeles.join("ailleurs.bin")).unwrap();
    assert_eq!(m.versions.applique(&ltx25), ltx25);
    fs::rename(m.modeles.join("ailleurs.bin"), &siens).unwrap();
    assert_eq!(m.versions.applique(&ltx25).composant("model").unwrap()["file"], OWN);
    // La livrée choisie de nouveau : plus rien de gardé.
    m.versions.utiliser(&ltx25, &m.modeles.join(PROVIDED)).unwrap();
    assert_eq!(m.garde.lock().unwrap().clone().unwrap()["used"], json!({}));
    // Ce qui ne peut pas servir est dit dans les mots de l'utilisateur.
    let refus = m
        .versions
        .utiliser(&ltx25, &m.modeles.join("absent.safetensors"))
        .unwrap_err();
    assert_eq!(
        (refus.statut, refus.texte()),
        (404, "Cette version n’est plus sur cet ordinateur.".to_string())
    );
    let musique = livre("acestep15");
    assert_eq!(
        m.versions.utiliser(&musique, &siens).unwrap_err().texte(),
        "Musique (ACE-Step 1.5 XL) n’a pas de version à choisir."
    );
}

#[test]
fn un_modele_calcule_de_deux_facons_le_dit_par_son_fichier_avec_son_second_fichier() {
    let m = monde();
    let h3 = livre("minimax_h3");
    poids(&m.modeles.join(OMNI), &minimax(true), "I8", None);
    poids(&m.modeles.join(FAST), &minimax(true), "I8", None);
    poids(
        &m.modeles.join(FL2VA),
        &minimax(false),
        "I8",
        Some("minimax_h3_fl2va_pruned_int8_convrot"),
    );
    poids(
        &m.modeles.join(REF2VA),
        &minimax(false),
        "I8",
        Some("MiniMax_H3_Ref2VA_pruned_int8_convrot"),
    );
    let liste = m.versions.liste(&h3, None).unwrap();
    let vues: Vec<(String, Value, Value)> = liste["versions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            (
                v["file"].as_str().unwrap().to_string(),
                v["recipe"].clone(),
                v["parameters"]["steps"].clone(),
            )
        })
        .collect();
    assert_eq!(
        vues,
        vec![
            (OMNI.to_string(), json!("fast"), json!(8)),
            (FAST.to_string(), json!("fast"), json!(8)),
            (FL2VA.to_string(), json!("full"), json!(20)),
        ]
    );
    assert_eq!(liste["versions"][2]["companion"]["file"], REF2VA);
    m.versions.utiliser(&h3, &m.modeles.join(FL2VA)).unwrap();
    let fait = m.versions.applique(&h3);
    assert_eq!(fait.composant("model").unwrap()["file"], FL2VA);
    assert_eq!(fait.composant("referenceModel").unwrap()["file"], REF2VA);
    assert_eq!(fait.parametres()["steps"], json!({ "policy": "fixed", "value": 20 }));
    for profil in fait.profils().unwrap().values() {
        assert_eq!(profil["parameters"]["steps"], 20);
    }
    // Son second fichier parti : la version sans lui.
    fs::remove_file(m.modeles.join(REF2VA)).unwrap();
    assert!(m.versions.applique(&h3).composant("referenceModel").is_none());
}

#[test]
fn un_gguf_se_convertit_avec_son_second_fichier_puis_les_deux_convertis_servent_ensemble() {
    let m = monde();
    let h3 = livre("minimax_h3");
    let premier = m.modeles.join("MiniMax_H3_FL2VA-Q8_0.gguf");
    let second = m.modeles.join("MiniMax_H3_Ref2VA-Q8_0.gguf");
    poids_gguf(&premier, &minimax(false));
    poids_gguf(&second, &minimax(false));
    let liste = m.versions.liste(&h3, None).unwrap();
    let version = &liste["versions"][0];
    assert_eq!(version["how"], "convert", "{liste}");
    assert_eq!(version["companion"]["path"], json!(second.to_string_lossy()));
    let pieces = m.versions.a_convertir(&h3, &premier).unwrap();
    assert_eq!(
        pieces.iter().map(|piece| piece.de.clone()).collect::<Vec<_>>(),
        [premier.clone(), second.clone()]
    );
    assert!(version.get("converted").is_none());
    // Un fichier qu'Axolithe n'a pas trouvé pour ce modèle ne se convertit pas.
    let refus = m
        .versions
        .a_convertir(&h3, &m.modeles.join("ailleurs.gguf"))
        .unwrap_err();
    assert_eq!(refus.code, Code::VersionAbsente);

    // Convertis : le GGUF le dit, et la version convertie prend le second converti, jamais le GGUF.
    for piece in &pieces {
        poids(&piece.vers, &minimax(false), "I8", None);
    }
    let liste = m.versions.liste(&h3, None).unwrap();
    let versions = liste["versions"].as_array().unwrap();
    let de = |chemin: &Path| {
        let chemin = json!(chemin.to_string_lossy());
        versions.iter().find(|v| v["path"] == chemin).unwrap()
    };
    assert_eq!(de(&premier)["converted"], json!(pieces[0].vers.to_string_lossy()));
    assert_eq!(de(&pieces[0].vers)["how"], "direct");
    assert_eq!(
        de(&pieces[0].vers)["companion"]["path"],
        json!(pieces[1].vers.to_string_lossy())
    );
    assert!(m.versions.a_convertir(&h3, &pieces[0].vers).unwrap().is_empty());
    m.versions.utiliser(&h3, &pieces[0].vers).unwrap();
    let fait = m.versions.applique(&h3);
    assert_eq!(
        fait.composant("referenceModel").unwrap()["file"],
        json!(pieces[1].vers.file_name().unwrap().to_string_lossy())
    );
}

/// La forme d'un modèle de vidéo en deux fichiers, à `canaux` entrées : les deux ont la même, seul leur nom les distingue.
fn en_deux(canaux: u64) -> Vec<(&'static str, Vec<u64>)> {
    vec![
        ("patch_embedding.weight", vec![5120, canaux, 1, 2, 2]),
        ("blocks.39.self_attn.q.weight", vec![5120, 5120]),
        ("head.head.weight", vec![64, 5120]),
        // Trois couches qui se réécrivent en INT8.
        ("blocks.0.ffn.0.weight", vec![512, 256]),
        ("blocks.1.ffn.0.weight", vec![512, 256]),
        ("blocks.2.ffn.0.weight", vec![512, 256]),
    ]
}

/// (27/12) Un modèle d'une autre génération, d'un seul fichier, a la même forme : pris pour le premier de la paire, il faisait
/// la vidéo avec le second fichier livré, sans rien dire.
#[test]
fn un_fichier_seul_n_est_jamais_pris_pour_la_moitie_d_une_paire() {
    for (famille, canaux, sorte) in [("wan22_text", 16, "t2v"), ("wan22", 36, "i2v")] {
        let m = monde();
        let livre = livre(famille);
        let ecrire = |nom: &str, genre: &str| {
            let chemin = m.modeles.join(nom);
            poids(&chemin, &en_deux(canaux), genre, None);
            chemin
        };
        let fichier = |role: &str| livre.composant(role).unwrap()["file"].as_str().unwrap().to_string();
        let seul = ecrire(&format!("wan2.1_{sorte}_14B_bf16.safetensors"), "BF16");
        let refuse = |chemin: &Path| {
            let refus = m.versions.utiliser(&livre, chemin).unwrap_err();
            assert!(
                refus.texte().contains("Modèle (bruit faible)"),
                "{famille} : {}",
                refus.texte()
            );
            assert!(m.versions.faite(&livre, chemin).is_err(), "{famille}");
            assert_eq!(m.versions.applique(&livre), livre, "{famille} : rien ne change");
        };
        refuse(&seul);
        // Le second fichier livré est là : il n'est pas le sien.
        ecrire(&fichier("modelLow"), "I8");
        refuse(&seul);
        let liste = m.versions.liste(&livre, None).unwrap();
        assert!(liste["versions"][0].get("companion").is_none(), "{liste}");
        // Le premier livré n'est pas là : le fichier seul n'en tient pas lieu, ni le second.
        assert_eq!(
            (&liste["used"], &liste["versions"][0]["used"]),
            (&Value::Null, &json!(false))
        );
        // La paire livrée sert, chacun avec le sien.
        let premier = ecrire(&fichier("model"), "I8");
        m.versions.utiliser(&livre, &premier).unwrap();
        assert_eq!(m.versions.applique(&livre), livre);
        refuse(&seul);
    }
}

#[test]
fn les_deux_fichiers_d_une_paire_se_reconnaissent_a_leur_nom() {
    let m = monde();
    let texte = livre("wan22_text");
    let ecrire = |nom: &str, genre: &str| {
        let chemin = nom.split('/').fold(m.modeles.clone(), |ici, mot| ici.join(mot));
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        poids(&chemin, &en_deux(16), genre, None);
        chemin
    };
    ecrire(texte.composant("modelLow").unwrap()["file"].as_str().unwrap(), "I8");
    let premier = ecrire("mien/Wan22-T2V-Cinema-v20High-fp16.safetensors", "F16");
    let autre = ecrire("mien/Wan22-T2V-Cinema-v19Low-fp16.safetensors", "F16");
    assert!(
        m.versions.utiliser(&texte, &premier).is_err(),
        "le second d'une autre version"
    );
    let second = ecrire("mien/Wan22-T2V-Cinema-v20Low-fp16.safetensors", "F16");
    m.versions.utiliser(&texte, &premier).unwrap();
    let nom = |chemin: &Path| json!(chemin.file_name().unwrap().to_string_lossy());
    let fait = m.versions.applique(&texte);
    assert_eq!(
        (
            &fait.composant("model").unwrap()["file"],
            &fait.composant("modelLow").unwrap()["file"]
        ),
        (&nom(&premier), &nom(&second))
    );
    // Les deux se convertissent, et l'INT8 du premier prend celui du second.
    let pieces = m.versions.a_convertir(&texte, &premier).unwrap();
    assert_eq!(
        pieces.iter().map(|piece| &piece.de).collect::<Vec<_>>(),
        [&premier, &second]
    );
    for piece in &pieces {
        poids(&piece.vers, &en_deux(16), "I8", None);
    }
    m.versions.utiliser(&texte, &pieces[0].vers).unwrap();
    let fait = m.versions.applique(&texte);
    assert_eq!(fait.composant("modelLow").unwrap()["file"], nom(&pieces[1].vers));
    // Son second parti : la paire n'est plus entière, le modèle livré revient.
    for parti in [&second, &pieces[1].vers] {
        fs::remove_file(parti).unwrap();
    }
    assert_eq!(m.versions.applique(&texte), texte);
    assert!(autre.is_file());
}

/// Un auteur ne refait parfois que l'un des deux : la paire que l'utilisateur garde reste, et sa ligne le dit.
#[test]
fn une_paire_deja_choisie_reste_meme_si_ses_noms_different() {
    let m = monde();
    let livre = livre("wan22");
    let ecrire = |nom: &str| {
        let chemin = m.modeles.join(nom);
        poids(&chemin, &en_deux(36), "I8", None);
        chemin
    };
    let premier = ecrire("mien_i2v_high_noise_4step_1030.safetensors");
    let second = ecrire("mien_i2v_low_noise_4step.safetensors");
    assert!(
        m.versions.utiliser(&livre, &premier).is_err(),
        "rien ne dit qu'ils vont ensemble"
    );
    // Choisie avant cette règle.
    let asset = |chemin: &Path, sorte: &str| {
        let dit = chemin.to_string_lossy();
        m.versions.enregistrer(&dit, sorte, "wan22").unwrap()
    };
    let garde = json!({
        "path": premier.to_string_lossy(),
        "asset": asset(&premier, "model"),
        "companion": { "role": "modelLow", "asset": asset(&second, "modelLow"), "path": second.to_string_lossy() },
    });
    let garder = |etat: &mut Map<String, Value>| {
        etat["used"]["wan22"] = garde.clone();
        Ok(true)
    };
    m.versions.changer(garder).unwrap();
    let fait = m.versions.applique(&livre);
    let fichiers = ["model", "modelLow"].map(|role| fait.composant(role).unwrap()["file"].clone());
    assert_eq!(fichiers, [&premier, &second].map(|un| json!(nom_de(un))));
    let liste = m.versions.liste(&livre, None).unwrap();
    let sienne = &liste["versions"][0];
    assert_eq!(
        (&sienne["used"], sienne.get("missing")),
        (&json!(true), None),
        "{liste}"
    );
    assert_eq!(sienne["companion"]["path"], json!(second.to_string_lossy()));
    assert_eq!(
        sienne["kept"],
        "Avec mien_i2v_low_noise_4step.safetensors, comme vous l’aviez choisi : leurs noms ne disent pas qu’ils vont ensemble."
    );
    assert!(m.versions.manque_un_second(&livre, &premier).is_none());
    // La reprendre ne la casse pas.
    m.versions.utiliser(&livre, &premier).unwrap();
    assert_eq!(m.versions.applique(&livre), fait);
    // Son second parti, elle n'est plus entière.
    fs::remove_file(&second).unwrap();
    assert_eq!(m.versions.applique(&livre), livre);
}

/// Choisis hors des dossiers des modèles : le second est cherché à côté du premier.
#[test]
fn une_paire_rangee_ailleurs_sert_avec_son_second_a_cote() {
    let (m, ailleurs) = (monde(), tempfile::tempdir().unwrap());
    let texte = livre("wan22_text");
    let [premier, second] = ["high", "low"].map(|bruit| {
        let chemin = ailleurs
            .path()
            .join(format!("essai_t2v_{bruit}_noise_fp16.safetensors"));
        poids(&chemin, &en_deux(16), "F16", None);
        chemin
    });
    m.versions.ajouter("wan22_text", &premier).unwrap();
    let liste = m.versions.liste(&texte, None).unwrap();
    assert_eq!(liste["versions"].as_array().unwrap().len(), 1, "{liste}");
    assert_eq!(
        liste["versions"][0]["companion"]["path"],
        json!(second.to_string_lossy())
    );
}

#[test]
fn une_version_d_un_workflow_son_fichier_ce_que_sa_recette_regle_les_seconds_vides() {
    let familles = familles();
    let h3 = livre("minimax_h3");
    let mut tenu = h3.objet().clone();
    tenu["components"]["referenceModel"] = json!({ "policy": "fixed", "asset": "old", "file": "old.safetensors" });
    tenu["parameters"]["steps"] = json!({ "policy": "model", "default": 8 });
    let tenu = verifier(&Value::Object(tenu), &familles).unwrap().en_valeur();
    let choix = Choix {
        role: "model".into(),
        asset: "a".into(),
        file: "a.safetensors".into(),
        parameters: json!({ "steps": 20, "unknown": 3 }).as_object().cloned().unwrap(),
        companions: vec!["referenceModel".into()],
        companion: None,
    };
    let fait = avec_version(&tenu, &choix, &familles).unwrap();
    assert_eq!(
        fait.composant("model").map(|c| Value::Object(c.clone())),
        Some(json!({ "policy": "fixed", "asset": "a", "file": "a.safetensors" }))
    );
    assert!(fait.composant("referenceModel").is_none());
    assert_eq!(fait.parametres()["steps"], json!({ "policy": "model", "default": 20 }));
    assert!(!fait.parametres().contains_key("unknown"));
    let zero = Choix {
        parameters: json!({ "steps": 0 }).as_object().cloned().unwrap(),
        companions: Vec::new(),
        ..choix.clone()
    };
    assert!(avec_version(&h3.clone().en_valeur(), &zero, &familles).is_err());
    let douze = Choix {
        parameters: json!({ "steps": 12 }).as_object().cloned().unwrap(),
        companions: Vec::new(),
        ..choix
    };
    assert_eq!(
        avec_version(&h3.en_valeur(), &douze, &familles).unwrap().parametres()["steps"]["value"],
        12
    );
}

#[test]
fn une_version_se_nomme_sans_son_modele_son_format_ni_sa_fabrication() {
    let familles = familles();
    let nom = |famille: &str, fichier: &str| nom_de_version(fichier, familles.manifestes.get(famille));
    for (famille, fichier, attendu) in [
        ("ltx25", PROVIDED, "Distillé"),
        ("ltx25", OWN, "Essai v1.1"),
        ("ltx25", "ltx25_essai_v1.1-fp8_scaled.safetensors", "Essai v1.1"),
        ("minimax_h3", OMNI, "Omni"),
        ("minimax_h3", FAST, "Fastvideo fasth3 v2"),
        ("minimax_h3", FL2VA, "De base"),
        ("seedvr2", "seedvr2_7b_sharp_fp8_e4m3fn.safetensors", "7B Sharp"),
        ("seedvr2", "seedvr2_ema_7b_fp16.safetensors", "7B EMA"),
        ("krea2", "krea2TurboOfficialComfy_krea2TurboInt8.safetensors", "Turbo"),
        ("wan22", "wan2.2_i2v_high_int8_convrot.safetensors", "Image vers vidéo"),
        (
            "ltx25",
            "D:/modeles/LTX-2.5_mon-essai_8steps_pruned.safetensors",
            "Mon essai",
        ),
        ("ltx25", "mon-modele.Q8_0.gguf", "Mon modele"),
        ("ltx25", "cinema-Q4_K_M.gguf", "Cinema"),
        // Converti par Axolithe (`conversion::cible`) : la marque du GGUF reste au milieu du nom.
        ("ltx25", "essai-Q8_0-int8.safetensors", "Essai"),
        ("ltx25", "essai.Q4_K_M-int8.safetensors", "Essai"),
        ("ltx25", "essai-Q5_K_S-int8.safetensors", "Essai"),
        ("ltx25", "essai-IQ4_XS.gguf", "Essai"),
        ("ltx25", "essai-Q3_K_XL-int8.safetensors", "Essai"),
        ("ltx25", "essai_Q6_K.gguf", "Essai"),
        ("ltx25", "essai-F16.gguf", "Essai"),
        ("ltx25", "essai-BF16-int8.safetensors", "Essai"),
        ("ltx25", "essai-FP8.safetensors", "Essai"),
        ("ltx25", "essai_fp8_scaled.safetensors", "Essai"),
        ("ltx25", "essai-INT8.safetensors", "Essai"),
        ("ltx25", "LTX-2.5-dev-Q4_0-int8.safetensors", "Dev"),
        ("krea2", "krea2_portraits_v3-Q8_0-int8.safetensors", "Portraits v3"),
        // Un nom qui ressemble à une marque sans en être une reste entier.
        ("ltx25", "essai_quartz_k2.safetensors", "Essai quartz k2"),
        ("krea2", "krea2_portraits_v3_bf16.safetensors", "Portraits v3"),
        ("ltx25", "ltx25-int8.safetensors", "ltx25-int8"),
        (
            "minimax_h3",
            "minimax_h3_hybrid_fl2va_ref2va_b25-49-int8.safetensors",
            "Hybrid fl2va ref2va b25 49",
        ),
    ] {
        assert_eq!(nom(famille, fichier), attendu, "{fichier}");
    }
    assert_eq!(nom_de_version("portraits_int8.safetensors", None), "Portraits");
}

#[test]
fn une_recette_se_dit_aussi_par_le_nom_et_un_nom_dit_ses_etapes() {
    let familles = familles();
    let manifeste = familles.manifestes.get("minimax_h3").unwrap();
    let (_, spec) = composant_des_versions(manifeste).unwrap();
    let decrit = json!({ "shapes": { "final_layer.video_out.weight": [96, 5376] } });
    let dit = |nom: &str| {
        let recette = recette(spec, &decrit, nom).and_then(|r| r.get("id")).cloned();
        let mut etapes = recette
            .as_ref()
            .and_then(|_| recette_parametres(spec, &decrit, nom))
            .unwrap_or_default();
        etapes.extend(dit_par_le_nom(spec, nom));
        (recette, etapes.get("steps").cloned())
    };
    assert_eq!(dit(FL2VA), (Some(json!("full")), Some(json!(20))));
    assert_eq!(dit(REF2VA), (Some(json!("full")), Some(json!(20))));
    for nom in [
        "FastVideo-H3.safetensors",
        "h3_turbo.safetensors",
        "h3-distilled.safetensors",
    ] {
        assert_eq!(dit(nom), (Some(json!("fast")), Some(json!(8))), "{nom}");
    }
    assert_eq!(dit("h3_4step.safetensors"), (Some(json!("fast")), Some(json!(4))));
    assert_eq!(dit("h3_6-steps.safetensors"), (Some(json!("fast")), Some(json!(6))));
    assert_eq!(dit("h3 12 Steps.safetensors"), (Some(json!("fast")), Some(json!(12))));
    assert_eq!(dit("h3_8steps_v2.gguf"), (Some(json!("fast")), Some(json!(8))));
    for nom in [
        "h3_v2_768p.safetensors",
        "h3_0step.safetensors",
        "h3_2footsteps.safetensors",
        "h3_3stepsister.safetensors",
    ] {
        assert!(dit_par_le_nom(spec, nom).is_empty(), "{nom}");
    }
    let (_, spec_ltx) = composant_des_versions(familles.manifestes.get("ltx25").unwrap()).unwrap();
    assert!(dit_par_le_nom(spec_ltx, "ltx_8step.safetensors").is_empty());
    // Le second fichier d'une recette, par son titre ou son nom, jamais par son dossier.
    let complete = liste_de(spec.get("recipes")).first();
    let titre = |t: &str| json!({ "metadata": { "modelspec.title": t } });
    assert!(est_second(
        complete,
        &titre("MiniMax_H3_Ref2VA"),
        Path::new("x.safetensors")
    ));
    assert!(est_second(complete, &json!({}), Path::new("mon_REF2VA.safetensors")));
    assert!(!est_second(
        complete,
        &titre("minimax_h3_fl2va"),
        Path::new("fl2va.safetensors")
    ));
    assert!(!est_second(
        complete,
        &json!({}),
        &Path::new("ref2va").join("fl2va.safetensors")
    ));
    assert!(!est_second(
        complete,
        &json!({}),
        Path::new("minimax_h3_hybrid_fl2va_ref2va_b25-49-int8.safetensors")
    ));
}

/// Les réglages d'une recette, comme `fait` les prend.
fn recette_parametres(spec: &Value, decrit: &Value, nom: &str) -> Option<Map<String, Value>> {
    recette(spec, decrit, nom).map(|r| objet_de(r.get("parameters")).clone())
}

#[test]
fn chaque_version_garde_ses_reglages_et_ce_qui_est_dit_d_elle() {
    let m = monde();
    let familles = familles();
    let h3 = livre("minimax_h3");
    let mut sien = h3.objet().clone();
    sien["parameters"]["steps"] = json!({ "policy": "fixed", "value": 6 });
    m.versions.garder("h3", OMNI, &Value::Object(sien)).unwrap();
    let garde = m.versions.garde_de("h3", &OMNI.to_uppercase()).unwrap();
    assert_eq!(garde["parameters"]["steps"]["value"], 6);
    assert_eq!(
        avec_reglages(&h3, Some(&garde), &familles).parametres()["steps"]["value"],
        6
    );
    assert_eq!(avec_reglages(&h3, None, &familles), h3);
    m.versions.proposer("h3", OMNI, false).unwrap();
    assert_eq!(m.versions.proposees("h3")[&OMNI.to_lowercase()], false);
    m.versions.oublier("h3").unwrap();
    assert!(m.versions.garde_de("h3", OMNI).is_none());
    assert!(m.versions.proposees("h3").is_empty());
    // Une version seule à télécharger : son identifiant à elle, son nom, livrée et pas prête.
    let seule = m
        .versions
        .version_seule(
            &h3,
            &json!({ "file": FL2VA, "name": "De base", "download": "h3_v0123456789abcdef" }),
        )
        .unwrap();
    assert_eq!(seule.id(), "h3_v0123456789abcdef");
    assert_eq!(seule.nom(), "MiniMax H3 · De base");
    assert!(
        seule.composant("model").unwrap()["asset"]
            .as_str()
            .unwrap()
            .starts_with("version-")
    );
}

/// Un GGUF en-tête seul, ses poids du type `genre` (2 : Q4_0, 8 : Q8_0, 12 : Q4_K, 13 : Q5_K, 14 : Q6_K).
fn poids_en(chemin: &Path, tenseurs: &[(&str, Vec<u64>)], genre: u32) {
    let mut octets = b"GGUF".to_vec();
    octets.extend(3u32.to_le_bytes());
    octets.extend((tenseurs.len() as u64).to_le_bytes());
    octets.extend(0u64.to_le_bytes());
    for (cle, forme) in tenseurs {
        octets.extend((cle.len() as u64).to_le_bytes());
        octets.extend(cle.as_bytes());
        octets.extend((forme.len() as u32).to_le_bytes());
        for taille in forme.iter().rev() {
            octets.extend(taille.to_le_bytes());
        }
        octets.extend(genre.to_le_bytes());
        octets.extend(0u64.to_le_bytes());
    }
    fs::write(chemin, octets).unwrap();
}

/// L'officiel dit pour chaque fichier de la liste, par son nom.
fn officiels(m: &Monde, pipeline: &str) -> Vec<(String, Option<String>)> {
    m.versions.liste(&livre(pipeline), None).unwrap()["versions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            (
                v["file"].as_str().unwrap().to_string(),
                v["official"].as_str().map(str::to_string),
            )
        })
        .collect()
}

#[test]
fn un_gguf_q5_ou_moins_du_modele_livre_dit_son_int8_officiel() {
    for (genre, nom, dit) in [
        (2, "ltx-2.5-22b-distilled-Q4_0.gguf", true),
        (12, "LTX-2.5-distilled.Q4_K_M.gguf", true),
        (13, "ltx2.5_22b_distilled_transformer-Q5_K_S.gguf", true),
        // Q6 et plus : comme avant, quoi que dise le nom.
        (14, "ltx-2.5-22b-distilled-Q6_K.gguf", false),
        (8, "ltx-2.5-22b-distilled-Q4_K_M.gguf", false),
        // Le doute : un mot de plus, ou un mot qui manque.
        (12, "ltx-2.5-22b-distilled-uncensored-Q4_K_M.gguf", false),
        (12, "ltx-2.5-22b-Q4_K_M.gguf", false),
        (12, "mon_modele-Q4_K_M.gguf", false),
    ] {
        let m = monde();
        poids_en(&m.modeles.join(nom), &ltx(), genre);
        assert_eq!(
            officiels(&m, "ltx25"),
            [(nom.to_string(), dit.then(|| PROVIDED.to_string()))],
            "{nom} {genre}"
        );
    }
}

#[test]
fn l_int8_officiel_deja_la_est_dit_aussi_et_une_version_convertie_ne_le_dit_plus() {
    let m = monde();
    let nom = "ltx-2.5-22b-distilled-Q4_K_M.gguf";
    poids(&m.modeles.join(PROVIDED), &ltx(), "I8", None);
    poids_en(&m.modeles.join(nom), &ltx(), 12);
    assert_eq!(
        officiels(&m, "ltx25"),
        [
            (PROVIDED.to_string(), None),
            (nom.to_string(), Some(PROVIDED.to_string()))
        ]
    );
    poids(&cible(&m.modeles.join(nom)), &ltx(), "I8", None);
    assert!(officiels(&m, "ltx25").iter().all(|(_, officiel)| officiel.is_none()));
}

#[test]
fn les_deux_fichiers_d_une_recette_doivent_etre_le_modele_livre() {
    let m = monde();
    let (premier, second) = (
        "minimax_h3_fl2va_pruned-Q4_K_M.gguf",
        "minimax_h3_ref2va_pruned-Q4_K_M.gguf",
    );
    poids_en(&m.modeles.join(premier), &minimax(false), 12);
    poids_en(&m.modeles.join(second), &minimax(false), 12);
    assert_eq!(
        officiels(&m, "minimax_h3"),
        [(premier.to_string(), Some(FL2VA.to_string()))]
    );
    // Le second en Q8, ou retravaillé : rien.
    poids_en(&m.modeles.join(second), &minimax(false), 8);
    let autre = monde();
    poids_en(&autre.modeles.join(premier), &minimax(false), 12);
    poids_en(&autre.modeles.join("MonMix_Ref2VA-Q4_K_M.gguf"), &minimax(false), 12);
    for m in [m, autre] {
        assert_eq!(officiels(&m, "minimax_h3"), [(premier.to_string(), None)]);
    }
}

/// Chaque officiel écrit dans une famille est un INT8 qu'Axolithe livre et sait télécharger.
#[test]
fn chaque_officiel_est_un_int8_qu_axolithe_telecharge() {
    let familles = familles();
    let telechargeables: Value =
        serde_json::from_slice(&fs::read(racine().join("runner/downloads.json")).unwrap()).unwrap();
    let mut vus = 0;
    for (famille, manifeste) in &familles.manifestes {
        let Some((role, spec)) = composant_des_versions(manifeste) else {
            continue;
        };
        for officiel in liste_de(spec.get("official")) {
            let fichier = officiel["file"].as_str().unwrap();
            vus += 1;
            assert!(fichier.to_lowercase().contains("int8"), "{famille}");
            assert!(telechargeables.get(fichier).is_some(), "{famille} {fichier}");
            let livre_avec = livre(famille).composant(role).unwrap()["file"] == fichier;
            let nomme = liste_de(manifeste["model"].get("downloads"))
                .iter()
                .any(|f| f == fichier);
            assert!(livre_avec || nomme, "{famille} {fichier}");
        }
    }
    assert_eq!(vus, 9);
}

/// Un original de Krea 2 en 16 bits : trois blocs qui se réécrivent en INT8, et ce qui reste en 16 bits.
fn original_krea() -> Vec<(&'static str, Vec<u64>)> {
    vec![
        ("first.weight", vec![6144, 64]),
        ("blocks.0.attn.wq.weight", vec![6144, 6144]),
        ("blocks.0.mlp.up.weight", vec![512, 256]),
        ("blocks.1.mlp.up.weight", vec![512, 256]),
        ("blocks.2.mlp.up.weight", vec![512, 256]),
    ]
}

#[test]
fn un_original_en_16_bits_sert_tel_quel_et_peut_se_convertir_en_int8() {
    let m = monde();
    let original = m.modeles.join("krea2_turbo_bf16.safetensors");
    poids(&original, &original_krea(), "BF16", None);
    let krea = livre("krea2");
    let liste = m.versions.liste(&krea, None).unwrap();
    let version = &liste["versions"][0];
    assert_eq!(
        (version["how"].as_str(), version["format"].as_str()),
        (Some("direct"), Some("BF16")),
        "{liste}"
    );
    // Les trois blocs en entiers (leur échelle par ligne et leur note), le reste en 16 bits : ce que le moteur écrit.
    let blocs = 3 * (512 * 256 + 512 * 4 + 72);
    let reste = (6144 * 64 + 6144 * 6144) * 2;
    assert!(version.get("official").is_none(), "{liste}");
    let pieces = m.versions.a_convertir(&krea, &original).unwrap();
    assert_eq!(pieces.len(), 1);
    assert_eq!(
        (pieces[0].octets, pieces[0].vers.clone()),
        (blocs + reste, cible(&original))
    );
    // Converti : l'original le dit, et la version convertie s'ajoute à côté.
    poids(&cible(&original), &original_krea(), "I8", None);
    let liste = m.versions.liste(&krea, None).unwrap();
    let de = liste["versions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["file"] == "krea2_turbo_bf16.safetensors")
        .unwrap();
    assert_eq!(de["converted"], json!(cible(&original).to_string_lossy()));
}

/// Un fichier ajouté d'ailleurs, converti à côté de lui : sa version convertie se liste et se prend comme une autre.
#[test]
fn la_conversion_d_un_fichier_ajoute_d_ailleurs_est_une_de_ses_versions() {
    let m = monde();
    let ailleurs = tempfile::tempdir().unwrap();
    let original = ailleurs.path().join("krea2_perso_bf16.safetensors");
    poids(&original, &original_krea(), "BF16", None);
    poids(&cible(&original), &original_krea(), "I8", None);
    let familles = familles();
    let registre = Arc::new(Registre::new(
        familles.clone(),
        Box::new(DossierSeul(m.modeles.clone())),
        Box::new(|| None),
        None,
        Box::new(|_| Ok(())),
    ));
    let versions = VersionsDesModeles::new(
        familles,
        registre,
        Some(&json!({ "added": { "krea2": [original] } })),
        Box::new(|_| Ok(())),
    );
    let liste = versions.liste(&livre("krea2"), None).unwrap();
    let fichiers: Vec<&str> = liste["versions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        fichiers,
        ["krea2_perso_bf16-int8.safetensors", "krea2_perso_bf16.safetensors"],
        "{liste}"
    );
}

#[test]
fn ce_qui_n_a_rien_a_gagner_ne_propose_aucune_conversion() {
    let m = monde();
    let krea = livre("krea2");
    // Déjà en INT8 ou en FP8 : rien. Un original sans bloc répété : le moteur n'aurait aucune couche à écrire.
    poids(&m.modeles.join("a-int8.safetensors"), &original_krea(), "I8", None);
    poids(&m.modeles.join("b-fp8.safetensors"), &original_krea(), "F8_E4M3", None);
    poids(
        &m.modeles.join("c-seul.safetensors"),
        &original_krea()[..2],
        "BF16",
        None,
    );
    let liste = m.versions.liste(&krea, None).unwrap();
    assert_eq!(liste["versions"].as_array().unwrap().len(), 3, "{liste}");
    assert!(
        m.versions
            .a_convertir(&krea, &m.modeles.join("a-int8.safetensors"))
            .unwrap()
            .is_empty()
    );
    // Un original qu'Axolithe ne sait pas réécrire : il ne dit pas qu'il n'en a pas besoin.
    let refus = m
        .versions
        .a_convertir(&krea, &m.modeles.join("c-seul.safetensors"))
        .unwrap_err();
    assert_eq!(refus.code, Code::ConversionPasEncore);
}
