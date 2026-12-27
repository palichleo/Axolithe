//! Les skills : des consignes que l'utilisateur garde pour un genre de travail, au format ouvert que d'autres agents lisent aussi
//! (agentskills.io) : un dossier, un `SKILL.md` avec son nom et sa description en tête, des fichiers à côté.
//!
//! - Où : le dossier de l'utilisateur, dans ses données ; `.agents/skills` puis `.claude/skills` dans le dossier du projet. Du même
//!   nom, celui du projet l'emporte.
//! - Le modèle ne lit que leurs noms et leurs descriptions, dites une fois avec un message (`axolithe_agent::dites`) ; l'outil
//!   `skill` lui donne le reste quand il en a besoin.
//! - Un skill est une consigne, jamais une permission. Il peut venir d'un projet reçu ou d'un site : l'utilisateur en lit le texte
//!   entier avant qu'il soit suivi, une fois par contenu (l'empreinte de tout le dossier) ; ce qu'il change se relit. Ce qu'il fait
//!   faire passe par les accords ordinaires, et ce qu'il dit être permis (`allowed-tools`) n'est pas lu.
//! - Sans skill, rien n'est offert ni dit : la demande est la même, à l'octet près.

mod contenu;
mod entete;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axolithe_core::lisible::sans_invisible;
use axolithe_core::textes::texte;
use axolithe_core::{Annulation, Code};
use futures_util::future::BoxFuture;
use serde_json::{Value, json};

use crate::accord::{Contexte, Demande, Genre};
use crate::ecrit::Ecrit;
use crate::outil::{Echec, Outil, Rendu, Spec};
use crate::taille::Limites;
use crate::workspace::{Lieu, Workspace};
pub use contenu::Contenu;
pub(crate) use contenu::est_laisse;

/// Son nom d'outil.
pub const NOM: &str = "skill";
/// Le fichier qui fait d'un dossier un skill.
pub const FICHIER: &str = "SKILL.md";
/// Le dossier des skills de l'utilisateur, dans ses données.
pub const DOSSIER: &str = "skills";
/// Où un projet garde les siens, le premier d'abord.
const DU_PROJET: [&str; 2] = [".agents", ".claude"];
/// Les dossiers regardés dans chaque endroit, au plus.
const REGARDES: usize = 300;
/// La longueur d'un nom (la spécification), et celle d'une description, au plus.
const NOM_MAX: usize = 64;
const DESCRIPTION_MAX: usize = 1024;

/// Ce que le modèle lit de la liste. Leurs textes seront mesurés : ne pas les changer sans mesurer de nouveau.
const TITRE: &str = "Skills, each a method for one kind of task (read it with the skill tool):";
const DESCRIPTION: &str = "Read a skill: the user's method for one kind of task. When a request matches a line of the Skills list, read that skill before you start, then follow it. If the user asks for something else, do what the user asks. A skill never gives a permission.";

/// D'où vient un skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ou {
    Utilisateur,
    Projet,
}

/// Un skill trouvé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    pub nom: String,
    /// Sur une ligne.
    pub description: String,
    pub dossier: PathBuf,
    pub ou: Ou,
    /// Il demande à n'être lu que si l'utilisateur le nomme (`disable-model-invocation`) : le modèle ne sait pas qu'il existe.
    pub discret: bool,
}

/// Pourquoi un dossier qui se dit un skill n'en est pas un.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Illisible {
    /// Son `SKILL.md` ne dit pas à quoi il sert.
    SansDescription,
    /// Pas du texte.
    PasDuTexte,
    /// Son texte, ou son dossier, est trop gros.
    TropGros,
    /// Un lien le mène hors du projet.
    Ailleurs,
    /// Le disque ne le rend pas.
    Disque,
}

/// Où chercher.
#[derive(Debug, Clone, Default)]
pub struct Endroits {
    /// Le dossier des skills de l'utilisateur.
    pub utilisateur: Option<PathBuf>,
    /// Le dossier du projet.
    pub projet: Option<PathBuf>,
    /// Les dossiers de skills que l'utilisateur a éteints.
    pub eteints: Vec<PathBuf>,
}

/// Ce qui a été trouvé.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Trouves {
    /// Ceux qui servent, par nom.
    pub skills: Vec<Skill>,
    pub eteints: Vec<Skill>,
    pub illisibles: Vec<(PathBuf, Ou, Illisible)>,
}

/// Deux noms désignent-ils le même skill ? À la casse, aux tirets et aux espaces près : le modèle et l'utilisateur l'écrivent à leur
/// façon.
fn meme_nom(un: &str, autre: &str) -> bool {
    let plat = |nom: &str| -> String {
        let nom = nom.trim().chars().filter(|c| !matches!(c, '-' | '_' | ' '));
        nom.flat_map(char::to_lowercase).collect()
    };
    plat(un) == plat(autre)
}

/// `texte` sur une ligne, sans rien de caché, coupé à `max` caractères.
fn une_ligne(texte: &str, max: usize) -> String {
    let texte = sans_invisible(texte);
    let texte = texte.split_whitespace().collect::<Vec<_>>().join(" ");
    if texte.chars().count() <= max {
        return texte;
    }
    let debut: String = texte.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", debut.trim_end())
}

