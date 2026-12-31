//! Les réglages facultatifs d'un LLM : sans eux (« Automatique »), Axolithe choisit. Un choix de l'utilisateur est
//! suivi tel quel, ou dit quand il ne peut pas l'être.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value, json};

use crate::bibliotheque::{absolu_partout, nettoye};
use crate::loras_llm::Loras;

/// « Deviner les mots suivants (MTP) », avec la tête que certains modèles ont pour cela, ou le fichier DFLASH posé à
/// côté d'eux.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mtp {
    /// Un fichier DFLASH sert d'office, une tête MTP s'essaie un lancement sur deux ; gardé s'il fait gagner du temps ici
    /// (`llama::devine`).
    #[default]
    Auto,
    Always,
    Never,
}

/// Le fichier DFLASH de ce modèle.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Dflash {
    /// Celui qui est posé à côté de lui (`gguf::dflash::trouver`).
    #[default]
    Auto,
    /// Celui que l'utilisateur a choisi, où qu'il soit.
    Choisi(String),
}

impl Serialize for Dflash {
    fn serialize<S: Serializer>(&self, vers: S) -> Result<S::Ok, S::Error> {
        match self {
            Dflash::Auto => vers.serialize_str("auto"),
            Dflash::Choisi(chemin) => vers.serialize_str(chemin),
        }
    }
}

impl<'de> Deserialize<'de> for Dflash {
    fn deserialize<D: Deserializer<'de>>(depuis: D) -> Result<Self, D::Error> {
        let chemin = nettoye(&String::deserialize(depuis)?);
        if chemin.is_empty() || chemin == "auto" {
            return Ok(Dflash::Auto);
        }
        if !absolu_partout(&chemin) || chemin.len() > 4096 || chemin.contains(['\0', '\r', '\n']) {
            return Err(D::Error::custom("le chemin entier d'un fichier est attendu"));
        }
        Ok(Dflash::Choisi(chemin))
    }
}

/// Un nombre que l'utilisateur choisit, de 0 à `MAX` parts, `PAR_UN` parts faisant 1 ; rien : à Axolithe de choisir.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Nombre<const PAR_UN: u16, const MAX: u16>(Option<u16>);

/// La part de hasard de ses réponses, de 0 à 2, au centième.
pub type Temperature = Nombre<100, 200>;
/// Les mots possibles gardés, par leur part de chances, de 0 à 1, au millième.
pub type TopP = Nombre<1000, 1000>;
/// Le nombre de mots possibles gardés, jusqu'à 200 ; 0 : sans limite.
pub type TopK = Nombre<1, 200>;

impl<const PAR_UN: u16, const MAX: u16> Nombre<PAR_UN, MAX> {
    pub const fn choisi(parts: u16) -> Self {
        Nombre(Some(parts))
    }

    /// Celui que l'utilisateur a choisi, en unités ; rien : `defaut`.
    pub fn ou(self, defaut: f64) -> f64 {
        self.0.map_or(defaut, |parts| f64::from(parts) / f64::from(PAR_UN))
    }

    /// Celui que l'utilisateur a choisi, tel qu'il part au modèle.
    fn valeur(self) -> Option<Value> {
        self.0.map(|parts| match PAR_UN {
            1 => json!(parts),
            _ => json!(f64::from(parts) / f64::from(PAR_UN)),
        })
    }
}

impl<const PAR_UN: u16, const MAX: u16> Serialize for Nombre<PAR_UN, MAX> {
    fn serialize<S: Serializer>(&self, vers: S) -> Result<S::Ok, S::Error> {
        self.valeur().unwrap_or_else(|| json!("auto")).serialize(vers)
    }
}

