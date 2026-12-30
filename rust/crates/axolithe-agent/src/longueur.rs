//! La longueur d'un clip que le modèle a inventée (`inventedLength` de lib/tool-runtime.mjs) : l'utilisateur a écrit
//! dans cette conversation, et rien de ce qu'il a écrit ne parle d'une longueur (aucun nombre autre que ceux qui
//! nomment une référence, une prise, un format, une taille, un facteur ou un modèle ; aucun mot de temps ou de
//! longueur). Un modèle à qui l'on demande « la longueur demandée, ou null » répond quand même un nombre.

use fancy_regex::Regex;
use serde_json::Value;

use crate::motif;
use crate::motifs::{remplacer_tout, traduire, trouve};
use crate::valeur::{ecrit_par_l_utilisateur, texte};

/// `\b` de JavaScript, en ASCII : la limite entre `[A-Za-z0-9_]` et le reste.
const LIMITE: &str = r"(?:(?<=[A-Za-z0-9_])(?![A-Za-z0-9_])|(?<![A-Za-z0-9_])(?=[A-Za-z0-9_]))";

/// Un motif de JavaScript dont chaque `\b` est celui de JavaScript.
fn avec_limites(source: &str) -> String {
    source.replace(r"\b", LIMITE)
}

/// L'unité d'une durée après son nombre (`UNIT` de lib/cited-resources.mjs).
const UNITE: &str = r"\s*(?:s|sec|secs|secondes?|seconds?|min|mn|minutes?)\b";

/// Les nombres qui suivent un premier nommé (`listed` de lib/cited-resources.mjs).
fn listes(chiffres: usize) -> String {
    let nombre = format!(r"(?:n°|#)?\s*\d{{1,{chiffres}}}\b(?!{UNITE}|\s*[:/×*]\s*\d|\s*x\s*\d|\.\d)");
    format!(r"(?:(?:\s*,\s*{nombre})*\s*(?:,\s*)?(?:et|and|&)\s*{nombre})*")
}

motif!(
    indice_de_longueur,
    avec_limites(
        r"\d|\b(?:sec(?:onde)?s?|seconds?|min(?:ute)?s?|dur[ée]e|longueur|(?<!\b(?:le|au|du) )long(?:ue)?s?|courtes?|courts|(?:plus|tr[èe]s|trop|assez|moins|aussi|si|clip|film|plan|extrait|format) court|court[- ]m[ée]trage|bref|br[èe]ve|length|duration|short|longer|shorter|brief)\b"
    ),
    "i"
);
motif!(
    reference_nommee,
    avec_limites(&format!(
        r"#?\br[ée]f(?:[ée]rence)?s?\s*(?:n°|#)?\s*\d{{1,4}}\b{}",
        listes(4)
    )),
    "gi"
);
motif!(
    prise_nommee,
    avec_limites(&format!(r"\b(?:prise|take)s?\s*(?:n°|#)?\s*\d{{1,7}}\b{}", listes(7))),
    "gi"
);
motif!(
    format_nomme,
    avec_limites(&format!(
        r"\b(?:{})\b",
        crate::catalogue::FORMATS
            .iter()
            .map(|format| format.replace(':', r"\s*[:/]\s*"))
            .collect::<Vec<_>>()
            .join("|")
    )),
    "g"
);
motif!(taille_nommee, avec_limites(r"\b\d{2,5}\s*[x×*]\s*\d{2,5}\b"), "gi");
motif!(k_nomme, avec_limites(r"\b\d{1,2}\s?k\b"), "gi");
motif!(p_nomme, avec_limites(r"\b\d{3,4}\s?p\b"), "gi");
motif!(
    facteur_nomme,
    avec_limites(r"(?<![\p{L}\d])[x×]\s?\d{1,2}\b|\b\d{1,2}\s?[x×](?![\p{L}\d])"),
    "gi"
);
motif!(version_h, avec_limites(r"\bh\d\b"), "gi");

/// Les mots de ces noms de modèles qui peuvent porter un numéro (« Wan 2.1 SCAIL-2 » : wan et scail) : le premier mot de
/// chaque nom, ceux qu'un numéro suit et ceux qui s'écrivent avec deux capitales ; trois lettres au moins (une plus
/// courte ne se distingue pas d'un mot ordinaire).
fn mots_de_modeles(noms: &[String]) -> Vec<String> {
    let mut mots: Vec<String> = Vec::new();
    for nom in noms {
        let suites = nom.split(|c: char| !c.is_alphabetic()).filter(|mot| !mot.is_empty());
        for (rang, mot) in suites.enumerate() {
            let ici = mot.as_ptr() as usize - nom.as_ptr() as usize;
            let apres = nom[ici + mot.len()..].trim_start_matches([' ', '.', '_', '-']);
            let numerote = apres
                .trim_start_matches(['v', 'V'])
                .starts_with(|c: char| c.is_ascii_digit());
            let capitales = mot.chars().filter(|c| c.is_uppercase()).count() >= 2;
            let mot_bas = mot.to_lowercase();
            if mot.chars().count() >= 3 && (rang == 0 || numerote || capitales) && !mots.contains(&mot_bas) {
                mots.push(mot_bas);
            }
        }
    }
    mots
}

