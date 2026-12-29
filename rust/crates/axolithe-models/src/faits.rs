//! Ce que la liste « Vos LLM » dit d'un LLM local sous son nom : sa taille (« 35 B (3 B actifs) »), sa
//! quantification (« Q4_K_M », ou la recette du Lab qu'il a suivie) et les octets de ses fichiers, lus dans les 2 premiers Mio de son GGUF et gardés
//! tant que le fichier ne change pas. Rien n'est chargé.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::UNIX_EPOCH;

use regex::Regex;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::contexte;
use crate::effort;
use crate::gguf::nature::fiche;
use crate::gguf::{self, Entete, LIMITE_DISPOSITION, morceaux};
use crate::lab::chat::base;
use crate::origine;
use crate::profils::{self, Automatique};
use crate::reglages::Dflash;

/// `general.file_type` de llama.cpp (`enum llama_ftype`), pour un fichier dont le nom n'en dit rien.
fn type_de_fichier(numero: u64) -> Option<&'static str> {
    Some(match numero {
        0 => "F32",
        1 => "F16",
        2 => "Q4_0",
        3 => "Q4_1",
        7 => "Q8_0",
        8 => "Q5_0",
        9 => "Q5_1",
        10 => "Q2_K",
        11 => "Q3_K_S",
        12 => "Q3_K_M",
        13 => "Q3_K_L",
        14 => "Q4_K_S",
        15 => "Q4_K_M",
        16 => "Q5_K_S",
        17 => "Q5_K_M",
        18 => "Q6_K",
        19 => "IQ2_XXS",
        20 => "IQ2_XS",
        21 => "Q2_K_S",
        22 => "IQ3_XS",
        23 => "IQ3_XXS",
        24 => "IQ1_S",
        25 => "IQ4_NL",
        26 => "IQ3_S",
        27 => "IQ3_M",
        28 => "IQ2_S",
        29 => "IQ2_M",
        30 => "IQ4_XS",
        31 => "IQ1_M",
        32 => "BF16",
        36 => "TQ1_0",
        37 => "TQ2_0",
        _ => return None,
    })
}

fn separateur(caractere: char) -> bool {
    matches!(caractere, '-' | '_' | '.')
}

/// Les fins possibles d'une quantification qui commence au début de `texte`, dans l'ordre où l'ancienne
/// expression les essayait (la plus longue d'abord) :
/// `(?:UD-)?(?:I?Q\d(?:_[A-Z0-9]+)*|BF16|F16|F32|TQ\d_\d)`, sans tenir compte de la casse.
fn fins(texte: &str) -> Vec<usize> {
    let octets = texte.as_bytes();
    let mut fins = Vec::new();
    let mut depuis = Vec::new();
    if octets.len() >= 3 && octets[..3].eq_ignore_ascii_case(b"ud-") {
        depuis.push(3);
    }
    depuis.push(0);
    for debut in depuis {
        let reste = &octets[debut..];
        // I?Q\d(?:_[A-Z0-9]+)*
        let mut q = 0;
        if reste.first().is_some_and(|o| o.eq_ignore_ascii_case(&b'i')) {
            q = 1;
        }
        let mut avec_i = vec![q];
        if q == 1 {
            avec_i.push(0);
        }
        for q in avec_i {
            if reste.get(q).is_some_and(|o| o.eq_ignore_ascii_case(&b'q'))
                && reste.get(q + 1).is_some_and(u8::is_ascii_digit)
            {
                let mut bouts = vec![q + 2];
                let mut position = q + 2;
                while reste.get(position) == Some(&b'_') {
                    let mot = reste[position + 1..]
                        .iter()
                        .take_while(|o| o.is_ascii_alphanumeric())
                        .count();
                    if mot == 0 {
                        break;
                    }
                    position += 1 + mot;
                    bouts.push(position);
                }
                fins.extend(bouts.into_iter().rev().map(|fin| debut + fin));
            }
        }
        for mot in [b"bf16".as_slice(), b"f16", b"f32"] {
            if reste.len() >= mot.len() && reste[..mot.len()].eq_ignore_ascii_case(mot) {
                fins.push(debut + mot.len());
            }
        }
        if reste.len() >= 5
            && reste[..2].eq_ignore_ascii_case(b"tq")
            && reste[2].is_ascii_digit()
            && reste[3] == b'_'
            && reste[4].is_ascii_digit()
        {
            fins.push(debut + 5);
        }
    }
    fins
}

