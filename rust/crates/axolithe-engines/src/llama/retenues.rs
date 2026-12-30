//! Ce que les moteurs ont déjà dit, gardé d'un lancement à l'autre (`moteur-reponses.json`, dans les données) : un modèle
//! ouvert une fois n'est plus essayé, sa mémoire n'est plus recomptée. Une réponse vaut pour un moteur et un modèle
//! reconnus à leur chemin, leur taille et leur date : en changer un la redemande. Les cartes, elles, sont regardées à
//! chaque lancement : une carte retirée se voit. Ce qu'un vrai lancement dément est oublié.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use axolithe_models::besoin::Mesure;
use futures_util::future::BoxFuture;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::choix::{AMesurer, Sondes};
use super::environnement::Variables;
use super::garde::Garde;
use super::sonde::{Aide, Ouverture};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Reponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    mesure: Option<Mesure>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    ouvert: bool,
    /// Il refuse ce modèle avec un contexte en 8 bits.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    seize: bool,
    /// Ce modèle écoute sa force de réflexion, avec le dernier moteur qui l'a ouvert.
    #[serde(skip_serializing_if = "Option::is_none")]
    ecoute: Option<bool>,
}

/// Des sondes qui se souviennent.
pub struct Retenues {
    sondes: Arc<dyn Sondes>,
    dites: Garde<Reponse>,
    /// Ce que cet ordinateur règle pour llama.cpp (`LLAMA_ARG_*`), trié.
    reglees: Vec<(String, String)>,
}

/// Un fichier, tel qu'il est maintenant ; rien : absent, et sa réponse ne se garde pas.
fn fichier(chemin: &Path) -> Option<Value> {
    let infos = std::fs::metadata(chemin).ok()?;
    let date = infos.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
    Some(json!([chemin.to_string_lossy(), infos.len(), date]))
}

fn cle_ouvert(moteur: &Path, modele: &Path) -> Option<String> {
    Some(json!([fichier(moteur)?, fichier(modele)?]).to_string())
}

fn cle_ecoute(modele: &Path) -> Option<String> {
    Some(json!(["ecoute", fichier(modele)?]).to_string())
}

fn cle_mesure(demande: &AMesurer<'_>) -> Option<String> {
    let mut dits = vec![
        fichier(demande.moteur)?,
        fichier(Path::new(demande.modele))?,
        json!(demande.contexte),
        json!(if demande.seize { "f16" } else { "q8_0" }),
        json!(demande.remplacement),
        json!(demande.cartes),
    ];
    // Ce qui a été compté à une place le reste, et de même comme llama.cpp calcule de lui-même.
    if demande.places > 1 {
        dits.push(json!(demande.places));
    }
    if demande.un_exemplaire {
        dits.push(json!("un exemplaire"));
    }
    Some(Value::from(dits).to_string())
}

impl Retenues {
    pub fn new(sondes: Arc<dyn Sondes>, fichier: Option<PathBuf>) -> Self {
        Retenues::avec(sondes, fichier, std::env::vars_os())
    }

    /// Le même, sur ces variables d'environnement.
    fn avec(
        sondes: Arc<dyn Sondes>,
        fichier: Option<PathBuf>,
        variables: impl IntoIterator<Item = (OsString, OsString)>,
    ) -> Self {
        let mut reglees: Vec<(String, String)> = variables
            .into_iter()
            .map(|(nom, valeur)| {
                let nom = nom.to_string_lossy().into_owned();
                // Sous Windows, le nom se lit sans tenir compte de la casse.
                let nom = if cfg!(windows) { nom.to_ascii_uppercase() } else { nom };
                (nom, valeur.to_string_lossy().into_owned())
            })
            .filter(|(nom, _)| nom.starts_with("LLAMA_ARG_"))
            .collect();
        reglees.sort();
        Retenues {
            sondes,
            dites: Garde::new(fichier),
            reglees,
        }
    }

    /// La clé d'un refus des 8 bits : un réglage de l'ordinateur peut le causer (`LLAMA_ARG_FLASH_ATTN=off`), il ne vaut
    /// donc que sous les mêmes. Sans aucun, la clé du modèle ouvert : les refus déjà retenus restent connus.
    fn cle_seize(&self, moteur: &Path, modele: &Path) -> Option<String> {
        let cle = cle_ouvert(moteur, modele)?;
        if self.reglees.is_empty() {
            return Some(cle);
        }
        Some(json!([cle, self.reglees]).to_string())
    }
}

