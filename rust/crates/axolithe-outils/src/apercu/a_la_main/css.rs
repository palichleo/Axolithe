//! Le style, à la main : où commence chaque règle, et la couleur d'une de ses déclarations changée, sans toucher au reste.

use std::ops::Range;

use super::super::balises::balises;
use super::super::integrer::est_une_page;

/// La place après le commentaire, le texte entre guillemets ou la parenthèse qui commence à `ici` ; rien sans l'un d'eux.
fn sauter(octets: &[u8], ici: usize) -> Option<usize> {
    let premier = *octets.get(ici)?;
    match premier {
        b'/' if octets.get(ici + 1) == Some(&b'*') => {
            let fin = (ici + 2..octets.len()).find(|la| octets[*la..].starts_with(b"*/"));
            Some(fin.map_or(octets.len(), |fin| fin + 2))
        }
        b'"' | b'\'' => {
            let mut la = ici + 1;
            while let Some(&octet) = octets.get(la) {
                la += 1;
                match octet {
                    b'\\' => la += 1,
                    octet if octet == premier => break,
                    _ => {}
                }
            }
            Some(la.min(octets.len()))
        }
        b'(' => {
            let mut la = ici + 1;
            while let Some(&octet) = octets.get(la) {
                if octet == b')' {
                    return Some(la + 1);
                }
                la = sauter(octets, la).unwrap_or(la + 1);
            }
            Some(octets.len())
        }
        _ => None,
    }
}

/// Sans les commentaires et les blancs qui le précèdent.
fn sans_tete(mut texte: &str) -> &str {
    loop {
        texte = texte.trim_start();
        match texte.strip_prefix("/*") {
            Some(reste) => texte = reste.split_once("*/").map_or("", |(_, suite)| suite),
            None => return texte,
        }
    }
}

/// Les accolades ouvrantes des règles de style : jamais celle d'un `@media` (la règle qui suit sauterait), d'un `@font-face`
/// ou d'une étape de `@keyframes`.
pub(super) fn regles(css: &str) -> Vec<usize> {
    let octets = css.as_bytes();
    let (mut regles, mut ouvertes, mut debut, mut ici) = (Vec::new(), Vec::new(), 0, 0);
    while ici < octets.len() {
        if let Some(apres) = sauter(octets, ici) {
            ici = apres;
            continue;
        }
        match octets[ici] {
            b'{' => {
                let tete = sans_tete(&css[debut..ici]).to_ascii_lowercase();
                let images = tete.starts_with('@')
                    && tete
                        .split_whitespace()
                        .next()
                        .is_some_and(|mot| mot.ends_with("keyframes"));
                let dans_des_images = images || ouvertes.contains(&true);
                if !tete.starts_with('@') && !tete.starts_with("--") && !dans_des_images {
                    regles.push(ici);
                }
                ouvertes.push(dans_des_images);
                debut = ici + 1;
            }
            b'}' => {
                ouvertes.pop();
                debut = ici + 1;
            }
            b';' => debut = ici + 1,
            _ => {}
        }
        ici += 1;
    }
    regles
}

/// Les accolades des règles d'un fichier : d'une page, celles de ses `<style>` ; sinon celles d'une feuille de style.
pub(super) fn regles_du_fichier(nom: &str, contenu: &str) -> Vec<usize> {
    if !est_une_page(nom) {
        return regles(contenu);
    }
    balises(contenu)
        .filter(|balise| balise.nom().eq_ignore_ascii_case("style"))
        .flat_map(|balise| {
            let ici = balise.contenu.start;
            regles(&contenu[balise.contenu.clone()])
                .into_iter()
                .map(move |la| ici + la)
        })
        .collect()
}

struct Declaration {
    nom: String,
    /// Sa valeur, sans `!important`.
    valeur: Range<usize>,
    important: bool,
    /// La place après elle, avant son `;`.
    fin: usize,
}

