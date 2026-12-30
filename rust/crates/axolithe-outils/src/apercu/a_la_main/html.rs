//! La page HTML, à la main : un morceau de texte d'un élément, ou la couleur de son attribut `style`. Le texte du fichier se
//! compare à celui que la page montre une fois décodé, comme le navigateur le lit (`&eacute;`, fins de ligne).

use std::collections::BTreeMap;
use std::ops::Range;

use dom_query::Document;

use super::super::balises::{Balise, balises};
use super::css;

/// Les éléments sans balise fermante (la norme HTML les fixe).
const VIDES: [&str; 13] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr",
];
/// Les blancs qu'HTML replie ; une espace insécable n'en est pas un.
const BLANCS: [char; 5] = [' ', '\t', '\n', '\r', '\x0c'];

/// La place (celle de son `<`) de chaque balise ouvrante.
pub(super) fn places_des_balises(html: &str) -> Vec<usize> {
    balises(html).map(|balise| balise.debut).collect()
}

enum Jeton<'a> {
    Ouvre(Balise<'a>),
    /// Une balise fermante, son nom.
    Ferme(&'a str),
    Texte(Range<usize>),
}

/// Les balises et les morceaux de texte à partir de `de` ; ni les commentaires, ni ce qu'un script ou un style contient.
fn jetons(html: &str, de: usize) -> Vec<Jeton<'_>> {
    let mut ouvertes: BTreeMap<usize, Balise<'_>> = balises(html).map(|balise| (balise.debut, balise)).collect();
    let (mut jetons, mut ici, mut texte) = (Vec::new(), de, de);
    while let Some(trouve) = html[ici..].find('<') {
        let debut = ici + trouve;
        let reste = &html[debut..];
        let apres = |marque: &str| reste.find(marque).map_or(html.len(), |fin| debut + fin + marque.len());
        let (jeton, fin) = if let Some(balise) = ouvertes.remove(&debut) {
            let fin = balise.contenu.end;
            (Some(Jeton::Ouvre(balise)), fin)
        } else if reste.starts_with("<!--") {
            (None, apres("-->"))
        } else if let Some(nom) = reste.strip_prefix("</") {
            let long = nom.find(|c: char| BLANCS.contains(&c) || c == '/' || c == '>');
            (Some(Jeton::Ferme(&nom[..long.unwrap_or(nom.len())])), apres(">"))
        } else if reste.starts_with("<!") || reste.starts_with("<?") {
            (None, apres(">"))
        } else {
            // (Un « < » écrit tel quel dans un texte.)
            ici = debut + 1;
            continue;
        };
        if texte < debut {
            jetons.push(Jeton::Texte(texte..debut));
        }
        jetons.extend(jeton);
        (ici, texte) = (fin, fin);
    }
    if texte < html.len() {
        jetons.push(Jeton::Texte(texte..html.len()));
    }
    jetons
}

/// Les morceaux de texte de l'élément dont la balise ouvrante est à `debut`, jusqu'à sa balise fermante.
fn textes_de(html: &str, debut: usize) -> Vec<Range<usize>> {
    let mut jetons = jetons(html, debut).into_iter();
    let Some(Jeton::Ouvre(elle)) = jetons.next() else {
        return Vec::new();
    };
    let nom = elle.nom();
    if VIDES.iter().any(|vide| vide.eq_ignore_ascii_case(nom)) {
        return Vec::new();
    }
    let mut ouvertes = 1;
    let mut textes = Vec::new();
    for jeton in jetons {
        match jeton {
            Jeton::Ouvre(autre) if autre.nom().eq_ignore_ascii_case(nom) => ouvertes += 1,
            Jeton::Ferme(ferme) if ferme.eq_ignore_ascii_case(nom) => {
                ouvertes -= 1;
                if ouvertes == 0 {
                    break;
                }
            }
            Jeton::Texte(place) => textes.push(place),
            Jeton::Ouvre(_) | Jeton::Ferme(_) => {}
        }
    }
    textes
}

/// Le texte tel que le navigateur le montre : ses écritures lues, ses fins de ligne en `\n`.
fn lu(ecrit: &str) -> String {
    let lu = if ecrit.contains('&') {
        Document::fragment(ecrit).text().to_string()
    } else {
        ecrit.to_owned()
    };
    lu.replace("\r\n", "\n").replace('\r', "\n")
}

/// Le texte à écrire entre deux balises, aux fins de ligne du fichier. Une espace insécable tapée reste écrite comme telle.
fn ecrit(texte: &str, fin_de_ligne: &str) -> String {
    let texte = texte.replace("\r\n", "\n");
    let mut ecrit = String::with_capacity(texte.len());
    for c in texte.chars() {
        match c {
            '&' => ecrit.push_str("&amp;"),
            '<' => ecrit.push_str("&lt;"),
            '>' => ecrit.push_str("&gt;"),
            '\u{a0}' => ecrit.push_str("&nbsp;"),
            '\n' => ecrit.push_str(fin_de_ligne),
            '\t' => ecrit.push('\t'),
            c if c.is_control() => ecrit.push(' '),
            c => ecrit.push(c),
        }
    }
    ecrit
}

/// Le `rang`-ième texte `avant` de l'élément à `debut` : sa place, sans les blancs qui l'entourent, et ce qui le remplace.
pub(super) fn texte(html: &str, debut: usize, rang: usize, avant: &str, apres: &str) -> Option<(Range<usize>, String)> {
    let avant = lu(avant);
    let avant = avant.trim_matches(BLANCS);
    let place = textes_de(html, debut)
        .into_iter()
        .filter_map(|place| {
            let morceau = &html[place.clone()];
            let net = morceau.trim_matches(BLANCS);
            let de = place.start + (morceau.len() - morceau.trim_start_matches(BLANCS).len());
            (!net.is_empty() && lu(net).trim_matches(BLANCS) == avant).then(|| de..de + net.len())
        })
        .nth(rang)?;
    let fin_de_ligne = if html.contains("\r\n") { "\r\n" } else { "\n" };
    Some((place, ecrit(apres, fin_de_ligne)))
}

/// La couleur dans l'attribut `style` de la balise à `debut`, ajouté quand elle n'en a pas.
pub(super) fn couleur(html: &str, debut: usize, propriete: &str, couleur: &str) -> Option<(Range<usize>, String)> {
    let balise = balises(html).find(|balise| balise.debut == debut)?;
    let style = balise.attributs().into_iter().find(|attribut| attribut.est("style"));
    let Some(style) = style else {
        let ici = balise.apres_le_nom;
        return Some((ici..ici, format!(" style=\"{propriete}: {couleur}\"")));
    };
    let ecrit = style.lue();
    let (ou, mis) = css::colorer(&ecrit, 0, propriete, couleur);
    let mut pret = ecrit.into_owned();
    pret.replace_range(ou, &mis);
    let valeur = format!("\"{}\"", pret.replace('&', "&amp;").replace('"', "&quot;"));
    if style.place_de_la_valeur.is_empty() {
        return Some((style.place, format!("style={valeur}")));
    }
    Some((style.place_de_la_valeur, valeur))
}
