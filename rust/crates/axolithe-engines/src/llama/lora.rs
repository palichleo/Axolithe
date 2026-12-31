//! Les LoRA du modèle de chat ouvert (`axolithe_models::loras_llm` les vérifie) : ceux de ses réglages qui lui vont, chargés
//! ensemble, leur place comptée avec celle des tenseurs qu'ils corrigent, leurs forces posées par `POST /lora-adapters`.
//! Le reste du moteur n'en sait que l'empreinte : ce qu'il a lu avec eux ne vaut pas sans eux, ni à une autre force.
//!
//! Ce que llama.cpp b13712 en fait, et qui décide d'ici : `--lora-scaled` coupe sur « : » et refuse donc `C:\…`, d'où
//! `--lora` (une liste CSV) et les forces à part ; `POST /lora-adapters` coupe ceux qu'on ne nomme pas et vaut pour les
//! demandes suivantes, chaque place relisant alors tout ; un fichier de place (`/slots`) n'en dit rien, et une place qui
//! n'a encore rien fait efface à sa première demande ce qu'on vient d'y reprendre : chaque place fait donc un jeton dès
//! les forces posées. Ce qui devine les mots (MTP, DFLASH) tourne sans eux ; le modèle vérifie, la réponse reste la sienne.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use axolithe_core::{Code, Probleme};
use axolithe_models::gguf::Disposition;
use axolithe_models::loras_llm::{Ajouts, Base, Loras};
use serde_json::{Value, json};

use super::Moteur;
use crate::etat::EtatModele;

/// Les LoRA chargés avec le modèle, dans l'ordre de `--lora` : leur rang est leur numéro pour llama.cpp.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Charges(Vec<Charge>);

#[derive(Debug, Clone, PartialEq)]
struct Charge {
    chemin: String,
    fichier: Empreinte,
    ajouts: Ajouts,
    /// Celle du moment ; 0 : coupé, ou retiré des réglages sans que le modèle soit rouvert.
    force: f64,
}

/// Sa taille et sa date : remplacé au même endroit, ce n'est plus le même.
type Empreinte = (u64, Option<SystemTime>);

fn empreinte_du_fichier(chemin: &str) -> Option<Empreinte> {
    let infos = std::fs::metadata(chemin).ok()?;
    Some((infos.len(), infos.modified().ok()))
}

impl Charges {
    /// Ceux de `loras` qui vont à `modele`, coupés compris : les allumer ne rouvrira rien. Et pourquoi un autre, allumé,
    /// n'en est pas.
    pub(super) fn choisir(modele: &Path, loras: &Loras) -> (Charges, Option<String>) {
        if loras.0.is_empty() {
            return (Charges::default(), None);
        }
        let base = Base::lire(modele);
        let mut ecartes = Vec::new();
        let charges = loras.0.iter().filter_map(|lora| {
            let pris = match &base {
                Ok(base) => base.accepte(&PathBuf::from(&lora.path)),
                Err(probleme) => Err(probleme.clone()),
            };
            match pris {
                Ok(ajouts) => Some(Charge {
                    chemin: lora.path.clone(),
                    fichier: empreinte_du_fichier(&lora.path)?,
                    ajouts,
                    force: lora.force(),
                }),
                Err(raison) => {
                    if lora.on {
                        let dit = Probleme::new(Code::MoteurLoraEcarte).avec("raison", raison.texte());
                        ecartes.push(dit.texte());
                    }
                    None
                }
            }
        });
        let charges = Charges(charges.collect());
        let ecartes = (!ecartes.is_empty()).then(|| ecartes.join(" "));
        (charges, ecartes)
    }

    pub(super) fn arguments(&self) -> Vec<String> {
        if self.0.is_empty() {
            return Vec::new();
        }
        // Chaque chemin entre guillemets : une virgule n'y coupe pas la liste.
        let cites: Vec<String> = self
            .0
            .iter()
            .map(|charge| format!("\"{}\"", charge.chemin.replace('"', "\"\"")))
            .collect();
        vec!["--lora".into(), cites.join(",")]
    }

    /// Ce qu'ils prennent en plus du modèle, en octets.
    pub(super) fn octets(&self) -> f64 {
        let tous = self.0.iter().flat_map(|charge| charge.ajouts.values());
        tous.map(|octets| *octets as f64).sum()
    }