/// La quantification que dit son nom (« …-UD-Q4_K_XL.gguf »), sinon son en-tête, sinon rien.
pub fn quantification(chemin: &Path, metadonnees: &Map<String, Value>) -> String {
    let nom = chemin
        .file_name()
        .map(|nom| nom.to_string_lossy().into_owned())
        .unwrap_or_default();
    let nom = sans_extension(&nom);
    // (?:^|[-_.]) : au début, puis après chaque séparateur, de gauche à droite ; (?=[-_.]|$) après.
    let mut debuts = vec![0];
    debuts.extend(
        nom.char_indices()
            .filter(|(_, c)| separateur(*c))
            .map(|(i, c)| i + c.len_utf8()),
    );
    for debut in debuts {
        for fin in fins(&nom[debut..]) {
            let apres = nom[debut + fin..].chars().next();
            if apres.is_none_or(separateur) {
                return nom[debut..debut + fin].to_uppercase();
            }
        }
    }
    metadonnees
        .get("general.file_type")
        .and_then(Value::as_u64)
        .and_then(type_de_fichier)
        .unwrap_or_default()
        .to_string()
}

/// Le nom sans `(-NNNNN-of-NNNNN)?.gguf` (sans tenir compte de la casse).
pub(crate) fn sans_extension(nom: &str) -> &str {
    let Some(base) = nom
        .len()
        .checked_sub(5)
        .filter(|coupe| nom.is_char_boundary(*coupe) && nom[*coupe..].eq_ignore_ascii_case(".gguf"))
        .map(|coupe| &nom[..coupe])
    else {
        return nom;
    };
    let octets = base.as_bytes();
    if octets.len() >= 15 {
        let fin = &octets[octets.len() - 15..];
        let chiffres = |morceau: &[u8]| morceau.iter().all(u8::is_ascii_digit);
        if fin[0] == b'-' && chiffres(&fin[1..6]) && fin[6..10].eq_ignore_ascii_case(b"-of-") && chiffres(&fin[10..]) {
            return &base[..base.len() - 15];
        }
    }
    base
}

/// Sa taille comme l'utilisateur la lit : « 35B-A3B » devient « 35 B (3 B actifs) », « 9B » « 9 B » ; rien inconnue.
pub fn taille_lisible(etiquette: &str) -> String {
    static MOE: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"(?i)^(\d+(?:\.\d+)?)\s*B\s*-\s*A(\d+(?:\.\d+)?)\s*B$").ok());
    static SIMPLE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i)^(\d+(?:\.\d+)?)\s*([BMT])$").ok());
    let texte = etiquette.trim();
    let virgule = |valeur: &str| valeur.replacen('.', ",", 1);
    if let Some(trouve) = MOE.as_ref().and_then(|motif| motif.captures(texte)) {
        return format!("{} B ({} B actifs)", virgule(&trouve[1]), virgule(&trouve[2]));
    }
    if let Some(trouve) = SIMPLE.as_ref().and_then(|motif| motif.captures(texte)) {
        return format!("{} {}", virgule(&trouve[1]), trouve[2].to_uppercase());
    }
    if texte.encode_utf16().count() <= 24 {
        texte.to_string()
    } else {
        String::new()
    }
}

/// De quoi deviner les mots suivants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GenreDevineur {
    Dflash,
    /// Une tête, dans le fichier du modèle.
    Mtp,
}

