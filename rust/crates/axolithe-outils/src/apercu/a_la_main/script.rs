//! Un texte qu'un script écrit : quand la page ne le contient pas tel quel, il se change là où il est entre guillemets, à
//! condition de n'être qu'à un seul endroit de la page et de ses scripts. Sans cela, on ne sait pas lequel changer.

use std::ops::Range;

use super::super::balises::balises;
use super::Fichiers;

/// Un texte entre guillemets d'un script : ce qu'il contient, et son guillemet.
struct Litteral {
    contenu: Range<usize>,
    guillemet: u8,
}

/// Les textes entre guillemets (`"`, `'`, accent grave) d'un script, sans ceux des commentaires ni des expressions.
fn litteraux(js: &str) -> Vec<Litteral> {
    let mut litteraux = Vec::new();
    code(js.as_bytes(), 0, &mut litteraux);
    litteraux
}

/// Lit du code à partir de `ici`, jusqu'à la fin ou à l'accolade qui ferme une expression `${…}` ; la place après.
fn code(js: &[u8], mut ici: usize, trouves: &mut Vec<Litteral>) -> usize {
    let mut accolades = 0;
    // Le dernier signe qui compte : après lui, « / » ouvre une expression régulière, pas une division.
    let mut avant = b'(';
    while let Some(&octet) = js.get(ici) {
        match octet {
            b'/' if js.get(ici + 1) == Some(&b'/') => {
                ici = js[ici..]
                    .iter()
                    .position(|c| *c == b'\n')
                    .map_or(js.len(), |la| ici + la);
                continue;
            }
            b'/' if js.get(ici + 1) == Some(&b'*') => {
                ici = (ici + 2..js.len())
                    .find(|la| js[*la..].starts_with(b"*/"))
                    .map_or(js.len(), |la| la + 2);
                continue;
            }
            b'"' | b'\'' => {
                let fin = texte(js, ici + 1, octet);
                trouves.push(Litteral {
                    contenu: ici + 1..fin,
                    guillemet: octet,
                });
                ici = fin + 1;
                avant = b'a';
                continue;
            }
            b'`' => {
                ici = modele(js, ici + 1, trouves);
                avant = b'a';
                continue;
            }
            b'/' if expression_permise(js, ici, avant) => {
                ici = expression(js, ici + 1);
                avant = b'a';
                continue;
            }
            b'{' => accolades += 1,
            b'}' if accolades == 0 => return ici + 1,
            b'}' => accolades -= 1,
            _ => {}
        }
        if !octet.is_ascii_whitespace() {
            avant = octet;
        }
        ici += 1;
    }
    js.len()
}

fn expression_permise(js: &[u8], ici: usize, avant: u8) -> bool {
    if b"(,=:[!&|?{};+-*%<>~^".contains(&avant) {
        return true;
    }
    let debut = js[..ici].trim_ascii_end();
    ["return", "typeof", "case"]
        .iter()
        .any(|mot| debut.ends_with(mot.as_bytes()))
}

/// La place du guillemet qui ferme, à partir de `ici`.
fn texte(js: &[u8], mut ici: usize, guillemet: u8) -> usize {
    while let Some(&octet) = js.get(ici) {
        match octet {
            b'\\' => ici += 1,
            b'\n' => break,
            octet if octet == guillemet => break,
            _ => {}
        }
        ici += 1;
    }
    ici.min(js.len())
}

/// Un texte entre accents graves : ses morceaux, entre lesquels ses expressions sont du code ; la place après.
fn modele(js: &[u8], mut ici: usize, trouves: &mut Vec<Litteral>) -> usize {
    let mut debut = ici;
    while let Some(&octet) = js.get(ici) {
        match octet {
            b'\\' => ici += 1,
            b'`' => break,
            b'$' if js.get(ici + 1) == Some(&b'{') => {
                trouves.push(Litteral {
                    contenu: debut..ici,
                    guillemet: b'`',
                });
                ici = code(js, ici + 2, trouves);
                debut = ici;
                continue;
            }
            _ => {}
        }
        ici += 1;
    }
    trouves.push(Litteral {
        contenu: debut.min(js.len())..ici.min(js.len()),
        guillemet: b'`',
    });
    ici + 1
}

/// La place après l'expression régulière dont le « / » est juste avant `ici`.
fn expression(js: &[u8], mut ici: usize) -> usize {
    let mut classe = false;
    while let Some(&octet) = js.get(ici) {
        ici += 1;
        match octet {
            b'\\' => ici += 1,
            b'[' => classe = true,
            b']' => classe = false,
            b'/' if !classe => break,
            b'\n' => break,
            _ => {}
        }
    }
    ici
}

/// `apres` écrit pour tenir dans un texte entre `guillemet`, contenant `dans`.
fn echappe(apres: &str, guillemet: u8, dans: &str) -> String {
    let mut apres = apres.replace("\r\n", "\n");
    // Un texte qui porte des balises est du HTML : ce qu'on y tape y reste du texte.
    if dans.contains('<') {
        apres = apres.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    }
    let mut echappe = apres.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "");
    echappe = match guillemet {
        b'"' => echappe.replace('"', "\\\""),
        b'\'' => echappe.replace('\'', "\\'"),
        _ => echappe.replace('`', "\\`").replace("${", "\\${"),
    };
    // (Rien ne ferme la balise du script.)
    echappe.replace("</", "<\\/")
}

/// Les scripts d'un fichier : ceux des `<script>` de la page, ou le fichier entier d'un script voisin.
fn scripts(nom: &str, contenu: &str, page: &str) -> Vec<Range<usize>> {
    if nom == page {
        return balises(contenu)
            .filter(|balise| balise.nom().eq_ignore_ascii_case("script"))
            .map(|balise| balise.contenu.clone())
            .collect();
    }
    let entier = 0..contenu.len();
    vec![entier]
}

/// Le texte `avant`, s'il n'est qu'une fois dans la page et ses scripts, et entre guillemets : son fichier, sa place et ce qui
/// le remplace.
pub(super) fn texte_de_script(
    fichiers: &Fichiers,
    page: &str,
    avant: &str,
    apres: &str,
) -> Option<(String, Range<usize>, String)> {
    let siens = fichiers.iter().filter(|(nom, _)| {
        let bas = nom.to_ascii_lowercase();
        nom.as_str() == page || bas.ends_with(".js") || bas.ends_with(".mjs")
    });
    let mut trouves =
        siens.flat_map(|(nom, contenu)| contenu.match_indices(avant).map(move |(ici, _)| (nom, contenu, ici)));
    let (nom, contenu, ici) = trouves.next()?;
    if trouves.next().is_some() {
        return None;
    }
    let ou = ici..ici + avant.len();
    scripts(nom, contenu, page).into_iter().find_map(|script| {
        let code = &contenu[script.clone()];
        let litteral = litteraux(code).into_iter().find(|litteral| {
            script.start + litteral.contenu.start <= ou.start && ou.end <= script.start + litteral.contenu.end
        })?;
        let mis = echappe(apres, litteral.guillemet, &code[litteral.contenu]);
        Some((nom.clone(), ou.clone(), mis))
    })
}
