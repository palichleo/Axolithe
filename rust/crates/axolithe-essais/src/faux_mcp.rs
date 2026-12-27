//! Un faux serveur MCP, écrit d'après la spécification (modelcontextprotocol.io, révisions 2026-07-28 et 2025-11-25, lues le
//! 27/12/2026) et non d'après le client d'Axolithe : il refuse tout ce qu'un vrai serveur a le droit de refuser, et le dit.
//!
//! - `servir_si_demande` : le programme d'essais, relancé avec `AXOLITHE_FAUX_MCP`, devient ce serveur sur son entrée et sa
//!   sortie. Ce que le client fait contre la règle s'écrit sur les erreurs (`VIOLATION …`), et le serveur s'arrête (code 97).
//! - `FauxMcp::ouvrir` : le même sur HTTP, à `adresse` ; ce qui est contre la règle se lit dans `violations`.
//!
//! Son caractère se dit en mots (`"ancienne muette pages"`) : voir `Caractere`.

mod outils;
mod regles;
mod reseau;
mod tuyau;

pub use reseau::FauxMcp;
pub use tuyau::{VARIABLE, servir_si_demande};

/// Le code de sortie d'un serveur qui a vu une faute du client.
pub const FAUTE: i32 = 97;
/// Celui d'un serveur qui meurt parce qu'on le lui a demandé.
pub const MORT: i32 = 3;

/// Les révisions que le faux serveur parle.
pub(crate) const MODERNE: &str = "2026-07-28";
pub(crate) const ANCIENNE: &str = "2025-11-25";
pub(crate) const PREMIERE: &str = "2024-11-05";

/// Ce que le serveur est, et ses travers. Un mot inconnu est une faute de l'essai, dite au lancement.
#[derive(Debug, Clone, Default)]
pub(crate) struct Caractere {
    /// `moderne` : sans poignée de main (2026-07-28).
    pub moderne: bool,
    /// `ancienne` : une poignée de main d'abord (2025-11-25). Avec `moderne`, il sert les deux (« dual-era »).
    pub ancienne: bool,
    /// `premiere` : ancienne, et ne connaît que 2024-11-05.
    pub premiere: bool,
    /// `future` : moderne, et ne connaît qu'une révision que personne d'autre ne connaît.
    pub future: bool,
    /// `muette` : ancienne, elle ne répond rien à ce qui précède `initialize`.
    pub muette: bool,
    /// `fragile` : ancienne, elle meurt de ce qui précède `initialize`.
    pub fragile: bool,
    /// `lente` : elle lit sa première ligne au bout d'une seconde et demie.
    pub lente: bool,
    /// `banniere` : elle écrit sur sa sortie des lignes qui ne sont pas du JSON.
    pub banniere: bool,
    /// `pages` : ses outils viennent trois par trois ; le premier curseur est un texte vide, qui en est un.
    pub pages: bool,
    /// `sans-fin` : chaque page en annonce une autre.
    pub sans_fin: bool,
    /// `bavarde` : elle entoure ses réponses d'avis, et, ancienne, demande des choses au client.
    pub bavarde: bool,
    /// `change` : ses outils ne disent plus la même chose à la deuxième lecture.
    pub change: bool,
    /// `famille` : elle lance un programme à elle, qui ne s'arrête pas seul.
    pub famille: bool,
    /// `sourde` : son entrée fermée ne l'arrête pas.
    pub sourde: bool,
    /// `note` : elle ajoute une ligne à `lancements` dans son dossier, chaque fois qu'elle est lancée.
    pub note: bool,
    /// `mort-nee` : elle s'arrête aussitôt lancée, en disant pourquoi.
    pub mort_nee: bool,
    /// `flux` : sur HTTP, elle répond par un flux d'événements.
    pub flux: bool,
    /// `cle` : sur HTTP, elle veut `Authorization: Bearer cle-d-essai`.
    pub cle: bool,
    /// `oublieuse` : sur HTTP, ancienne, elle oublie la session après trois demandes.
    pub oublieuse: bool,
    /// `sourde-a-mcp` : sur HTTP, l'adresse n'est pas celle d'un serveur MCP (404 à tout).
    pub pas_mcp: bool,
}

impl Caractere {
    pub fn lire(mots: &str) -> Result<Self, String> {
        let mut lu = Caractere::default();
        for mot in mots.split_whitespace() {
            match mot {
                "moderne" => lu.moderne = true,
                "ancienne" => lu.ancienne = true,
                "premiere" => (lu.ancienne, lu.premiere) = (true, true),
                "future" => (lu.moderne, lu.future) = (true, true),
                "muette" => lu.muette = true,
                "fragile" => lu.fragile = true,
                "lente" => lu.lente = true,
                "banniere" => lu.banniere = true,
                "pages" => lu.pages = true,
                "sans-fin" => lu.sans_fin = true,
                "bavarde" => lu.bavarde = true,
                "change" => lu.change = true,
                "famille" => lu.famille = true,
                "sourde" => lu.sourde = true,
                "note" => lu.note = true,
                "mort-nee" => lu.mort_nee = true,
                "flux" => lu.flux = true,
                "cle" => lu.cle = true,
                "oublieuse" => lu.oublieuse = true,
                "sourde-a-mcp" => lu.pas_mcp = true,
                autre => return Err(format!("caractère inconnu du faux serveur MCP : {autre}")),
            }
        }
        if !lu.moderne && !lu.ancienne {
            return Err("le faux serveur MCP est « moderne », « ancienne », ou les deux".into());
        }
        Ok(lu)
    }

    /// Les révisions sans poignée de main qu'elle connaît.
    pub fn modernes(&self) -> Vec<&'static str> {
        match (self.moderne, self.future) {
            (false, _) => Vec::new(),
            (true, true) => vec!["2031-01-01"],
            (true, false) => vec![MODERNE],
        }
    }

    /// Celles à poignée de main, la plus récente d'abord.
    pub fn anciennes(&self) -> Vec<&'static str> {
        match (self.ancienne, self.premiere) {
            (false, _) => Vec::new(),
            (true, true) => vec![PREMIERE],
            (true, false) => vec![ANCIENNE, "2025-06-18", "2025-03-26", PREMIERE],
        }
    }
}