    /// Chacun va avec le tenseur qu'il corrige, sur sa carte ou en mémoire vive : le placement les compte avec lui.
    pub(super) fn peser(&self, disposition: &mut Disposition) {
        for (tenseur, octets) in self.0.iter().flat_map(|charge| &charge.ajouts) {
            if let Some(pese) = disposition.tenseurs.get_mut(tenseur) {
                *pese += octets;
            }
        }
    }

    /// Ce qui distingue ce que le modèle lit avec eux ; vide quand aucun ne sert, comme sans eux.
    pub(super) fn empreinte(&self) -> String {
        let servent: Vec<Value> = self
            .0
            .iter()
            .filter(|charge| charge.force != 0.0)
            .map(|charge| {
                let (taille, date) = charge.fichier;
                json!([charge.chemin, taille, format!("{date:?}"), charge.force])
            })
            .collect();
        if servent.is_empty() {
            String::new()
        } else {
            Value::from(servent).to_string()
        }
    }

    /// Aux forces de `loras`, sans rouvrir le modèle ; rien : l'un de ceux qui doivent servir n'est pas chargé.
    fn aux_forces(&self, loras: &Loras) -> Option<Charges> {
        let charge = |chemin: &str| self.0.iter().find(|charge| charge.chemin == chemin);
        let manque = loras.0.iter().filter(|lora| lora.force() != 0.0).any(|lora| {
            charge(&lora.path).is_none_or(|charge| empreinte_du_fichier(&lora.path) != Some(charge.fichier))
        });
        if manque {
            return None;
        }
        let mut suivantes = self.clone();
        for charge in &mut suivantes.0 {
            let regle = loras.0.iter().find(|lora| lora.path == charge.chemin);
            charge.force = regle.map_or(0.0, axolithe_models::loras_llm::Lora::force);
        }
        Some(suivantes)
    }

    fn corps(&self) -> Value {
        let forces = self.0.iter().enumerate();
        forces
            .map(|(id, charge)| json!({ "id": id, "scale": charge.force }))
            .collect()
    }
}

/// Ce que la pose des forces a donné.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Forces {
    Posees,
    /// Le moteur répond qu'il n'en veut pas.
    Refusees,
    /// Il n'est plus là : son suivi dira pourquoi.
    Parti,
}

impl Moteur {
    /// Choisit les LoRA de ce lancement ; rend ce qui est dit sous le modèle de ceux qui n'en sont pas.
    pub(super) async fn choisir_les_loras(&self, modele: PathBuf, loras: Loras) -> Result<Option<String>, Probleme> {
        let (charges, ecartes) = tokio::task::spawn_blocking(move || Charges::choisir(&modele, &loras))
            .await
            .map_err(Probleme::interne)?;
        self.verrou().loras = charges;
        Ok(ecartes)
    }

    /// Pose les forces du moment sur le modèle qui vient de répondre présent, puis fait faire un jeton à chaque place.
    pub(super) async fn poser_les_loras(&self) -> Forces {
        let (charges, places) = {
            let interieur = self.verrou();
            (interieur.loras.clone(), interieur.places)
        };
        if charges.0.is_empty() {
            return Forces::Posees;
        }
        let Some(porte) = self.porte() else {
            return Forces::Parti;
        };
        match porte.poster("/lora-adapters", &charges.corps()).send().await {
            Ok(reponse) if reponse.status().is_success() => {}
            Ok(_) => return Forces::Refusees,
            Err(_) => return Forces::Parti,
        }
        for place in 0..places {
            // Sans ce jeton, ce qu'on y reprendrait serait relu : plus lent, rien de faux.
            porte.ranger(place).await;
        }
        Forces::Posees
    }

    /// Les LoRA des réglages ont changé, aucune réponse en cours : le modèle ouvert les prend pour la suivante. Faux : il
    /// faut le rouvrir (un fichier qu'il n'a pas chargé, ou un moteur qui refuse).
    pub async fn regler_les_loras(&self, loras: &Loras) -> bool {
        let (etat, avant) = {
            let interieur = self.verrou();
            (interieur.etat, interieur.loras.clone())
        };
        match etat {
            EtatModele::Stopped | EtatModele::Error => return true,
            EtatModele::Loading | EtatModele::Stopping => return false,
            EtatModele::Ready => {}
        }
        let Some(suivants) = avant.aux_forces(loras) else {
            return false;
        };
        if suivants == avant {
            return true;
        }
        self.verrou().loras = suivants;
        if self.poser_les_loras().await != Forces::Posees {
            return false;
        }
        // Ce qui a été gardé sur le disque avec les forces d'avant ne vaut plus.
        self.oublier_la_reprise();
        if let Some(debuts) = &self.debuts {
            debuts.ouvrir(self.ouvert_courant().map(|ouvert| ouvert.modele));
        }
        true
    }
}

