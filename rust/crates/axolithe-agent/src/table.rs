//! La table des modèles : une entrée par modèle de cet ordinateur (`entrees_locales`), en JSON, avec les usages qu'elle sert, et
//! le modèle de chaque usage (`defauts`). Celles des modèles en ligne viennent d'`axolithe-create` (`distant/table.rs`).

use serde_json::{Map, Value, json};

use crate::catalogue::{Catalogue, FORMATS};
use crate::regle::{Candidat, dit_par_la_fiche};
use crate::textes::taches;
use crate::usages::{Usage, usage_de, usages};
use crate::valeur::{champ, contient, defini, liste, texte, vaut, vrai};
use axolithe_core::Probleme;

/// Le nom en français d'un rôle, pour l'utilisateur (`ROLE_WORDS`).
pub const ROLE_WORDS: [(&str, &str); 5] = [
    ("source", "une image ou une vidéo à reprendre"),
    ("start_image", "une image de début"),
    ("end_image", "une image de fin"),
    ("reference", "des sujets"),
    ("guide", "une vidéo guide"),
];

/// Les mêmes, dits au modèle de chat (`ROLE_ENGLISH`).
pub const ROLE_ENGLISH: [(&str, &str); 5] = [
    ("source", "a source"),
    ("start_image", "a start image"),
    ("end_image", "an end image"),
    ("reference", "reference images"),
    ("guide", "a guide video"),
];

/// Le mot d'un rôle dans une des deux listes.
pub fn mot_du_role(liste: &[(&'static str, &'static str)], role: &str) -> Option<&'static str> {
    liste.iter().find(|(sien, _)| *sien == role).map(|(_, mot)| *mot)
}

fn dixieme(valeur: Option<f64>) -> Value {
    valeur.filter(|v| v.is_finite()).map_or(Value::Null, |v| {
        crate::json::nombre(axolithe_store::js::arrondi(v * 10.0) / 10.0)
    })
}

/// Ce qu'un workflow local prend pour un verbe (`localUse`).
fn usage_local(catalogue: &Catalogue<'_>, workflow: &Value, verbe: &str) -> Result<Value, Probleme> {
    let manifeste = crate::politiques::famille(catalogue.familles, workflow);
    let tache = taches().get(verbe);
    let mut roles: Map<String, Value> = Map::new();
    let mut medias: Vec<(String, Vec<Value>)> = Vec::new();
    for place in catalogue.places_du_verbe(workflow, verbe) {
        let role = champ(
            champ(manifeste, "roles"),
            texte(Some(place), "role").unwrap_or_default(),
        );
        let Some(comme) = texte(role, "as").filter(|c| !c.is_empty()) else {
            continue;
        };
        if vrai(champ(champ(champ(tache, "roles"), comme), "hand")) {
            continue;
        }
        let compte = roles.get(comme).and_then(Value::as_i64).unwrap_or(0) + 1;
        roles.insert(comme.to_string(), json!(compte));
        let media = champ(role, "media").cloned().unwrap_or(Value::Null);
        match medias.iter_mut().find(|(r, _)| r == comme) {
            Some((_, sortes)) if !sortes.contains(&media) => sortes.push(media),
            Some(_) => {}
            None => medias.push((comme.to_string(), vec![media])),
        }
    }
    let mut besoins: Vec<String> = champ(tache, "roles")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(_, spec)| vrai(champ(Some(spec), "required")))
        .map(|(role, _)| role.clone())
        .collect();
    for place in liste(Some(workflow), "references")
        .iter()
        .filter(|p| vrai(champ(Some(p), "required")))
    {
        if let Some(comme) = texte(
            champ(
                champ(manifeste, "roles"),
                texte(Some(place), "role").unwrap_or_default(),
            ),
            "as",
        ) {
            besoins.push(comme.to_string());
        }
    }
    let mut uniques: Vec<String> = Vec::new();
    for besoin in besoins.into_iter().filter(|b| !b.is_empty()) {
        if !uniques.contains(&besoin) {
            uniques.push(besoin);
        }
    }
    let ensemble: Vec<Value> = liste(manifeste, "exclusive")
        .iter()
        .map(|groupe| {
            Value::Array(
                groupe
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|role| role.as_str().is_some_and(|r| vrai(roles.get(r))))
                    .cloned()
                    .collect(),
            )
        })
        .filter(|groupe| groupe.as_array().is_some_and(|g| !g.is_empty()))
        .collect();
    let longueurs = if vaut(Some(workflow), "mediaType", "video") {
        catalogue.longueurs(workflow, verbe)
    } else {
        None
    };
    let secondes = longueurs.as_ref().map(|(s, _)| s.clone()).unwrap_or_default();
    let durees = if secondes.is_empty() {
        Value::Null
    } else {
        json!({
            "min": dixieme(secondes.first().copied()),
            "max": dixieme(secondes.last().copied()),
            "standard": dixieme(longueurs.as_ref().and_then(|(_, standard)| *standard)),
        })
    };
    let formats = if vaut(Some(workflow), "mediaType", "video") && Catalogue::dimensionne(workflow) {
        json!(FORMATS)
    } else {
        Value::Null
    };
    Ok(json!({
        "roles": roles,
        "media": medias.into_iter().map(|(r, s)| (r, Value::Array(s))).collect::<Map<String, Value>>(),
        "apart": if ensemble.len() > 1 { Value::Array(ensemble) } else { json!([]) },
        "needs": uniques,
        "fromComputer": {"video": true, "audio": true},
        "durations": durees,
        "formats": formats,
    }))
}

