use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::json;

use super::*;

fn objet(valeur: Value) -> Map<String, Value> {
    valeur.as_object().unwrap().clone()
}

fn noms(spec: &Value, siens: &[&str]) -> Vec<String> {
    let tenseurs = siens.iter().map(|nom| ((*nom).to_string(), json!([1]))).collect();
    renommes(spec.as_object().unwrap(), &tenseurs)
        .unwrap()
        .into_iter()
        .map(|(nom, _)| nom.into_owned())
        .collect()
}

#[test]
fn un_prefixe_part_et_le_premier_debut_qui_convient_est_remplace() {
    // La même règle et les mêmes noms que l'essai du moteur (runner/tests/test_naming.py).
    let spec = json!({ "naming": {
        "prefixes": ["model.", "other."],
        "renames": [["block{}.sub{}.", "blocks.{}.{}."], ["block{}.", "blocks.{}.last."]],
    } });
    for prefixe in ["model.", "other.", ""] {
        let siens: Vec<String> = ["block12.sub3.weight", "block4.weight", "block.weight", "first.block2.x"]
            .iter()
            .map(|nom| format!("{prefixe}{nom}"))
            .collect();
        let siens: Vec<&str> = siens.iter().map(String::as_str).collect();
        assert_eq!(
            noms(&spec, &siens),
            [
                "blocks.12.3.weight",
                "blocks.4.last.weight",
                "block.weight",
                "first.block2.x"
            ]
        );
    }
    assert_eq!(noms(&spec, &["other.a", "model.b", "c"]), ["other.a", "b", "c"]);
    // Sans règle, rien ne change ; ce que le fichier dit de lui n'est pas un poids.
    assert_eq!(noms(&json!({}), &["model.a"]), ["model.a"]);
    let dit = objet(json!({ "__metadata__": { "by": "x" }, "model.a": [1] }));
    let suite = renommes(spec.as_object().unwrap(), &dit).unwrap();
    assert_eq!(
        suite,
        [
            ("__metadata__".into(), &json!({ "by": "x" })),
            ("a".into(), &json!([1]))
        ]
    );
}

#[test]
fn deux_noms_du_meme_poids_refusent_le_fichier() {
    let spec = objet(json!({ "naming": { "renames": [["block{}.last.", "blocks.{}."], ["block{}.", "blocks.{}."]] } }));
    let tenseurs = objet(json!({ "block1.last.x": [1], "block1.x": [1] }));
    assert_eq!(renommes(&spec, &tenseurs), None);
}

#[test]
fn ce_qu_une_signature_demande() {
    let tenseurs = objet(json!({
        "__metadata__": { "fiche": "{}", "nombre": 3 },
        "a.weight": { "dtype": "F32", "shape": [4, 8] },
        "b.0.weight": { "dtype": "F32", "shape": [2] },
    }));
    let tenseurs = renommes(&Map::new(), &tenseurs).unwrap();
    let oui = |entree: Value| manque(&tenseurs, Some(&json!([entree]))).is_none();
    assert!(oui(json!({ "key": "^a\\.", "shape": [null, 8] })));
    assert!(!oui(json!({ "key": "^a\\.", "shape": [8, 8] })));
    assert!(!oui(json!({ "key": "^a\\.", "absent": true })));
    assert!(oui(json!({ "metadata": "fiche" })));
    assert!(!oui(json!({ "metadata": "nombre" })), "un texte est attendu");
    assert!(!oui(json!({ "metadata": "autre" })));
    let ou =
        |taille: u32| json!({ "any": [[{ "key": "^a", "shape": [taille, 8] }], [{ "key": "^b" }, { "key": "^c" }]] });
    assert!(oui(ou(4)) && !oui(ou(5)));
    assert!(oui(json!({ "only": "^(?:a|b\\.\\d)\\.weight$" })));
    assert!(!oui(json!({ "only": "^a\\.weight$" })));
    assert!(!oui(json!({ "only": "(" })), "un motif illisible ne reconnaît rien");
    assert!(manque(&tenseurs, None).is_none());
}

fn moteur() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../runner")
}

fn lu(chemin: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(chemin).unwrap()).unwrap()
}

