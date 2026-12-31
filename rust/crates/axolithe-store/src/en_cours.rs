//! Les créations envoyées au moteur et pas encore rangées (`creations_en_cours`) : écrites avant que le moteur ne
//! reçoive le travail, retirées avec la prise rangée (`prises::mettre_et_finir`) ou quand la création n'a rien fait.
//! Ici aussi ce qu'elles écrivent sur le disque ; la prise rangée (`rangement`) ; et, au lancement, les lignes qui restent
//! reprises (`reprise`), avec ou sans le Studio (rust/ARCHITECTURE.md § 11).

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};
use serde_json::{Map, Value};

use crate::Sql;
use crate::effacement::FIN_DU_GUIDE;
use crate::medias::{Source, fichier_genere};
use axolithe_core::Probleme;

mod rangement;
mod reprise;

pub use rangement::ranger;
pub use reprise::{Reprise, reprendre};

/// Une création en cours : ce qu'il faut pour ranger sa prise.
#[derive(Debug, Clone, PartialEq)]
pub struct EnCours {
    /// L'identifiant de la prise à venir.
    pub id: String,
    pub conversation: String,
    pub appel: Option<String>,
    /// Le nom du fichier que le moteur écrit, sans son extension.
    pub nom_de_sortie: String,
    /// `image`, `video`, `audio` ou `object`.
    pub media: String,
    /// La prise se range dans la base (l'historique gardé), sinon pour la session.
    pub ecrite: bool,
    pub commencee_le: String,
    /// La fiche de la prise, sans ses sorties.
    pub fiche: Map<String, Value>,
}

/// Garde une création en cours (la remplace si elle l'était déjà).
pub fn garder(connexion: &Connection, en_cours: &EnCours) -> Result<(), Probleme> {
    connexion
        .execute(
            "INSERT OR REPLACE INTO creations_en_cours \
             (id, conversation, appel, nom_de_sortie, media, ecrite, commencee_le, fiche) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                en_cours.id,
                en_cours.conversation,
                en_cours.appel,
                en_cours.nom_de_sortie,
                en_cours.media,
                en_cours.ecrite,
                en_cours.commencee_le,
                Value::Object(en_cours.fiche.clone()).to_string(),
            ],
        )
        .sql()?;
    Ok(())
}

/// La création n'a rien fait (arrêtée, échouée) : plus rien à reprendre.
pub fn retirer(connexion: &Connection, id: &str) -> Result<(), Probleme> {
    connexion
        .execute("DELETE FROM creations_en_cours WHERE id = ?1", params![id])
        .sql()?;
    Ok(())
}

/// Le nom des fichiers de chaque création en cours d'une conversation.
pub(crate) fn noms_de(connexion: &Connection, conversation: &str) -> Result<Vec<String>, Probleme> {
    let mut requete = connexion
        .prepare("SELECT nom_de_sortie FROM creations_en_cours WHERE conversation = ?1")
        .sql()?;
    let noms = requete.query_map(params![conversation], |ligne| ligne.get(0)).sql()?;
    noms.collect::<Result<Vec<_>, _>>().sql()
}

/// Toutes les créations en cours, la plus ancienne d'abord. Une fiche qui ne se lit pas est rendue vide : la reprise
/// la retire sans rien ranger.
pub fn toutes(connexion: &Connection) -> Result<Vec<EnCours>, Probleme> {
    let mut requete = connexion
        .prepare(
            "SELECT id, conversation, appel, nom_de_sortie, media, ecrite, commencee_le, fiche \
             FROM creations_en_cours ORDER BY commencee_le, id",
        )
        .sql()?;
    let lignes = requete
        .query_map([], |ligne| {
            let fiche: String = ligne.get(7)?;
            Ok(EnCours {
                id: ligne.get(0)?,
                conversation: ligne.get(1)?,
                appel: ligne.get(2)?,
                nom_de_sortie: ligne.get(3)?,
                media: ligne.get(4)?,
                ecrite: ligne.get(5)?,
                commencee_le: ligne.get(6)?,
                fiche: serde_json::from_str::<Value>(&fiche)
                    .ok()
                    .and_then(|valeur| valeur.as_object().cloned())
                    .unwrap_or_default(),
            })
        })
        .sql()?;
    lignes.collect::<Result<Vec<_>, _>>().sql()
}

/// Les fichiers qu'une création écrit avant de les mettre à leur place (runner/media.py, runner/video/).
const FINS_TEMPORAIRES: [&str; 7] = [
    ".tmp.mp4",
    ".tmp.wav",
    ".tmp.mux.mp4",
    ".mux.mp4",
    ".png.tmp",
    ".wav.tmp",
    ".glb.tmp",
];