/// Où en est ce qui devine les mots suivants, sur cet ordinateur.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EtatDevineur {
    /// Il sert.
    Used,
    /// Pas encore essayé, ou pas assez pour choisir.
    #[default]
    Untried,
    /// Mis de côté : il ne fait pas gagner de temps ici.
    Slower,
    /// Mis de côté : le moteur s'arrête avec lui, ou ne le connaît pas.
    Refused,
    /// Mis de côté : il ne tient pas à côté du modèle entier.
    NoRoom,
    /// Mis de côté sans avoir été mesuré : la mémoire de la carte ne se lit pas.
    Unmeasured,
    /// Axolithe ne l'essaie pas de lui-même aujourd'hui (`llama::Options::mtp_essaye`).
    Paused,
    /// Coupé par l'utilisateur.
    Off,
    /// Le fichier choisi ne peut pas servir.
    Missing,
}

/// Ce qui devine les mots suivants d'un LLM, pour sa page.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Devineur {
    pub kind: GenreDevineur,
    /// Le fichier en usage (DFLASH, ou tête MTP livrée à part) ; vide pour la tête MTP du modèle.
    pub path: String,
    /// Celui qu'Axolithe trouve de lui-même, à côté du modèle ou dans le dossier des devineurs ; vide : aucun.
    pub found: String,
    /// Dit par le moteur, d'après ce qu'il a noté (`Moteur::juger`), comme les deux vitesses.
    pub state: EtatDevineur,
    /// « Automatique » s'en sert, quel que soit le choix de l'utilisateur. Une tête MTP : seulement quand le moteur l'essaie de
    /// lui-même (`llama::Options::mtp_essaye`).
    pub auto: bool,
    /// Les tokens qu'il écrit par seconde avec lui, puis sans.
    pub with: Option<f64>,
    pub without: Option<f64>,
}

/// Le fichier DFLASH choisi, sinon le devineur trouvé (à côté, ou dans les dossiers `devineurs`), sinon la tête du modèle ;
/// rien : il ne sait pas deviner.
fn devineur(chemin: &Path, choisi: &Dflash, tete: bool, devineurs: &[PathBuf]) -> Option<Devineur> {
    let ecrit = |chemin: &Path| chemin.to_string_lossy().into_owned();
    let trouve = gguf::dflash::trouver(chemin, devineurs);
    let a_part = *choisi == Dflash::Auto && trouve.as_deref().is_some_and(|trouve| fiche(trouve).tete);
    let trouve = trouve.as_deref().map(ecrit);
    let (path, state) = match choisi {
        Dflash::Auto => (trouve.clone(), EtatDevineur::Untried),
        Dflash::Choisi(sien) => {
            let bon = gguf::dflash::convient(chemin, Path::new(sien)).is_ok();
            let etat = if bon {
                EtatDevineur::Untried
            } else {
                EtatDevineur::Missing
            };
            (Some(sien.clone()), etat)
        }
    };
    let pose = path.is_some();
    let kind = if pose && !a_part {
        GenreDevineur::Dflash
    } else if pose || tete {
        GenreDevineur::Mtp
    } else {
        return None;
    };
    Some(Devineur {
        kind,
        path: path.unwrap_or_default(),
        found: trouve.unwrap_or_default(),
        state,
        // Un fichier posé l'est exprès.
        auto: pose,
        with: None,
        without: None,
    })
}

/// Ce qu'« Automatique » peut valoir pour ce fichier.
#[derive(Debug, Clone, Default, PartialEq)]
struct Tirages {
    ordinaire: Automatique,
    des_auteurs: Automatique,
    /// Ce que son gabarit laisse deviner de celui qu'il prend.
    d_apres_le_gabarit: Option<bool>,
}

impl Tirages {
    /// `suit` : ce que son moteur en a dit, qui passe avant son gabarit.
    fn selon(&self, suit: Option<bool>) -> Automatique {
        if self.ordinaire == self.des_auteurs {
            return self.ordinaire;
        }
        match suit.or(self.d_apres_le_gabarit) {
            Some(true) => self.des_auteurs,
            Some(false) => self.ordinaire,
            None => Automatique::default(),
        }
    }
}