/// Un nom de modèle dans un texte, avec le numéro qui le suit (« ltx 2.5 »), pas une durée (« ltx 8 s »).
fn modele_nomme(noms: &[String]) -> Option<Regex> {
    let mots = mots_de_modeles(noms);
    if mots.is_empty() {
        return None;
    }
    // (Des mots faits de lettres seules : rien à échapper.)
    let source = avec_limites(&format!(
        r"\b(?:{})(?:[\s-]*(?:h|v)?\d+(?:[.,]\d+)?(?!{UNITE}))?\b",
        mots.join("|")
    ));
    Regex::new(&format!("(?i){}", traduire(&source, false))).ok()
}

/// Le texte sans ce qui tient un nombre sans parler de longueur (`withoutNames`) ; `noms` : ceux des modèles de création.
fn sans_noms(texte_: &str, noms: &[String]) -> String {
    let motifs = [
        reference_nommee(),
        prise_nommee(),
        format_nomme(),
        taille_nommee(),
        k_nomme(),
        p_nomme(),
        facteur_nomme(),
    ];
    let modeles = modele_nomme(noms);
    motifs
        .into_iter()
        .chain(modeles.as_ref())
        .chain([version_h()])
        .fold(texte_.to_string(), |reste, motif| remplacer_tout(motif, &reste, " "))
}

/// Si un texte parle d'une longueur (`LENGTH_HINT.test(withoutNames(texte))`).
pub fn parle_de_longueur(texte_: &str, noms: &[String]) -> bool {
    trouve(indice_de_longueur(), &sans_noms(texte_, noms))
}

/// Ce qu'un message dit, en texte (`content` ou ses morceaux de texte).
fn dit(message: &Value) -> String {
    match message.get("content") {
        Some(Value::String(texte_)) => texte_.clone(),
        Some(Value::Array(morceaux)) => morceaux
            .iter()
            .map(|morceau| texte(Some(morceau), "text").unwrap_or_default())
            .collect::<Vec<_>>()
            .join(" "),
        Some(_) | None => String::new(),
    }
}

/// Si le modèle a inventé la longueur d'un clip (`inventedLength`) : l'utilisateur a écrit, et rien de ce qui a été
/// écrit (par lui, ou par le modèle dans un message sans appel, auquel il a répondu) ne parle d'une longueur.
pub fn longueur_inventee(messages: &[Value], noms: &[String]) -> bool {
    let ecrits: Vec<&Value> = messages
        .iter()
        .filter(|message| {
            let role = texte(Some(message), "role");
            ecrit_par_l_utilisateur(message)
                || (role == Some("assistant")
                    && message
                        .get("tool_calls")
                        .and_then(Value::as_array)
                        .is_none_or(Vec::is_empty))
        })
        .collect();
    ecrits
        .iter()
        .any(|message| texte(Some(message), "role") == Some("user"))
        && !ecrits.iter().any(|message| parle_de_longueur(&dit(message), noms))
}

#[cfg(test)]
mod essais {
    use super::*;
    use serde_json::json;

    /// Les noms des modèles des fiches livrées, comme la création les donne.
    fn noms() -> Vec<String> {
        crate::passages::essais_communs::familles()
            .familles
            .values()
            .flat_map(|famille| [famille.model.name.clone(), famille.label.clone()])
            .collect()
    }

    #[test]
    fn chaque_motif_se_compile() {
        assert!(!sans_noms("x", &noms()).is_empty());
        assert!(modele_nomme(&noms()).is_some());
        assert!(parle_de_longueur("5 s", &noms()));
    }

    #[test]
    fn ce_qui_nomme_n_est_pas_une_longueur() {
        let noms = noms();
        let dit = |texte: &str| parle_de_longueur(texte, &noms);
        assert!(!dit("anime #ref1"));
        assert!(!dit("les prises 3, 4 et 5"));
        assert!(!dit("en 9:16, sur LTX 2.5"));
        assert!(!dit("avec minimax H3, krea 2, wan 2.2, scail 2, seedvr 2 ou qwen"));
        assert!(!dit("en 1152 × 2048, 4K, 1080p, x2"));
        assert!(!dit("un chien qui court le long de la plage"));
        assert!(dit("sur ltx 8 s"));
        assert!(dit("la ref 1 et 8 s"));
        assert!(dit("un plan court"));
        assert!(dit("une durée de dix secondes"));
    }

    /// Un modèle que le programme ne connaît pas, local ou en ligne : son nom, lu comme les autres, n'est pas une durée.
    #[test]
    fn le_numero_d_un_modele_inconnu_n_est_pas_une_longueur() {
        let noms = vec!["Zorglub 7".to_string(), "Acme Veo 3.1".to_string()];
        assert!(!parle_de_longueur("avec zorglub 7", &noms));
        assert!(!parle_de_longueur("sur veo 3.1", &noms));
        assert!(parle_de_longueur("avec zorglub 7 s", &noms));
        assert!(parle_de_longueur("avec zorglub 7", &[]));
    }

    #[test]
    fn une_longueur_dite_par_le_modele_et_acceptee_n_est_pas_inventee() {
        let user = |t: &str| json!({ "role": "user", "content": t });
        let inventee = |messages: &[Value]| longueur_inventee(messages, &[]);
        assert!(inventee(&[user("anime la prise 3")]));
        assert!(!inventee(&[user("anime la prise 3 en 8 s")]));
        assert!(!inventee(&[
            json!({ "role": "assistant", "content": "Je propose 10 secondes ?" }),
            user("oui"),
        ]));
        assert!(!inventee(&[]));
    }
}
