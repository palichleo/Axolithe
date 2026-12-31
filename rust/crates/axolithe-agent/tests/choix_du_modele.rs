//! Avec quoi une demande se fait, sur les fiches et les workflows livrés : ce que prend quelqu'un qui a tout, quelqu'un qui n'a
//! rien, et quelqu'un qui n'a qu'une partie. Le chat, « Qui fait quoi ? » et la Bobine répondent la même chose.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "des essais : un échec fait tomber l'essai"
)]

use std::path::Path;

use axolithe_agent::catalogue::{Catalogue, ContexteStudio, Fournies, OptionsRoute, Origine, Route, deja_dit};
use axolithe_agent::choix::Choix;
use axolithe_agent::directeur::{Dirige, Etat, diriger, table_de_la_page};
use axolithe_agent::film::plans::Projet;
use axolithe_agent::formulation::Formulation;
use axolithe_agent::table;
use axolithe_agent::usages::usage_de;
use axolithe_core::Probleme;
use axolithe_models::familles::{self, Familles};
use serde_json::{Map, Value, json};

struct Ordinateur {
    familles: Familles,
    workflows: Vec<Value>,
}

/// Un ordinateur où sont les fichiers de ces familles ; les autres se téléchargent.
fn ordinateur(la: impl Fn(&str) -> bool) -> Ordinateur {
    let racine = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut chemins: Vec<_> = std::fs::read_dir(racine.join("runner/workflows"))
        .unwrap()
        .map(|entree| entree.unwrap().path())
        .filter(|chemin| chemin.extension().is_some_and(|e| e == "json"))
        .collect();
    chemins.sort();
    let workflows = chemins
        .iter()
        .map(|chemin| {
            let mut workflow: Value = serde_json::from_str(&std::fs::read_to_string(chemin).unwrap()).unwrap();
            let pret = la(workflow["pipeline"].as_str().unwrap());
            workflow["ready"] = json!(pret);
            workflow["builtin"] = json!(true);
            if !pret {
                workflow["unavailableKind"] = json!("files");
            }
            workflow
        })
        .collect();
    Ordinateur {
        familles: familles::lire(&racine.join("runner/families")).unwrap(),
        workflows,
    }
}

fn tout() -> Ordinateur {
    ordinateur(|_| true)
}

fn rien() -> Ordinateur {
    ordinateur(|_| false)
}

fn avec(presents: &'static [&'static str]) -> Ordinateur {
    ordinateur(move |famille| presents.contains(&famille))
}

/// Des entrées, par rôle : `("reference", "image", 3)`.
fn entrees(donnees: &[(&str, &str, usize)]) -> Fournies {
    donnees
        .iter()
        .map(|(role, media, combien)| {
            let source = json!({"image": 0, "media": media}).as_object().unwrap().clone();
            ((*role).to_string(), vec![source; *combien])
        })
        .collect()
}

