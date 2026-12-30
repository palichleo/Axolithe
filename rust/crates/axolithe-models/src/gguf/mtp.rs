//! Certaines conversions annoncent une couche MTP (la tête qui devine les jetons suivants) sans en donner les poids.
//! llama.cpp les lit telles quelles depuis longtemps ; un moteur plus ancien les refuse, et les ouvre avec deux
//! valeurs remplacées au lancement (`--override-kv`). Le fichier n'est jamais réécrit, ni copié.

use serde_json::{Map, Value};

use super::Disposition;
use crate::moe::PAR_VALEUR;

/// Ce que llama.cpp lit d'une conversation en une fois (`--batch-size`), tant que personne ne le change.
pub(super) const LOT: f64 = 2048.0;
const MIO: f64 = 1_048_576.0;
/// Ce que llama.cpp prend de plus autour d'elle, et par jeton de contexte.
const AUTOUR: f64 = 32.0 * MIO;
const AUTOUR_D_UN_JETON: f64 = 40.0;

/// Les couches MTP que ce modèle annonce (`<architecture>.nextn_predict_layers`).
fn annoncees(disposition: &Disposition) -> u64 {
    disposition
        .metadonnees
        .get(&format!("{}.nextn_predict_layers", disposition.architecture))
        .and_then(Value::as_u64)
        .unwrap_or(0)
}

/// Le modèle a une tête MTP, poids compris : la règle de llama.cpp, son tenseur `nextn.eh_proj`.
pub fn present(disposition: &Disposition) -> bool {
    annoncees(disposition) > 0
        && disposition
            .tenseurs
            .keys()
            .any(|nom| nom.ends_with(".nextn.eh_proj.weight"))
}

/// Un nombre, plus grand que zéro, que l'en-tête d'un modèle dit de lui.
pub(super) fn nombre(architecture: &str, metadonnees: &Map<String, Value>, cle: &str) -> Option<f64> {
    metadonnees
        .get(&format!("{architecture}.{cle}"))
        .and_then(Value::as_f64)
        .filter(|nombre| *nombre > 0.0)
}

/// Comment ce qui devine garde sa mémoire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Garde {
    Seize,
    /// Comme son modèle.
    Huit,
}

impl Garde {
    /// Les octets d'une valeur.
    pub(super) fn pese(self) -> f64 {
        match self {
            Garde::Seize => 2.0,
            Garde::Huit => PAR_VALEUR,
        }
    }
}

/// Les valeurs qu'une couche garde d'un jeton. Une attention qui trie d'abord ce qu'elle relira garde une clé de plus.
pub(super) fn par_jeton(architecture: &str, metadonnees: &Map<String, Value>) -> f64 {
    let nombre = |cle: &str| nombre(architecture, metadonnees, cle);
    let largeur = nombre("embedding_length").unwrap_or(LARGEUR);
    let tetes = nombre("attention.head_count").unwrap_or(1.0);
    let gardees = nombre("attention.head_count_kv").unwrap_or(tetes);
    let cle = nombre("attention.key_length").unwrap_or(largeur / tetes);
    let valeur = nombre("attention.value_length").unwrap_or(cle);
    let tri = nombre("attention.indexer.head_count").map_or(0.0, |_| cle);
    gardees * (cle + valeur) + tri
}

/// La largeur d'un modèle qui ne la dit pas.
const LARGEUR: f64 = 4096.0;

/// Ce tenseur est-il de la tête MTP ? Ses couches suivent celles du modèle.
pub fn sienne(disposition: &Disposition, tenseur: &str) -> bool {
    let blocs = nombre(&disposition.architecture, &disposition.metadonnees, "block_count").unwrap_or(0.0);
    let annoncees = annoncees(disposition) as f64;
    let rang = || tenseur.strip_prefix("blk.")?.split('.').next()?.parse::<f64>().ok();
    annoncees > 0.0 && rang().is_some_and(|rang| rang >= blocs - annoncees)
}

/// Ce que la tête MTP prend sur la carte en plus du modèle, en octets : ses poids, que llama.cpp laisse de côté sans
/// elle, et `travail`.
pub fn octets(disposition: &Disposition, contexte: u32, garde: Garde) -> f64 {
    let tenseurs = disposition.tenseurs.iter();
    let siens = tenseurs.filter(|(nom, _)| sienne(disposition, nom));
    let poids: u64 = siens.map(|(_, octets)| *octets).sum();
    poids as f64 + travail(disposition, contexte, garde)
}

/// Ce qu'elle prend sans ses poids : sa propre mémoire de `contexte` jetons, et ce que la dernière couche de son modèle écrit d'un lot,
/// qu'elle relit en 32 bits. Elle calcule dans les tampons de son modèle (llama.cpp, depuis b13368 au moins).
pub fn travail(disposition: &Disposition, contexte: u32, garde: Garde) -> f64 {
    let (architecture, metadonnees) = (&disposition.architecture, &disposition.metadonnees);
    let jetons = f64::from(contexte);
    let memoire = annoncees(disposition) as f64 * par_jeton(architecture, metadonnees) * garde.pese() * jetons;
    let largeur = nombre(architecture, metadonnees, "embedding_length").unwrap_or(LARGEUR);
    // Un modèle à plusieurs flux les lui donne tous.
    let flux = nombre(architecture, metadonnees, "hyper_connection.count").unwrap_or(1.0);
    memoire + largeur * flux * 4.0 * (LOT + 1.0) + AUTOUR + jetons * AUTOUR_D_UN_JETON
}