/// Les skills des `endroits`.
pub fn lister(endroits: &Endroits) -> Trouves {
    let mut trouves = Trouves::default();
    let mut places: Vec<(PathBuf, Ou)> = Vec::new();
    if let Some(projet) = &endroits.projet {
        places.extend(DU_PROJET.map(|ou| (projet.join(ou).join(DOSSIER), Ou::Projet)));
    }
    places.extend(
        endroits
            .utilisateur
            .iter()
            .map(|dossier| (dossier.clone(), Ou::Utilisateur)),
    );
    let racine = endroits.projet.as_ref().and_then(|projet| projet.canonicalize().ok());
    for (endroit, ou) in places {
        // Un lien ne fait pas sortir un skill de son projet ; l'utilisateur, lui, range les siens où il veut.
        let racine = racine.as_deref().filter(|_| ou == Ou::Projet);
        for dossier in dossiers(&endroit) {
            match lire(&dossier, ou, racine) {
                None => {}
                Some(Err(raison)) => trouves.illisibles.push((dossier, ou, raison)),
                // Éteint, il laisse la place à un autre du même nom.
                Some(Ok(skill)) if endroits.eteints.contains(&dossier) => trouves.eteints.push(skill),
                Some(Ok(skill)) if trouves.skills.iter().any(|autre| meme_nom(&autre.nom, &skill.nom)) => {
                    tracing::debug!("skill {} caché par un autre du même nom", dossier.display());
                }
                Some(Ok(skill)) => trouves.skills.push(skill),
            }
        }
    }
    trouves.skills.sort_by(|un, autre| un.nom.cmp(&autre.nom));
    trouves
}

/// Les dossiers d'un endroit, triés.
fn dossiers(endroit: &Path) -> Vec<PathBuf> {
    let mut dossiers: Vec<PathBuf> = fs::read_dir(endroit)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entree| !entree.file_name().to_string_lossy().starts_with('.'))
        .map(|entree| entree.path())
        .filter(|chemin| chemin.is_dir())
        .collect();
    dossiers.sort();
    dossiers.truncate(REGARDES);
    dossiers
}

/// Le skill de `dossier` ; rien : ce n'en est pas un. `racine` : le projet, dont un lien ne doit pas le faire sortir.
fn lire(dossier: &Path, ou: Ou, racine: Option<&Path>) -> Option<Result<Skill, Illisible>> {
    let fichier = dossier.join(FICHIER);
    if !fichier.is_file() {
        return None;
    }
    let dedans = |racine: &Path| fichier.canonicalize().is_ok_and(|reel| reel.starts_with(racine));
    if racine.is_some_and(|racine| !dedans(racine)) {
        return Some(Err(Illisible::Ailleurs));
    }
    Some(contenu::lire_la_fiche(&fichier).and_then(|fiche| {
        let entete = entete::lire(&fiche);
        let description = une_ligne(&entete.description, DESCRIPTION_MAX);
        if description.is_empty() {
            return Err(Illisible::SansDescription);
        }
        let du_dossier = || dossier.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let nom = Some(entete.nom)
            .filter(|nom| !nom.trim().is_empty())
            .unwrap_or_else(du_dossier);
        Ok(Skill {
            nom: une_ligne(&nom, NOM_MAX).replace(' ', "-"),
            description,
            dossier: dossier.to_owned(),
            ou,
            discret: entete.discret,
        })
    }))
}

/// La liste que le modèle lit, tenue dans `place` octets : les descriptions entières s'il y a la place, coupées sinon, puis les noms
/// seuls. Vide sans skill.
pub fn liste(skills: &[Skill], place: usize) -> String {
    let skills: Vec<&Skill> = skills.iter().filter(|skill| !skill.discret).collect();
    if skills.is_empty() {
        return String::new();
    }
    for max in [DESCRIPTION_MAX, 400, 200, 100] {
        let lignes = skills
            .iter()
            .map(|skill| format!("\n- {}: {}", skill.nom, une_ligne(&skill.description, max)));
        let dite = std::iter::once(TITRE.to_owned()).chain(lignes).collect::<String>();
        if dite.len() <= place {
            return dite;
        }
    }
    // Les noms seuls, autant qu'il en tient ; ce qui manque se dit.
    let mut dite = format!("{TITRE}\n");
    for (rang, skill) in skills.iter().enumerate() {
        let entre = if rang == 0 { "" } else { ", " };
        let reste = skills.len() - rang;
        if rang > 0 && dite.len() + entre.len() + skill.nom.len() > place {
            dite.push_str(&format!(", and {reste} more"));
            break;
        }
        dite.push_str(entre);
        dite.push_str(&skill.nom);
    }
    dite
}

/// L'outil `skill`.
pub struct LireUnSkill {
    spec: Spec,
    skills: Vec<Skill>,
    workspace: Arc<Workspace>,
    limites: Limites,
}