impl Ordinateur {
    fn catalogue(&self) -> Catalogue<'_> {
        Catalogue {
            workflows: &self.workflows,
            familles: &self.familles,
        }
    }

    fn route(
        &self,
        verbe: &str,
        donnees: &[(&str, &str, usize)],
        arguments: Map<String, Value>,
        options: OptionsRoute<'_>,
    ) -> Result<Route, Probleme> {
        self.catalogue().router(verbe, &arguments, &entrees(donnees), options)
    }

    /// Ce que l'application dit du modèle pris : ses notes, et le fait à dire une fois ; ou son refus.
    fn dit(&self, verbe: &str, donnees: &[(&str, &str, usize)], arguments: Value) -> (Vec<String>, Option<String>) {
        match self.route(
            verbe,
            donnees,
            arguments.as_object().unwrap().clone(),
            OptionsRoute::default(),
        ) {
            Ok(route) => (route.notes, route.fait),
            Err(probleme) => (vec![probleme.texte()], None),
        }
    }

    /// La famille que le chat prend, sans modèle nommé.
    fn prend(&self, verbe: &str, donnees: &[(&str, &str, usize)], plus: Value, faite_par: &[&str]) -> String {
        let mut arguments = plus.as_object().unwrap().clone();
        arguments.insert("prompt".into(), json!("A boat at dawn."));
        let origines: Vec<Origine> = faite_par
            .iter()
            .map(|famille| Origine {
                workflow: String::new(),
                famille: Some((*famille).to_string()),
            })
            .collect();
        let options = OptionsRoute {
            origines: &origines,
            ..OptionsRoute::default()
        };
        match self.route(verbe, donnees, arguments, options) {
            Ok(route) => route.workflow["pipeline"].as_str().unwrap().to_string(),
            Err(probleme) => format!("refus : {}", probleme.texte()),
        }
    }

    /// Ce que « Qui fait quoi ? » montre, sans choix de l'utilisateur.
    fn montre(&self, usage: &str) -> String {
        let entrees = table::entrees_locales(&self.catalogue()).unwrap();
        let id = table::defaut_implicite(usage, &entrees).unwrap_or_default();
        let entree = entrees.iter().find(|e| e["id"] == json!(id));
        entree.map_or_else(String::new, |e| e["family"].as_str().unwrap().to_string())
    }

    /// La famille d'une prise de la Bobine à qui personne n'a choisi de modèle.
    fn filme(&self, plan: Value) -> String {
        self.filme_avec(plan, &Map::new())
    }

    fn filme_avec(&self, plan: Value, choisis: &Map<String, Value>) -> String {
        let modeles = self.catalogue().modeles_video(false, choisis);
        let projet = Projet {
            prises: &[],
            modeles: &modeles,
            membres: &[],
        };
        let mut entier =
            json!({ "id": "p", "at": 0, "from": 0, "to": 5, "kind": "video", "todo": { "prompt": "Une barque" } });
        for (cle, valeur) in plan.as_object().cloned().unwrap_or_else(Map::new) {
            entier[cle] = valeur;
        }
        let modele = projet.modele_du_plan(&entier).unwrap();
        modele["family"].as_str().unwrap().to_string()
    }
}

const IMAGE: (&str, &str, usize) = ("source", "image", 1);
const DEBUT: (&str, &str, usize) = ("start_image", "image", 1);
const VIDEO: (&str, &str, usize) = ("source", "video", 1);

/// Quelqu'un qui a déjà tous les modèles : ce qu'il avait hier.
#[test]
fn qui_a_tout_garde_ses_modeles() {
    let ici = tout();
    for (verbe, donnees, attendu) in [
        ("create_image", &[][..], "krea2"),
        ("create_image", &[IMAGE][..], "qwen_image_edit"),
        ("create_image", &[("reference", "image", 1)][..], "qwen_image_edit"),
        (
            "create_image",
            &[IMAGE, ("reference", "image", 2)][..],
            "qwen_image_edit",
        ),
        ("create_video", &[][..], "ltx25"),
        ("create_video", &[DEBUT][..], "ltx25"),
        ("create_video", &[DEBUT, ("end_image", "image", 1)][..], "ltx25"),
        ("create_video", &[("reference", "image", 2)][..], "ltx25"),
        ("extend_video", &[VIDEO][..], "ltx25"),
        (
            "replace_character",
            &[VIDEO, ("reference", "image", 1)][..],
            "wan_scail2",
        ),
        ("create_object", &[IMAGE][..], "trellis"),
        ("upscale", &[IMAGE][..], "seedvr2"),
        ("upscale", &[VIDEO][..], "realesrgan_video"),
        ("interpolate", &[VIDEO][..], "rife"),
    ] {
        assert_eq!(
            ici.prend(verbe, donnees, json!({}), &[]),
            attendu,
            "{verbe} {donnees:?}"
        );
    }
    for (usage, attendu) in [
        ("image", "krea2"),
        ("image_edit", "qwen_image_edit"),
        ("video", "ltx25"),
        ("animate", "ltx25"),
        ("extend", "ltx25"),
        ("replace", "wan_scail2"),
        ("camera", "ltx25_refilm"),
        ("music", "acestep15"),
        ("sound", "moss_sfx"),
        ("object", "trellis"),
        ("upscale", "seedvr2"),
        ("interpolate", "rife"),
    ] {
        assert_eq!(ici.montre(usage), attendu, "{usage}");
    }
    for plan in [
        json!({}),
        json!({ "photos": { "start": { "runId": "a" } } }),
        json!({ "todo": { "prompt": "La suite", "suite": true } }),
    ] {
        assert_eq!(ici.filme(plan.clone()), "ltx25", "{plan}");
    }
}