/// Les valeurs qui retirent la couche annoncée sans poids, pour un moteur qui refuse le fichier. Rien quand tout est
/// là, ou quand une liste compte aussi cette couche : llama.cpp ne sait pas remplacer une liste.
pub fn remplacement(disposition: &Disposition) -> Option<String> {
    let architecture = &disposition.architecture;
    let annoncees = annoncees(disposition);
    if annoncees == 0 || present(disposition) {
        return None;
    }
    let blocs = disposition
        .metadonnees
        .get(&format!("{architecture}.block_count"))?
        .as_u64()?;
    let reste = blocs.checked_sub(annoncees).filter(|reste| *reste > 0)?;
    // Ses poids sont là sous d'autres noms : rien à retirer.
    if disposition
        .tenseurs
        .keys()
        .any(|nom| nom.starts_with(&format!("blk.{reste}.")))
    {
        return None;
    }
    let sienne = format!("{architecture}.");
    let en_liste = disposition.metadonnees.iter().any(|(cle, valeur)| {
        cle.starts_with(&sienne) && valeur.as_array().is_some_and(|liste| liste.len() as u64 == blocs)
    });
    (!en_liste).then(|| format!("{architecture}.block_count=int:{reste},{architecture}.nextn_predict_layers=int:0"))
}

#[cfg(test)]
mod essais {
    use std::collections::BTreeMap;

    use serde_json::{Map, json};

    use super::*;

    fn modele(architecture: &str, metadonnees: &Value, tenseurs: &[&str]) -> Disposition {
        Disposition {
            architecture: architecture.into(),
            metadonnees: metadonnees.as_object().cloned().unwrap_or_else(Map::new),
            tenseurs: tenseurs
                .iter()
                .map(|nom| ((*nom).to_string(), 32))
                .collect::<BTreeMap<_, _>>(),
            taille: 0,
            fichiers: Vec::new(),
        }
    }

    #[test]
    fn une_couche_annoncee_sans_poids_se_retire_pour_toute_architecture() {
        for architecture in ["qwen35", "jamais_vue"] {
            let cle = |suite: &str| format!("{architecture}.{suite}");
            let en_tete = json!({ cle("block_count"): 4, cle("nextn_predict_layers"): 1 });
            let sans = modele(architecture, &en_tete, &["blk.2.attn_norm.weight"]);
            assert!(!present(&sans));
            assert_eq!(
                remplacement(&sans).unwrap(),
                format!("{architecture}.block_count=int:3,{architecture}.nextn_predict_layers=int:0")
            );
            let avec = modele(architecture, &en_tete, &["blk.3.nextn.eh_proj.weight"]);
            assert!(present(&avec));
            assert_eq!(remplacement(&avec), None);
        }
    }

    /// Ce que la carte a pris de plus avec elle, le 29/12/2026 (RTX 3090 seule, b13759), en Mio : jamais plus que ce qui est compté, ni guère
    /// moins.
    #[test]
    fn sa_place_est_celle_que_la_carte_a_mesuree() {
        let qwen4 = json!({
            "qwen4exp.block_count": 41, "qwen4exp.nextn_predict_layers": 1, "qwen4exp.embedding_length": 2048,
            "qwen4exp.attention.head_count": 16, "qwen4exp.attention.head_count_kv": 2,
            "qwen4exp.attention.key_length": 256, "qwen4exp.attention.value_length": 256,
            "qwen4exp.attention.indexer.head_count": 4, "qwen4exp.hyper_connection.count": 4,
        });
        let ornith = json!({
            "qwen35.block_count": 33, "qwen35.nextn_predict_layers": 1, "qwen35.embedding_length": 4096,
            "qwen35.attention.head_count": 16, "qwen35.attention.head_count_kv": 4,
            "qwen35.attention.key_length": 256, "qwen35.attention.value_length": 256,
        });
        let mesures = [
            (
                "qwen4exp",
                &qwen4,
                873,
                Garde::Seize,
                &[(32_768, 1048.0), (131_072, 1279.0), (524_288, 2267.0)][..],
            ),
            (
                "qwen4exp",
                &qwen4,
                873,
                Garde::Huit,
                &[(131_072, 1117.0), (524_288, 1660.0)][..],
            ),
            (
                "qwen35",
                &ornith,
                247,
                Garde::Seize,
                &[(32_768, 427.0), (131_072, 809.0)][..],
            ),
        ];
        for (architecture, metadonnees, poids, garde, prises) in mesures {
            let couche = metadonnees[format!("{architecture}.block_count")].as_u64().unwrap() - 1;
            let mut lui = modele(architecture, metadonnees, &["blk.0.attn_norm.weight"]);
            lui.tenseurs
                .insert(format!("blk.{couche}.nextn.eh_proj.weight"), poids << 20);
            for (contexte, pris) in prises {
                let compte = octets(&lui, *contexte, garde) / MIO;
                assert!(
                    (*pris..pris * 1.04).contains(&compte),
                    "{architecture}, {contexte}, {garde:?} : {compte} pour {pris}"
                );
            }
        }
    }

    #[test]
    fn rien_a_remplacer_quand_une_liste_compte_la_couche_ou_que_ses_poids_sont_la() {
        let en_tete = json!({
            "qwen35.block_count": 4,
            "qwen35.nextn_predict_layers": 1,
            "qwen35.attention.recurrent_layers": [true, true, true, false],
        });
        assert_eq!(
            remplacement(&modele("qwen35", &en_tete, &["blk.2.attn_norm.weight"])),
            None
        );
        let en_tete = json!({ "qwen35.block_count": 4, "qwen35.nextn_predict_layers": 1 });
        assert_eq!(
            remplacement(&modele("qwen35", &en_tete, &["blk.3.attn_norm.weight"])),
            None
        );
        assert_eq!(
            remplacement(&modele("qwen35", &json!({ "qwen35.block_count": 4 }), &[])),
            None
        );
    }
}