impl<'de, const PAR_UN: u16, const MAX: u16> Deserialize<'de> for Nombre<PAR_UN, MAX> {
    fn deserialize<D: Deserializer<'de>>(depuis: D) -> Result<Self, D::Error> {
        let lue = Value::deserialize(depuis)?;
        if lue == "auto" {
            return Ok(Nombre(None));
        }
        lue.as_f64()
            .map(|valeur| valeur * f64::from(PAR_UN))
            .filter(|parts| (0.0..=f64::from(MAX)).contains(parts))
            .map(|parts| Nombre(Some(parts.round() as u16)))
            .ok_or_else(|| D::Error::custom("ce nombre est hors de ses bornes"))
    }
}

/// Comment ses réponses sont tirées. Cela part avec chaque demande : le changer ne rouvre pas le modèle. Chacun est à part :
/// en choisir un laisse les autres à Axolithe.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Tirage {
    #[serde(skip_serializing_if = "automatique")]
    pub temperature: Temperature,
    #[serde(skip_serializing_if = "automatique")]
    pub top_p: TopP,
    #[serde(skip_serializing_if = "automatique")]
    pub top_k: TopK,
}

impl Tirage {
    /// Ce que l'utilisateur a choisi, sous les noms de la requête.
    pub fn choisi(self) -> Map<String, Value> {
        [
            ("temperature", self.temperature.valeur()),
            ("top_p", self.top_p.valeur()),
            ("top_k", self.top_k.valeur()),
        ]
        .into_iter()
        .filter_map(|(nom, valeur)| Some((nom.to_string(), valeur?)))
        .collect()
    }
}

/// Tous, tels que `config.json` et `models.json` les gardent : absents quand ils sont automatiques. Un réglage qui n'existe
/// plus (`kvCache`, jusqu'à la 0.7.349) y est ignoré, et part au prochain enregistrement.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    #[serde(skip_serializing_if = "automatique")]
    pub mtp: Mtp,
    #[serde(flatten)]
    pub tirage: Tirage,
    #[serde(skip_serializing_if = "automatique")]
    pub dflash: Dflash,
    #[serde(skip_serializing_if = "automatique")]
    pub loras: Loras,
}

fn automatique<T: Default + PartialEq>(valeur: &T) -> bool {
    *valeur == T::default()
}

const MTP: &str = "mtp";
const TEMPERATURE: &str = "temperature";
const TOP_P: &str = "topP";
const TOP_K: &str = "topK";
pub(crate) const DFLASH: &str = "dflash";
pub(crate) const LORAS: &str = "loras";

/// Les noms de ces réglages.
pub const CLES: [&str; 6] = [MTP, TEMPERATURE, TOP_P, TOP_K, DFLASH, LORAS];

/// Le réglage `cle` de `objet`, `avant` quand il n'y est pas ; son nom, quand sa valeur n'existe pas.
fn un<T: for<'de> Deserialize<'de>>(
    objet: &Map<String, Value>,
    cle: &'static str,
    avant: T,
) -> Result<T, &'static str> {
    match objet.get(cle) {
        None | Some(Value::Null) => Ok(avant),
        Some(donne) => serde_json::from_value(donne.clone()).map_err(|_| cle),
    }
}

impl Options {
    /// Ceux que son lancement lit : le tirage, qui part avec chaque demande, n'en est pas.
    pub fn du_lancement(&self) -> Options {
        Options {
            tirage: Tirage::default(),
            ..self.clone()
        }
    }

    /// Les mêmes, sans ses LoRA : leurs forces se changent modèle ouvert (`llama::lora`).
    pub fn sans_les_loras(&self) -> Options {
        Options {
            loras: Loras::default(),
            ..self.clone()
        }
    }

    /// Ceux de `objet` : une valeur inconnue y est automatique, sans gêner les autres.
    pub fn relire(objet: &Map<String, Value>) -> Options {
        fn garde<T: Default + for<'de> Deserialize<'de>>(objet: &Map<String, Value>, cle: &'static str) -> T {
            un(objet, cle, T::default()).unwrap_or_default()
        }
        Options {
            mtp: garde(objet, MTP),
            tirage: Tirage {
                temperature: garde(objet, TEMPERATURE),
                top_p: garde(objet, TOP_P),
                top_k: garde(objet, TOP_K),
            },
            dflash: garde(objet, DFLASH),
            loras: garde(objet, LORAS),
        }
    }

