//! Ce que l'utilisateur change pendant qu'un tour travaille : le dossier du projet, ou ce qu'un fournisseur fait sans demander
//! (`Boucle::revoir`). Le tour le prend à son geste suivant, et la question à l'écran est jugée de nouveau (`Conduite::reponse_a`) :
//! elle s'en va s'il n'y a plus rien à demander.
//!
//! Le dossier choisi est tout de suite celui où il travaille : ses outils et ses consignes sont repris, tels qu'un message neuf les
//! recevrait. L'appel dont la question attendait se refait depuis le début (il n'avait encore rien fait : un outil demande avant
//! d'agir), et ses chemins relatifs partent de ce dossier. Rien n'est accordé pour autant : ce qu'il demande est jugé comme le reste.
//!
//! Ce que cela coûte : le modèle relit la conversation une fois, à sa réponse suivante au lieu du message suivant. Ses consignes disent
//! le dossier, et elles sont au début.
//!
//! Le dossier choisi a pu disparaître aussi (`Conduite::attendre_le_dossier`) : le message attend, et rien n'est demandé au modèle.

use std::path::Path;

use serde_json::json;

use axolithe_core::Probleme;
use axolithe_store::etapes::Genre;
use axolithe_store::{dossiers, projets};

use super::{Arret, Boucle, Conduite};
use crate::accords::Choix;
use crate::tour::{Attente, EtatTour};

/// La demande telle que la page la lit (`kind`) : `{nom, chemin, encore}`.
pub(super) const GENRE: &str = "dossier";

/// `choisi`, s'il n'est plus là. (Le disque d'un serveur peut faire attendre sa réponse.)
async fn introuvable(choisi: Option<String>) -> Option<String> {
    let choisi = choisi?;
    let regard = tokio::task::spawn_blocking(move || (!Path::new(&choisi).is_dir()).then_some(choisi));
    regard.await.ok().flatten()
}

fn nom_de(chemin: &str) -> String {
    let nom = Path::new(chemin).file_name();
    nom.map_or_else(|| chemin.to_string(), |nom| nom.to_string_lossy().into_owned())
}

impl Boucle {
    /// L'utilisateur vient de choisir un dossier, dans `(projet, conversation)`, ou (rien) ce qu'un fournisseur fait sans demander.
    pub async fn revoir(&self, ou: Option<(&str, &str)>) {
        for vivant in self.vivants.lock().await.iter() {
            let concerne = match ou {
                None => true,
                Some((projets::INBOX, conversation)) => vivant.est_de(Some(conversation)),
                Some((projet, _)) => vivant.donnees().projet == projet,
            };
            if concerne {
                vivant.a_revoir.send_replace(());
            }
        }
    }
}

impl Conduite {
    /// Le dossier du projet ou, hors d'un projet, de la conversation, tel qu'il est choisi maintenant.
    pub(super) async fn dossier_choisi(&self) -> Result<Option<String>, Probleme> {
        let principale = self.famille.as_ref().map(|famille| &famille.parent);
        let conversation = principale.unwrap_or(&self.vivant.conversation).clone();
        let projet = self.projet.clone();
        let base = &self.services.base;
        base.faire(move |connexion| dossiers::choisi(connexion, &projet, &conversation))
            .await
    }

    /// Avant un geste : les outils du dossier que l'utilisateur vient de choisir, s'il l'a fait. Vrai : ils ont changé.
    pub(super) async fn suivre_le_dossier(&mut self) -> bool {
        if !self.a_revoir.has_changed().unwrap_or(false) {
            return false;
        }
        self.a_revoir.mark_unchanged();
        self.relire_le_dossier().await
    }

    /// Avant la première réponse du modèle, puis avant chacune : le dossier choisi est là. Renommé, supprimé, ou son disque
    /// débranché, le message attend que l'utilisateur en choisisse un autre, le remette en place (« Réessayer »), ou se passe de ses
    /// fichiers. Un sous-agent ne demande rien : ses outils rendent l'erreur, et la conversation qui l'a lancé demande ensuite.
    pub(super) async fn attendre_le_dossier(&mut self) -> Result<(), Arret> {
        let mut encore = false;
        while !self.sans_fichiers && self.famille.is_none() {
            let choisi = self.dossier_choisi().await.unwrap_or_default();
            let Some(perdu) = introuvable(choisi).await else {
                return Ok(());
            };
            // Des outils d'un autre dossier, ou aucun (l'Agent éteint) : celui-ci ne sert pas.
            match &self.agent {
                Some(boite) if boite.workspace.racine().is_none() => return Ok(()),
                Some(_) => {}
                None => {
                    self.lire_l_agent().await;
                    if self.agent.is_some() || !self.dossier_absent {
                        return Ok(());
                    }
                }
            }
            // Une suite que rien ne montre encore ne demande rien : personne ne verrait la question. Elle se fait sans fichiers.
            if self.vivant.cachee() || self.demander_un_dossier(&perdu, encore).await? == Choix::Refuser {
                self.se_passer_de_fichiers().await;
            } else {
                self.relire_le_dossier().await;
            }
            encore = true;
        }
        Ok(())
    }

    /// La question, montrée jusqu'à ce que l'utilisateur y réponde ou choisisse un autre dossier.
    async fn demander_un_dossier(&mut self, perdu: &str, encore: bool) -> Result<Choix, Arret> {
        let id = uuid::Uuid::new_v4().to_string();
        let demande = json!({ "kind": GENRE, "id": id, "nom": nom_de(perdu), "chemin": perdu, "encore": encore });
        self.vivant.etape_commence(Genre::Attend, "");
        self.changer(|d| {
            d.attente = Some(Attente::Accord {
                appel: String::new(),
                demande,
                reprise: None,
            });
        });
        self.ecrire(EtatTour::Attente, None, false).await?;
        let choix = self.reponse_a(&id, None, true).await;
        self.vivant.etape_finie(None);
        self.changer(|d| d.attente = None);
        let choix = choix.ok_or(Arret::Arrete)?;
        self.ecrire(EtatTour::Contexte, None, false).await?;
        Ok(choix)
    }

    /// La suite du message se fait sans les outils d'agent, jusqu'à ce qu'un autre dossier soit choisi.
    pub(super) async fn se_passer_de_fichiers(&mut self) {
        self.sans_fichiers = true;
        self.agent = None;
        self.lire_l_agent().await;
    }

    /// Les outils du dossier choisi, s'il n'est plus celui du tour. Illisible, ou disparu : ceux d'avant restent.
    pub(super) async fn relire_le_dossier(&mut self) -> bool {
        match self.dossier_choisi().await {
            Ok(choisi) if choisi == self.dossier => return false,
            Ok(_) => {}
            Err(probleme) => {
                tracing::warn!("Dossier du projet non relu : {probleme}");
                return false;
            }
        }
        // Ce qu'il a fait jusqu'ici dans les dossiers de travail d'Axolithe reçoit sa fiche : il n'y revient pas.
        self.ranger_les_dossiers();
        let avant = (self.agent.take(), self.dossier.take());
        self.sans_fichiers = false;
        self.lire_l_agent().await;
        if self.agent.is_none() && avant.0.is_some() {
            (self.agent, self.dossier) = avant;
            return false;
        }
        true
    }
}
