//! Ce qu'un texte venu d'ailleurs montre, et ce qu'il cache : des lettres sans largeur, un sens de lecture forcé, des lettres
//! fantômes qu'un modèle lit et qu'un œil ne voit pas.

/// Ce signe ne se voit pas, et ne sert à aucun texte ordinaire. (Ni les retours à la ligne ni les tabulations.)
pub fn invisible(c: char) -> bool {
    (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        || matches!(c,
            '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

/// `texte` sans ce qui ne s'y voit pas : ce que l'utilisateur lit est ce que le modèle lit.
pub fn sans_invisible(texte: &str) -> String {
    texte.chars().filter(|&c| !invisible(c)).collect()
}

/// `texte` sur une ligne, sans rien de caché, coupé à `max` caractères.
pub fn une_ligne(texte: &str, max: usize) -> String {
    let texte = sans_invisible(texte);
    let texte = texte.split_whitespace().collect::<Vec<_>>().join(" ");
    if texte.chars().count() <= max {
        return texte;
    }
    let debut: String = texte.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", debut.trim_end())
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn rien_ne_se_cache_et_rien_d_ordinaire_ne_part() {
        assert_eq!(
            sans_invisible("a\u{200b}b\u{202e}c\u{e0041}\u{1b}[8m\u{feff}"),
            "abc[8m"
        );
        // Un émoji composé garde son lien (U+200D), le persan le sien (U+200C), les accents décomposés les leurs.
        for ordinaire in ["l'été\r\n\tà 20 °C", "👩‍👧", "می‌خواهم", "e\u{301}", "« oui »"] {
            assert_eq!(sans_invisible(ordinaire), ordinaire);
        }
        assert_eq!(une_ligne(" un\n\u{200b} deux ", 9), "un deux");
        assert_eq!(une_ligne("un deux trois", 8), "un deux…");
    }
}
