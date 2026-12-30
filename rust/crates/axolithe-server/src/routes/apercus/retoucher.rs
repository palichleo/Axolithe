//! `POST /api/apercus/{conversation}/{numero}/retoucher` `{page?, seance?, retouches, fin}` : la liste entière des retouches de
//! la séance, comptée depuis la version `numero`, celle qu'on a ouverte. Le fichier en repart (`a_la_main`), et la séance garde
//! une seule version, remplacée à chaque envoi (`apercus::retoucher`) ; `seance` : son numéro, rendu par l'envoi d'avant.
//! `fin` : la séance est close, l'agent le lira (`Boucle::maquette_retouchee`). Refusé pendant qu'Axolithe répond.

use axolithe_core::{Code, Probleme};
use axolithe_outils::apercu::a_la_main::{self, Refus, Retouche};
use axolithe_outils::apercu::integrer::est_une_page;
use axolithe_store::apercus::{self, Fichiers};
use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{dire, numero_lu, versions};
use crate::corps;
use crate::etat::Etat;
use crate::reponse::{Resultat, json};

#[derive(Deserialize, Default)]
#[serde(default)]
struct Demande {
    /// Une autre page de la maquette que sa première, celle qu'on a retouchée.
    page: Option<String>,
    seance: Option<u32>,
    retouches: Vec<Retouche>,
    fin: bool,
}

pub(super) async fn retoucher(
    State(etat): State<Etat>,
    Path((conversation, numero)): Path<(String, String)>,
    demande: Request,
) -> Resultat {
    let numero = numero_lu(&numero)?;
    let (parties, corps_) = demande.into_parts();
    let lue = Value::Object(corps::objet(&parties.headers, corps_, corps::LIMITE).await?);
    let demande: Demande = serde_json::from_value(lue).map_err(|_| Probleme::new(Code::ApercuRetoucheImpossible))?;
    let boucle = etat.boucle();
    // Aucune réponse ne commence pendant que le fichier se récrit.
    let place = boucle
        .place(&conversation)
        .await
        .ok_or_else(|| Probleme::new(Code::ApercuAxolitheEcrit))?;
    let (id, fin) = (conversation.clone(), demande.fin);
    let (seance, dite) = etat
        .sur_les_versions(move |historique| {
            // Pas pendant qu'un outil d'Axolithe écrit.
            let _seul = axolithe_outils::empreintes::seul_a_ecrire();
            let version = apercus::retoucher(historique, &id, numero, demande.seance, |fichiers| {
                let premiere = apercus::une(historique, &id, numero)?.nom;
                let page = demande.page.as_deref().unwrap_or(&premiere);
                faire(fichiers, page, &demande.retouches)
            })?;
            let toutes = apercus::liste(historique, &id)?;
            let dite = version.as_ref().map(|version| {
                let resume = a_la_main::resume(&demande.retouches);
                (apercus::nom_dit(&toutes, version), version.version, resume)
            });
            Ok((version.map(|version| version.numero), dite))
        })
        .await?;
    drop(place);
    if let Some((nom, version, resume)) = dite.filter(|_| fin) {
        let historique = super::super::donnees::historique_garde(&etat).await?;
        boucle
            .maquette_retouchee(&conversation, &nom, version, &resume, historique)
            .await;
    }
    dire(&etat, &conversation);
    let versions = versions(&etat, &conversation).await?;
    Ok(json(StatusCode::OK, &json!({ "seance": seance, "versions": versions })))
}

/// Les retouches faites sur les textes d'une version ; une marque d'ordre des octets reste à sa place.
fn faire(fichiers: &mut Fichiers, page: &str, retouches: &[Retouche]) -> Result<(), Probleme> {
    const BOM: &str = "\u{feff}";
    let est_un_texte = |nom: &str| {
        let bas = nom.to_ascii_lowercase();
        est_une_page(&bas) || [".css", ".js", ".mjs"].iter().any(|fin| bas.ends_with(fin))
    };
    if let Some(Err(_)) = fichiers.get(page).map(|contenu| std::str::from_utf8(contenu)) {
        return Err(Probleme::new(Code::ApercuPasEnUtf8).avec("fichier", page));
    }
    let mut textes = a_la_main::Fichiers::new();
    let mut marques = Vec::new();
    for (nom, contenu) in fichiers.iter().filter(|(nom, _)| est_un_texte(nom)) {
        let Ok(texte) = std::str::from_utf8(contenu) else {
            continue;
        };
        if let Some(sans) = texte.strip_prefix(BOM) {
            marques.push(nom.clone());
            textes.insert(nom.clone(), sans.to_owned());
        } else {
            textes.insert(nom.clone(), texte.to_owned());
        }
    }
    a_la_main::appliquer(&mut textes, page, retouches).map_err(|refus| {
        Probleme::new(match refus {
            Refus::Script => Code::ApercuTexteDeScript,
            Refus::Impossible => Code::ApercuRetoucheImpossible,
        })
    })?;
    for (nom, texte) in textes {
        let marque = if marques.contains(&nom) { BOM } else { "" };
        fichiers.insert(nom, [marque, &texte].concat().into_bytes());
    }
    Ok(())
}
