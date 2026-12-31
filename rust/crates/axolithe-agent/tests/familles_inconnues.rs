//! Aucun modèle n'est connu par son identifiant : les familles livrées, renommées, sont traitées exactement comme
//! sous leur nom (le Studio, les actions, les modèles de la Bobine, les outils du chat). Aucun identifiant n'est écrit
//! ici.

#![allow(clippy::unwrap_used, reason = "des essais : un échec fait tomber l'essai")]

use std::fs;
use std::path::{Path, PathBuf};

use axolithe_agent::catalogue::{Catalogue, ContexteStudio};
use axolithe_agent::formulation::Formulation;
use axolithe_models::familles::Familles;
use serde_json::{Map, Value, json};

fn racine() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// Les workflows livrés, tous prêts.
fn livres() -> Vec<Value> {
    let mut noms: Vec<PathBuf> = fs::read_dir(racine().join("runner/workflows"))
        .unwrap()
        .map(|entree| entree.unwrap().path())
        .filter(|chemin| chemin.extension().is_some_and(|e| e == "json"))
        .collect();
    noms.sort();
    noms.iter()
        .map(|chemin| {
            let mut workflow: Value = serde_json::from_str(&fs::read_to_string(chemin).unwrap()).unwrap();
            workflow["ready"] = json!(true);
            workflow["builtin"] = json!(true);
            workflow
        })
        .collect()
}

/// Ce que le serveur dit de ces familles et de ces workflows, à la page et au modèle du chat.
fn dit(familles: &Familles, workflows: &[Value]) -> String {
    let catalogue = Catalogue { workflows, familles };
    let capacites: Map<String, Value> = familles
        .manifestes
        .iter()
        .filter(|(_, manifeste)| manifeste.get("reach").is_some())
        .map(|(famille, _)| (famille.clone(), json!({ "ready": true, "maxPixels": 7_000_000 })))
        .collect();
    let studio = catalogue.studio(ContexteStudio {
        capacites: Some(&capacites),
        ..ContexteStudio::default()
    });
    let chat: Vec<Value> = [Formulation::Rails, Formulation::Capable]
        .into_iter()
        .flat_map(|formulation| catalogue.definitions(None, formulation).outils)
        .collect();
    serde_json::to_string(&json!([
        studio,
        catalogue.actions(),
        catalogue.modeles_video(true, &serde_json::Map::new()),
        chat
    ]))
    .unwrap()
}

#[test]
fn des_familles_renommees_sont_traitees_comme_sous_leur_nom() {
    let familles = axolithe_models::familles::lire(&racine().join("runner/families")).unwrap();
    let workflows = livres();
    let autre = |nom: &str| format!("x{nom}");
    let mut renommees = Familles::default();
    for (nom, famille) in &familles.familles {
        let mut manifeste = familles.manifestes[nom].clone();
        manifeste["family"] = json!(autre(nom));
        let mut famille = famille.clone();
        famille.family = autre(nom);
        renommees.familles.insert(autre(nom), famille);
        renommees.manifestes.insert(autre(nom), manifeste);
    }
    let sous_leur_nom = workflows.clone();
    let renommes: Vec<Value> = workflows
        .into_iter()
        .map(|mut workflow| {
            let pipeline = workflow["pipeline"].as_str().unwrap().to_string();
            workflow["pipeline"] = json!(autre(&pipeline));
            workflow
        })
        .collect();
    let mut attendu = dit(&familles, &sous_leur_nom);
    let mut obtenu = dit(&renommees, &renommes);
    // Les nouveaux identifiants rendus à leurs noms, les plus longs d'abord (l'un peut commencer un autre).
    let mut noms: Vec<&String> = familles.familles.keys().collect();
    noms.sort_by_key(|nom| std::cmp::Reverse(nom.len()));
    for nom in noms {
        obtenu = obtenu.replace(&autre(nom), nom);
    }
    // Le premier endroit qui diffère, plutôt que des centaines de milliers de signes.
    let ecart = attendu
        .bytes()
        .zip(obtenu.bytes())
        .position(|(a, b)| a != b)
        .or_else(|| (attendu.len() != obtenu.len()).then(|| attendu.len().min(obtenu.len())));
    if let Some(ici) = ecart {
        let debut = ici.saturating_sub(120);
        let extrait = |texte: &mut String| {
            String::from_utf8_lossy(&texte.as_bytes()[debut..(ici + 120).min(texte.len())]).into_owned()
        };
        panic!(
            "sous son nom : {}\nrenommée : {}",
            extrait(&mut attendu),
            extrait(&mut obtenu)
        );
    }
}

/// Un modèle qui refait son agrandissement (`repeats` dans sa fiche) le dit à la page, quel que soit le nom du modèle et du réglage.
#[test]
fn un_reglage_qui_refait_l_agrandissement_se_dit_par_la_fiche() {
    let livrees = axolithe_models::familles::lire(&racine().join("runner/families")).unwrap();
    let (nom, reglage) = livrees
        .manifestes
        .iter()
        .find_map(|(nom, manifeste)| {
            let reglages = manifeste["parameters"].as_object()?;
            let (cle, _) = reglages.iter().find(|(_, spec)| spec.get("repeats").is_some())?;
            Some((nom.clone(), cle.clone()))
        })
        .expect("un modèle livré qui refait son agrandissement");
    let mut workflow = livres().into_iter().find(|w| w["pipeline"] == json!(nom)).unwrap();
    let annoncees = |workflow: &Value, familles: &Familles| {
        let workflows = std::slice::from_ref(workflow);
        let studio = Catalogue { workflows, familles }.studio(ContexteStudio::default());
        let ecrit = serde_json::to_string(&studio).unwrap();
        ecrit.contains("\"passes\":2")
    };
    assert!(!annoncees(&workflow, &livrees));
    workflow["parameters"][&reglage] = json!({ "policy": "fixed", "value": 2 });
    assert!(annoncees(&workflow, &livrees));
    // Sans la clé, le même réglage n'annonce rien.
    let mut muettes = livrees.clone();
    let muette = muettes.manifestes.get_mut(&nom).unwrap();
    muette["parameters"][&reglage]
        .as_object_mut()
        .unwrap()
        .remove("repeats");
    assert!(!annoncees(&workflow, &muettes));
}
