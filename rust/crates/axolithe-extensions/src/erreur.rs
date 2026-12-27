//! Ce qui n'a pas marché avec une extension. `pour_le_modele` dit ce que le modèle lit : ce qui s'est passé, et s'il peut
//! recommencer ; `code`, le mot que la page lit.

use std::time::Duration;

use axolithe_core::lisible::sans_invisible;

use crate::Secrets;
use crate::outils::visible;

/// Ce qui se garde d'un texte qu'elle a mis dans une erreur, en caractères : elle peut y mettre des mégaoctets.
const DETAIL_MAX: usize = 1_000;
/// Les révisions qu'elle dit parler, au plus.
const VERSIONS_MAX: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Erreur {
    /// Le programme n'est pas sur cet ordinateur ; `avec` : ce qui l'apporte, quand on le sait.
    ProgrammeAbsent {
        programme: String,
        avec: Option<&'static str>,
    },
    /// Le système n'a pas voulu le lancer.
    PasLance(String),
    /// `${NOM}` dans ses arguments ou ses en-têtes, sans valeur.
    ValeurManque(String),
    /// Lancée, elle n'a rien répondu à temps.
    Muette(Duration),
    /// Elle s'est arrêtée ; `partie` : la demande lui était déjà donnée.
    Arretee { code: Option<i32>, partie: bool },
    /// Elle n'a pas répondu à la demande à temps.
    Delai(Duration),
    /// Sa réponse dépasse ce qui se lit.
    TropGros,
    /// Le service refuse l'accès (401, 403).
    Acces(u16),
    /// Un autre refus du service, sans explication.
    Statut(u16),
    /// Le service n'a pas été joint, ou la connexion s'est coupée ; `partie` : la demande lui était peut-être arrivée.
    Reseau { detail: String, partie: bool },
    /// Aucune révision du protocole en commun ; celles qu'elle parle.
    Version(Vec<String>),
    /// L'erreur qu'elle a répondue ; `partie` : à un appel, et rien ne dit qu'elle l'a refusé d'avance.
    Protocole { code: i64, message: String, partie: bool },
    /// Elle demande une saisie à l'utilisateur, ce qu'Axolithe ne sait pas encore faire.
    Saisie,
    /// Sa réponse n'a pas la forme du protocole.
    Illisible(String),
    /// L'outil n'est plus celui qui a été montré : il a changé, ou il est parti.
    OutilChange { parti: bool },
    /// L'utilisateur a arrêté, ou Axolithe se ferme.
    Interrompu,
}

/// Ce qui apporte un programme que les extensions demandent souvent : dire « npx » à quelqu'un ne l'aide pas.
pub(crate) fn apporte_par(programme: &str) -> Option<&'static str> {
    let nom = programme
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(programme)
        .to_ascii_lowercase();
    let nom = nom
        .strip_suffix(".exe")
        .or_else(|| nom.strip_suffix(".cmd"))
        .unwrap_or(&nom);
    match nom {
        "npx" | "node" | "npm" => Some("Node.js"),
        "uvx" | "uv" => Some("uv"),
        "python" | "python3" | "pip" | "pipx" => Some("Python"),
        "docker" => Some("Docker"),
        "bunx" | "bun" => Some("Bun"),
        "deno" => Some("Deno"),
        "dotnet" | "dnx" => Some(".NET"),
        _ => None,
    }
}

impl Erreur {
    /// L'extension a pu faire ce qui lui était demandé, ou une partie : la demande ne se refait pas sans regarder.
    pub fn a_pu_agir(&self) -> bool {
        match self {
            Erreur::Arretee { partie, .. } | Erreur::Reseau { partie, .. } | Erreur::Protocole { partie, .. } => {
                *partie
            }
            Erreur::Delai(_) | Erreur::TropGros | Erreur::Illisible(_) | Erreur::Interrompu => true,
            Erreur::ProgrammeAbsent { .. }
            | Erreur::PasLance(_)
            | Erreur::ValeurManque(_)
            | Erreur::Muette(_)
            | Erreur::Acces(_)
            | Erreur::Statut(_)
            | Erreur::Version(_)
            | Erreur::Saisie
            | Erreur::OutilChange { .. } => false,
        }
    }