/// Ce que « Vos LLM » montre d'un LLM.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FaitsLlm {
    pub bytes: u64,
    pub quant: String,
    /// D'une version du Lab, le nom de son modèle, sans rien de ce que le Lab ajoute au nom du fichier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    pub size: String,
    pub architecture: String,
    pub family: String,
    pub min_build: Option<u32>,
    /// Axolithe place ses poids lui-même : « tout sur la carte » n'est pas vrai pour lui.
    pub automatic: bool,
    /// Le plus grand contexte qu'on peut lui donner : celui que son en-tête dit, dans les bornes de tous les LLM.
    pub context_max: u32,
    /// Il a une tête MTP, poids compris, ou un devineur à part : il sait deviner les mots suivants.
    pub mtp: bool,
    /// Le tirage de ses réponses tant que l'utilisateur ne l'a pas réglé.
    #[serde(flatten)]
    pub automatique: Automatique,
    /// Ce qui devine ses mots suivants.
    pub draft: Option<Devineur>,
    #[serde(skip)]
    tirages: Tirages,
}

static GARDES: LazyLock<Mutex<HashMap<String, FaitsLlm>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Les faits du LLM dont le fichier principal est `chemin` ; rien quand il ne se lit pas. `suit` : son moteur a dit qu'il
/// prend le tirage de ses auteurs, ou non ; `choisi` : son fichier DFLASH ; `devineurs` : les dossiers des devineurs.
pub fn faits(chemin: &Path, suit: Option<bool>, choisi: &Dflash, devineurs: &[PathBuf]) -> Option<FaitsLlm> {
    let faits = faits_avec(chemin, profils::entete)?;
    // Cherché à chaque fois : ce fichier arrive ou part sans que celui du modèle change.
    let draft = devineur(chemin, choisi, faits.mtp, devineurs);
    Some(FaitsLlm {
        mtp: draft.is_some(),
        draft,
        automatique: faits.tirages.selon(suit),
        ..faits
    })
}

pub fn faits_avec(chemin: &Path, lire: impl Fn(&Path) -> Option<Entete>) -> Option<FaitsLlm> {
    let infos = fs::metadata(chemin).ok()?;
    let date = infos
        .modified()
        .ok()
        .and_then(|date| date.duration_since(UNIX_EPOCH).ok())
        .map(|duree| duree.as_nanos())
        .unwrap_or(0);
    let cle = format!("{}|{}|{date}", chemin.display(), infos.len());
    if let Some(gardes) = GARDES.lock().unwrap_or_else(PoisonError::into_inner).get(&cle) {
        return Some(gardes.clone());
    }
    let octets: u64 = morceaux(chemin)
        .iter()
        .map(|morceau| fs::metadata(morceau).map(|infos| infos.len()).unwrap_or(0))
        .sum();
    let lu = lire(chemin);
    let vide = Map::new();
    let metadonnees = lu.as_ref().map_or(&vide, |entete| &entete.metadonnees);
    let architecture = lu
        .as_ref()
        .map(|entete| entete.architecture.clone())
        .unwrap_or_default();
    let connue = profils::faits_architecture(&architecture);
    // L'en-tête entier (plusieurs Mio, le vocabulaire compris) n'est lu que pour qui en a besoin.
    let entier = std::cell::LazyCell::new(|| gguf::disposition(chemin, LIMITE_DISPOSITION));
    let des_auteurs = lu.as_ref().map(profils::tirage_des_auteurs).unwrap_or_default();
    let mut tirages = Tirages {
        ordinaire: profils::automatique(&architecture, &vide),
        des_auteurs: profils::automatique(&architecture, &des_auteurs),
        d_apres_le_gabarit: None,
    };
    if tirages.ordinaire != tirages.des_auteurs {
        tirages.d_apres_le_gabarit = entier.as_ref().and_then(|lue| {
            let gabarit = lue.metadonnees.get("tokenizer.chat_template");
            effort::d_apres_le_gabarit(gabarit.and_then(Value::as_str))
        });
    }
    let faits = FaitsLlm {
        bytes: if octets > 0 { octets } else { infos.len() },
        quant: origine::signature(metadonnees)
            .map_or_else(|| quantification(chemin, metadonnees), |recette| recette.nom),
        base: base(&chemin.file_name().unwrap_or_default().to_string_lossy()).map(str::to_string),
        size: taille_lisible(
            metadonnees
                .get("general.size_label")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        ),
        // Certains l'annoncent sans ses poids.
        mtp: metadonnees
            .get(&format!("{architecture}.nextn_predict_layers"))
            .and_then(Value::as_u64)
            .is_some_and(|couches| couches > 0)
            && entier.as_ref().is_some_and(gguf::mtp::present),
        automatique: tirages.selon(None),
        draft: None,
        tirages,
        architecture,
        family: connue.as_ref().map(|faits| faits.nom.to_string()).unwrap_or_default(),
        min_build: connue.as_ref().and_then(|faits| faits.version_minimale),
        automatic: connue.is_some_and(|faits| faits.automatique),
        context_max: contexte::plafond(lu.as_ref().and_then(contexte::du_modele)),
    };
    let mut gardes = GARDES.lock().unwrap_or_else(PoisonError::into_inner);
    if gardes.len() > 200 {
        gardes.clear();
    }
    gardes.insert(cle, faits.clone());
    Some(faits)
}

