//! Réparer une installation et la mettre à jour ; la désinstallation est à part (`desinstaller`).
//!
//! Réparer : chaque fichier de la version en place comparé au manifeste (taille, empreinte) ; ce qui manque ou a
//! changé est remis depuis le paquet de la même version ; le lanceur, l'installeur et le système sont reposés. Les
//! données ne sont pas touchées.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use axolithe_core::{Code, Probleme};
use serde::Serialize;

use crate::disposition::{self, Disposition, Installation};
use crate::installation::{self, Choix};
use crate::integration;
use crate::paquet::{self, Manifeste};
use crate::source::SourcePaquet;
use crate::verrou;

mod desinstaller;
pub(crate) use desinstaller::defaire_la_premiere;
pub use desinstaller::{AvantDesinstaller, Desinstallation, avant_desinstaller, desinstaller, desinstaller_en_disant};

#[derive(Debug, Clone, Serialize)]
pub struct Reparation {
    pub verifies: usize,
    /// Les fichiers remis.
    pub remis: Vec<String>,
}

/// Les fichiers abîmés de la version en place (rien à télécharger pour le savoir).
pub fn verifier(
    disposition: &Disposition,
    avancee: impl FnMut(u64, u64),
) -> Result<(String, Manifeste, BTreeSet<String>), Probleme> {
    let actuelle = disposition
        .actuelle()
        .ok_or_else(|| disposition::non_installe(&disposition.racine))?;
    let dossier = disposition.version(&actuelle.version);
    let manifeste: Manifeste = disposition::lire_json(&dossier.join(paquet::MANIFESTE))
        .ok_or_else(|| Probleme::new(Code::ReparationSansPaquet).avec("version", &actuelle.version))?;
    let abimes = paquet::fichiers_abimes(&dossier, &manifeste, avancee);
    Ok((actuelle.version, manifeste, abimes))
}

/// Répare avec `source`, le paquet de la même version (sinon refusé). Le manifeste du paquet fait foi (celui de la
/// version installée pourrait lui-même avoir été changé).
pub fn reparer(
    disposition: &Disposition,
    source: Option<&SourcePaquet>,
    mut avancee: impl FnMut(u64, u64),
) -> Result<Reparation, Probleme> {
    let _verrou = verrou::ecrire_dans(&disposition.racine, Duration::ZERO)?;
    let lu = verifier(disposition, &mut avancee);
    let version = disposition.actuelle().map(|a| a.version).unwrap_or_default();
    let dossier = disposition.version(&version);
    let mut paquet = match source.map(SourcePaquet::ouvrir).transpose()? {
        Some(paquet) if paquet.manifeste.version == version => Some(paquet),
        Some(_) | None => None,
    };
    let (verifies, sans_manifeste, abimes) = match (lu, &paquet) {
        (Ok((_, local, mut abimes)), paquet) => {
            if let Some(paquet) = paquet
                && paquet.manifeste != local
            {
                abimes.extend(paquet::fichiers_abimes(&dossier, &paquet.manifeste, |_, _| {}));
            }
            (local.fichiers.len(), false, abimes)
        }
        // Le manifeste lui-même a disparu : celui du paquet revient avec le reste.
        (Err(probleme), Some(paquet)) if probleme.code == Code::ReparationSansPaquet => (
            paquet.manifeste.fichiers.len(),
            true,
            paquet::fichiers_abimes(&dossier, &paquet.manifeste, |_, _| {}),
        ),
        (Err(probleme), _) => return Err(probleme),
    };
    let installation = disposition
        .installation()
        .ok_or_else(|| disposition::non_installe(&disposition.racine))?;
    if sans_manifeste || !abimes.is_empty() {
        let paquet = paquet
            .as_mut()
            .ok_or_else(|| Probleme::new(Code::ReparationSansPaquet).avec("version", &version))?;
        paquet.extraire(&dossier, &abimes, |fait, total, _| avancee(fait, total), &|| false)?;
    }
    installation::poser_outil(&dossier.join(disposition::outil_lanceur()), &disposition.lanceur())?;
    if dossier.join(disposition::outil_installeur()).is_file() {
        installation::poser_outil(
            &dossier.join(disposition::outil_installeur()),
            &disposition.installeur(),
        )?;
    }
    reposer_le_systeme(disposition, &installation, &version)?;
    Ok(Reparation {
        verifies,
        remis: abimes.into_iter().collect(),
    })
}

/// Les raccourcis, l'entrée du système, `dossiers.json` : reposés comme à l'installation (le Bureau s'il y était). Ceux
/// d'une version d'avant le changement de nom restent jusqu'au passage.
fn reposer_le_systeme(disposition: &Disposition, installation: &Installation, version: &str) -> Result<(), Probleme> {
    if integration::d_avant(&installation.integration) {
        return Ok(());
    }
    let emplacements = emplacements_de(installation);
    let mut integration = installation.integration.clone();
    integration::poser(
        &integration::APoser {
            emplacements: &emplacements,
            disposition,
            version,
            bureau: installation.integration.bureau.is_some(),
            taille: disposition.taille(),
        },
        &mut integration,
    )?;
    disposition.ecrire_installation(&Installation {
        integration,
        ..installation.clone()
    })
}

