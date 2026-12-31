//! Les copies des conversations par le serveur lancé pour de vrai : ce qui s'efface en part sans qu'on le demande, et l'on revient à
//! l'une d'elles en relançant.

// Les aides ci-dessous sont des essais elles aussi : leurs `unwrap` font échouer l’essai qui les appelle.
#![cfg(test)]

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axolithe_core::chemins::Dossiers;
use axolithe_core::evenements::Recu;
use axolithe_core::file::{Acces, Demande, Genre, Lieu, Politique};
use axolithe_essais::{AU_PLUS, client::Client};
use axolithe_server::{ChoixCoffre, Lance, Options, ReglesControle, Relanceur, lancer};
use axolithe_store::copies::{self, Moyens};
use axolithe_store::instants::maintenant_ms;
use serde_json::{Value, json};

const UNE: &str = "11111111-2222-4333-8444-0000000000c1";
const DEUX: &str = "11111111-2222-4333-8444-0000000000c2";
const MOT: &str = "zyxoquarvimbelstrode";

fn recopier(de: &Path, vers: &Path) {
    std::fs::create_dir_all(vers).unwrap();
    for entree in std::fs::read_dir(de).unwrap().flatten() {
        let la = vers.join(entree.file_name());
        if entree.path().is_dir() {
            recopier(&entree.path(), &la);
        } else if entree.file_name() != "axolithe.verrou" {
            std::fs::copy(entree.path(), la).unwrap();
        }
    }
}

struct Banc {
    lance: Option<Lance>,
    donnees: axolithe_essais::Dossier,
    public: axolithe_essais::Dossier,
    relances: Arc<Mutex<usize>>,
}

impl Banc {
    async fn new() -> Banc {
        let (donnees, public) = (axolithe_essais::dossier().unwrap(), axolithe_essais::dossier().unwrap());
        std::fs::write(
            public.path().join("index.html"),
            "<!doctype html><title>Axolithe</title>",
        )
        .unwrap();
        let mut banc = Banc {
            lance: None,
            donnees,
            public,
            relances: Arc::default(),
        };
        banc.lancer().await;
        banc
    }

    /// Le serveur d'avant arrêté, le suivant sur les mêmes données. (Ailleurs : dans ce même programme, celui d'avant tient encore
    /// sa base, et Windows ne la laisserait pas changer de nom.)
    async fn lancer(&mut self) {
        self.arreter().await;
        let neuves = axolithe_essais::dossier().unwrap();
        recopier(self.donnees(), neuves.path());
        self.donnees = neuves;
        let notees = self.relances.clone();
        let relanceur = Relanceur::new(move |_| {
            *notees.lock().unwrap() += 1;
            Ok(())
        });
        let dossiers = Dossiers::depuis(self.donnees().to_path_buf(), None, self.public.path().to_path_buf());
        let controle = ReglesControle {
            relanceur,
            ..ReglesControle::default()
        };
        let options = Options {
            port: 0,
            dossiers,
            coffre: ChoixCoffre::Memoire,
            controle,
        };
        self.lance = Some(lancer(options).await.unwrap());
    }

    fn donnees(&self) -> &Path {
        self.donnees.path()
    }

    fn lance(&self) -> &Lance {
        self.lance.as_ref().unwrap()
    }

    async fn demander(&self, ligne: &str, corps: Value) -> (u16, Value) {
        let client = Client::nouveau(self.lance().adresse, &self.lance().etat.jeton);
        let corps = if corps.is_null() {
            String::new()
        } else {
            corps.to_string()
        };
        let reponse = client.demander(ligne, &corps).await.unwrap();
        (
            reponse.statut,
            serde_json::from_slice(&reponse.corps).unwrap_or(Value::Null),
        )
    }

    async fn ecrire(&self, id: &str, texte: &str) {
        let deja = self.demander(&format!("GET /api/history/{id}"), Value::Null).await.1;
        let corps = json!({"id": id, "revision": deja["revision"], "messages": [{"role": "user", "content": texte}]});
        assert_eq!(self.demander("POST /api/history/save", corps).await.0, 200);
    }

    /// Le soin des copies, comme au calme.
    fn soigner(&self) {
        let moyens = Moyens {
            continuer: &|| true,
            libre: &|_| None,
        };
        let base = self.donnees().join("axolithe.sqlite");
        copies::entretenir(self.donnees(), &base, &moyens, maintenant_ms()).unwrap();
    }

    async fn copies(&self) -> Value {
        self.demander("GET /api/copies", Value::Null).await.1
    }

    /// Ce que tient la copie `nom`, dépliée.
    fn tient(&self, nom: &str, mot: &str) -> bool {
        copies::preparer(self.donnees(), nom, maintenant_ms(), &|| true).unwrap();
        let depliee = self.donnees().join("sauvegardes/retour/axolithe.sqlite");
        let octets = std::fs::read(depliee).unwrap();
        copies::annuler(self.donnees());
        octets.windows(mot.len()).any(|bout| bout == mot.as_bytes())
    }