/// Ce qui reste d'une création qui n'est pas allée au bout, sous son nom (`leftTemporaries`).
fn effacer_les_temporaires(sorties: &Path, nom: &str) {
    if nom.is_empty() || nom.contains(['/', '\\']) || nom.contains("..") {
        return;
    }
    for fin in FINS_TEMPORAIRES {
        let _ = fs::remove_file(sorties.join(format!("{nom}{fin}")));
    }
}

/// Le guide gardé avec un clip guidé, à côté de la fiche du moteur.
pub fn guide_garde(donnees: &Path, nom_de_sortie: &str) -> PathBuf {
    donnees
        .join("output-manifests")
        .join(format!("{nom_de_sortie}{FIN_DU_GUIDE}"))
}

/// La fiche que le moteur écrit d'une création, avec ses fichiers : ce qu'il aurait répondu (runner/media.py).
fn fiche_du_moteur(donnees: &Path, nom_de_sortie: &str) -> PathBuf {
    donnees.join("output-manifests").join(format!("{nom_de_sortie}.json"))
}

/// Efface ce qu'une création sans prise a laissé sous son nom : ses fichiers temporaires, son guide.
pub fn effacer_les_restes(sorties: &Path, donnees: &Path, nom: &str) {
    effacer_les_temporaires(sorties, nom);
    if !nom.is_empty() && !nom.contains(['/', '\\']) {
        let _ = fs::remove_file(guide_garde(donnees, nom));
    }
}

/// La fiche que le moteur a écrite pour cette création (`output-manifests/<nom>.json`), quand chacun de ses fichiers
/// est là, entier (à sa place, pas un `.tmp`, non vide) : ce qu'il aurait répondu. Sinon rien.
pub async fn reponse_ecrite(sorties: &Path, donnees: &Path, creation: &EnCours) -> Option<Value> {
    let nom = &creation.nom_de_sortie;
    if nom.is_empty() || nom.contains(['/', '\\']) || nom.contains("..") || creation.fiche.is_empty() {
        return None;
    }
    let fiche = fiche_du_moteur(donnees, nom);
    let sorties = sorties.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let reponse = axolithe_core::json::lire(&std::fs::read(fiche).ok()?).ok()?;
        let rendues = reponse.get("outputs").and_then(Value::as_array)?;
        let entieres = !rendues.is_empty()
            && rendues.iter().all(|sortie| {
                Source::depuis(sortie)
                    .and_then(|source| fichier_genere(&sorties, &source).ok())
                    .and_then(|(chemin, _)| std::fs::metadata(chemin).ok())
                    .is_some_and(|infos| infos.is_file() && infos.len() > 0)
            });
        entieres.then_some(reponse)
    })
    .await
    .ok()
    .flatten()
}

/// Une création coupée dont la conversation s'efface pour de bon : ce que le moteur dit avoir rendu, à effacer comme les
/// fichiers d'une prise (sa fiche part avec eux) ; ses restes partent ici, et sa fiche quand elle ne nomme rien.
pub(crate) fn effacer_la_coupee(sorties: &Path, donnees: &Path, nom: &str) -> Vec<Source> {
    if nom.is_empty() || nom.contains(['/', '\\']) || nom.contains("..") {
        return Vec::new();
    }
    let fiche = fiche_du_moteur(donnees, nom);
    let lue = fs::read(&fiche)
        .ok()
        .and_then(|octets| axolithe_core::json::lire(&octets).ok());
    let rendues: Vec<Source> = lue
        .as_ref()
        .and_then(|lue| lue.get("outputs"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Source::depuis)
        .collect();
    if rendues.is_empty() {
        let _ = fs::remove_file(fiche);
    }
    effacer_les_restes(sorties, donnees, nom);
    rendues
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::Base;

    #[test]
    fn une_creation_en_cours_se_garde_se_relit_et_se_retire() {
        let dossier = tempfile::tempdir().unwrap();
        let base = Base::ouvrir(&dossier.path().join("axolithe.sqlite")).unwrap();
        let connexion = base.tenir();
        let mut fiche = Map::new();
        fiche.insert("workflowName".into(), Value::from("Krea 2"));
        let en_cours = EnCours {
            id: "11111111-1111-4111-8111-111111111111".into(),
            conversation: "22222222-2222-4222-8222-222222222222".into(),
            appel: Some("call_1".into()),
            nom_de_sortie: "2026-12-15_10-00-00_krea-2_ab12".into(),
            media: "image".into(),
            ecrite: true,
            commencee_le: "2026-12-15T10:00:00.000Z".into(),
            fiche,
        };
        garder(&connexion, &en_cours).unwrap();
        assert_eq!(toutes(&connexion).unwrap(), vec![en_cours.clone()]);
        retirer(&connexion, &en_cours.id).unwrap();
        assert!(toutes(&connexion).unwrap().is_empty());
    }
}