impl Sondes for Retenues {
    fn ouvre<'a>(
        &'a self,
        moteur: &'a Path,
        modele: &'a Path,
        architecture: Option<&'a str>,
        variables: &'a Variables,
    ) -> BoxFuture<'a, Ouverture> {
        Box::pin(async move {
            let cle = cle_ouvert(moteur, modele);
            if cle.as_ref().is_some_and(|cle| self.dites.lire(cle).ouvert) {
                return Ouverture::Oui;
            }
            let dite = self.sondes.ouvre(moteur, modele, architecture, variables).await;
            if let Some(cle) = cle.filter(|_| dite == Ouverture::Oui) {
                self.dites.changer(&cle, |reponse| reponse.ouvert = true);
            }
            dite
        })
    }

    fn appareils<'a>(&'a self, moteur: &'a Path, variables: &'a Variables) -> BoxFuture<'a, Option<Vec<String>>> {
        self.sondes.appareils(moteur, variables)
    }

    fn aide<'a>(&'a self, moteur: &'a Path, variables: &'a Variables) -> BoxFuture<'a, Option<Arc<Aide>>> {
        self.sondes.aide(moteur, variables)
    }

    fn couches_sur_la_carte<'a>(
        &'a self,
        demande: &'a AMesurer<'a>,
        variables: &'a Variables,
    ) -> BoxFuture<'a, Option<i64>> {
        self.sondes.couches_sur_la_carte(demande, variables)
    }

    fn mesure<'a>(&'a self, demande: &'a AMesurer<'a>, variables: &'a Variables) -> BoxFuture<'a, Option<Mesure>> {
        Box::pin(async move {
            if let Some(connue) = self.mesure_connue(demande) {
                return Some(connue);
            }
            let dite = self.sondes.mesure(demande, variables).await;
            if let Some(cle) = cle_mesure(demande).filter(|_| dite.is_some()) {
                self.dites.changer(&cle, |reponse| reponse.mesure = dite);
            }
            dite
        })
    }

    fn mesure_connue(&self, demande: &AMesurer<'_>) -> Option<Mesure> {
        cle_mesure(demande).and_then(|cle| self.dites.lire(&cle).mesure)
    }

    fn refuse_les_8_bits(&self, moteur: &Path, modele: &Path) -> bool {
        self.cle_seize(moteur, modele)
            .is_some_and(|cle| self.dites.lire(&cle).seize)
    }

    fn retenir_le_refus(&self, moteur: &Path, modele: &Path) {
        if let Some(cle) = self.cle_seize(moteur, modele) {
            self.dites.changer(&cle, |reponse| reponse.seize = true);
        }
    }

    fn retenir_l_ecoute(&self, modele: &Path, ecoute: bool) {
        if let Some(cle) = cle_ecoute(modele) {
            self.dites.changer(&cle, |reponse| reponse.ecoute = Some(ecoute));
        }
    }

    fn ecoute_connue(&self, modele: &Path) -> Option<bool> {
        cle_ecoute(modele).and_then(|cle| self.dites.lire(&cle).ecoute)
    }

    fn oublier(&self, moteur: &Path, modele: &Path) {
        if let Some(cle) = cle_ouvert(moteur, modele) {
            self.dites.changer(&cle, |reponse| reponse.ouvert = false);
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Ce que les versions d'avant ont compté en 8 bits sert encore ; ce qu'elles ont compté en 16 n'est jamais pris pour.
    #[test]
    fn les_comptes_deja_gardes_se_relisent() {
        let dossier = tempfile::tempdir().unwrap();
        let (moteur, modele) = (dossier.path().join("llama-server"), dossier.path().join("m.gguf"));
        std::fs::write(&moteur, b"m").unwrap();
        std::fs::write(&modele, b"GGUF").unwrap();
        let (deux, chemin) = ([fichier(&moteur), fichier(&modele)], modele.to_string_lossy());
        let compte = |poids: u32| json!({ "vu": 1, "mesure": { "poids": poids, "contexte": 2, "calcul": 1 } });
        let gardes: serde_json::Map<String, Value> = [("f16", 16), ("q8_0", 8)]
            .into_iter()
            .map(|(genre, poids)| (json!([deux[0], deux[1], 8192, genre, "", 1]).to_string(), compte(poids)))
            .collect();
        let garde = dossier.path().join("moteur-reponses.json");
        std::fs::write(&garde, Value::from(gardes).to_string()).unwrap();
        let retenues = Retenues::new(Arc::new(super::super::choix::Systeme), Some(garde));
        for (seize, poids) in [(false, 8.0), (true, 16.0)] {
            let demande = AMesurer {
                moteur: &moteur,
                modele: &chemin,
                contexte: 8192,
                places: 1,
                seize,
                remplacement: "",
                table: false,
                cartes: 1,
                un_exemplaire: false,
            };
            assert_eq!(retenues.mesure_connue(&demande).map(|mesure| mesure.poids), Some(poids));
            let un_exemplaire = AMesurer {
                un_exemplaire: true,
                ..demande
            };
            assert_eq!(retenues.mesure_connue(&un_exemplaire), None);
        }
        assert!(!retenues.refuse_les_8_bits(&moteur, &modele));
    }

    /// `LLAMA_ARG_FLASH_ATTN=off` posé un jour sur l'ordinateur fait refuser les 8 bits : retiré, le refus ne vaut plus.
    #[test]
    fn un_refus_sous_un_reglage_de_l_ordinateur_ne_vaut_que_sous_lui() {
        let dossier = tempfile::tempdir().unwrap();
        let (moteur, modele) = (dossier.path().join("llama-server"), dossier.path().join("m.gguf"));
        std::fs::write(&moteur, b"m").unwrap();
        std::fs::write(&modele, b"GGUF").unwrap();
        let garde = dossier.path().join("moteur-reponses.json");
        let avec = |variables: &[(&str, &str)]| {
            let variables: Vec<(OsString, OsString)> = variables.iter().map(|(n, v)| (n.into(), v.into())).collect();
            Retenues::avec(Arc::new(super::super::choix::Systeme), Some(garde.clone()), variables)
        };
        let off = [("LLAMA_ARG_FLASH_ATTN", "off")];
        avec(&off).retenir_le_refus(&moteur, &modele);
        assert!(
            !avec(&[]).refuse_les_8_bits(&moteur, &modele),
            "retiré, les 8 bits se réessaient"
        );
        assert!(
            avec(&off).refuse_les_8_bits(&moteur, &modele),
            "remis, le refus est connu"
        );
        // Un refus sans réglage reste, même quand un réglage sans rapport avec le moteur change.
        avec(&[("PATH", "a")]).retenir_le_refus(&moteur, &modele);
        assert!(avec(&[("PATH", "b")]).refuse_les_8_bits(&moteur, &modele));
    }
}