/// Une suite reste au modèle qui a fait la vidéo, un agrandissement à celui qui l'a déjà agrandie.
#[test]
fn une_suite_reste_au_modele_qui_a_fait_la_video() {
    let ici = tout();
    assert_eq!(
        ici.prend("extend_video", &[VIDEO], json!({}), &["minimax_h3"]),
        "minimax_h3"
    );
    assert_eq!(ici.prend("extend_video", &[VIDEO], json!({}), &["ltx25"]), "ltx25");
    // Même avec un sujet de plus, que LTX 2.5 ne met pas dans une suite : il est laissé, et c'est dit.
    let sujet = [VIDEO, ("reference", "image", 1)];
    assert_eq!(ici.prend("extend_video", &sujet, json!({}), &["ltx25"]), "ltx25");
    assert_eq!(
        ici.prend("upscale", &[IMAGE], json!({}), &["realesrgan_image"]),
        "realesrgan_image"
    );
    // Une vidéo neuve qui part d'une image n'est pas une suite : son modèle ne compte pas.
    assert_eq!(ici.prend("create_video", &[DEBUT], json!({}), &["wan22"]), "ltx25");
}

/// Ce qui change chez quelqu'un qui a tout : celui qui prend toute la demande, sujets et longueur, passe devant.
#[test]
fn celui_qui_prend_toute_la_demande_passe_devant() {
    let trois = [("reference", "image", 3)];
    assert_eq!(tout().prend("create_video", &trois, json!({}), &[]), "minimax_h3");
    // Pas là, il ne se propose pas : sa licence a des conditions. Celui qui est là en prend deux.
    assert_eq!(
        avec(&["ltx25", "wan22"]).prend("create_video", &trois, json!({}), &[]),
        "ltx25"
    );
    // Libre, il se propose : il prend l'image et la référence, celui qui est là n'en prend qu'une.
    let deux = [IMAGE, ("reference", "image", 1)];
    assert_eq!(
        avec(&["krea2"]).prend("create_image", &deux, json!({}), &[]),
        "qwen_image_edit"
    );
    // La longueur en fait partie : LTX 2.5 s'arrête à dix secondes, MiniMax H3 à quatorze ; au-delà, aucun ne la fait.
    for (secondes, attendu) in [(8, "ltx25"), (12, "minimax_h3"), (15, "minimax_h3"), (30, "ltx25")] {
        let longue = json!({ "duration": secondes });
        assert_eq!(tout().prend("create_video", &[], longue, &[]), attendu, "{secondes} s");
    }
    let court = json!({ "duration": 2 });
    assert_eq!(
        avec(&["pi_h3", "wan22_text"]).prend("create_video", &[], court, &[]),
        "wan22_text"
    );
}

/// Quelqu'un qui n'a rien : un modèle libre, jamais un modèle à conditions tant qu'un libre sait faire.
#[test]
fn qui_n_a_rien_recoit_un_modele_libre() {
    let ici = rien();
    for (verbe, donnees, attendu) in [
        ("create_image", &[][..], "moss"),
        ("create_image", &[IMAGE][..], "qwen_image_edit"),
        ("create_video", &[][..], "wan22_text"),
        ("create_video", &[DEBUT][..], "wan22"),
        (
            "replace_character",
            &[VIDEO, ("reference", "image", 1)][..],
            "wan_scail2",
        ),
        ("create_object", &[IMAGE][..], "trellis"),
    ] {
        assert_eq!(
            ici.prend(verbe, donnees, json!({}), &[]),
            attendu,
            "{verbe} {donnees:?}"
        );
    }
    for (usage, attendu) in [
        ("image", "moss"),
        ("image_edit", "qwen_image_edit"),
        ("video", "wan22_text"),
        ("animate", "wan22"),
    ] {
        assert_eq!(ici.montre(usage), attendu, "{usage}");
    }
    assert_eq!(ici.filme(json!({})), "wan22_text");
    assert_eq!(ici.filme(json!({ "photos": { "start": { "runId": "a" } } })), "wan22");
}