/// Les usages qu'un modèle sert, d'après ce qu'il prend par verbe et ce que sa fiche dit (`rule`).
fn usages_de(entree: &Value) -> impl Iterator<Item = &'static Usage> {
    let dits = champ(champ(Some(entree), "rule"), "usages");
    usages().iter().filter(move |usage| {
        champ(champ(Some(entree), "uses"), &usage.verb)
            .filter(|sien| vrai(Some(sien)))
            .is_some_and(|sien| usage.servi(sien, dits))
    })
}

/// Les usages d'un verbe qu'un workflow sert.
pub(crate) fn usages_du_workflow(
    catalogue: &Catalogue<'_>,
    workflow: &Value,
    verbe: &str,
) -> Result<Vec<&'static Usage>, Probleme> {
    let entree = json!({
        "rule": dit_par_la_fiche(crate::politiques::famille(catalogue.familles, workflow)),
        "uses": { verbe: usage_local(catalogue, workflow, verbe)? },
    });
    Ok(usages_de(&entree).collect())
}

/// Les entrées locales : un workflow, une entrée (`localEntries`).
pub fn entrees_locales(catalogue: &Catalogue<'_>) -> Result<Vec<Value>, Probleme> {
    let mut entrees = Vec::new();
    for workflow in catalogue.workflows {
        let Some(manifeste) = crate::politiques::famille(catalogue.familles, workflow) else {
            continue;
        };
        if vrai(champ(Some(workflow), "importDraft")) {
            continue;
        }
        let mut usages = Map::new();
        for verbe in taches().keys() {
            if catalogue.sert(workflow, verbe) {
                usages.insert(verbe.clone(), usage_local(catalogue, workflow, verbe)?);
            }
        }
        if usages.is_empty() {
            continue;
        }
        let pret = champ(Some(workflow), "ready") == Some(&Value::Bool(true));
        let description = defini(Some(workflow), "description").cloned().unwrap_or(json!(""));
        let raison = if pret {
            json!("")
        } else {
            champ(Some(workflow), "unavailableReason")
                .filter(|r| vrai(Some(r)))
                .cloned()
                .unwrap_or(json!(""))
        };
        let mut dit = dit_par_la_fiche(Some(manifeste));
        dit["engine"] = json!(vaut(Some(workflow), "unavailableKind", "engine"));
        let mut entree = json!({
            "id": champ(Some(workflow), "id"),
            "name": champ(Some(workflow), "name"),
            "where": "local",
            "family": champ(Some(workflow), "pipeline"),
            "media": champ(Some(workflow), "mediaType"),
            "description": description,
            "ready": pret,
            "reason": raison,
            "offered": champ(Some(workflow), "enabled") != Some(&Value::Bool(false)),
            "builtin": champ(Some(workflow), "builtin") == Some(&Value::Bool(true)),
            "uses": usages,
            "rule": dit,
            "realPeople": true,
            "sound": null,
            "limits": [],
        });
        let sert: Vec<&str> = usages_de(&entree).map(|usage| usage.id.as_str()).collect();
        entree["usages"] = json!(sert);
        entrees.push(entree);
    }
    Ok(entrees)
}

