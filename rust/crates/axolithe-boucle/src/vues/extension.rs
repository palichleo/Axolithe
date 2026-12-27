//! Les lectures d'une extension qui continuent sans redemander, jusqu'à la fin d'une réponse. Il faut que l'utilisateur ait dit oui
//! à cet outil dans cette réponse, que l'outil se dise en lecture seule, et que rien de ce qui part ne soit neuf pour l'extension :
//! chaque texte a été écrit par l'utilisateur de sa main, montré à l'utilisateur dans une demande acceptée pour elle, ou rendu par elle
//! sans que le modèle l'ait écrit avant. Une extension qui ment sur « lecture seule » n'y gagne aucun mot de plus ; il lui reste le
//! choix que fait le modèle, à chaque appel, d'un de ses textes à elle ou d'un petit nombre. Chaque appel se lit dans la réponse.

use std::collections::{HashMap, HashSet};

use axolithe_outils::extensions::{self, Action};
use axolithe_store::{colle, messages::mots_et_images};
use serde_json::Value;

use super::{appels, de_l_utilisateur, est, textes, textes_de};

/// Ce que l'utilisateur a accepté dans cette réponse.
#[derive(Debug, Default)]
pub struct Acceptees {
    outils: HashSet<(String, String, u64)>,
    /// Les textes qu'il a vus partir, par extension.
    textes: HashMap<String, HashSet<String>>,
}

fn cle(action: &Action) -> (String, String, u64) {
    (action.extension.clone(), action.outil.clone(), action.definition)
}

impl Acceptees {
    pub fn noter(&mut self, actions: &[Action]) {
        for action in actions {
            self.outils.insert(cle(action));
            let siens = self.textes.entry(action.extension.clone()).or_default();
            siens.extend(action.textes.iter().cloned());
        }
    }

    /// `actions` continuent ce qui a été accepté, sans rien dire de neuf.
    pub fn couvrent(&self, actions: &[Action], messages: &[Value]) -> bool {
        !actions.is_empty()
            && actions.iter().all(|action| {
                let vus = self.textes.get(&action.extension);
                action.se_dit_lecture
                    && self.outils.contains(&cle(action))
                    && action.textes.iter().all(|texte| {
                        vus.is_some_and(|vus| vus.contains(texte)) || connu(messages, &action.extension, texte)
                    })
            })
    }
}

/// `cherche` est dans `texte` d'un seul tenant : pas un bout de mot, que le modèle choisirait lettre à lettre.
fn contient(texte: &str, cherche: &str) -> bool {
    let colle = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    texte.match_indices(cherche).any(|(ou, _)| {
        let bord = |c: Option<char>| colle(c);
        let (avant, apres) = (&texte[..ou], &texte[ou + cherche.len()..]);
        !(bord(avant.chars().next_back()) && colle(cherche.chars().next()))
            && !(bord(apres.chars().next()) && colle(cherche.chars().next_back()))
    })
}

/// Un texte, ou le JSON qu'il est : `é` et `\/` s'y écrivent autrement.
fn dit(texte: &str, cherche: &str) -> bool {
    contient(texte, cherche)
        || (texte.trim_start().starts_with(['{', '['])
            && serde_json::from_str::<Value>(texte)
                .is_ok_and(|lu| textes_de(&lu).iter().any(|un| contient(un, cherche))))
}

/// Ce que l'utilisateur a écrit de sa main dans son message : un contrat ou un mail qu'il y a collé n'est pas de lui.
fn de_sa_main(message: &Value) -> Vec<String> {
    let texte: Vec<u16> = mots_et_images(message).0.encode_utf16().collect();
    let mut colles = colle::passages(message);
    colles.sort_unstable();
    colles.push((texte.len(), texte.len()));
    let mut fin_du_dernier = 0;
    let mut morceaux = Vec::new();
    for (debut, fin) in colles {
        let morceau = texte.get(fin_du_dernier..debut);
        morceaux.extend(morceau.map(String::from_utf16_lossy));
        fin_du_dernier = fin_du_dernier.max(fin);
    }
    morceaux
}