/// Un modèle déjà là passe avant un meilleur à télécharger, et « libre » ne départage jamais deux modèles présents.
#[test]
fn ce_qui_est_deja_la_passe_avant_un_telechargement() {
    let ici = avec(&["wan22_text", "krea2"]);
    assert_eq!(ici.prend("create_video", &[], json!({}), &[]), "wan22_text");
    assert_eq!(ici.montre("video"), "wan22_text");
    assert_eq!(ici.filme(json!({})), "wan22_text");
    assert_eq!(ici.prend("create_image", &[], json!({}), &[]), "krea2");
    // Il ne sait pas partir d'un texte seul : un libre qui le sait se propose.
    assert_eq!(
        avec(&["wan22"]).prend("create_video", &[], json!({}), &[]),
        "wan22_text"
    );
}

/// Un modèle que le programme ne connaît pas : la fiche et le workflow d'un modèle livré, sous un autre nom.
fn ajoute(ici: &mut Ordinateur, comme: &str, nom: &str, fiche: impl Fn(&mut Value)) {
    let mut manifeste = ici.familles.manifestes[comme].clone();
    manifeste["family"] = json!(nom);
    manifeste["model"]["name"] = json!(nom);
    fiche(&mut manifeste);
    let famille = serde_json::from_value(manifeste.clone()).unwrap();
    ici.familles.familles.insert(nom.to_string(), famille);
    ici.familles.manifestes.insert(nom.to_string(), manifeste);
    let mut workflow = ici
        .workflows
        .iter()
        .find(|w| w["pipeline"] == json!(comme))
        .unwrap()
        .clone();
    workflow["id"] = json!(nom);
    workflow["name"] = json!(nom);
    workflow["pipeline"] = json!(nom);
    ici.workflows.push(workflow);
}

/// Le premier modèle que le Studio montre pour un verbe.
fn studio(ici: &Ordinateur, verbe: &str) -> String {
    let vu = ici.catalogue().studio(ContexteStudio::default());
    vu[verbe][0]["family"].as_str().unwrap().to_string()
}

/// Une fiche de plus, la meilleure pour un usage : elle est le choix d'Axolithe partout, sans une ligne de code.
#[test]
fn une_fiche_de_plus_devient_le_choix_d_axolithe_partout() {
    let mut ici = tout();
    ajoute(&mut ici, "ltx25", "inventee", |fiche| {
        fiche["usages"] = json!({"video": {"rang": 99}, "animate": {"rang": 99}});
    });
    assert_eq!(ici.prend("create_video", &[], json!({}), &[]), "inventee");
    assert_eq!(ici.montre("video"), "inventee");
    assert_eq!(ici.filme(json!({})), "inventee");
    assert_eq!(studio(&ici, "create_video"), "inventee");
    // Elle ne dit rien d'une suite : celui qui le dit garde sa place.
    assert_eq!(ici.prend("extend_video", &[VIDEO], json!({}), &[]), "ltx25");
    assert_eq!(studio(&tout(), "create_video"), "ltx25");
}

/// Une fiche muette n'est pas mauvaise : après les autres, choisissable partout, et prise quand elle est seule.
#[test]
fn une_fiche_muette_reste_choisissable_et_sert_quand_elle_est_seule() {
    let muette = |ici: &mut Ordinateur| {
        ajoute(ici, "ltx25", "muette", |fiche| {
            fiche.as_object_mut().unwrap().shift_remove("usages");
        });
    };
    let mut ici = tout();
    muette(&mut ici);
    assert_eq!(ici.montre("video"), "ltx25");
    let entrees = table::entrees_locales(&ici.catalogue()).unwrap();
    let sienne = entrees.iter().find(|e| e["family"] == "muette").unwrap();
    assert_eq!(
        sienne["usages"],
        json!(["video", "animate", "between", "subjects", "extend"])
    );
    // Les autres partis, elle fait tout ce que ses entrées permettent.
    ici.workflows.retain(|w| w["pipeline"] == "muette");
    assert_eq!(ici.prend("create_video", &[DEBUT], json!({}), &[]), "muette");
    assert_eq!(ici.montre("animate"), "muette");
}