#[cfg(test)]
mod essais {
    use axolithe_models::loras_llm::{Force, Lora};

    use super::*;

    fn charge(chemin: &Path, force: f64) -> Charge {
        std::fs::write(chemin, "lora").unwrap();
        let chemin = chemin.to_string_lossy().into_owned();
        Charge {
            fichier: empreinte_du_fichier(&chemin).unwrap(),
            chemin,
            ajouts: Ajouts::from([("blk.0.attn_q.weight".to_string(), 100)]),
            force,
        }
    }

    fn ligne(chemin: &str, parts: u16, on: bool) -> Lora {
        Lora {
            path: chemin.to_string(),
            strength: Force::choisi(parts),
            on,
        }
    }

    #[test]
    fn la_liste_passe_virgules_deux_points_et_guillemets() {
        let dossier = tempfile::tempdir().unwrap();
        let un = charge(&dossier.path().join("un, deux.gguf"), 1.0);
        let mut autre = un.clone();
        autre.chemin = "C:\\m\\dit \"a\".gguf".into();
        let attendu = format!("\"{}\",\"C:\\m\\dit \"\"a\"\".gguf\"", un.chemin);
        assert_eq!(Charges(vec![un, autre]).arguments(), ["--lora".to_string(), attendu]);
        assert!(Charges::default().arguments().is_empty());
    }

    #[test]
    fn leur_poids_va_au_tenseur_qu_ils_corrigent() {
        let dossier = tempfile::tempdir().unwrap();
        let un = charge(&dossier.path().join("a.gguf"), 1.0);
        let mut disposition = Disposition {
            architecture: String::new(),
            metadonnees: Default::default(),
            tenseurs: [("blk.0.attn_q.weight".to_string(), 1_000)].into(),
            taille: 1_000,
            fichiers: Vec::new(),
        };
        let deux = Charges(vec![un.clone(), un]);
        deux.peser(&mut disposition);
        assert_eq!(disposition.tenseurs["blk.0.attn_q.weight"], 1_200);
        assert_eq!(deux.octets(), 200.0);
    }

    #[test]
    fn les_forces_changent_sans_rouvrir_tant_que_rien_de_neuf_ne_doit_servir() {
        let dossier = tempfile::tempdir().unwrap();
        let (a, b) = (
            charge(&dossier.path().join("a.gguf"), 1.0),
            charge(&dossier.path().join("b.gguf"), 0.0),
        );
        let (ea, eb) = (a.chemin.clone(), b.chemin.clone());
        let avant = Charges(vec![a, b]);
        // Une autre force, celui qui était coupé allumé, puis le premier retiré : par leur numéro, sans rouvrir.
        let loras = Loras(vec![ligne(&ea, 50, true), ligne(&eb, 100, true)]);
        let suivants = avant.aux_forces(&loras).unwrap();
        assert_eq!(
            suivants.corps(),
            json!([{ "id": 0, "scale": 0.5 }, { "id": 1, "scale": 1.0 }])
        );
        assert_ne!(suivants.empreinte(), avant.empreinte());
        let seul = avant.aux_forces(&Loras(vec![ligne(&eb, 100, true)])).unwrap();
        assert_eq!(seul.corps()[0], json!({ "id": 0, "scale": 0.0 }));
        // Tout coupé : ce qu'il lit est ce qu'il lirait sans eux.
        let coupes = avant.aux_forces(&Loras(vec![ligne(&ea, 100, false)])).unwrap();
        assert_eq!(coupes.empreinte(), "");
        // Un fichier qu'il n'a pas, ou remplacé au même endroit, s'il doit servir : il faut rouvrir.
        let neuf = dossier.path().join("neuf.gguf").to_string_lossy().into_owned();
        assert_eq!(avant.aux_forces(&Loras(vec![ligne(&neuf, 100, true)])), None);
        assert!(avant.aux_forces(&Loras(vec![ligne(&neuf, 100, false)])).is_some());
        std::fs::write(&ea, "un autre").unwrap();
        assert_eq!(avant.aux_forces(&loras), None);
    }
}