#[cfg(test)]
mod essais {
    use super::*;
    use serde_json::json;

    #[test]
    fn la_quantification_par_le_nom_puis_par_l_entete() {
        let sans = Map::new();
        let q = |nom: &str| quantification(Path::new(nom), &sans);
        assert_eq!(q("Qwen4-35B-A3B-essai-UD-Q4_K_XL.gguf"), "UD-Q4_K_XL");
        assert_eq!(q("Qwen4-35B-A3B-essai-UD-IQ4_XS-00001-of-00002.gguf"), "UD-IQ4_XS");
        assert_eq!(q("DeepSeek-essai.Q6_K.gguf"), "Q6_K");
        assert_eq!(q("mmproj-F16.gguf"), "F16");
        assert_eq!(q("modele-bf16.gguf"), "BF16");
        assert_eq!(q("modele-tq1_0.gguf"), "TQ1_0");
        assert_eq!(q("Q4_K_M+x.gguf"), "Q4_K");
        assert_eq!(q("modele.gguf"), "");
        let entete: Map<String, Value> = [("general.file_type".to_string(), json!(15))].into_iter().collect();
        assert_eq!(quantification(Path::new("modele.gguf"), &entete), "Q4_K_M");
    }

    #[test]
    fn une_version_du_lab_dit_sa_recette_et_le_nom_de_son_modele() {
        use crate::gguf::lecteur::fabrique::{gguf, paire_texte, paire_u32};
        let dossier = tempfile::tempdir().unwrap();
        let dits = |nom: &str, marquee: bool| {
            let marques = [paire_texte(origine::RECETTE, "NATTE"), paire_u32(origine::NUMERO, 3)];
            let chemin = dossier.path().join(nom);
            fs::write(&chemin, gguf(3, if marquee { &marques } else { &[] }, &[])).unwrap();
            let dits = faits(&chemin, None, &Dflash::Auto, &[]).unwrap();
            (dits.quant, dits.base)
        };
        let sien = |quant: &str, base: Option<&str>| (quant.to_string(), base.map(str::to_string));
        // Renommée, elle dit encore sa recette ; sans elle, c'est un fichier comme un autre.
        assert_eq!(
            dits("Qwen3.5-4B-3.1GB-Q4_K_M.gguf", true),
            sien("NATTE", Some("Qwen3.5-4B"))
        );
        assert_eq!(dits("la mienne.gguf", true), sien("NATTE", None));
        assert_eq!(dits("Qwen3.5-4B-Q4_K_M.gguf", false), sien("Q4_K_M", None));
    }