    /// Tous, « auto » compris : dit à qui garde la valeur d'avant quand rien n'est dit.
    pub fn explicites(&self) -> Map<String, Value> {
        [
            (MTP, json!(self.mtp)),
            (TEMPERATURE, json!(self.tirage.temperature)),
            (TOP_P, json!(self.tirage.top_p)),
            (TOP_K, json!(self.tirage.top_k)),
            (DFLASH, json!(self.dflash)),
            (LORAS, json!(self.loras)),
        ]
        .into_iter()
        .map(|(cle, valeur)| (cle.to_string(), valeur))
        .collect()
    }

    /// Ceux que la page envoie ; un réglage qu'elle n'envoie pas garde sa valeur d'`avant`. Le nom de celui dont la
    /// valeur n'existe pas, sinon.
    pub fn recevoir(objet: &Map<String, Value>, avant: Options) -> Result<Options, &'static str> {
        Ok(Options {
            mtp: un(objet, MTP, avant.mtp)?,
            tirage: Tirage {
                temperature: un(objet, TEMPERATURE, avant.tirage.temperature)?,
                top_p: un(objet, TOP_P, avant.tirage.top_p)?,
                top_k: un(objet, TOP_K, avant.tirage.top_k)?,
            },
            dflash: un(objet, DFLASH, avant.dflash)?,
            loras: un(objet, LORAS, avant.loras)?,
        })
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn objet(valeur: Value) -> Map<String, Value> {
        valeur.as_object().cloned().unwrap()
    }

    #[test]
    fn un_reglage_absent_reste_et_un_reglage_abime_ne_gene_pas_l_autre() {
        let toujours = Options {
            mtp: Mtp::Always,
            ..Options::default()
        };
        assert_eq!(json!(toujours), json!({ "mtp": "always" }));
        assert_eq!(json!(Options::default()), json!({}));
        assert_eq!(Options::relire(&objet(json!(toujours))), toujours);
        assert_eq!(
            Options::relire(&objet(
                json!({ "temperature": "chaude", "topP": 3, "topK": [], "dflash": "a.gguf", "mtp": "always" })
            )),
            toujours
        );
        assert_eq!(
            Options::recevoir(&objet(json!({ "contextSize": 1 })), toujours.clone()),
            Ok(toujours.clone())
        );
        assert_eq!(
            Options::recevoir(&objet(json!({ "mtp": "auto" })), toujours.clone()),
            Ok(Options::default())
        );
        assert_eq!(Options::recevoir(&objet(json!({ "mtp": "oui" })), toujours), Err("mtp"));
    }

    /// « Mémoire de la conversation », gardé par une version d'avant : lu et reçu sans erreur, quelle que soit sa valeur, et
    /// plus jamais écrit.
    #[test]
    fn un_reglage_d_avant_s_ignore_et_part_au_prochain_enregistrement() {
        for ancien in [json!("f16"), json!("q4"), json!("q3"), json!(3)] {
            let garde = json!({ "kvCache": ancien, "mtp": "always" });
            let lues = Options::relire(garde.as_object().unwrap());
            assert_eq!(
                Options::recevoir(garde.as_object().unwrap(), Options::default()),
                Ok(lues.clone())
            );
            assert_eq!(serde_json::from_value::<Options>(garde).unwrap(), lues);
            assert_eq!(json!(lues), json!({ "mtp": "always" }));
            assert!(!lues.explicites().contains_key("kvCache"));
        }
    }