/// L'état du directeur, avec ce que l'utilisateur a choisi : `{usage: famille}`.
fn choisi(ici: &Ordinateur, choix: &[(&str, &str)]) -> Etat {
    let id = |famille: &str| {
        let workflow = ici.workflows.iter().find(|w| w["pipeline"] == json!(famille)).unwrap();
        workflow["id"].clone()
    };
    let defauts: Map<String, Value> = choix.iter().map(|(usage, f)| ((*usage).to_string(), id(f))).collect();
    let entrees = table::entrees_locales(&ici.catalogue()).unwrap();
    Etat::nouveau(entrees, Choix::lire(Some(&json!({ "defaults": defauts }))))
}

fn famille_de(etat: &Etat, usage: &str) -> String {
    let entree = etat
        .entrees
        .iter()
        .find(|e| e["id"] == etat.defauts[usage]["id"])
        .unwrap();
    entree["family"].as_str().unwrap().to_string()
}

/// Le modèle choisi pour une image vaut pour une affiche, tant que l'affiche n'a pas le sien.
#[test]
fn le_choix_d_une_image_vaut_pour_une_affiche() {
    let ici = tout();
    let sans = choisi(&ici, &[]);
    assert_eq!(
        (famille_de(&sans, "image"), famille_de(&sans, "with_text")),
        ("krea2".into(), "moss".into())
    );
    let krea = choisi(&ici, &[("image", "krea2")]);
    assert_eq!(famille_de(&krea, "with_text"), "krea2");
    assert_eq!(
        krea.defauts["image"]["explicit"], true,
        "gardé, même quand Axolithe prendrait le même"
    );
    let deux = choisi(&ici, &[("image", "krea2"), ("with_text", "moss")]);
    assert_eq!(famille_de(&deux, "with_text"), "moss");
}

/// Un choix dont les fichiers sont partis : un modèle qui est là le remplace pour cette fois, et c'est dit. Le choix reste.
#[test]
fn un_choix_parti_de_l_ordinateur_est_remplace_et_dit() {
    let vers = |ici: &Ordinateur| {
        let etat = choisi(ici, &[("image", "krea2")]);
        let demande = json!({"prompt": "A boat."}).as_object().unwrap().clone();
        diriger(&etat.entrees, &etat.defauts, "create_image", &demande, false, &[]).unwrap()
    };
    let Some(Dirige::Local { arguments, notes }) = vers(&avec(&["moss"])) else {
        panic!("un modèle de cet ordinateur");
    };
    assert_eq!(
        arguments["workflow"],
        choisi(&tout(), &[("image", "moss")]).defauts["image"]["id"]
    );
    assert_eq!(
        notes,
        ["Krea 2 n’est pas sur cet ordinateur : la proposition passe par MOSS Image."]
    );
    let Some(Dirige::Local { arguments, notes }) = vers(&tout()) else {
        panic!("un modèle de cet ordinateur");
    };
    assert_eq!(
        arguments["workflow"],
        choisi(&tout(), &[("image", "krea2")]).defauts["image"]["id"]
    );
    assert!(notes.is_empty());
}