    #[test]
    fn la_taille_lisible() {
        assert_eq!(taille_lisible("35B-A3B"), "35 B (3 B actifs)");
        assert_eq!(taille_lisible("1.5B"), "1,5 B");
        assert_eq!(taille_lisible("9b"), "9 B");
        assert_eq!(taille_lisible("  autre  "), "autre");
        assert_eq!(taille_lisible(&"x".repeat(25)), "");
    }

    #[test]
    fn un_fichier_dflash_pose_apres_coup_se_voit() {
        use crate::gguf::nature::essais::{dflash, modele};
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("m.gguf");
        fs::write(&chemin, modele("muse", 4096)).unwrap();
        let lus = |choisi: &Dflash| faits(&chemin, None, choisi, &[]).unwrap();
        assert!(!lus(&Dflash::Auto).mtp && lus(&Dflash::Auto).draft.is_none());
        let a_cote = dossier.path().join("dflash-m.gguf");
        fs::write(&a_cote, dflash(4096, &[2, 14])).unwrap();
        let ecrit = |chemin: &Path| chemin.to_string_lossy().into_owned();
        let dit = |choisi: &Dflash| {
            let lus = lus(choisi);
            assert!(lus.mtp);
            json!(lus.draft)
        };
        assert_eq!(
            dit(&Dflash::Auto),
            json!({ "kind": "dflash", "path": ecrit(&a_cote), "found": ecrit(&a_cote), "state": "untried", "auto": true,
                "with": null, "without": null })
        );
        // Choisi ailleurs, celui d'à côté se dit encore ; perdu depuis, il n'est pas remplacé.
        let ailleurs = dossier.path().join("autre.dflash");
        let choisi = Dflash::Choisi(ecrit(&ailleurs));
        for (pose, etat) in [(true, "untried"), (false, "missing")] {
            if pose {
                fs::write(&ailleurs, dflash(4096, &[3])).unwrap();
            } else {
                fs::remove_file(&ailleurs).unwrap();
            }
            assert_eq!(
                dit(&choisi),
                json!({ "kind": "dflash", "path": ecrit(&ailleurs), "found": ecrit(&a_cote), "state": etat, "auto": true,
                    "with": null, "without": null })
            );
        }
    }

    /// Une tête MTP livrée à part, dans le dossier des devineurs : la page dit « MTP » et d'où elle vient.
    #[test]
    fn une_tete_mtp_du_dossier_se_dit_avec_son_chemin() {
        use crate::gguf::nature::essais::{modele, tete_a_part};
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("m.gguf");
        fs::write(&chemin, modele("qwen35", 4096)).unwrap();
        let devineurs = [dossier.path().join("mtp_dflash")];
        fs::create_dir(&devineurs[0]).unwrap();
        let tete = devineurs[0].join("mtp-m.gguf");
        fs::write(&tete, tete_a_part("qwen35", 4096)).unwrap();
        let lus = faits(&chemin, None, &Dflash::Auto, &devineurs).unwrap();
        let ecrit = tete.to_string_lossy().into_owned();
        assert!(lus.mtp);
        assert_eq!(
            json!(lus.draft),
            json!({ "kind": "mtp", "path": ecrit, "found": ecrit, "state": "untried", "auto": true,
                "with": null, "without": null })
        );
    }

