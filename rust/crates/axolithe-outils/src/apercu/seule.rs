//! Une page que l'agent a écrite sans la montrer s'ouvre-t-elle telle quelle ? Oui quand rien ne la construit, rien ne la sert,
//! qu'elle ne mène à aucune autre page et qu'aucune ne mène à elle. Sinon elle est un morceau de site ou de programme : la montrer
//! seule la montrerait fausse.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use axolithe_core::Probleme;
use futures_util::future::BoxFuture;
use serde_json::json;

use super::balises::{Balise, balises};
use super::integrer::{est_un_media, est_une_page, pages, voisin_nomme};
use super::voisins::autour;
use super::{NOM, lire_texte};
use crate::accord::{Accord, Contexte, Demande, Genre};
use crate::appel::{Boite, Sortie};
use crate::workspace::{Workspace, plus_proche_reel};

/// Les fichiers qui disent comment un programme se construit ou se lance.
const MANIFESTES: [&str; 14] = [
    "package.json",
    "Cargo.toml",
    "pyproject.toml",
    "requirements.txt",
    "setup.py",
    "composer.json",
    "go.mod",
    "Gemfile",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "CMakeLists.txt",
    "Makefile",
    "Dockerfile",
];
/// Le dossier de la page, et ceux au-dessus où un manifeste se cherche : `projet/apps/site/public/index.html`.
const DOSSIERS: usize = 4;

/// La dernière page de `changes` (les fichiers changés par une réponse, le dernier à la fin) qui s'ouvre telle quelle ; rien quand
/// la dernière page n'est pas de celles-là : une plus ancienne ne la remplace pas.
pub fn a_montrer<'a>(workspace: &Workspace, changes: &'a [PathBuf]) -> Option<&'a Path> {
    let page = changes
        .iter()
        .rev()
        .find(|fichier| est_une_page(&fichier.to_string_lossy()))?;
    s_ouvre_seule(workspace, page, changes).then_some(page)
}

fn s_ouvre_seule(workspace: &Workspace, page: &Path, changes: &[PathBuf]) -> bool {
    let (Some(dossier), Some(nom)) = (page.parent(), page.file_name()) else {
        return false;
    };
    let nom = nom.to_string_lossy();
    let Ok(html) = lire_texte(workspace, page, &nom) else {
        return false;
    };
    // Un morceau de page (un gabarit, un composant) n'a ni l'une ni l'autre.
    let entiere = balises(&html).any(|balise| ["html", "body"].iter().any(|la| balise.nom().eq_ignore_ascii_case(la)));
    let mene_ailleurs =
        |html: &str, page: &str, vers: &dyn Fn(&str) -> bool| pages(html, page).iter().any(|la| vers(la));
    if !entiere
        || construite(workspace, dossier)
        || mene_ailleurs(&html, &nom, &|autre| *autre != *nom && dossier.join(autre).is_file())
        || !balises(&html).all(|balise| avec_elle(&balise, dossier))
    {
        return false;
    }
    let nommes: BTreeSet<PathBuf> = autour(workspace, page, &html, &|_| true)
        .voisins
        .into_iter()
        .map(|(nom, _)| plus_proche_reel(&dossier.join(nom)))
        .collect();
    changes.iter().filter(|autre| *autre != page).all(|autre| {
        let dit = autre.to_string_lossy();
        if est_une_page(&dit) {
            // Une autre page de la même réponse : une variante, sauf si elle mène à celle-ci.
            let Some((leur_dossier, leur_nom)) = autre.parent().zip(autre.file_name()) else {
                return false;
            };
            return !lire_texte(workspace, autre, &dit).is_ok_and(|html| {
                mene_ailleurs(&html, &leur_nom.to_string_lossy(), &|la| leur_dossier.join(la) == page)
            });
        }
        // Un fichier qu'elle ne nomme pas, ni note ni image : ce qui la sert, ou ce qui l'a faite.
        let note = autre
            .extension()
            .is_some_and(|la| ["md", "txt"].iter().any(|une| la.eq_ignore_ascii_case(une)));
        note || est_un_media(&dit) || nommes.contains(&plus_proche_reel(autre))
    })
}

/// Un manifeste est à côté d'elle ou au-dessus, sans sortir du dossier où l'agent travaille.
fn construite(workspace: &Workspace, dossier: &Path) -> bool {
    let racine = plus_proche_reel(workspace.depart());
    let dossier = plus_proche_reel(dossier);
    let dedans = dossier.starts_with(&racine);
    dossier
        .ancestors()
        .take_while(|la| !dedans || la.starts_with(&racine))
        .take(DOSSIERS)
        .any(|la| MANIFESTES.iter().any(|nom| la.join(nom).is_file()))
}

/// Le script ou la feuille de style de `balise` est à côté de la page, ou sur le web ; vrai pour toute autre balise. Une adresse
/// qui part de la racine du site, ou de cet ordinateur, demande un serveur.
fn avec_elle(balise: &Balise<'_>, dossier: &Path) -> bool {
    let attributs = balise.attributs();
    let lu = |nom: &str| attributs.iter().find(|attribut| attribut.est(nom)).map(|la| la.lue());
    let adresse = if balise.nom().eq_ignore_ascii_case("script") {
        lu("src")
    } else if balise.nom().eq_ignore_ascii_case("link")
        && lu("rel").is_some_and(|rel| {
            rel.split_ascii_whitespace()
                .any(|la| la.eq_ignore_ascii_case("stylesheet"))
        })
    {
        lu("href")
    } else {
        None
    };
    let Some(adresse) = adresse else { return true };
    let adresse = adresse.trim();
    let entiere = if adresse.starts_with("//") {
        url::Url::parse(&format!("https:{adresse}"))
    } else {
        url::Url::parse(adresse)
    };
    match entiere {
        Ok(entiere) => entiere.scheme() == "data" || du_web(&entiere),
        Err(_) => voisin_nomme("", adresse).is_some_and(|nom| dossier.join(nom).is_file()),
    }
}

/// Une adresse d'Internet : le nom d'un site, pas celui de cet ordinateur ni un numéro du réseau.
fn du_web(adresse: &url::Url) -> bool {
    ["http", "https"].contains(&adresse.scheme()) && adresse.domain().is_some_and(|site| site.contains('.'))
}

/// Ce qui se lit sans rien demander pour la montrer : elle-même, que la conversation vient d'écrire.
struct ElleSeule<'a>(&'a Path);

impl Accord for ElleSeule<'_> {
    fn demander<'a>(&'a self, demande: &'a Demande) -> BoxFuture<'a, bool> {
        let elle = demande.genre == Genre::Lecture && plus_proche_reel(&demande.chemin) == plus_proche_reel(self.0);
        Box::pin(async move { elle })
    }
}

/// Montre `page`, comme si le modèle avait appelé `preview` ; rien quand l'outil n'est pas donné, ou n'a rien pu montrer.
pub async fn montrer(boite: &Boite, page: &Path, contexte: &Contexte<'_>) -> Result<Option<Sortie>, Probleme> {
    if boite.trouver(NOM).is_none() {
        return Ok(None);
    }
    let seule = ElleSeule(page);
    let contexte = Contexte {
        accord: &seule,
        annulation: contexte.annulation,
        lanceur: None,
        messager: None,
        ecoute: None,
        temoin: None,
    };
    let appel = json!({ "path": boite.workspace.afficher(page) }).to_string();
    let sortie = boite.appeler(NOM, &appel, &contexte).await?;
    Ok(Some(sortie).filter(|sortie| !sortie.echoue))
}

#[cfg(test)]
mod essais;
