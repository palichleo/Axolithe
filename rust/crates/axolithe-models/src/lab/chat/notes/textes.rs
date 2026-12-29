//! Les textes qu'un modèle lit pendant qu'on l'étudie : des extraits de Wikipédia, de cours et de projets libres. Ils existaient déjà :
//! aucun n'a été écrit pour Axolithe, ni par un modèle (règle de Léo, 28/12/2026). Leurs auteurs et leurs licences sont dans
//! `THIRD_PARTY_NOTICES.md`. Ceux qui jugent une recette n'y sont pas, et n'y viendront jamais ; ceux qui jugent une version sont à part
//! (`JUGES`), et l'étude ne les lit pas.

use sha2::{Digest, Sha256};

/// Chaque extrait suit une ligne qui dit sa sorte (`recette`, `parts`), marquée d'un saut de page : aucun texte n'en a.
pub const TEXTES: &str = include_str!("../../../../donnees/etude/textes.txt");
/// De même, ceux sur lesquels une version répond à côté de son original.
const JUGES: &str = include_str!("../../../../donnees/etude/juges.txt");

/// Chaque extrait, avec sa sorte.
fn extraits(ecrits: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    let suite = ecrits.split('\u{c}').filter_map(|un| un.split_once('\n'));
    suite.map(|(sorte, texte)| (sorte, texte.trim_end_matches('\n')))
}

/// Tous à la suite, une ligne vide entre deux.
pub fn tous() -> String {
    extraits(TEXTES)
        .map(|(_, texte)| texte)
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Ceux de chaque sorte à la suite : ce qu'un modèle perd se dit pour chacune.
pub fn sortes() -> Vec<(&'static str, String)> {
    par_sorte(TEXTES)
}

/// Les textes qui jugent une version, de même.
pub fn juges() -> Vec<(&'static str, String)> {
    par_sorte(JUGES)
}

fn par_sorte(ecrits: &'static str) -> Vec<(&'static str, String)> {
    let mut sortes: Vec<(&str, Vec<&str>)> = Vec::new();
    for (sorte, texte) in extraits(ecrits) {
        match sortes.iter_mut().find(|(sienne, _)| *sienne == sorte) {
            Some((_, siens)) => siens.push(texte),
            None => sortes.push((sorte, vec![texte])),
        }
    }
    sortes
        .into_iter()
        .map(|(sorte, siens)| (sorte, siens.join("\n\n")))
        .collect()
}

/// Les tokens qu'ils font, au plus : trois octets chacun, au moins, chez tous les modèles.
pub fn tokens_au_plus() -> u64 {
    TEXTES.len() as u64 / 3
}

/// Ce qui les distingue d'autres.
pub fn empreinte() -> String {
    hex::encode(Sha256::digest(TEXTES))
}

/// Combien d'extraits.
pub fn nombre() -> usize {
    extraits(TEXTES).count()
}

/// Combien de tokens le moteur lit à la fois, et combien il en calcule ensemble : ce qu'il prend de mémoire en dépend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lot {
    pub lus: u32,
    pub ensemble: u32,
}

impl Lot {
    pub fn arguments(&self) -> [String; 4] {
        [
            "-b".into(),
            self.lus.to_string(),
            "-ub".into(),
            self.ensemble.to_string(),
        ]
    }
}

/// Pour noter ce qui travaille, puis pour comparer les réponses.
pub const LECTURE: Lot = Lot {
    lus: 2048,
    ensemble: 512,
};
pub const SONDE: Lot = Lot {
    lus: 1024,
    ensemble: 1024,
};
/// Tant de morceaux sont relus à chaque tenseur essayé : l'incertitude d'une note est alors de 5 % (mesuré le 28/12/2026).
pub const RELUS: usize = 12;