    /// `cle`, ses valeurs permises et ce qui en est gardé, celles qui sont refusées.
    fn un_nombre(cle: &'static str, permises: &[(Value, Value)], refusees: &[Value]) {
        let avant = Options::recevoir(&objet(json!({ cle: 1 })), Options::default()).unwrap();
        for (ecrite, gardee) in permises {
            let lue = Options::recevoir(&objet(json!({ cle: ecrite })), Options::default()).unwrap();
            // Gardé, relu, dit à la page : le même, et lui seul. 0 n'est pas « Automatique ».
            assert_eq!(json!(lue), json!({ cle: gardee }), "{cle} {ecrite}");
            assert_eq!(Options::relire(&objet(json!(lue))), lue);
            assert_eq!(serde_json::from_value::<Options>(json!(lue)).unwrap(), lue);
            assert_eq!(lue.explicites()[cle], *gardee);
            assert_eq!(lue.du_lancement(), Options::default());
        }
        for refusee in refusees.iter().chain(&[json!("chaude"), json!([0.7]), json!(true)]) {
            let objet = objet(json!({ cle: refusee }));
            assert_eq!(Options::recevoir(&objet, avant.clone()), Err(cle), "{refusee}");
            assert_eq!(Options::relire(&objet), Options::default(), "{refusee}");
        }
        // Absent, il reste ; « auto » le rend à Axolithe, et rien n'en est gardé.
        assert_eq!(Options::recevoir(&objet(json!({})), avant.clone()), Ok(avant.clone()));
        let rendu = Options::recevoir(&objet(json!({ cle: "auto" })), avant).unwrap();
        assert_eq!(json!(rendu), json!({}));
        assert_eq!(rendu.explicites()[cle], "auto");
    }

    #[test]
    fn la_temperature_se_garde_au_centieme_et_zero_n_est_pas_automatique() {
        let permises = [
            (json!(0), json!(0.0)),
            (json!(0.7), json!(0.7)),
            (json!(0.15), json!(0.15)),
        ];
        un_nombre("temperature", &permises, &[json!(-0.1), json!(2.01)]);
        un_nombre("temperature", &[(json!(2), json!(2.0))], &[]);
    }

    #[test]
    fn top_p_va_de_0_a_1_et_top_k_de_0_a_200() {
        let permises = [
            (json!(0), json!(0.0)),
            (json!(0.95), json!(0.95)),
            (json!(0.995), json!(0.995)),
            (json!(1), json!(1.0)),
        ];
        un_nombre("topP", &permises, &[json!(-0.1), json!(1.01)]);
        let permises = [(json!(0), json!(0)), (json!(64), json!(64)), (json!(200.0), json!(200))];
        un_nombre("topK", &permises, &[json!(-1), json!(201)]);
    }

    #[test]
    fn chacun_se_choisit_sans_figer_les_autres() {
        let k = Options::recevoir(&objet(json!({ "topK": 40 })), Options::default()).unwrap();
        assert_eq!(json!(k.tirage.choisi()), json!({ "top_k": 40 }));
        let deux = Options::recevoir(&objet(json!({ "temperature": 0.6 })), k).unwrap();
        assert_eq!(json!(deux), json!({ "temperature": 0.6, "topK": 40 }));
        let reste = Options::recevoir(&objet(json!({ "topK": "auto" })), deux).unwrap();
        assert_eq!(json!(reste.tirage.choisi()), json!({ "temperature": 0.6 }));
    }

    #[test]
    fn un_fichier_dflash_choisi_se_garde_et_se_rend() {
        let recu = |valeur: Value| Options::recevoir(&objet(json!({ "dflash": valeur })), Options::default());
        let choisi = recu(json!("\"C:\\m\\dflash.gguf\"")).unwrap();
        assert_eq!(json!(choisi), json!({ "dflash": "C:\\m\\dflash.gguf" }));
        assert_eq!(Options::relire(&objet(json!(choisi))), choisi);
        // Son lancement le lit.
        assert_eq!(choisi.du_lancement(), choisi);
        for rendu in ["auto", ""] {
            assert_eq!(recu(json!(rendu)), Ok(Options::default()));
        }
        for refuse in [json!("dflash.gguf"), json!(3), json!("C:\\a\nb.gguf")] {
            assert_eq!(recu(refuse), Err("dflash"));
        }
    }
}