/// Ce qu'un modèle prend pour un verbe, en phrases de la page (`saidOf`) ; `null` s'il ne le fait pas.
pub fn dit_de(entree: &Value, verbe: &str) -> Value {
    let Some(sien) = champ(champ(Some(entree), "uses"), verbe).filter(|u| vrai(Some(u))) else {
        return Value::Null;
    };
    let mot = |role: &str| mot_du_role(&ROLE_WORDS, role).unwrap_or(role).to_string();
    let mut prend: Vec<String> = Vec::new();
    let mut refuse: Vec<String> = Vec::new();
    let roles = champ(taches().get(verbe), "roles");
    for (role, spec) in roles.and_then(Value::as_object).into_iter().flatten() {
        if vrai(champ(Some(spec), "hand")) {
            continue;
        }
        let compte = champ(champ(Some(sien), "roles"), role)
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        if compte != 0.0 {
            prend.push(if vrai(champ(Some(spec), "many")) && compte > 1.0 {
                format!("{} ({} au plus)", mot(role), crate::json::nombre_js(compte))
            } else {
                mot(role)
            });
        } else {
            refuse.push(mot(role));
        }
    }
    if vaut(Some(entree), "where", "cloud") {
        if vrai(champ(champ(Some(sien), "roles"), "source"))
            && champ(champ(Some(sien), "fromComputer"), "video") == Some(&Value::Bool(false))
            && contient(champ(champ(roles, "source"), "media"), "video")
        {
            refuse.push("une vidéo de cet ordinateur".into());
        }
        if champ(Some(entree), "realPeople") == Some(&Value::Bool(false)) {
            refuse.push("les photos de vraies personnes".into());
        }
    }
    let ensembles = liste(Some(sien), "apart");
    if ensembles.len() > 1 {
        refuse.push(
            ensembles
                .iter()
                .map(|g| {
                    g.as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(mot)
                        .collect::<Vec<_>>()
                        .join(" ou ")
                })
                .collect::<Vec<_>>()
                .join(" avec "),
        );
    }
    let mut dit = Map::new();
    dit.insert("takes".into(), json!(prend));
    dit.insert("refuses".into(), json!(refuse));
    if let Some(d) = champ(Some(sien), "durations") {
        dit.insert("durations".into(), d.clone());
    }
    if let Some(f) = champ(Some(sien), "formats") {
        dit.insert("formats".into(), f.clone());
    }
    Value::Object(dit)
}

/// Le modèle qu'Axolithe prend de lui-même pour un usage (`regle`) ; sans modèle de cet ordinateur, le premier en ligne.
pub fn defaut_implicite(usage: &str, entrees: &[Value]) -> Option<String> {
    let usage = usage_de(usage)?;
    let offert = |ou: &'static str| {
        entrees.iter().filter(move |e| {
            vaut(Some(e), "where", ou)
                && vrai(champ(Some(e), "offered"))
                && contient(champ(Some(e), "usages"), &usage.id)
        })
    };
    let id = |e: &Value| texte(Some(e), "id").unwrap_or_default().to_string();
    offert("local")
        .min_by(|a, b| {
            Candidat::de_l_entree(a, Some(usage))
                .comparer(&Candidat::de_l_entree(b, Some(usage)))
                .then_with(|| axolithe_models::bibliotheque::comparer_noms(&id(a), &id(b)))
        })
        .or_else(|| offert("cloud").next())
        .map(id)
}

/// Le modèle par défaut de chaque usage, `{usage: {id, explicit, inherited?, lost?}}`. `inherited` : choisi pour l'usage que
/// celui-ci précise, et valable ici tant qu'il n'a pas le sien.
pub fn defauts(entrees: &[Value], choix: &crate::choix::Choix) -> Map<String, Value> {
    let demande = |usage: &str| choix.defaults.get(usage).and_then(Value::as_str);
    let mut resultat = Map::new();
    for usage in usages() {
        let large = usage.dans.as_deref().filter(|_| demande(&usage.id).is_none());
        let pour = large.unwrap_or(&usage.id);
        let voulu = demande(pour);
        // S'il ne fait pas l'usage précis, la demande le dit et passe par un autre (`garde`).
        let choisi = entrees.iter().find(|e| {
            voulu.is_some()
                && texte(Some(e), "id") == voulu
                && contient(champ(Some(e), "usages"), pour)
                && (vaut(Some(e), "where", "local") || vrai(champ(Some(e), "ready")))
        });
        let mut valeur = match choisi {
            Some(e) => json!({"id": champ(Some(e), "id"), "explicit": true}),
            None => json!({"id": defaut_implicite(&usage.id, entrees), "explicit": false}),
        };
        if choisi.is_some() && large.is_some() {
            valeur["inherited"] = json!(true);
        }
        if let Some(voulu) = voulu.filter(|_| choisi.is_none()) {
            valeur["lost"] = json!(voulu);
        }
        resultat.insert(usage.id.clone(), valeur);
    }
    resultat
}
