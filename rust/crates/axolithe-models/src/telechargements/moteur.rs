//! Le moteur d'une installation neuve, préparé à la suite des fichiers du premier modèle.

use axolithe_core::{Code, Probleme};

use super::{EtapeMoteur, Travail};

impl Travail {
    /// Le moteur d'une installation neuve, une fois les fichiers là : préparé puis démarré. Raté, les fichiers restent,
    /// enregistrés, et sa raison est dite ; « Télécharger » propose alors le moteur seul.
    pub(super) async fn preparer_le_moteur(&self) -> Result<(), Probleme> {
        let Some(moteur) = &self.moteur else { return Ok(()) };
        if self.annulation.est_annulee() {
            return Err(Probleme::new(Code::OperationAnnulee));
        }
        self.dire(|etat| etat.engine = Some(EtapeMoteur::Preparing));
        if let Err(probleme) = moteur.preparer(self.annulation.clone()).await {
            if self.annulation.est_annulee() {
                return Err(probleme);
            }
            // (Ce qu'uv dit peut faire des pages : sa première ligne et sa dernière.)
            let texte = probleme.texte();
            let lignes: Vec<&str> = texte.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
            let raison = match lignes.as_slice() {
                [] => "raison inconnue".to_string(),
                [une] => (*une).to_string(),
                [premiere, .., derniere] => format!("{premiere} … {derniere}"),
            };
            return Err(Probleme::new(Code::TelechargementMoteurPasPrepare)
                .avec("raison", raison.chars().take(400).collect::<String>())
                .statut(502));
        }
        let octets = moteur.octets();
        self.dire(|etat| {
            etat.engine = Some(EtapeMoteur::Ready);
            etat.received = etat.total.min(etat.received + octets);
        });
        Ok(())
    }
}
