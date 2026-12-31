use std::path::Path;

use serde_json::json;

use super::*;
use crate::familles;

fn noms(fichiers: &[&str]) -> Vec<String> {
    fichiers.iter().map(ToString::to_string).collect()
}

fn inventee() -> Value {
    json!({ "loras": { "max": 8, "ignore": "nord[ _]?est", "parts": {
        "a": { "component": "un", "label": "le nord", "match": "(?:^|[^a-z])nord(?:[^a-z]|$)" },
        "b": { "component": "deux", "label": "le sud", "match": "(?:^|[^a-z])sud(?:[^a-z]|$)" }
    } } })
}

#[test]
fn le_bloc_de_la_fiche_suffit() {
    assert!(pris(Some(&json!({ "loras": { "max": 1 } }))));
    for sans in [json!({}), json!({ "loras": { "max": 0 } }), json!({ "styles": true })] {
        assert!(!pris(Some(&sans)), "{sans}");
        assert!(Moities::de(Some(&sans)).is_none());
    }
    assert!(!pris(None));
}

#[test]
fn les_deux_moities_d_un_lora_font_une_ligne() {
    let fiche = inventee();
    let moities = Moities::de(Some(&fiche)).unwrap();
    let liste = noms(&[
        "a\\encre_SUD_r16.safetensors",
        "a\\Encre_nord_r16.safetensors",
        "b\\encre_nord_r16.safetensors",
        "grain.safetensors",
        "nordique.safetensors",
        "pluie-nord_est-sud.safetensors",
        "les deux nord sud.safetensors",
    ]);
    let ligne = |fichiers: &[&str], nom: Option<&str>, seule: Option<(&str, &str)>| Ligne {
        fichiers: noms(fichiers),
        nom: nom.map(str::to_string),
        seule: seule.map(|(a, b)| (a.to_string(), b.to_string())),
    };
    assert_eq!(
        moities.lignes(&liste),
        [
            // Dans l'ordre des modèles, quel que soit celui de la liste ; d'un autre dossier, un autre LoRA.
            ligne(&[&liste[1], &liste[0]], Some("encre_r16"), None),
            ligne(&[&liste[2]], None, Some(("le nord", "le sud"))),
            ligne(&[&liste[3]], None, None),
            ligne(&[&liste[4]], None, None),
            ligne(&[&liste[5]], None, Some(("le sud", "le nord"))),
            ligne(&[&liste[6]], None, None),
        ]
    );
    // Nommé par l'une ou par l'autre : les deux, une seule force.
    for nom in [&liste[0], &liste[1]] {
        assert_eq!(moities.fichiers_de(nom, &liste), [liste[1].clone(), liste[0].clone()]);
    }
    assert_eq!(moities.fichiers_de("parti.safetensors", &liste), ["parti.safetensors"]);
}

/// Le moteur donne chaque moitié au modèle qu'elle nomme par la même règle (runner/tests/test_adapters.py).
#[test]
fn les_fiches_livrees_disent_leurs_moities() {
    let familles = familles::lire(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../runner/families")).unwrap();
    let mut vues = 0;
    for (nom, manifeste) in &familles.manifestes {
        let Some(parties) = manifeste.pointer("/loras/parts").and_then(Value::as_object) else {
            continue;
        };
        vues += 1;
        let moities = Moities::de(Some(manifeste)).unwrap_or_else(|| panic!("{nom} : un motif ne se lit pas"));
        for dite in parties.values() {
            assert!(
                manifeste["components"]
                    .get(dite["component"].as_str().unwrap())
                    .is_some()
            );
        }
        for (un, deux) in [
            ("style_t2v_high_noise_r16", "style_t2v_low_noise_r16"),
            ("Style-HighNoise-3", "Style-LowNoise-3"),
            ("style_HN", "style_LN"),
            ("style high low_vram", "style low low_vram"),
        ] {
            let liste = noms(&[&format!("{un}.safetensors"), &format!("{deux}.safetensors")]);
            let lignes = moities.lignes(&liste);
            assert_eq!((lignes.len(), &lignes[0].fichiers), (1, &liste), "{nom} : {un}");
        }
        assert_eq!(
            moities
                .lignes(&noms(&["flow_slow.safetensors", "x_low_vram.safetensors"]))
                .len(),
            2
        );
    }
    assert!(vues >= 3);
}
