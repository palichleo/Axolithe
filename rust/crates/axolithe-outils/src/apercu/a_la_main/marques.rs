//! La copie d'une maquette qu'on retouche : chaque balise y dit sa place dans le fichier (`data-axolithe-place`), et chaque
//! règle de style la sienne, dans une propriété à nous que la page relit (`--axolithe-regle`, « fichier@accolade »). Rien
//! d'autre ne change, et aucune ligne n'est ajoutée.

use super::super::balises::{Balise, balises};
use super::css;

/// Un nom de fichier sans rien qui ferme un texte CSS ; la page le relit (`decodeURIComponent`).
fn nom_sur(nom: &str) -> String {
    let mut sur = String::with_capacity(nom.len());
    for octet in nom.bytes() {
        if octet.is_ascii_alphanumeric() || b"._-/".contains(&octet) {
            sur.push(char::from(octet));
        } else {
            sur.push_str(&format!("%{octet:02X}"));
        }
    }
    sur
}

/// `texte`, chaque `ajout` mis à sa place (les places sont dans l'ordre).
fn avec(texte: &str, ajouts: Vec<(usize, String)>) -> String {
    let mut pret = String::with_capacity(texte.len() + ajouts.iter().map(|(_, un)| un.len()).sum::<usize>());
    let mut ici = 0;
    for (place, ajout) in ajouts {
        pret.push_str(&texte[ici..place]);
        pret.push_str(&ajout);
        ici = place;
    }
    pret.push_str(&texte[ici..]);
    pret
}

/// La marque de chaque règle de `css`, qui commence à `depuis` dans le fichier `nom`.
fn regles(css_: &str, nom: &str, depuis: usize) -> impl Iterator<Item = (usize, String)> {
    let nom = nom_sur(nom);
    css::regles(css_).into_iter().map(move |ici| {
        (
            depuis + ici + 1,
            format!("--axolithe-regle:\"{nom}@{}\";", depuis + ici),
        )
    })
}

fn place(balise: &Balise<'_>) -> (usize, String) {
    (
        balise.apres_le_nom,
        format!(" data-axolithe-place=\"{}\"", balise.debut),
    )
}

/// Une page HTML (sans sa marque d'ordre des octets), nommée `nom`, à retoucher.
pub fn page(html: &str, nom: &str) -> String {
    let mut ajouts = Vec::new();
    for balise in balises(html) {
        ajouts.push(place(&balise));
        if balise.nom().eq_ignore_ascii_case("style") {
            ajouts.extend(regles(&html[balise.contenu.clone()], nom, balise.contenu.start));
        }
    }
    avec(html, ajouts)
}

/// La même sans ses règles, quand seules les places des éléments servent (les notes).
pub fn places(html: &str) -> String {
    avec(html, balises(html).map(|balise| place(&balise)).collect())
}

/// Une feuille de style voisine, nommée `nom`.
pub fn feuille(css_: &str, nom: &str) -> String {
    avec(css_, regles(css_, nom, 0).collect())
}
