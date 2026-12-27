//! Le rangement que torchao donne à un fichier quantifié (ceux d'Unsloth, et de quiconque enregistre ainsi un modèle de
//! diffusers), ramené à celui que le moteur lit. Connu une fois, pour toutes les familles.
//!
//! Là où il est quantifié, un tel fichier n'a pas de `<couche>.weight` mais `<couche>._weight_qdata` et
//! `<couche>._weight_scale`, et dit dans son en-tête, sous le nom du poids, ce qu'ils sont. Les nombres sont ceux des autres
//! fichiers : seuls les noms et la note changent. Le moteur lit les mêmes en-têtes de la même façon
//! (`runner/models/torchao.py`) et refuse les mêmes : un autre type, d'autres blocs, un tenseur ou un réglage de plus, une
//! rotation inconnue. Pris pour ce que nous connaissons, un tel fichier ferait une image de bruit sans rien dire.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value, json};

const RANGE: &str = "._weight_qdata";
/// Ce qu'une couche range à côté de ce qu'elle stocke, et son nom pour le moteur.
const A_COTE: [(&str, &str); 3] = [
    ("qdata", ".weight"),
    ("scale", ".weight_scale"),
    ("zero_point", ".weight_zero_point"),
];
/// Les types lus, le nom du format pour le moteur, et le type du tenseur stocké.
const TYPES: [(&str, &str, &str); 2] = [
    ("Int8Tensor", "int8_tensorwise", "I8"),
    ("Float8Tensor", "float8_e4m3fn", "F8_E4M3"),
];
/// Ce qu'un type dit de lui sans que le poids en dépende.
const SANS_EFFET: [&str; 6] = [
    "act_quant_kwargs",
    "reduce_range",
    "mm_config",
    "kernel_preference",
    "dtype",
    "block_size",
];
/// La rotation qu'Unsloth note pour le fichier entier (« INT8-ConvRot ») : celle du moteur.
const ROTATION: &str = "convrot_hadamard_v1";
const TOURNE: [&str; 3] = ["rotat", "convrot", "hadamard"];
/// Ce que le même outil met devant le nom d'un poids qui n'est dans aucune couche.
const RACINE: &str = "unsloth_root::";

/// Pourquoi un en-tête n'est pas lu : le format qu'il a, tel qu'un refus le dit.
pub type Refus = String;

fn dit(texte: Option<&Value>) -> Map<String, Value> {
    texte
        .and_then(Value::as_str)
        .and_then(|texte| serde_json::from_str::<Map<String, Value>>(texte).ok())
        .unwrap_or_default()
}

/// Une couche quantifiée : le format que le moteur lui connaît, et la largeur de ses lignes.
struct Couche {
    format: &'static str,
    colonnes: u64,
}

fn couche(dit: &Map<String, Value>, tenus: &HashMap<&str, &Value>) -> Result<Couche, Refus> {
    let genre = dit.get("_type").and_then(Value::as_str).unwrap_or("sans description");
    let Some((_, format, stocke)) = TYPES.iter().find(|(type_, ..)| *type_ == genre) else {
        return Err(format!("torchao {genre}"));
    };
    let incomplet = || format!("torchao {genre} incomplet");
    let donnees = dit.get("_data").and_then(Value::as_object).ok_or_else(incomplet)?;
    let parts: HashSet<&str> = dit
        .get("_tensor_data_names")
        .and_then(Value::as_array)
        .ok_or_else(incomplet)?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mut autres: Vec<&str> = donnees
        .iter()
        .filter(|(_, valeur)| !valeur.is_null())
        .map(|(nom, _)| nom.as_str())
        .filter(|nom| !SANS_EFFET.contains(nom))
        .chain(
            parts
                .iter()
                .copied()
                .filter(|part| !A_COTE.iter().any(|(connu, _)| connu == part)),
        )
        .collect();
    if !autres.is_empty() {
        autres.sort_unstable();
        return Err(format!("torchao {genre} ({})", autres.join(", ")));
    }
    let forme = |part: &str| tenus.get(part)?.get("shape")?.as_array().cloned();
    let (Some(qdata), Some(echelle)) = (forme("qdata"), forme("scale")) else {
        return Err(incomplet());
    };
    if parts != tenus.keys().copied().collect() {
        return Err(incomplet());
    }
    let nombres: Vec<u64> = qdata.iter().filter_map(Value::as_u64).collect();
    let bloc = donnees.get("block_size").cloned().unwrap_or_default();
    let [lignes, colonnes] = nombres[..] else {
        return Err(format!("torchao {genre} par blocs de {bloc}"));
    };
    // Une échelle par ligne, ou une pour toute la matrice.
    let attendue = if bloc == json!([1, colonnes]) {
        lignes
    } else if bloc == json!([lignes, colonnes]) {
        1
    } else {
        return Err(format!("torchao {genre} par blocs de {bloc}"));
    };
    if Value::Array(echelle) != json!([attendue, 1]) {
        return Err(incomplet());
    }
    let sien = tenus.get("qdata").and_then(|tenseur| tenseur.get("dtype"));
    if sien.and_then(Value::as_str) != Some(*stocke) {
        return Err(format!("torchao {genre} dans un autre type"));
    }
    Ok(Couche { format, colonnes })
}