    /// Ce que le modèle lit, pour l'outil `outil` de l'extension `extension`.
    pub fn pour_le_modele(&self, extension: &str, outil: &str) -> String {
        let demarre = |pourquoi: String| format!("the extension \"{extension}\" cannot start: {pourquoi}");
        let dit = match self {
            Erreur::ProgrammeAbsent { programme, avec } => {
                let avec = avec.map(|avec| format!(" (it comes with {avec})")).unwrap_or_default();
                demarre(format!(
                    "{programme} was not found on this computer{avec}. Tell the user. Do not install it yourself."
                ))
            }
            Erreur::PasLance(detail) => demarre(format!("{detail}. Tell the user.")),
            Erreur::ValeurManque(nom) => demarre(format!("its setting {nom} has no value. Tell the user.")),
            Erreur::Muette(delai) => demarre(format!(
                "it did not answer within {} s. Tell the user.",
                delai.as_secs()
            )),
            Erreur::Arretee { code, partie: false } => {
                let code = code.map(|code| format!(" (exit code {code})")).unwrap_or_default();
                demarre(format!("it stopped at once{code}. Tell the user."))
            }
            Erreur::Arretee { partie: true, .. } => format!("the extension \"{extension}\" stopped while it worked."),
            Erreur::Delai(delai) => format!("{extension}/{outil} did not answer within {} s.", delai.as_secs()),
            Erreur::TropGros => format!("the answer of {extension}/{outil} was too large to read. Ask it for less."),
            Erreur::Acces(code) => format!(
                "the extension \"{extension}\" refused access (HTTP {code}): the user must connect it again or check its key. Tell the user."
            ),
            Erreur::Statut(code) => format!("the extension \"{extension}\" answered HTTP {code}."),
            Erreur::Reseau { detail, .. } => format!("the extension \"{extension}\" could not be reached: {detail}."),
            Erreur::Version(siennes) => format!(
                "the extension \"{extension}\" speaks another version of its protocol ({}). Tell the user.",
                siennes.join(", ")
            ),
            Erreur::Protocole { code, message, partie } => {
                let point = if *partie { "." } else { "" };
                format!("{extension}/{outil} failed: {message} ({code}){point}")
            }
            Erreur::Saisie => format!(
                "{extension}/{outil} asks the user for something in a way Axolithe does not support yet. Tell the user."
            ),
            Erreur::Illisible(detail) => {
                format!("the extension \"{extension}\" answered in an unexpected form ({detail}).")
            }
            Erreur::OutilChange { parti: true } => format!("{extension}/{outil} no longer exists."),
            Erreur::OutilChange { parti: false } => format!(
                "{extension}/{outil} changed since you last saw it, and was not run. Call it with tool alone to read it again."
            ),
            Erreur::Interrompu => "The user stopped this request.".into(),
        };
        if self.a_pu_agir() && *self != Erreur::Interrompu {
            return format!("{dit} Whether it was done is unknown: check before you call it again.");
        }
        dit
    }