/// Chaque fiche livrée dit sa licence, et ne nomme que des usages qui existent et qu'elle sert.
#[test]
fn chaque_fiche_livree_dit_sa_licence_et_des_usages_qu_elle_sert() {
    let ici = tout();
    let entrees = table::entrees_locales(&ici.catalogue()).unwrap();
    let racine = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let lus = std::fs::read_to_string(racine.join("runner/downloads.json")).unwrap();
    let telecharges: Map<String, Value> = serde_json::from_str(&lus).unwrap();
    for (nom, fiche) in &ici.familles.manifestes {
        let licence = &fiche["model"]["license"];
        let sorte = licence["kind"].as_str();
        assert!(
            matches!(sorte, Some("open" | "open_except_arms" | "conditions")),
            "{nom}"
        );
        // Son nom et son lien sont ceux d'un de ses fichiers, tels qu'ils se montrent avant de les télécharger.
        let memes = |l: &Value| l["name"] == licence["name"] && l["url"] == licence["url"];
        assert!(telecharges.values().any(|f| memes(&f["license"])), "{nom}");
        for (usage, dit) in fiche["usages"].as_object().unwrap() {
            assert!(usage_de(usage).is_some(), "{nom} : {usage}");
            assert!(dit.get("rang").is_none_or(Value::is_number), "{nom} : {usage}");
            assert_eq!(
                dit.get("source").is_some(),
                dit.get("date").is_some(),
                "{nom} : {usage}"
            );
        }
        // Une version ne dit que des usages de sa fiche.
        for version in fiche["model"]["names"].as_array().into_iter().flatten() {
            for usage in version["usages"].as_array().into_iter().flatten() {
                assert!(
                    fiche["usages"].get(usage.as_str().unwrap()).is_some(),
                    "{nom} : {usage}"
                );
            }
        }
        let servis: Vec<&Value> = entrees
            .iter()
            .filter(|e| e["family"] == json!(nom))
            .map(|e| &e["usages"])
            .collect();
        assert!(
            servis.iter().any(|s| s.as_array().is_some_and(|l| !l.is_empty())),
            "{nom}"
        );
    }
}

/// Ce que chaque version sait faire, dit à la page : ce que sa fiche dit, et que ses entrées permettent.
#[test]
fn chaque_version_dit_ses_gestes_et_sa_licence() {
    let etat = choisi(&tout(), &[]);
    let page = table_de_la_page(&etat.entrees, &etat.defauts, false, false);
    let de = |famille: &str| {
        let modeles = page["models"].as_array().unwrap();
        modeles.iter().find(|m| m["family"] == json!(famille)).unwrap().clone()
    };
    for (famille, gestes) in [
        ("ltx25", json!(["video", "animate", "between", "subjects", "extend"])),
        // Sa version Omni ne part pas d'une image, bien que la fiche de la famille le dise d'une autre.
        ("minimax_h3", json!(["video", "subjects", "extend"])),
        ("pi_h3", json!(["video", "animate", "between"])),
        ("wan22", json!(["animate"])),
        ("wan22_camera", json!(["camera_move"])),
        ("wan22_text", json!(["video"])),
        ("wan_scail2", json!(["replace"])),
        ("ltx25_refilm", json!(["camera"])),
        ("krea2", json!(["image", "image_edit"])),
        ("moss", json!(["image", "with_text"])),
        ("moss_sfx", json!(["sound"])),
    ] {
        assert_eq!(de(famille)["gestures"], gestes, "{famille}");
        assert!(de(famille).get("rule").is_none(), "{famille}");
    }
    assert_eq!(de("ltx25")["license"]["kind"], "conditions");
    assert_eq!(de("wan_scail2")["license"]["kind"], "open_except_arms");
    assert_eq!(de("moss")["license"]["name"], "Apache-2.0");
}

/// Ce que le chat dit d'une demande : l'usage choisit, ce qui est donné passe devant lui.
#[test]
fn l_usage_dit_par_le_chat_choisit_le_modele() {
    let ici = tout();
    let affiche = json!({ "use": "with_text" });
    assert_eq!(ici.prend("create_image", &[], affiche.clone(), &[]), "moss");
    assert_eq!(ici.prend("create_image", &[], json!({ "use": "image" }), &[]), "krea2");
    assert_eq!(ici.prend("create_image", &[IMAGE], affiche, &[]), "qwen_image_edit");
    assert_eq!(
        ici.prend("create_audio", &[], json!({ "use": "music" }), &[]),
        "acestep15"
    );
    assert_eq!(
        ici.prend("create_audio", &[], json!({ "use": "sound" }), &[]),
        "moss_sfx"
    );
}