/// Les emplacements qu'une installation a pris : ceux qu'elle a notés, le reste du système (ou de la racine d'essai,
/// si sa configuration est à part).
pub fn emplacements_de(installation: &Installation) -> crate::emplacements::Emplacements {
    let integration = &installation.integration;
    let systeme = crate::emplacements::Emplacements::du_systeme();
    // Une installation d'essai : tout est dans sa racine, rien dans le système.
    let essai = installation
        .configuration
        .as_deref()
        .and_then(Path::parent)
        .map(crate::emplacements::Emplacements::rediriger);
    crate::emplacements::Emplacements {
        programme: installation.programme.clone(),
        donnees: installation.donnees.clone(),
        modeles: installation.modeles.clone(),
        configuration: integration
            .dossiers
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .or_else(|| installation.configuration.clone())
            .or_else(|| systeme.as_ref().map(|s| s.configuration.clone()))
            .unwrap_or_default(),
        configuration_redirigee: installation.configuration.is_some(),
        menu: integration
            .menu
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            // Un raccourci qui n'a pas pu se poser se repose à sa place.
            .or_else(|| essai.as_ref().or(systeme.as_ref()).and_then(|s| s.menu.clone())),
        bureau: integration
            .bureau
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .or_else(|| essai.as_ref().or(systeme.as_ref()).and_then(|s| s.bureau.clone())),
        icones: integration
            .icone
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf),
        registre: integration.registre.clone(),
        // Une installation d'essai a ses fichiers de passage dans sa racine, comme le reste.
        temporaire: installation
            .configuration
            .as_deref()
            .and_then(Path::parent)
            .map_or_else(std::env::temp_dir, |racine| racine.join("Temp")),
    }
}

/// Une mise à jour coupée au milieu (l'installeur fermé pendant « Mise à jour… ») : son journal
/// (`installation-en-cours.json`, écrit au début, retiré à la fin) dans une installation qui est là. L'installeur rouvert
/// ouvre alors sur l'installation existante, jamais sur une première installation. Rien pour une première installation
/// coupée : elle se reprend par « Installer ».
pub fn mise_a_jour_a_finir(disposition: &Disposition) -> Option<installation::Journal> {
    disposition.actuelle()?;
    disposition.installation()?;
    disposition::lire_json::<installation::Journal>(&disposition.racine.join(disposition::JOURNAL))
        .filter(|journal| journal.installation_existante)
}

/// Le paquet qui finit la mise à jour coupée `journal` : celui de sa version (l'installeur qui la faisait, relancé).
pub fn paquet_pour_finir(journal: &installation::Journal, locale: Option<SourcePaquet>) -> Option<SourcePaquet> {
    let locale = locale?;
    let manifeste = crate::source::manifeste(&locale).ok()?;
    (!journal.version.is_empty() && manifeste.version == journal.version).then_some(locale)
}

/// Une réinstallation : les choix d'une installation existante, pour la refaire par-dessus (réparer avec un
/// paquet plus récent).
pub fn choix_de(installation: &Installation) -> Choix {
    Choix {
        emplacements: emplacements_de(installation),
        bureau: installation.integration.bureau.is_some(),
        creation_possible: false,
        dictee: false,
        blocs: Vec::new(),
        moteurs: false,
        ancien: None,
        canal: installation.canal.clone(),
    }
}

/// Le suivi d'une mise à jour faite d'un paquet déjà là : quelques secondes, une avancée à dire, rien à arrêter.
struct SuiviSimple<F>(F);

impl<F: Fn(u64, u64) + Send + Sync> installation::Suivi for SuiviSimple<F> {
    fn dire(&self, _: installation::Travail, etat: installation::EtatTravail) {
        if let installation::EtatTravail::EnCours { fait, total, .. } = etat {
            (self.0)(fait, total);
        }
    }
    fn arrete(&self) -> bool {
        false
    }
}

/// Pose la version de ce paquet par-dessus l'installation : ses dossiers, ses raccourcis et ses données gardés, la base
/// copiée d'abord (comme par une mise à jour lancée d'Axolithe). La version d'avant reste, pour y revenir ; celles
/// d'avant elle s'en vont. `avancee(octets écrits, total)`.
pub async fn mettre_a_jour(
    disposition: &Disposition,
    paquet: SourcePaquet,
    avancee: impl Fn(u64, u64) + Send + Sync,
) -> Result<String, Probleme> {
    let installation = disposition
        .installation()
        .ok_or_else(|| disposition::non_installe(&disposition.racine))?;
    let version = crate::source::manifeste(&paquet)?.version;
    crate::mise_a_jour::sauvegarder_la_base(&installation.donnees, &version, |_, _| {})?;
    let provenance = installation::Provenance::Locale(paquet);
    let (_, version) =
        installation::installer_le_programme(&choix_de(&installation), &provenance, &SuiviSimple(avancee)).await?;
    installation::effacer_anciennes_versions(disposition);
    crate::mise_a_jour::a_confirmer(disposition, &installation)?;
    Ok(version.to_string())
}

#[cfg(test)]
mod essais;
