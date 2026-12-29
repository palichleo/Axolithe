//! Une seule lettre, sans fin : « //// », « GGGG ». Comptée en jetons, pas en octets : un modèle qui écrit exprès une longue ligne
//! de tirets en écrit des dizaines d'un coup ; un calcul qui déraille, un seul à la fois. C'est aussi ce qui fait attendre.
//!
//! Mesuré le 28/12 dans 2,6 Go de vrais textes (llama.cpp, paquets Rust, bibliothèque de Python, documentation de Rust, paquets
//! npm, Wikipédia), découpés comme Qwen 4, Glimmer et Qwen 3.5 : la plus longue suite d'une même lettre fait 144 jetons (48 fois
//! « 🚨 »). Un chiffre, lui, se répète jusqu'à 2 224 jetons (des zéros), autant qu'un motif de plusieurs lettres (« 0 0 0 ») : ils
//! gardent la mesure en octets (`REDITS`).

/// Sept fois la plus longue suite mesurée.
const JETONS: u64 = 1_000;

/// La lettre par laquelle finit ce qui s'écrit, et les jetons qui n'ont été faits que d'elle depuis.
#[derive(Default)]
pub(super) struct Suite {
    lettre: Option<char>,
    jetons: u64,
}

impl Suite {
    /// `ajout` vient de s'écrire, en tant de `jetons`. La lettre, quand il n'y a plus qu'elle.
    pub(super) fn lire(&mut self, ajout: &str, jetons: u64) -> Option<char> {
        let derniere = ajout.chars().next_back()?;
        let seule = ajout.chars().all(|lettre| lettre == derniere);
        if self.lettre != Some(derniere) || !seule {
            *self = Suite {
                lettre: Some(derniere),
                jetons: 0,
            };
        }
        if seule {
            self.jetons += jetons;
        }
        Some(derniere).filter(|lettre| self.jetons >= JETONS && !lettre.is_numeric())
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Après combien de jetons elle est constatée, écrite par morceaux de tant de lettres et de jetons.
    fn constatee(lettre: char, (lettres, jetons): (usize, u64), morceaux: u64) -> Option<u64> {
        let mut suite = Suite::default();
        suite.lire("Voici : ", 3);
        let morceau = lettre.to_string().repeat(lettres);
        (1..=morceaux)
            .find(|_| suite.lire(&morceau, jetons).is_some())
            .map(|n| n * jetons)
    }

    #[test]
    fn une_lettre_sans_fin_se_compte_en_jetons() {
        for lettre in ['/', 'G', 'é', '\n'] {
            assert_eq!(constatee(lettre, (1, 1), 5_000), Some(JETONS), "{lettre:?}");
        }
        // Plusieurs jetons par morceau, comme quand le modèle devine les mots suivants.
        assert_eq!(constatee('/', (4, 4), 5_000), Some(JETONS));
        // Vingt mille tirets écrits exprès, par jetons de trente-deux ; des zéros, un par un.
        assert_eq!(constatee('-', (32, 1), 625), None);
        assert_eq!(constatee('0', (1, 1), 5_000), None);
    }

    #[test]
    fn une_autre_lettre_recommence_le_compte() {
        let mut suite = Suite::default();
        for _ in 0..5 {
            assert!((1..JETONS).all(|_| suite.lire("/", 1).is_none()));
            assert_eq!(suite.lire("\n", 1), None);
        }
        assert!((1..JETONS).all(|_| suite.lire("/", 1).is_none()));
        assert_eq!(suite.lire("/", 1), Some('/'));
    }
}