/// `use` ne se demande que s'il y a un choix à faire.
#[test]
fn le_chat_ne_dit_l_usage_que_s_il_change_quelque_chose() {
    let proprietes = |ici: &Ordinateur, verbe: &str| {
        let outils = ici.catalogue().definitions(None, Formulation::Rails).outils;
        let outil = outils.iter().find(|o| o["function"]["name"] == json!(verbe)).unwrap();
        outil["function"]["parameters"].clone()
    };
    let tous = tout();
    assert_eq!(
        proprietes(&tous, "create_image")["properties"]["use"]["enum"],
        json!(["with_text", "image"])
    );
    let son = proprietes(&tous, "create_audio");
    assert_eq!(son["properties"]["use"]["enum"], json!(["music", "sound"]));
    assert!(son["required"].as_array().unwrap().contains(&json!("use")));
    let peu = avec(&["krea2", "qwen_image_edit", "ltx25"]);
    assert!(proprietes(&peu, "create_image")["properties"].get("use").is_none());
}

/// Le modèle choisi sert aussi à la Bobine, tant qu'il est là et qu'il fait la prise.
#[test]
fn la_bobine_prend_le_modele_choisi() {
    let choix = |usage: &str, famille: &str| choisi(&tout(), &[(usage, famille)]).choix.defaults;
    let debut = json!({ "photos": { "start": { "runId": "a" } } });
    assert_eq!(
        tout().filme_avec(json!({}), &choix("video", "minimax_h3")),
        "minimax_h3"
    );
    assert_eq!(tout().filme_avec(debut.clone(), &choix("animate", "wan22")), "wan22");
    // Choisi pour créer d'après un texte, il ne part pas d'une image : la règle reprend.
    assert_eq!(tout().filme_avec(debut, &choix("video", "wan22_text")), "ltx25");
    assert_eq!(
        avec(&["ltx25"]).filme_avec(json!({}), &choix("video", "minimax_h3")),
        "ltx25"
    );
    // La page lit la même chose : le rang de chacun, par usage.
    let ici = tout();
    let modeles = ici.catalogue().modeles_video(false, &choix("video", "pi_h3"));
    let premier = modeles.iter().find(|m| m["places"]["video"] == 0).unwrap();
    assert_eq!(premier["family"], "pi_h3");
}

/// Les phrases sur les modèles à conditions : des faits, et seulement quand il n'y a pas mieux ici.
#[test]
fn l_application_dit_un_fait_jamais_un_conseil() {
    let sans_le_son = "Fait avec Wan 2.2 Texte, un modèle libre. Il ne fait pas le son ; d’autres modèles le font, avec une licence à conditions.";
    assert_eq!(
        rien().dit("create_video", &[], json!({})),
        (vec![], Some(sans_le_son.into()))
    );
    let (dites, fait) = rien().dit("extend_video", &[VIDEO], json!({}));
    assert_eq!(
        dites,
        [
            "Aucun des modèles libres d’Axolithe ne prolonge une vidéo. D’autres le font, avec une licence à conditions : LTX 2.5, MiniMax H3. Ils sont dans Paramètres › Création."
        ]
    );
    assert!(fait.is_none());
    // Rien à dire quand un modèle d'ici fait le son, ni d'une image : aucun classement n'a de source.
    assert_eq!(tout().dit("create_video", &[], json!({})), (vec![], None));
    assert_eq!(rien().dit("create_image", &[], json!({})), (vec![], None));
    let mut ici = rien();
    ajoute(&mut ici, "krea2", "classee", |fiche| {
        fiche["usages"] = json!({"image": {"rang": 30, "source": "un classement", "date": "2026-12-30"}});
    });
    let mieux = "Fait avec MOSS Image, un modèle libre. D’autres modèles sont mieux classés pour ce genre d’image ; leur licence a des conditions.";
    assert_eq!(ici.dit("create_image", &[], json!({})).1.as_deref(), Some(mieux));
    // Une fois par conversation.
    assert!(!deja_dit(&[json!({"role": "user", "content": "Fait avec Wan 2.2 ?"})]));
    for phrase in [sans_le_son, dites[0].as_str(), mieux] {
        assert!(
            deja_dit(&[json!({"role": "tool", "content": format!("{{\"notes\":[\"{phrase}\"]}}")})]),
            "{phrase}"
        );
    }
}