/// Les noms d'un en-tête d'essai, chaque « [a-b] » écrit en entier.
fn etales(court: &Map<String, Value>) -> Map<String, Value> {
    let repete = motif(r"\[(\d+)-(\d+)\]").unwrap();
    let mut sortie = Map::new();
    for (nom, valeur) in court {
        let Some(bornes) = repete.captures(nom) else {
            sortie.insert(nom.clone(), valeur.clone());
            continue;
        };
        let entier = bornes.get(0).unwrap();
        for rang in bornes[1].parse::<u32>().unwrap()..=bornes[2].parse().unwrap() {
            let un = format!("{}{rang}{}", &nom[..entier.start()], &nom[entier.end()..]);
            sortie.extend(etales(&Map::from_iter([(un, valeur.clone())])));
        }
    }
    sortie
}

/// L'en-tête d'un fichier public, et le format que ses notes disent.
fn entete(nom: &str) -> (Map<String, Value>, String) {
    let tenu = lu(&moteur().join(format!("tests/fixtures/modeles/{nom}.json")));
    let couches = tenu
        .get("layers")
        .and_then(Value::as_object)
        .map(etales)
        .unwrap_or_default();
    let mut entete = Map::new();
    let mut metadonnees = tenu
        .get("metadata")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if !couches.is_empty() {
        let layers: Map<String, Value> = couches
            .into_iter()
            .map(|(couche, format)| (couche, json!({ "format": format })))
            .collect();
        metadonnees.insert(
            "_quantization_metadata".into(),
            json!(json!({ "layers": layers }).to_string()),
        );
    }
    // Un fichier de torchao dit ce qu'est chacune de ses couches ; un d'Unsloth, celles qu'il a tournées.
    for (couche, dit) in tenu
        .get("torchao")
        .and_then(Value::as_object)
        .map(etales)
        .unwrap_or_default()
    {
        metadonnees.insert(couche, json!(dit.to_string()));
    }
    if let Some(mut dit) = tenu.get("unsloth").cloned() {
        if let Some(noms) = dit.get("activation_rotation_fqns").and_then(Value::as_array) {
            let noms = noms.iter().map(|nom| (nom.as_str().unwrap().to_string(), json!(null)));
            dit["activation_rotation_fqns"] = json!(etales(&noms.collect()).keys().collect::<Vec<_>>());
        }
        metadonnees.insert("unsloth_metadata".into(), json!(dit.to_string()));
    }
    if !metadonnees.is_empty() {
        entete.insert("__metadata__".into(), Value::Object(metadonnees));
    }
    for (cle, tenseur) in etales(tenu["tensors"].as_object().unwrap()) {
        entete.insert(cle, json!({ "dtype": tenseur[0], "shape": tenseur[1] }));
    }
    let entete = crate::torchao::arranger(entete).unwrap();
    let format = crate::fichiers::format_d_un_entete(&entete, tenu.get("note"));
    (entete, format)
}

#[test]
fn chaque_fichier_public_est_pris_pour_ce_qu_il_est_et_pour_rien_d_autre() {
    // Les réponses du moteur sur les mêmes en-têtes (runner/tests/test_naming.py) : aucun des deux ne contredit l'autre.
    let verdicts: BTreeMap<String, Vec<String>> =
        serde_json::from_value(lu(&moteur().join("tests/fixtures/modeles-verdicts.json"))).unwrap();
    assert!(verdicts.len() > 60);
    let familles = crate::familles::lire(&moteur().join("families")).unwrap();
    // Les composants que le moteur juge d'un en-tête seul.
    let mut juges: Vec<&String> = verdicts.values().flatten().collect();
    juges.sort();
    juges.dedup();
    assert!(juges.len() >= 14, "{juges:?}");
    let mut ecarts = Vec::new();
    for (nom, attendus) in &verdicts {
        let (entete, format) = entete(nom);
        for composant in &juges {
            let (famille, role) = composant.split_once('.').unwrap();
            let spec = familles.manifestes[famille]["components"][role].as_object().unwrap();
            let lisible = !spec.contains_key("reads") || crate::fichiers::LUS.contains(&format.as_str());
            let pris = lisible && crate::registre::juger(spec, famille, role, &entete).is_ok();
            if pris != attendus.contains(composant) {
                ecarts.push(format!("{nom} ({format}) comme {composant} : le serveur dit {pris}"));
            }
        }
    }
    assert!(ecarts.is_empty(), "{ecarts:#?}");
}
