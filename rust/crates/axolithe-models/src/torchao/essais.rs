use super::*;

/// L'en-tête d'un fichier d'une couche quantifiée, « a », et d'une ordinaire, « b ».
fn fichier(
    changer: impl FnOnce(&mut Map<String, Value>, &mut Map<String, Value>, &mut Map<String, Value>),
) -> Map<String, Value> {
    let mut dit = json!({
        "_type": "Int8Tensor",
        "_data": { "block_size": [1, 512], "act_quant_kwargs": { "_type": "x" }, "reduce_range": false, "act_pre_scale": null },
        "_tensor_data_names": ["qdata", "scale", "zero_point"],
    })
    .as_object()
    .unwrap()
    .clone();
    let mut fichier =
        json!({ "activation_rotation": ROTATION, "activation_rotation_group": 256, "activation_rotation_fqns": ["a"] })
            .as_object()
            .unwrap()
            .clone();
    let mut entete = json!({
        "a._weight_qdata": { "dtype": "I8", "shape": [16, 512] },
        "a._weight_scale": { "dtype": "F32", "shape": [16, 1] },
        "a._weight_zero_point": { "dtype": "I8", "shape": [16, 1] },
        "b.weight": { "dtype": "BF16", "shape": [4, 4] },
    })
    .as_object()
    .unwrap()
    .clone();
    changer(&mut dit, &mut fichier, &mut entete);
    entete.insert(
        "__metadata__".into(),
        json!({
            "a.weight": Value::Object(dit).to_string(),
            "b.weight": "{\"_type\": \"Tensor\"}",
            "unsloth_metadata": Value::Object(fichier).to_string(),
            "par": "x",
        }),
    );
    entete
}

#[test]
fn un_fichier_de_torchao_prend_les_noms_et_la_note_des_autres() {
    let lu = arranger(fichier(|_, _, _| {})).unwrap();
    let mut noms: Vec<&String> = lu.keys().collect();
    noms.sort();
    assert_eq!(
        noms,
        [
            "__metadata__",
            "a.weight",
            "a.weight_scale",
            "a.weight_zero_point",
            "b.weight"
        ]
    );
    let metadonnees = lu["__metadata__"].as_object().unwrap();
    assert!(!metadonnees.contains_key("a.weight") && metadonnees["par"] == "x");
    let note: Value = serde_json::from_str(metadonnees["_quantization_metadata"].as_str().unwrap()).unwrap();
    assert_eq!(
        note["layers"],
        json!({ "a": { "format": "int8_tensorwise", "convrot": true, "convrot_groupsize": 256 } })
    );
    // Sans rotation, rien ne l'annonce ; un fichier d'un autre rangement revient tel quel.
    let droit = arranger(fichier(|_, fichier, _| fichier.clear())).unwrap();
    assert!(!droit["__metadata__"].to_string().contains("convrot"));
    let autre = json!({ "a.weight": { "dtype": "F32", "shape": [2] } })
        .as_object()
        .unwrap()
        .clone();
    assert_eq!(arranger(autre.clone()), Ok(autre));
}

#[test]
fn ce_qui_n_est_pas_connu_est_refuse_par_son_nom() {
    type Changer = fn(&mut Map<String, Value>, &mut Map<String, Value>, &mut Map<String, Value>);
    let cas: [(&str, Changer); 11] = [
        ("torchao Int4Tensor", |dit, _, _| {
            dit["_type"] = json!("Int4Tensor");
        }),
        ("torchao sans description", |dit, _, _| dit.clear()),
        ("torchao Int8Tensor (act_pre_scale)", |dit, _, _| {
            dit["_data"]["act_pre_scale"] = json!(2);
        }),
        ("torchao Int8Tensor (act_scale)", |dit, _, _| {
            dit["_tensor_data_names"] = json!(["qdata", "scale", "zero_point", "act_scale"]);
        }),
        ("torchao Int8Tensor incomplet", |_, _, entete| {
            entete.remove("a._weight_scale");
        }),
        ("torchao Int8Tensor par blocs de [1,256]", |dit, _, _| {
            dit["_data"]["block_size"] = json!([1, 256]);
        }),
        ("torchao Int8Tensor dans un autre type", |_, _, entete| {
            entete["a._weight_qdata"]["dtype"] = json!("F8_E4M3");
        }),
        ("torchao avec une rotation inconnue", |_, fichier, _| {
            fichier["activation_rotation"] = json!("quarot");
        }),
        ("torchao avec une rotation inconnue", |_, fichier, _| {
            fichier["activation_rotation_group"] = json!(1024);
        }),
        ("torchao avec une rotation inconnue", |_, fichier, _| {
            fichier["activation_rotation_fqns"] = json!(["a", "b"]);
        }),
        ("torchao avec une rotation inconnue", |_, fichier, _| {
            *fichier = json!({ "weight_rotation": "x" }).as_object().unwrap().clone();
        }),
    ];
    for (raison, changer) in cas {
        assert_eq!(arranger(fichier(changer)).unwrap_err(), raison);
    }
}