/// Les déclarations du bloc qui commence à `de` (ou d'un attribut `style`), et la place où il finit.
fn declarations(css: &str, de: usize) -> (Vec<Declaration>, usize) {
    let octets = css.as_bytes();
    let (mut lues, mut debut, mut ici, mut dedans) = (Vec::new(), de, de, 0);
    let mut lire = |debut: usize, fin: usize| {
        let morceau = &css[debut..fin];
        let net = sans_tete(morceau);
        let ou = fin - net.len();
        let Some((nom, valeur)) = net.split_once(':') else {
            return;
        };
        let fin = ou + net.trim_end().len();
        let de = ou + nom.len() + 1 + (valeur.len() - valeur.trim_start().len());
        let ecrite = &css[de.min(fin)..fin];
        let bas = ecrite.to_ascii_lowercase();
        let important = bas.trim_end().ends_with("important") && bas.contains('!');
        let longueur = if important {
            ecrite
                .rfind('!')
                .map_or(ecrite.len(), |la| ecrite[..la].trim_end().len())
        } else {
            ecrite.len()
        };
        lues.push(Declaration {
            nom: nom.trim().to_ascii_lowercase(),
            valeur: de.min(fin)..de.min(fin) + longueur,
            important,
            fin,
        });
    };
    while ici < octets.len() {
        if let Some(apres) = sauter(octets, ici) {
            ici = apres;
            continue;
        }
        match octets[ici] {
            b'{' => dedans += 1,
            b'}' if dedans == 0 => break,
            // (Une règle imbriquée finie : rien d'elle n'est une déclaration d'ici.)
            b'}' => {
                dedans -= 1;
                if dedans == 0 {
                    debut = ici + 1;
                }
            }
            b';' if dedans == 0 => {
                lire(debut, ici);
                debut = ici + 1;
            }
            _ => {}
        }
        ici += 1;
    }
    if dedans == 0 {
        lire(debut, ici);
    }
    (lues, ici)
}

/// Une valeur d'un seul mot, qu'une couleur remplace entière sans rien perdre (`white`, `#fff`, `var(--fond)`, `rgb(…)`).
fn un_seul_mot(valeur: &str) -> bool {
    let octets = valeur.as_bytes();
    let mut ici = 0;
    while ici < octets.len() {
        if octets[ici].is_ascii_whitespace() || octets[ici] == b',' {
            return false;
        }
        ici = sauter(octets, ici).unwrap_or(ici + 1);
    }
    let bas = valeur.to_ascii_lowercase();
    !bas.starts_with("url(") && !bas.contains("gradient(")
}

/// Ce qu'il faut écrire, et où, pour que le bloc qui commence à `de` donne `couleur` à `propriete`.
pub(super) fn colorer(css: &str, de: usize, propriete: &str, couleur: &str) -> (Range<usize>, String) {
    let (lues, fin) = declarations(css, de);
    let fond = propriete == "background-color";
    let siennes = || {
        lues.iter()
            .filter(|une| une.nom == propriete || (fond && une.nom == "background"))
    };
    // Celle qui l'emporte : la dernière marquée `!important`, sinon la dernière.
    let gagnante = siennes().rfind(|une| une.important).or_else(|| siennes().next_back());
    if let Some(une) = gagnante {
        if une.nom == propriete || un_seul_mot(&css[une.valeur.clone()]) {
            return (une.valeur.clone(), couleur.to_owned());
        }
        // Un fond qui a aussi une image : la couleur s'ajoute après, l'image reste.
        let important = if une.important { " !important" } else { "" };
        return (une.fin..une.fin, format!("; {propriete}: {couleur}{important}"));
    }
    let bloc = &css[de..fin];
    let ici = de + bloc.trim_end().len();
    let point = if bloc.trim_end().ends_with([';', '{', '}']) || bloc.trim().is_empty() {
        ""
    } else {
        ";"
    };
    let suite = if bloc.contains('\n') {
        let ligne = css[..ici].rfind('\n').map_or("", |la| &css[la + 1..ici]);
        let retrait = &ligne[..ligne.len() - ligne.trim_start().len()];
        let fin_de_ligne = if css.contains("\r\n") { "\r\n" } else { "\n" };
        let retrait = if bloc.trim().is_empty() { "  " } else { retrait };
        format!("{point}{fin_de_ligne}{retrait}{propriete}: {couleur};")
    } else if bloc.trim().is_empty() {
        format!("{propriete}: {couleur};")
    } else {
        format!("{point} {propriete}: {couleur};")
    };
    (ici..ici, suite)
}