    /// Fermé, un modèle dit le tirage qu'il prendra : celui de ses auteurs quand son gabarit écoute sa force de réflexion, et
    /// ce que son moteur en a dit passe avant. Personne ne le sait encore : rien n'est dit.
    #[test]
    fn automatique_se_dit_aussi_modele_ferme() {
        use crate::gguf::lecteur::fabrique::{Paire, paire_texte, u32};
        use crate::gguf::nature::essais::avec;
        let dossier = tempfile::tempdir().unwrap();
        let virgule = |cle: &str, valeur: f32| -> Paire { (cle.into(), 6, valeur.to_le_bytes().to_vec()) };
        let poser = |nom: &str, architecture: &str, gabarit: Option<&str>| {
            let mut paires = vec![
                paire_texte("general.architecture", architecture),
                paire_texte("tokenizer.ggml.model", "gpt2"),
            ];
            if architecture == "muse" {
                paires.push(virgule("general.sampling.temp", 1.0));
                paires.push(virgule("general.sampling.top_p", 0.95));
                paires.push(("general.sampling.top_k".into(), 5, u32(64)));
            }
            paires.extend(gabarit.map(|gabarit| paire_texte("tokenizer.chat_template", gabarit)));
            let chemin = dossier.path().join(nom);
            fs::write(&chemin, avec(&paires, "token_embd.weight")).unwrap();
            chemin
        };
        let dit = |chemin: &Path, suit: Option<bool>| {
            let lus = json!(faits(chemin, suit, &Dflash::Auto, &[]).unwrap());
            json!([lus["temperature"], lus["topP"], lus["topK"]])
        };
        let (chat, muse, nano) = (json!([0.7, 0.95, 20]), json!([1.0, 0.95, 64]), json!([1.0, 1.0, 0]));
        let rien = json!([null, null, null]);
        for (nom, architecture, gabarit, attendu, suivi) in [
            ("force", "muse", Some("{{ reasoning_effort }}"), &muse, &muse),
            ("pense", "muse", Some("{% if enable_thinking %}"), &chat, &muse),
            (
                "deux",
                "muse",
                Some("{{ reasoning_effort or enable_thinking }}"),
                &rien,
                &muse,
            ),
            ("aucun", "muse", None, &chat, &muse),
            ("nano", "nemochonk", Some("{{ reasoning_effort }}"), &nano, &nano),
            // Ni table, ni tirage écrit : rien à savoir.
            (
                "autre",
                "qwen35",
                Some("{{ reasoning_effort or enable_thinking }}"),
                &chat,
                &chat,
            ),
        ] {
            let chemin = poser(&format!("{nom}.gguf"), architecture, gabarit);
            assert_eq!(dit(&chemin, None), *attendu, "{nom}");
            assert_eq!(dit(&chemin, Some(true)), *suivi, "{nom}");
            assert_eq!(dit(&chemin, Some(false)), chat, "{nom}");
        }
    }

    #[test]
    fn les_faits_d_un_modele_coupe_comptent_tous_ses_morceaux() {
        let dossier = tempfile::tempdir().unwrap();
        let premier = dossier.path().join("m-Q8_0-00001-of-00002.gguf");
        fs::write(&premier, vec![0u8; 100]).unwrap();
        fs::write(dossier.path().join("m-Q8_0-00002-of-00002.gguf"), vec![0u8; 50]).unwrap();
        let lus = faits_avec(&premier, |_| {
            Some(Entete {
                architecture: "qwen4exp".into(),
                metadonnees: [
                    ("general.size_label".to_string(), json!("35B-A3B")),
                    ("qwen4exp.context_length".to_string(), json!(262_144)),
                ]
                .into_iter()
                .collect(),
                taille: 100,
            })
        })
        .unwrap();
        assert_eq!(
            serde_json::to_value(&lus).unwrap(),
            json!({
                "bytes": 150, "quant": "Q8_0", "size": "35 B (3 B actifs)", "architecture": "qwen4exp",
                "family": "Qwen4", "minBuild": 12977, "automatic": true, "contextMax": 262_144, "mtp": false,
                "temperature": 1.0, "topP": 0.95, "topK": 20, "draft": null
            })
        );
        assert!(faits(&dossier.path().join("absent.gguf"), None, &Dflash::Auto, &[]).is_none());
    }
}
