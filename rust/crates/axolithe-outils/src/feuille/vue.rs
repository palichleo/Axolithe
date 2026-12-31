//! Une feuille calculée, telle que la page la lit : des textes prêts, des courbes en points. Une valeur impossible y porte sa
//! raison, que la page dit en français.

use std::collections::BTreeSet;

use axolithe_calcul::calcul::{Bloc, Corps, Courbe, Grandeur, Preuve, Recoupement, Signe, Tableau};
use axolithe_calcul::{Calcul, Cle, Raison};
use serde_json::{Map, Value, json};

/// Les points du petit trait que montre la carte.
const POINTS_DU_TRAIT: usize = 42;

/// La vue entière.
pub fn de(calcul: &Calcul, titre: &str) -> Value {
    let libelle = |cle: &Cle| libelle_de(calcul, cle);
    json!({
        "titre": titre,
        "blocs": calcul.blocs.iter().map(|bloc| un_bloc(bloc, &libelle)).collect::<Vec<_>>(),
        "reponse": calcul.reponse,
        "tient": calcul.tient,
        "pasRegarde": calcul.pas_regarde,
        "grand": calcul.grand.as_ref().map(|grand| json!({
            "libelle": grand.libelle,
            "valeur": grandeur(&grand.valeur),
            "limite": grand.limite.as_ref().map(|(borne, tient, part)| json!({
                "borne": grandeur(borne), "tient": tient, "part": part,
            })),
        })),
        "trait": calcul.blocs.iter().find_map(|bloc| {
            if let Corps::Courbe(Ok(courbe)) = &bloc.corps { Some(trait_de(courbe)) } else { None }
        }),
        // Les nombres que personne n'a donnés.
        "doutes": calcul.douteuses.iter().map(|cle| json!({"nom": cle.to_string(), "libelle": libelle(cle)})).collect::<Vec<_>>(),
        "empeche": calcul.blocs.iter().find_map(|bloc| Some(json!({
            "libelle": libelle(&bloc.cle), "raison": raison(raison_de(&bloc.corps)?, &libelle),
        }))),
    })
}

/// Les données que personne n'avait données dans une vue gardée.
pub fn douteuses(vue: &Value) -> BTreeSet<Cle> {
    let doutes = vue["doutes"].as_array().map(Vec::as_slice).unwrap_or_default();
    doutes
        .iter()
        .filter_map(|doute| doute["nom"].as_str())
        .map(Cle::nommee)
        .collect()
}

/// Ce que la liste des versions en garde : de quoi faire la carte, sans les blocs.
pub fn carte(vue: &Value) -> Value {
    let mut carte = Map::new();
    for cle in ["titre", "reponse", "tient", "grand", "trait", "doutes"] {
        carte.insert(cle.into(), vue[cle].clone());
    }
    Value::Object(carte)
}

fn libelle_de(calcul: &Calcul, cle: &Cle) -> String {
    let bloc = calcul.blocs.iter().find(|bloc| bloc.cle == *cle);
    let sien = bloc
        .map(|bloc| bloc.libelle.clone())
        .filter(|libelle| !libelle.is_empty());
    let colonne = || {
        calcul.blocs.iter().find_map(|bloc| {
            let Corps::Tableau(Ok(tableau)) = &bloc.corps else {
                return None;
            };
            let elle = tableau.colonnes.iter().find(|colonne| colonne.cle == *cle);
            elle.map(|colonne| colonne.libelle.clone())
        })
    };
    sien.or_else(colonne).unwrap_or_else(|| cle.to_string())
}

fn grandeur(valeur: &Grandeur) -> Value {
    json!({"texte": valeur.texte, "unite": valeur.unite})
}

fn preuve(preuve: &Preuve, libelle: &dyn Fn(&Cle) -> String) -> Value {
    let (recoupee, contredite) = match &preuve.formule {
        Recoupement::Aucun => (None, None),
        Recoupement::Fait(autre) => (Some(grandeur(autre)), None),
        Recoupement::Contredit { gauche, droite } => (None, Some(json!([grandeur(gauche), grandeur(droite)]))),
    };
    json!({
        "signe": match preuve.signe() {
            Signe::Plein => "plein",
            Signe::Moitie => "moitie",
            Signe::Faux => "faux",
        },
        "compte": preuve.compte,
        "recoupee": recoupee,
        "contredite": contredite,
        "doutes": preuve.doutes.iter().map(libelle).collect::<Vec<_>>(),
    })
}