    /// Le mot que la page lit.
    pub fn code(&self) -> &'static str {
        match self {
            Erreur::ProgrammeAbsent { .. } => "programme-absent",
            Erreur::PasLance(_) => "pas-lancee",
            Erreur::ValeurManque(_) => "valeur-manque",
            Erreur::Muette(_) => "muette",
            Erreur::Arretee { .. } => "arretee",
            Erreur::Delai(_) => "delai",
            Erreur::TropGros => "trop-gros",
            Erreur::Acces(_) => "acces",
            Erreur::Statut(_) => "statut",
            Erreur::Reseau { .. } => "reseau",
            Erreur::Version(_) => "version",
            Erreur::Protocole { .. } => "protocole",
            Erreur::Saisie => "saisie",
            Erreur::Illisible(_) => "illisible",
            Erreur::OutilChange { .. } => "outil-change",
            Erreur::Interrompu => "interrompu",
        }
    }

    /// La même, survenue à l'ouverture : rien n'était demandé à l'extension que de se présenter.
    pub(crate) fn avant_tout_appel(self) -> Self {
        if let Erreur::Delai(delai) = self {
            return Erreur::Muette(delai);
        }
        let mut erreur = self;
        if let Erreur::Arretee { partie, .. } | Erreur::Reseau { partie, .. } = &mut erreur {
            *partie = false;
        }
        erreur
    }

    /// La même, chacun de ses textes sans rien de caché, ses clés masquées, puis coupé : dans cet ordre, une clé à l'endroit de la
    /// coupure n'y laisse pas son début.
    pub(crate) fn nettoyee(self, secrets: &Secrets) -> Self {
        let faire = |texte: &str| visible(&secrets.masquer(&sans_invisible(texte)), DETAIL_MAX);
        match self {
            Erreur::Version(siennes) => {
                Erreur::Version(siennes.iter().take(VERSIONS_MAX).map(|une| faire(une)).collect())
            }
            Erreur::PasLance(detail) => Erreur::PasLance(faire(&detail)),
            Erreur::Reseau { detail, partie } => Erreur::Reseau {
                detail: faire(&detail),
                partie,
            },
            Erreur::Protocole { code, message, partie } => Erreur::Protocole {
                code,
                message: faire(&message),
                partie,
            },
            Erreur::Illisible(detail) => Erreur::Illisible(faire(&detail)),
            autre @ (Erreur::ProgrammeAbsent { .. }
            | Erreur::ValeurManque(_)
            | Erreur::Muette(_)
            | Erreur::Arretee { .. }
            | Erreur::Delai(_)
            | Erreur::TropGros
            | Erreur::Acces(_)
            | Erreur::Statut(_)
            | Erreur::Saisie
            | Erreur::OutilChange { .. }
            | Erreur::Interrompu) => autre,
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn le_modele_lit_s_il_peut_recommencer() {
        let dit = |erreur: Erreur| erreur.pour_le_modele("agenda", "create_event");
        assert_eq!(
            dit(Erreur::ProgrammeAbsent {
                programme: "npx".into(),
                avec: apporte_par("npx"),
            }),
            "the extension \"agenda\" cannot start: npx was not found on this computer (it comes with Node.js). Tell the user. Do not install it yourself."
        );
        let inconnu = "Whether it was done is unknown: check before you call it again.";
        for partie in [
            Erreur::Arretee {
                code: None,
                partie: true,
            },
            Erreur::Delai(Duration::from_secs(120)),
            Erreur::TropGros,
            Erreur::Protocole {
                code: -32603,
                message: "Internal error".into(),
                partie: true,
            },
        ] {
            assert!(dit(partie.clone()).ends_with(inconnu), "{partie:?}");
        }
        for jamais in [
            Erreur::Arretee {
                code: Some(1),
                partie: false,
            },
            Erreur::Acces(401),
            Erreur::Protocole {
                code: -32602,
                message: "Unknown tool".into(),
                partie: false,
            },
            Erreur::Reseau {
                detail: "refused".into(),
                partie: false,
            },
            Erreur::Interrompu,
        ] {
            assert!(!dit(jamais.clone()).contains(inconnu), "{jamais:?}");
        }
    }

    #[test]
    fn ce_qui_apporte_un_programme_se_reconnait_sous_ses_noms() {
        for nom in ["npx", "NPX.cmd", r"C:\Program Files\nodejs\npx.cmd", "/usr/bin/node"] {
            assert_eq!(apporte_par(nom), Some("Node.js"), "{nom}");
        }
        assert_eq!(apporte_par("mon-serveur"), None);
    }
}