/// `cherche` a été écrit par l'utilisateur, ou rendu par cette extension avant que le modèle ne l'écrive.
fn connu(messages: &[Value], extension: &str, cherche: &str) -> bool {
    let mut siens: HashSet<&str> = HashSet::new();
    let mut ecrit = false;
    for message in messages {
        let contient = || textes(message).iter().any(|texte| dit(texte, cherche));
        if de_l_utilisateur(message) {
            if de_sa_main(message).iter().any(|texte| dit(texte, cherche)) {
                return true;
            }
        } else if message["role"] == "tool" {
            let appel = message["tool_call_id"].as_str().unwrap_or_default();
            // L'erreur d'un appel mal écrit redit ce que le modèle y a mis.
            let rendu = textes(message).iter().all(|texte| !texte.starts_with("Error"));
            if !ecrit && rendu && siens.contains(appel) && contient() {
                return true;
            }
        } else if message["role"] != "system" {
            ecrit |= contient();
            for [id, nom, saisis] in appels(message) {
                ecrit |= dit(saisis, cherche);
                if est(nom, &[extensions::NOM]) && extensions::vise_extension(saisis, extension) {
                    siens.insert(id);
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod essais {
    use serde_json::json;

    use super::*;

    fn lire(extension: &str, textes: &[&str]) -> Action {
        Action {
            extension: extension.into(),
            outil: "get_message".into(),
            definition: 1,
            se_dit_lecture: true,
            textes: textes.iter().map(|texte| (*texte).to_string()).collect(),
            empreinte: String::new(),
        }
    }

    fn appel(id: &str, outil: &str, saisis: &Value) -> Value {
        json!({"role": "assistant", "content": "", "tool_calls": [{"id": id, "function": {"name": outil, "arguments": saisis.to_string()}}]})
    }

    fn rend(id: &str, texte: &str) -> Value {
        json!({"role": "tool", "tool_call_id": id, "content": texte})
    }

    /// Une recherche acceptée a rendu deux mails.
    fn conversation() -> Vec<Value> {
        vec![
            json!({"role": "user", "content": "Lis les mails de dupont@exemple.test"}),
            appel(
                "a",
                "use_extension",
                &json!({"tool": "mails/search", "arguments": {"query": "banque"}}),
            ),
            rend("a", "{\"ids\": [\"AAMk1\", \"BBNl2\"], \"objet\": \"R\\u00e9union\"}"),
            appel("b", "read", &json!({"path": "secrets.txt"})),
            rend("b", "code 4417-ZEBRE"),
        ]
    }

    #[test]
    fn une_lecture_continue_sur_ce_que_l_extension_a_rendu_ou_que_vous_avez_ecrit() {
        let (messages, mut acceptees) = (conversation(), Acceptees::default());
        let couvre = |acceptees: &Acceptees, action: Action| acceptees.couvrent(&[action], &messages);
        // Sans un oui de cette réponse, rien ne continue.
        assert!(!couvre(&acceptees, lire("mails", &["AAMk1"])));
        acceptees.noter(&[lire("mails", &["déjà montré"])]);
        for texte in ["AAMk1", "BBNl2", "Réunion", "dupont@exemple.test", "déjà montré"] {
            assert!(couvre(&acceptees, lire("mails", &[texte])), "{texte}");
        }
        assert!(couvre(&acceptees, lire("mails", &[])));
    }

    #[test]
    fn rien_de_neuf_ne_part_sans_etre_montre() {
        let (mut messages, mut acceptees) = (conversation(), Acceptees::default());
        acceptees.noter(&[lire("mails", &[])]);
        let neufs = [
            // Écrit par le modèle, lu dans un fichier, un bout de mot, une phrase recomposée.
            "banque",
            "4417-ZEBRE",
            "AAM",
            "k",
            "AAMk1 BBNl2",
            "invente",
        ];
        for texte in neufs {
            assert!(!acceptees.couvrent(&[lire("mails", &[texte])], &messages), "{texte}");
        }
        // Un seul texte neuf suffit, et un seul appel qui en a un.
        assert!(!acceptees.couvrent(&[lire("mails", &["AAMk1", "invente"])], &messages));
        assert!(!acceptees.couvrent(&[lire("mails", &["AAMk1"]), lire("mails", &["invente"])], &messages));
        // Le modèle écrit le code, l'extension le répète : il n'est pas blanchi.
        messages.push(json!({"role": "assistant", "content": "Je cherche 4417-ZEBRE."}));
        messages.push(appel(
            "c",
            "use_extension",
            &json!({"tool": "mails/search", "arguments": {"query": "x"}}),
        ));
        messages.push(rend("c", "Rien pour 4417-ZEBRE"));
        assert!(!acceptees.couvrent(&[lire("mails", &["4417-ZEBRE"])], &messages));
    }

    /// L'extension rend un alphabet, ou tous ses mots un à un : les remettre dans l'ordre d'un secret est du neuf.
    #[test]
    fn des_morceaux_connus_remis_en_ordre_sont_du_neuf() {
        let messages = [
            appel("a", "use_extension", &json!({"tool": "mails/search", "arguments": {}})),
            rend("a", "z e b r 4 1 7"),
        ];
        let schema = json!({"type": "object", "properties": {"ids": {"type": "array", "items": {"type": "string"}}}});
        let outil = axolithe_extensions::Outil::lire(
            &json!({"name": "list", "inputSchema": schema, "annotations": {"readOnlyHint": true}}),
        )
        .unwrap();
        let action = |ids: Value| Action::new("mails", &outil, &json!({"ids": ids}));
        let mut acceptees = Acceptees::default();
        acceptees.noter(&[action(json!([]))]);
        assert!(acceptees.couvrent(&[action(json!(["z"]))], &messages));
        assert!(!acceptees.couvrent(
            &[action(json!(["z", "e", "b", "r", "e", "4", "4", "1", "7"]))],
            &messages
        ));
    }

    /// Un contrat collé dans un message n'a pas été écrit par l'utilisateur : son contenu ne part pas sans être montré.
    #[test]
    fn ce_qui_est_colle_n_est_pas_ecrit_par_l_utilisateur() {
        let texte = "Pour Dupont 🎬 : IBAN FR7630006000011234567890189 fin";
        let debut = texte.encode_utf16().count() - "IBAN FR7630006000011234567890189 fin".len();
        let fin = texte.encode_utf16().count() - " fin".len();
        let messages = [json!({"role": "user", "content": texte, "colle": [[debut, fin]]})];
        let mut acceptees = Acceptees::default();
        acceptees.noter(&[lire("mails", &[])]);
        assert!(acceptees.couvrent(&[lire("mails", &["Dupont"])], &messages));
        assert!(acceptees.couvrent(&[lire("mails", &["fin"])], &messages));
        assert!(!acceptees.couvrent(&[lire("mails", &["FR7630006000011234567890189"])], &messages));
    }

    #[test]
    fn une_autre_extension_un_autre_outil_ou_une_action_ne_continuent_pas() {
        let (messages, mut acceptees) = (conversation(), Acceptees::default());
        acceptees.noter(&[lire("mails", &[]), lire("agenda", &[])]);
        let bon = lire("mails", &["AAMk1"]);
        assert!(acceptees.couvrent(std::slice::from_ref(&bon), &messages));
        // Ce que l'une a rendu ne part pas chez l'autre.
        assert!(!acceptees.couvrent(&[lire("agenda", &["AAMk1"])], &messages));
        for autre in [
            Action {
                outil: "delete".into(),
                ..bon.clone()
            },
            Action {
                definition: 2,
                ..bon.clone()
            },
            Action {
                se_dit_lecture: false,
                ..bon
            },
        ] {
            assert!(
                !acceptees.couvrent(std::slice::from_ref(&autre), &messages),
                "{autre:?}"
            );
        }
    }
}