fn un_bloc(bloc: &Bloc, libelle: &dyn Fn(&Cle) -> String) -> Value {
    let ou_raison = |valeur: &Result<Grandeur, Raison>| match valeur {
        Ok(valeur) => grandeur(valeur),
        Err(pourquoi) => json!({"raison": raison(pourquoi, libelle)}),
    };
    let mut dit = match &bloc.corps {
        Corps::Donnee {
            symbole,
            valeur,
            douteuse,
        } => json!({
            "genre": "donnee", "nom": bloc.cle.to_string(), "symbole": symbole, "valeur": grandeur(valeur), "douteuse": douteuse,
        }),
        Corps::Fonction { tex } => json!({"genre": "fonction", "tex": tex}),
        Corps::Etape {
            tex,
            nombres,
            detail,
            valeur,
            preuve: sienne,
        } => json!({
            "genre": "etape", "tex": tex, "nombres": nombres, "detail": detail, "valeur": ou_raison(valeur),
            "preuve": preuve(sienne, libelle),
        }),
        Corps::Limite {
            tex,
            borne,
            tient,
            part,
        } => json!({
            "genre": "limite", "tex": tex, "valeur": ou_raison(borne), "tient": tient, "part": part,
        }),
        Corps::Courbe(Ok(courbe)) => json!({
            "genre": "courbe", "bas": courbe.bas, "haut": courbe.haut, "repere": courbe.repere,
            "points": courbe.points.iter().map(|point| {
                point.as_ref().map(|point| json!([point.x, point.y, point.dit_x, point.dit_y]))
            }).collect::<Vec<_>>(),
        }),
        Corps::Tableau(Ok(tableau)) => un_tableau(tableau, libelle),
        Corps::Courbe(Err(pourquoi)) => json!({"genre": "courbe", "raison": raison(pourquoi, libelle)}),
        Corps::Tableau(Err(pourquoi)) => json!({"genre": "tableau", "raison": raison(pourquoi, libelle)}),
    };
    if let Some(objet) = dit.as_object_mut() {
        objet.insert("cle".into(), json!(bloc.cle.to_string()));
        objet.insert("libelle".into(), json!(bloc.libelle));
        objet.insert("aide".into(), json!(bloc.aide));
    }
    dit
}

fn un_tableau(tableau: &Tableau, libelle: &dyn Fn(&Cle) -> String) -> Value {
    let colonnes = tableau.colonnes.iter().map(|colonne| {
        let place = if let Cle::Colonne(table, sienne) = &colonne.cle
            && colonne.donnees
        {
            json!({"table": table, "colonne": sienne})
        } else {
            Value::Null
        };
        json!({"libelle": colonne.libelle, "aide": colonne.aide, "unite": colonne.unite, "place": place})
    });
    json!({
        "genre": "tableau", "compte": tableau.compte, "colonnes": colonnes.collect::<Vec<_>>(), "lignes": tableau.lignes,
        "groupes": tableau.groupes.as_ref().map(|groupes| json!({"libelle": groupes.libelle, "lignes": groupes.lignes})),
        "juste": tableau.juste, "doutes": tableau.doutes.iter().map(libelle).collect::<Vec<_>>(),
    })
}

/// Une courbe en quelques points, de 0 (en haut) à 1 (en bas) : un dessin, sans nombre.
fn trait_de(courbe: &Courbe) -> Vec<[f64; 2]> {
    let hauteur = (courbe.haut - courbe.bas).max(f64::MIN_POSITIVE);
    let saut = courbe.points.len().div_ceil(POINTS_DU_TRAIT).max(1);
    let dernier = courbe.points.len().saturating_sub(1);
    let points = courbe.points.iter().enumerate();
    let gardes = points
        .filter(|(rang, _)| rang % saut == 0 || *rang == dernier)
        .filter_map(|(_, point)| point.as_ref());
    let court = |x: f64| (x * 1e4).round() / 1e4;
    gardes
        .map(|point| [court(point.x), court((courbe.haut - point.y) / hauteur)])
        .collect()
}

fn raison_de(corps: &Corps) -> Option<&Raison> {
    let sienne = match corps {
        Corps::Etape {
            valeur: Err(raison), ..
        }
        | Corps::Limite { borne: Err(raison), .. }
        | Corps::Courbe(Err(raison))
        | Corps::Tableau(Err(raison)) => raison,
        Corps::Donnee { .. }
        | Corps::Fonction { .. }
        | Corps::Etape { .. }
        | Corps::Limite { .. }
        | Corps::Courbe(Ok(_))
        | Corps::Tableau(Ok(_)) => return None,
    };
    Some(sienne).filter(|raison| !matches!(raison, Raison::Attend(_)))
}

/// Pourquoi une valeur est impossible : un genre, et ce qu'il faut pour le dire (`public/prises/feuille-mots.mjs`).
pub fn raison(raison: &Raison, libelle: &dyn Fn(&Cle) -> String) -> Value {
    if let Raison::HorsBornes { min, max } = raison {
        return json!({"genre": "hors-bornes", "min": min, "max": max});
    }
    if let Raison::PasEntier(dit) = raison {
        return json!({"genre": "pas-entier", "nombre": dit.replace('.', ",")});
    }
    if let Raison::TropDeLignes { max, .. } = raison {
        return json!({"genre": "trop-de-lignes", "max": max});
    }
    if let Raison::Attend(nom) = raison {
        return json!({"genre": "attend", "libelle": libelle(&Cle::nommee(nom))});
    }
    let genres = [
        ("pas-un-nombre", matches!(raison, Raison::PasUnNombre)),
        ("division", matches!(raison, Raison::DivisionParZero)),
        ("racine", matches!(raison, Raison::RacineDUnNegatif)),
        ("logarithme", matches!(raison, Raison::LogarithmeDUnNegatif)),
        (
            "solution",
            matches!(raison, Raison::RacineIntrouvable | Raison::PlusieursRacines(_)),
        ),
        ("vide", matches!(raison, Raison::EtendueVide)),
        ("ligne-absente", matches!(raison, Raison::RangAbsent { .. })),
        (
            "trop-grand",
            matches!(raison, Raison::TropGrand | Raison::TropDeTermes | Raison::TropDeCalculs),
        ),
    ];
    let genre = genres
        .iter()
        .find(|(_, est)| *est)
        .map_or("impossible", |(genre, _)| genre);
    json!({ "genre": genre })
}
