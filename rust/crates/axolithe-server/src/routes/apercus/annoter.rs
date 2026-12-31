//! Les notes posées sur une version (`apercus::notes`), lues et changées par la page d'Axolithe, jamais par la maquette :
//! - `GET /api/apercus/{conversation}/{numero}/notes` : `{nom, version, notes}`, chacune avec sa place dans le fichier (`place`,
//!   comme la marquent les copies), sa `ligne` et, quand plusieurs balises pareilles la partagent, son `rang` sur elle ;
//! - `POST` à la même adresse : `{ajouter}`, `{changer: {id, mots}}`, `{effacer: id}`, ou `{reporter: numero}` (celles qui
//!   attendent vont à la version qu'une retouche a faite). Tous rendent la liste qui en résulte.

use axolithe_core::{Code, Probleme};
use axolithe_outils::apercu::balises::{Repere, reperes};
use axolithe_store::annotations::{MOTS_MAX, TEXTE_MAX};
use axolithe_store::apercus::{self, notes::Note};
use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{dire, numero_lu};
use crate::corps;
use crate::etat::Etat;
use crate::reponse::{Resultat, json};

#[derive(Deserialize)]
struct Ajoutee {
    place: usize,
    #[serde(default)]
    page: Option<String>,
    balise: String,
    #[serde(default)]
    texte: String,
    mots: String,
    #[serde(default)]
    x: Option<f64>,
    #[serde(default)]
    y: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Geste {
    Ajouter(Ajoutee),
    Changer { id: u32, mots: String },
    Effacer(u32),
    Reporter(u32),
}

fn impossible() -> Probleme {
    Probleme::new(Code::ApercuRetoucheImpossible)
}

fn net(texte: &str, max: usize) -> String {
    let net = texte.split_whitespace().collect::<Vec<_>>().join(" ");
    net.chars().take(max).collect()
}

/// Les repères des balises d'une page d'une version ; `page` : son nom, quand ce n'est pas la première.
fn reperes_de(
    historique: &std::path::Path,
    conversation: &str,
    version: &apercus::Version,
    page: Option<&str>,
) -> Result<Vec<Repere>, Probleme> {
    let contenu = match page {
        Some(page) if page != version.nom => apercus::voisin(historique, conversation, version, page)
            .ok_or_else(|| Probleme::new(Code::ApercuVersionIntrouvable))?,
        _ => apercus::contenu(historique, conversation, version.numero)?,
    };
    let html = String::from_utf8_lossy(&contenu);
    Ok(reperes(html.strip_prefix('\u{feff}').unwrap_or(&html)))
}

/// Les notes telles que la page les lit, avec leur place et leur ligne.
fn lues(historique: &std::path::Path, conversation: &str, numero: u32) -> Result<Value, Probleme> {
    let version = apercus::une(historique, conversation, numero)?;
    let mut dites = Vec::new();
    for note in apercus::notes::lire(historique, conversation, numero)? {
        let reperes = reperes_de(historique, conversation, &version, note.page.as_deref())?;
        let Some(repere) = reperes.get(note.rang) else { continue };
        let pareilles: Vec<&Repere> = reperes
            .iter()
            .filter(|autre| autre.ligne == repere.ligne && autre.nom == repere.nom)
            .collect();
        let mut dite: Map<String, Value> = note.json().as_object().cloned().unwrap_or_default();
        dite.remove("rang");
        dite.insert("place".into(), json!(repere.place));
        dite.insert("ligne".into(), json!(repere.ligne));
        // (Seulement pour la balise du fichier : une qu'un script a faite dedans se distingue par son texte.)
        if pareilles.len() > 1 && note.balise.eq_ignore_ascii_case(&repere.nom) {
            let rang = pareilles
                .iter()
                .position(|autre| autre.place == repere.place)
                .unwrap_or(0)
                + 1;
            dite.insert("rang".into(), json!(rang));
        }
        dites.push(Value::Object(dite));
    }
    Ok(json!({ "nom": version.nom, "version": version.version, "notes": dites }))
}

pub(super) async fn lire(State(etat): State<Etat>, Path((conversation, numero)): Path<(String, String)>) -> Resultat {
    let numero = numero_lu(&numero)?;
    let dites = etat
        .sur_les_versions(move |historique| lues(historique, &conversation, numero))
        .await?;
    Ok(json(StatusCode::OK, &dites))
}

pub(super) async fn changer(
    State(etat): State<Etat>,
    Path((conversation, numero)): Path<(String, String)>,
    demande: Request,
) -> Resultat {
    let numero = numero_lu(&numero)?;
    let (parties, corps_) = demande.into_parts();
    let lue = Value::Object(corps::objet(&parties.headers, corps_, corps::LIMITE).await?);
    let geste: Geste = serde_json::from_value(lue).map_err(|_| impossible())?;
    let id = conversation.clone();
    let dites = etat
        .sur_les_versions(move |historique| {
            let rendue = match geste {
                Geste::Ajouter(ajoutee) => {
                    ajouter(historique, &id, numero, ajoutee)?;
                    numero
                }
                Geste::Changer { id: note, mots } => {
                    let mots = net(&mots, MOTS_MAX);
                    apercus::notes::changer(historique, &id, numero, |notes| {
                        for une in notes
                            .iter_mut()
                            .filter(|une| une.id == note && !une.envoyee && !mots.is_empty())
                        {
                            une.mots.clone_from(&mots);
                        }
                    })?;
                    numero
                }
                Geste::Effacer(note) => {
                    apercus::notes::changer(historique, &id, numero, |notes| {
                        notes.retain(|une| une.id != note || une.envoyee);
                    })?;
                    numero
                }
                Geste::Reporter(vers) => {
                    apercus::notes::reporter(historique, &id, numero, vers)?;
                    vers
                }
            };
            lues(historique, &id, rendue)
        })
        .await?;
    dire(&etat, &conversation);
    Ok(json(StatusCode::OK, &dites))
}

fn ajouter(historique: &std::path::Path, conversation: &str, numero: u32, ajoutee: Ajoutee) -> Result<(), Probleme> {
    let version = apercus::une(historique, conversation, numero)?;
    let page = ajoutee.page.filter(|page| *page != version.nom);
    let rang = reperes_de(historique, conversation, &version, page.as_deref())?
        .iter()
        .position(|repere| repere.place == ajoutee.place)
        .ok_or_else(impossible)?;
    let mots = net(&ajoutee.mots, MOTS_MAX);
    let balise = net(&ajoutee.balise, TEXTE_MAX).to_ascii_lowercase();
    if mots.is_empty() || balise.is_empty() || !balise.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(impossible());
    }
    let part = |part: Option<f64>| part.filter(|part| (0.0..=1.0).contains(part));
    let point = part(ajoutee.x).zip(part(ajoutee.y));
    let texte = net(&ajoutee.texte, TEXTE_MAX);
    apercus::notes::changer(historique, conversation, numero, |notes| {
        let id = notes.iter().map(|une| une.id).max().unwrap_or(0) + 1;
        notes.push(Note {
            id,
            page,
            rang,
            balise,
            texte,
            mots,
            point,
            envoyee: false,
        });
    })?;
    Ok(())
}