/// Un autre modèle que celui de d'habitude se dit, avec sa raison.
#[test]
fn un_modele_pris_pour_toute_la_demande_dit_pourquoi() {
    let dit = |donnees: &[(&str, &str, usize)], plus: Value| tout().dit("create_video", donnees, plus).0;
    assert_eq!(
        dit(&[("reference", "image", 3)], json!({})),
        ["3 sujets : MiniMax H3 Omni les prend tous."]
    );
    assert_eq!(
        dit(&[], json!({ "duration": 12 }))[0],
        "12 secondes : MiniMax H3 Omni les fait d’un coup."
    );
    assert!(dit(&[], json!({ "duration": 8 })).is_empty());
}

/// Sans modèle qui prolonge, une suite s'anime depuis la dernière image, avec un modèle libre.
#[test]
fn une_suite_se_fait_aussi_avec_un_modele_qui_anime_une_image() {
    assert!(avec(&["wan22"]).catalogue().suite_en_animant());
    assert!(rien().catalogue().suite_en_animant());
    assert!(!tout().catalogue().suite_en_animant());
}

/// L'outil « changer d'angle » n'est lu que par qui peut s'en servir, et ne dit que ce que ses modèles savent.
#[test]
fn changer_d_angle_se_donne_avec_un_modele_qui_sait_le_faire() {
    let outil = |ici: &Ordinateur| {
        ici.catalogue()
            .definitions(Some(&json!({ "tout": true })), Formulation::Rails)
            .outils
            .into_iter()
            .find(|outil| outil["function"]["name"] == "change_angle")
            .map(|outil| outil["function"].clone())
    };
    let champs = |outil: &Value| -> Vec<String> {
        let proprietes = outil["parameters"]["properties"].as_object().unwrap();
        proprietes.keys().cloned().collect()
    };
    assert_eq!(outil(&avec(&["wan22", "moss", "krea2"])), None);
    let image = outil(&avec(&["qwen_image_edit"])).unwrap();
    assert_eq!(champs(&image), ["source", "side", "height", "distance"]);
    // La distance d'une vidéo : ce modèle-ci la garde.
    let video = outil(&avec(&["ltx25_refilm"])).unwrap();
    assert_eq!(champs(&video), ["source", "side", "height", "from"]);
    let tous = outil(&tout()).unwrap();
    assert!(tous["description"].as_str().unwrap().contains("a video or an image"));
    // Il se paie à chaque tour : aucun modèle n'y est nommé, aucun degré, et il reste court.
    let ecrit = tous.to_string();
    assert!(!ecrit.contains("LTX") && !ecrit.contains("Qwen"), "{ecrit}");
    assert!(ecrit.len() < 1500, "{} signes : {ecrit}", ecrit.len());
    // Le verbe du Studio n'est pas un second outil.
    let noms = |ici: &Ordinateur| -> Vec<String> {
        let outils = ici.catalogue().definitions(None, Formulation::Capable).outils;
        outils
            .iter()
            .map(|o| o["function"]["name"].as_str().unwrap().to_string())
            .collect()
    };
    assert!(!noms(&tout()).contains(&"refilm_video".to_string()));
}

#[test]
fn refilmer_sans_modele_est_dit_sans_pousser_a_le_prendre() {
    let qui = |ici: &Ordinateur, media: &str| {
        let catalogue = ici.catalogue();
        let choisi = catalogue.qui_change_l_angle(media);
        choisi
            .map(|w| w["pipeline"].as_str().unwrap().to_string())
            .map_err(|refus| refus.texte())
    };
    assert_eq!(qui(&tout(), "video").unwrap(), "ltx25_refilm");
    assert_eq!(
        qui(&avec(&["qwen_image_edit"]), "video").unwrap_err(),
        "Aucun des modèles libres d’Axolithe ne refilme une vidéo. LTX 2.5 le fait, avec une licence à conditions. Il est dans Paramètres › Création."
    );
    // Un modèle libre absent se propose, lui, au téléchargement.
    assert_eq!(qui(&rien(), "image").unwrap(), "qwen_image_edit");
    let mut ici = rien();
    ici.workflows.retain(|w| w["pipeline"] != "ltx25_refilm");
    assert_eq!(
        qui(&ici, "video").unwrap_err(),
        "Aucun modèle de cet ordinateur ne change l’angle d’une vidéo."
    );
}