/// Les couches tournées, et la largeur de leurs groupes, d'après ce que le fichier dit de lui.
fn rotations(metadonnees: &Map<String, Value>, couches: &HashMap<&str, Couche>) -> Result<HashMap<String, u64>, Refus> {
    let inconnue = || "torchao avec une rotation inconnue".to_string();
    let mut tournees = HashMap::new();
    for (nom, texte) in metadonnees {
        let mut dit = dit(Some(texte));
        let genre = dit.remove("activation_rotation").filter(|valeur| !valeur.is_null());
        let groupe = dit
            .remove("activation_rotation_group")
            .filter(|valeur| !valeur.is_null());
        let noms = dit
            .remove("activation_rotation_fqns")
            .filter(|valeur| !valeur.is_null());
        let reste = if dit.is_empty() && (genre.is_some() || groupe.is_some() || noms.is_some()) {
            String::new()
        } else if dit.is_empty() {
            texte.as_str().unwrap_or_default().to_lowercase()
        } else {
            Value::Object(dit).to_string().to_lowercase()
        };
        if TOURNE
            .iter()
            .any(|mot| reste.contains(mot) || nom.to_lowercase().contains(mot))
        {
            return Err(inconnue());
        }
        if genre.is_none() && groupe.is_none() && noms.is_none() {
            continue;
        }
        // Une puissance de quatre : ce dont la matrice est faite.
        let groupe = groupe
            .and_then(|valeur| valeur.as_u64())
            .filter(|groupe| *groupe > 1 && groupe.is_power_of_two() && groupe.trailing_zeros() % 2 == 0)
            .ok_or_else(inconnue)?;
        let noms = noms.and_then(|noms| noms.as_array().cloned()).unwrap_or_default();
        if genre.as_ref().and_then(Value::as_str) != Some(ROTATION) || noms.is_empty() {
            return Err(inconnue());
        }
        for nom in &noms {
            let nom = nom.as_str().unwrap_or_default();
            if !couches
                .get(nom)
                .is_some_and(|couche| couche.format == "int8_tensorwise" && couche.colonnes % groupe == 0)
            {
                return Err(inconnue());
            }
            tournees.insert(nom.to_string(), groupe);
        }
    }
    Ok(tournees)
}

/// L'en-tête d'un safetensors dans le rangement du moteur ; tel quel quand il n'est pas de torchao.
pub fn arranger(entete: Map<String, Value>) -> Result<Map<String, Value>, Refus> {
    if !entete.keys().any(|nom| nom.ends_with(RANGE)) {
        return Ok(entete);
    }
    let mut metadonnees = entete
        .get("__metadata__")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut noms: HashMap<String, String> = HashMap::new();
    let mut couches: HashMap<&str, Couche> = HashMap::new();
    for nom in entete.keys() {
        let Some(sienne) = nom.strip_suffix(RANGE) else {
            continue;
        };
        let mut tenus = HashMap::new();
        for (part, a_nous) in A_COTE {
            let sien = format!("{sienne}._weight_{part}");
            if let Some(tenseur) = entete.get(&sien) {
                tenus.insert(part, tenseur);
                noms.insert(sien, format!("{sienne}{a_nous}"));
            }
        }
        let dit = dit(metadonnees.remove(&format!("{sienne}.weight")).as_ref());
        couches.insert(sienne, couche(&dit, &tenus)?);
    }
    // Ce que le fichier dit de ses autres tenseurs : qu'ils sont ordinaires.
    for nom in entete.keys().filter(|nom| nom.as_str() != "__metadata__") {
        let dit = dit(metadonnees.remove(nom).as_ref());
        match dit.get("_type").and_then(Value::as_str) {
            None | Some("Tensor") if noms.contains_key(nom) || !nom.contains("._weight_") => {}
            autre => return Err(format!("torchao {}", autre.unwrap_or("inconnu"))),
        }
    }
    let tournees = rotations(&metadonnees, &couches)?;
    let notes: Map<String, Value> = couches
        .iter()
        .map(|(nom, couche)| {
            let note = match tournees.get(*nom) {
                Some(groupe) => json!({ "format": couche.format, "convrot": true, "convrot_groupsize": groupe }),
                None => json!({ "format": couche.format }),
            };
            ((*nom).to_string(), note)
        })
        .collect();
    let note = json!({ "format_version": "1.0", "layers": notes }).to_string();
    metadonnees.insert("_quantization_metadata".into(), json!(note));
    if noms.values().any(|nom| entete.contains_key(nom)) {
        return Err("torchao en double".into());
    }
    let mut sortie: Map<String, Value> = entete
        .into_iter()
        .map(|(nom, tenseur)| {
            let nom = noms.remove(&nom).unwrap_or(nom);
            (nom.strip_prefix(RACINE).map(str::to_string).unwrap_or(nom), tenseur)
        })
        .collect();
    sortie.insert("__metadata__".into(), Value::Object(metadonnees));
    Ok(sortie)
}

#[cfg(test)]
mod essais;
