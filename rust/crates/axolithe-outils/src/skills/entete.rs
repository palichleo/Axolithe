//! L'en-tête d'un `SKILL.md`, entre deux lignes `---` : du YAML, dont seules quelques clés du premier rang servent. Lu ici, sans
//! bibliothèque : ce qui s'écrit vraiment dans ces fichiers, et ce que d'autres agents acceptent sans que ce soit du YAML
//! (« description: Pour : les factures »).

/// Ce qu'on en lit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Entete {
    pub nom: String,
    pub description: String,
    pub discret: bool,
}

/// `texte` partagé : l'en-tête, sans ses `---`, et ce qui le suit. Sans en-tête, tout le texte est la suite.
pub(super) fn partager(texte: &str) -> (&str, &str) {
    let texte = texte.trim_start_matches('\u{feff}');
    let Some(apres) = texte.trim_start().strip_prefix("---") else {
        return ("", texte);
    };
    let Some((reste_de_ligne, apres)) = apres.split_once('\n') else {
        return ("", texte);
    };
    if !reste_de_ligne.trim().is_empty() {
        return ("", texte);
    }
    let mut lu = 0;
    for ligne in apres.split_inclusive('\n') {
        if ligne.trim_end() == "---" || ligne.trim_end() == "..." {
            return (&apres[..lu], &apres[lu + ligne.len()..]);
        }
        lu += ligne.len();
    }
    // Jamais refermé : rien n'est sûr.
    ("", texte)
}

pub(super) fn lire(texte: &str) -> Entete {
    let mut lu = Entete::default();
    let lignes: Vec<&str> = partager(texte).0.lines().collect();
    let mut rang = 0;
    while rang < lignes.len() {
        let ligne = lignes[rang];
        rang += 1;
        // Une clé du premier rang ; le reste est à une clé d'au-dessus, ou un commentaire.
        let Some((cle, debut)) = ligne
            .split_once(':')
            .filter(|(cle, _)| !cle.starts_with([' ', '\t', '#', '-']))
        else {
            continue;
        };
        let suite: Vec<&str> = lignes[rang..]
            .iter()
            .copied()
            .take_while(|ligne| ligne.trim().is_empty() || ligne.starts_with([' ', '\t']))
            .collect();
        rang += suite.len();
        let valeur = || valeur(debut.trim(), &suite);
        match cle.trim() {
            "name" => lu.nom = valeur(),
            "description" => lu.description = valeur(),
            "disable-model-invocation" => lu.discret = valeur() == "true",
            _ => {}
        }
    }
    lu
}

/// La valeur qui commence par `debut`, sur la ligne de sa clé, et continue sur les lignes en retrait `suite`.
fn valeur(debut: &str, suite: &[&str]) -> String {
    let suivie = || {
        let lignes = std::iter::once(debut).chain(suite.iter().map(|ligne| ligne.trim()));
        lignes.filter(|ligne| !ligne.is_empty()).collect::<Vec<_>>().join(" ")
    };
    match debut.chars().next() {
        // Un bloc : `|` garde ses lignes, `>` les met à la suite.
        Some(marque @ ('|' | '>')) if debut[1..].chars().all(|c| matches!(c, '-' | '+' | '0'..='9' | ' ')) => {
            let entre = if marque == '|' { "\n" } else { " " };
            let lignes: Vec<&str> = suite.iter().map(|ligne| ligne.trim()).collect();
            lignes.join(entre).trim().to_owned()
        }
        Some('"') => entre_guillemets(&suivie()),
        Some('\'') => {
            let entiere = suivie();
            let dedans = entiere[1..].trim_end();
            // Une apostrophe y est doublée ; la dernière la ferme.
            dedans.strip_suffix('\'').unwrap_or(dedans).replace("''", "'")
        }
        _ => {
            let entiere = suivie();
            // « # » après un blanc commence un commentaire.
            entiere.split(" #").next().unwrap_or_default().trim_end().to_owned()
        }
    }
}

/// Le texte `"…"`, ses `\` dépliés.
fn entre_guillemets(texte: &str) -> String {
    let mut lu = String::new();
    let mut signes = texte[1..].chars();
    while let Some(signe) = signes.next() {
        match signe {
            '"' => break,
            '\\' => match signes.next() {
                Some('n') => lu.push('\n'),
                Some('t') => lu.push('\t'),
                Some('u') => {
                    let code: String = signes.by_ref().take(4).collect();
                    lu.extend(u32::from_str_radix(&code, 16).ok().and_then(char::from_u32));
                }
                Some(autre) => lu.push(autre),
                None => {}
            },
            autre => lu.push(autre),
        }
    }
    lu
}

#[cfg(test)]
mod essais {
    use super::*;

    fn de(entete: &str) -> Entete {
        lire(&format!("---\n{entete}\n---\nLe corps."))
    }

    #[test]
    fn les_ecritures_d_une_description_se_lisent_toutes() {
        for (ecrite, attendue) in [
            ("description: Trie les factures.", "Trie les factures."),
            (
                "description: \"Trie : \\\"tout\\\" \\u00e0 part.\"",
                "Trie : \"tout\" à part.",
            ),
            ("description: 'L''été, on trie.'", "L'été, on trie."),
            // Pas du YAML, et partout.
            (
                "description: Use this skill when: the user asks",
                "Use this skill when: the user asks",
            ),
            ("description: Trie   # un mot pour moi", "Trie"),
            ("description: |\n  Trie.\n  Range.", "Trie.\nRange."),
            ("description: >-\n  Trie\n  et range.\n", "Trie et range."),
            ("description:\n  Trie et\n  range.", "Trie et range."),
            ("description: Trie et\n  range.", "Trie et range."),
            ("description: \"Trie et\n  range.\"", "Trie et range."),
        ] {
            assert_eq!(de(ecrite).description, attendue, "{ecrite}");
        }
    }

    #[test]
    fn seules_les_cles_du_premier_rang_comptent() {
        let lu = de(
            "# description: non\nname: factures\nmetadata:\n  name: autre\n  description: non plus\nallowed-tools: Bash(*)\ndisable-model-invocation: true\ndescription: Oui.",
        );
        assert_eq!(
            lu,
            Entete {
                nom: "factures".into(),
                description: "Oui.".into(),
                discret: true
            }
        );
    }

    #[test]
    fn le_corps_commence_apres_l_en_tete() {
        assert_eq!(
            partager("\u{feff}---\r\nname: a\r\n---\r\n\r\nCorps\r\n").1,
            "\r\nCorps\r\n"
        );
        for sans in [
            "Un texte.",
            "--- titre ---\ntexte",
            "---\nname: a\njamais refermé",
            "---",
        ] {
            assert_eq!(partager(sans), ("", sans), "{sans}");
        }
        // Un trait dans le corps n'est pas la fin de l'en-tête.
        assert_eq!(partager("---\nname: a\n---\nUn\n---\nDeux").1, "Un\n---\nDeux");
    }
}