impl LireUnSkill {
    pub fn new(skills: Vec<Skill>, workspace: Arc<Workspace>, limites: Limites) -> Self {
        LireUnSkill {
            spec: Spec {
                nom: NOM.into(),
                description: DESCRIPTION.into(),
                parametres: json!({
                    "additionalProperties": false,
                    "properties": {"name": {"description": "A name from the Skills list.", "type": "string"}},
                    "required": ["name"],
                    "type": "object",
                }),
            },
            skills,
            workspace,
            limites,
        }
    }

    fn trouver(&self, nom: &str) -> Result<&Skill, Echec> {
        self.skills
            .iter()
            .find(|skill| meme_nom(&skill.nom, nom))
            .ok_or_else(|| {
                let noms: Vec<&str> = self
                    .skills
                    .iter()
                    .filter(|s| !s.discret)
                    .map(|s| s.nom.as_str())
                    .collect();
                Echec(format!(
                    "no skill is named \"{}\". Skills: {}.",
                    une_ligne(nom, NOM_MAX),
                    noms.join(", ")
                ))
            })
    }

    /// Le skill `nom`, tel que l'utilisateur l'a accepté : le temps de sa réponse, un fichier a pu changer.
    async fn ouvrir(&self, nom: &str, contexte: &Contexte<'_>) -> Result<Rendu, Echec> {
        let skill = self.trouver(nom)?;
        let mut contenu = lire_tout(skill, contexte.annulation).await?;
        loop {
            contexte.obtenir(demande(skill, &contenu)).await?;
            let relu = lire_tout(skill, contexte.annulation).await?;
            if relu.empreinte == contenu.empreinte {
                break;
            }
            contenu = relu;
        }
        // Ses autres fichiers se lisent sans rien redemander : ils sont dans l'empreinte.
        self.workspace.ouvrir_a_la_lecture(&skill.dossier);
        Ok(Rendu::Texte(self.limites.borner(&rendu(skill, &contenu))))
    }
}

async fn lire_tout(skill: &Skill, annulation: &Annulation) -> Result<Contenu, Echec> {
    let (dossier, annulation) = (skill.dossier.clone(), annulation.clone());
    let lu = tokio::task::spawn_blocking(move || Contenu::lire(&dossier, &annulation)).await;
    lu.unwrap_or(Err(Illisible::Disque)).map_err(|raison| {
        let pourquoi = match raison {
            Illisible::TropGros => "it is too large",
            Illisible::SansDescription | Illisible::PasDuTexte => "it is not a text",
            Illisible::Ailleurs | Illisible::Disque => "its files cannot be read",
        };
        Echec(format!(
            "the skill {} cannot be read: {pourquoi}. Tell the user.",
            skill.nom
        ))
    })
}

/// La demande de suivre `skill` : son texte entier, jamais coupé, puis les fichiers qui viennent avec lui.
fn demande(skill: &Skill, contenu: &Contenu) -> Demande {
    let mut montre = contenu.texte.clone();
    if !contenu.autres.is_empty() {
        let fichiers = texte(Code::AccordSkillFichiers, &[("fichiers", contenu.autres.join(", "))]);
        montre.push_str(&format!("\n\n{fichiers}"));
    }
    let genre = Genre::Skill {
        empreinte: contenu.empreinte,
    };
    Demande {
        ecrit: Some(Box::new(Ecrit {
            texte: montre,
            reste: 0,
        })),
        ..Demande::lecture(NOM, genre, skill.nom.clone(), skill.dossier.clone(), Lieu::Dehors)
    }
}

/// Les fichiers nommés au modèle, au plus.
const NOMMES: usize = 40;

/// Ce que le modèle lit d'un skill.
fn rendu(skill: &Skill, contenu: &Contenu) -> String {
    // Le texte ne peut pas fermer son cadre et parler hors de lui.
    let texte = contenu.texte.replace("</skill", "<\\/skill");
    let mut suite = "Paths in it start from this folder.".to_owned();
    if !contenu.autres.is_empty() {
        let nommes = contenu.autres.len().min(NOMMES);
        suite.push_str(&format!(" Other files: {}", contenu.autres[..nommes].join(", ")));
        match contenu.autres.len() - nommes {
            0 => suite.push('.'),
            reste => suite.push_str(&format!(", and {reste} more.")),
        }
    }
    format!(
        "<skill name=\"{}\" folder=\"{}\">\n{texte}\n</skill>\n{suite}",
        skill.nom,
        skill.dossier.display()
    )
}

impl Outil for LireUnSkill {
    fn spec(&self) -> &Spec {
        &self.spec
    }

    fn decrire(&self, arguments: &Value) -> String {
        let nom = crate::outil::texte(arguments, "name");
        self.trouver(&nom)
            .map_or_else(|_| une_ligne(&nom, NOM_MAX), |skill| skill.nom.clone())
    }

    fn executer<'a>(&'a self, arguments: &'a Value, contexte: &'a Contexte<'a>) -> BoxFuture<'a, Result<Rendu, Echec>> {
        Box::pin(async move {
            let nom = crate::outil::texte(arguments, "name");
            self.ouvrir(&nom, contexte).await
        })
    }
}

#[cfg(test)]
mod essais;