    async fn arreter(&mut self) {
        if let Some(lance) = self.lance.take() {
            lance.etat.arret.annuler();
            tokio::time::timeout(AU_PLUS, lance.fini).await.unwrap().unwrap();
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn supprimee_definitivement_une_conversation_part_aussi_des_copies_sans_rien_demander() {
    let mut banc = Banc::new().await;
    banc.ecrire(UNE, MOT).await;
    banc.ecrire(DEUX, "le jardin").await;
    banc.soigner();
    let nom = banc.copies().await["copies"][0]["name"].as_str().unwrap().to_owned();
    assert!(banc.tient(&nom, MOT));
    let id = json!({"id": UNE, "confirm": true});
    assert_eq!(banc.demander("POST /api/history/delete", id.clone()).await.0, 200);
    assert_eq!(banc.demander("POST /api/history/erase", id).await.0, 200);
    // Pas encore faite, la copie ne se propose pas ; faite, elle est là, sans elle.
    tokio::time::timeout(AU_PLUS, async {
        while banc.copies().await["copies"].as_array().is_none_or(Vec::is_empty) {
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    })
    .await
    .unwrap();
    assert!(!banc.tient(&nom, MOT));
    assert!(banc.tient(&nom, "le jardin"));
    banc.arreter().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn on_revient_a_une_copie_en_relancant_et_a_ce_qui_etait_la_de_meme() {
    let mut banc = Banc::new().await;
    banc.ecrire(UNE, "hier").await;
    banc.soigner();
    banc.ecrire(DEUX, "aujourd'hui").await;
    let vue = banc.copies().await;
    assert_eq!(
        (&vue["folder"], &vue["absent"], &vue["failed"]),
        (&Value::Null, &json!(false), &json!(false))
    );
    let nom = json!({"name": vue["copies"][0]["name"]});
    // Quelque chose tourne : rien ne se prépare.
    let place = Demande::new(Genre::Creation, &[(Lieu::Carte(0), Acces::Seul)], true);
    let creation = banc.lance().etat.file.prendre(place, Politique::SiLibre).await.unwrap();
    let (statut, dit) = banc.demander("POST /api/copies/revenir", nom.clone()).await;
    assert_eq!((statut, dit["code"].as_str()), (409, Some("relance-occupee")));
    drop(creation);
    assert_eq!(
        banc.demander("POST /api/copies/revenir", json!({"name": "autre"}))
            .await
            .0,
        404
    );
    assert!(!banc.donnees().join("sauvegardes/retour").exists());
    assert_eq!(*banc.relances.lock().unwrap(), 0);

    let (statut, dit) = banc.demander("POST /api/copies/revenir", nom).await;
    assert_eq!((statut, dit), (202, json!({"relaunching": true})));
    assert_eq!(*banc.relances.lock().unwrap(), 1);
    // Écrit entre la demande et la relance : gardé aussi.
    banc.ecrire(DEUX, "juste avant").await;
    banc.lancer().await;
    assert_eq!(
        banc.demander(&format!("GET /api/history/{UNE}"), Value::Null).await.0,
        200
    );
    assert_eq!(
        banc.demander(&format!("GET /api/history/{DEUX}"), Value::Null).await.0,
        404
    );
    banc.soigner();
    let vue = banc.copies().await;
    assert_eq!(vue["copies"][0]["return"], true, "{vue}");
    let nom = json!({"name": vue["copies"][0]["name"]});
    assert_eq!(banc.demander("POST /api/copies/revenir", nom).await.0, 202);
    banc.lancer().await;
    let (statut, lue) = banc.demander(&format!("GET /api/history/{DEUX}"), Value::Null).await;
    assert_eq!((statut, &lue["messages"][0]["content"]), (200, &json!("juste avant")));
    banc.arreter().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn le_dossier_des_copies_se_choisit_et_son_disque_debranche_se_dit() {
    let mut banc = Banc::new().await;
    let ailleurs = axolithe_essais::dossier().unwrap();
    let disque = ailleurs.path().join("E");
    let refuse = banc
        .demander("POST /api/copies/dossier", json!({"folder": disque}))
        .await;
    assert_eq!(
        (refuse.0, refuse.1["code"].as_str()),
        (400, Some("dossier-des-copies-refuse"))
    );
    std::fs::create_dir(&disque).unwrap();
    let (statut, vue) = banc
        .demander("POST /api/copies/dossier", json!({"folder": disque}))
        .await;
    assert_eq!(
        (statut, &vue["folder"], &vue["absent"]),
        (200, &json!(disque), &json!(false))
    );
    let mut fil = banc.lance().etat.fil.suivre(None);
    std::fs::remove_dir(&disque).unwrap();
    assert_eq!(banc.copies().await["absent"], true);
    let dit = tokio::time::timeout(AU_PLUS, async {
        loop {
            if let Recu::Evenement(evenement) = fil.prochain().await
                && evenement.genre.nom() == "copies"
            {
                return evenement.donnees.clone();
            }
        }
    });
    assert_eq!(dit.await.unwrap(), json!({"absent": true}));
    assert_eq!(
        banc.demander("POST /api/copies/dossier", json!({"folder": null}))
            .await
            .1["folder"],
        Value::Null
    );
    banc.arreter().await;
}
