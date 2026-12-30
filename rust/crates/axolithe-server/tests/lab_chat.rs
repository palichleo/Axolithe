//! Le Lab pour un modèle de chat, par le vrai serveur : `llama-quantize` et `llama-fit-params` sont joués par ce programme
//! d'essais, copié sous leur nom (`axolithe_essais::faux_atelier`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "un programme d'essais (sans le harnais de Rust, cfg(test) n'y est pas posé)"
)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axolithe_core::chemins::Dossiers;
use axolithe_core::file::{Acces, Demande, Genre, Lieu, Place, Politique};
use axolithe_engines::llama::carte::EtatCarte;
use axolithe_essais::faux_atelier::{
    self, petit_devineur, petit_modele, petit_modele_en_huit, petite_vision, types_de,
};
use axolithe_essais::{AU_PLUS, Dossier, jouer_les_essais};
use axolithe_machine::cartes::CarteLue;
use axolithe_models::conversion::place_voulue;
use axolithe_models::lab::chat::disques::Disques;
use axolithe_server::{ChoixCoffre, Lance, Options, lancer};
use futures_util::FutureExt;
use futures_util::future::BoxFuture;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const GO: u64 = 1 << 30;
/// Ce qui n'est pas pour un modèle sur une petite carte où rien d'autre ne tourne, en Mio : la marge d'Axolithe, et ce que le moteur prend à
/// côté de lui.
const MARGE: u64 = 512 + 256;

type Futur = fn() -> BoxFuture<'static, ()>;

fn main() -> ExitCode {
    if faux_atelier::est_un_outil() {
        return faux_atelier::jouer().into();
    }
    let essais: Vec<(&'static str, Futur)> = vec![
        ("toutes_les_tailles_d_un_coup", || {
            toutes_les_tailles_d_un_coup().boxed()
        }),
        ("ce_qui_est_montre_est_ce_qui_est_ecrit", || {
            ce_qui_est_montre_est_ce_qui_est_ecrit().boxed()
        }),
        ("un_original_en_8_bits_se_reduit_encore", || {
            un_original_en_8_bits_se_reduit_encore().boxed()
        }),
        ("les_autres_programmes_ont_leur_place_et_la_version_la_garde", || {
            les_autres_programmes_ont_leur_place_et_la_version_la_garde().boxed()
        }),
        ("rien_ne_reste_d_une_conversion_ratee_ou_arretee", || {
            rien_ne_reste_d_une_conversion_ratee_ou_arretee().boxed()
        }),
        ("l_utiliser_marche_apres_avoir_supprime_l_original", || {
            l_utiliser_marche_apres_avoir_supprime_l_original().boxed()
        }),
        ("un_modele_livre_en_dossier_devient_un_gguf", || {
            un_modele_livre_en_dossier_devient_un_gguf().boxed()
        }),
        ("un_modele_en_un_seul_safetensors_garde_son_nom", || {
            un_modele_en_un_seul_safetensors_garde_son_nom().boxed()
        }),
        ("deux_originaux_du_meme_nom_ont_chacun_leurs_versions", || {
            deux_originaux_du_meme_nom_ont_chacun_leurs_versions().boxed()
        }),
        ("ce_qui_devine_a_sa_place_ou_la_rend", || {
            ce_qui_devine_a_sa_place_ou_la_rend().boxed()
        }),
        ("une_etude_incomplete_se_refait", || {
            une_etude_incomplete_se_refait().boxed()
        }),
        ("une_partie_d_un_autre_modele_n_est_pas_un_modele_de_chat", || {
            une_partie_d_un_autre_modele_n_est_pas_un_modele_de_chat().boxed()
        }),
        ("d_un_dossier_rien_ne_reste_quand_ca_rate", || {
            d_un_dossier_rien_ne_reste_quand_ca_rate().boxed()
        }),
        ("une_etude_dit_chaque_partie_et_change_le_partage", || {
            une_etude_dit_chaque_partie_et_change_le_partage().boxed()
        }),
        ("trop_gros_pour_sa_machine_il_s_etudie_quand_meme", || {
            trop_gros_pour_sa_machine_il_s_etudie_quand_meme().boxed()
        }),
        ("livre_en_dossier_il_s_etudie_aussi", || {
            livre_en_dossier_il_s_etudie_aussi().boxed()
        }),
        ("les_cartes_etudient_et_ecrivent_un_modele", || {
            les_cartes_etudient_et_ecrivent_un_modele().boxed()
        }),
        ("livre_en_dossier_les_cartes_l_ecrivent_d_un_trait", || {
            livre_en_dossier_les_cartes_l_ecrivent_d_un_trait().boxed()
        }),
        ("une_version_coupee_avec_axolithe_reprend_ou_elle_en_etait", || {
            une_version_coupee_avec_axolithe_reprend_ou_elle_en_etait().boxed()
        }),
        ("commencee_dans_son_dossier_une_version_reprend_aussi", || {
            commencee_dans_son_dossier_une_version_reprend_aussi().boxed()
        }),
        ("une_version_sans_la_recette_dit_pourquoi", || {
            une_version_sans_la_recette_dit_pourquoi().boxed()
        }),
        ("la_memoire_manque_une_fois_et_personne_n_a_rien_a_faire", || {
            la_memoire_manque_une_fois_et_personne_n_a_rien_a_faire().boxed()
        }),
        ("sans_la_place_d_etudier_par_les_cartes_ce_qui_manque_se_dit", || {
            sans_la_place_d_etudier_par_les_cartes_ce_qui_manque_se_dit().boxed()
        }),
        ("un_moteur_inconnu_se_dit_et_ne_s_essaie_qu_une_fois", || {
            un_moteur_inconnu_se_dit_et_ne_s_essaie_qu_une_fois().boxed()
        }),
        ("un_moteur_sans_cuda_se_dit_aussi", || {
            un_moteur_sans_cuda_se_dit_aussi().boxed()
        }),
        ("trop_gros_pour_les_cartes_l_outil_le_fait_et_la_page_le_dit", || {
            trop_gros_pour_les_cartes_l_outil_le_fait_et_la_page_le_dit().boxed()
        }),
        ("une_etude_qui_rate_s_arrete_le_dit_et_reprend", || {
            une_etude_qui_rate_s_arrete_le_dit_et_reprend().boxed()
        }),
        ("une_version_qui_rate_s_arrete_le_dit_et_reprend", || {
            une_version_qui_rate_s_arrete_le_dit_et_reprend().boxed()
        }),
        ("coupee_pendant_les_versions_entieres_une_etude_reprend", || {
            coupee_pendant_les_versions_entieres_une_etude_reprend().boxed()
        }),
        ("le_disque_des_donnees_presque_plein_l_etude_va_au_bout", || {
            le_disque_des_donnees_presque_plein_l_etude_va_au_bout().boxed()
        }),
        ("reprendre_une_etude_ne_demande_que_la_place_du_reste", || {
            reprendre_une_etude_ne_demande_que_la_place_du_reste().boxed()
        }),
        ("une_version_deja_fidele_n_apprend_que_si_on_le_demande", || {
            une_version_deja_fidele_n_apprend_que_si_on_le_demande().boxed()
        }),
        ("une_version_apprend_quand_on_le_redemande", || {
            une_version_apprend_quand_on_le_redemande().boxed()
        }),
        ("la_place_de_relire_se_demande_avant_de_commencer", || {
            la_place_de_relire_se_demande_avant_de_commencer().boxed()
        }),
        ("une_deuxieme_taille_attend_l_etude_d_un_autre_modele", || {
            une_deuxieme_taille_attend_l_etude_d_un_autre_modele().boxed()
        }),
        ("une_relecture_qui_rate_garde_l_etude", || {
            une_relecture_qui_rate_garde_l_etude().boxed()
        }),
        ("une_relecture_dit_ce_qu_elle_attend", || {
            une_relecture_dit_ce_qu_elle_attend().boxed()
        }),
        ("personne_n_efface_ce_dont_une_version_se_sert", || {
            personne_n_efface_ce_dont_une_version_se_sert().boxed()
        }),
        ("une_version_entiere_reste_quand_le_moteur_tombe_en_la_lisant", || {
            une_version_entiere_reste_quand_le_moteur_tombe_en_la_lisant().boxed()
        }),
        ("une_etude_arretee_ne_laisse_aucun_gros_fichier", || {
            une_etude_arretee_ne_laisse_aucun_gros_fichier().boxed()
        }),
        ("une_etude_arretee_ou_ratee_reprend_ou_elle_en_etait", || {
            une_etude_arretee_ou_ratee_reprend_ou_elle_en_etait().boxed()
        }),
        ("une_etude_attend_la_carte_et_la_rend", || {
            une_etude_attend_la_carte_et_la_rend().boxed()
        }),
        ("ce_qui_ne_se_peut_pas_dit_pourquoi", || {
            ce_qui_ne_se_peut_pas_dit_pourquoi().boxed()
        }),
    ];
    let essais = essais.into_iter().map(|(nom, essai)| {
        axolithe_essais::Essai::new(nom, move || {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(essai());
            Ok(())
        })
    });
    jouer_les_essais(essais.collect())
}

struct Reponse {
    statut: u16,
    corps: Value,
}

struct Essai {
    racine: Dossier,
    lance: Lance,
}

fn carte(octets: u64) -> CarteLue {
    CarteLue {
        id: "GPU-essai".into(),
        name: "Carte d'essai".into(),
        memory: octets as f64,
        compute_cap: Some(8.6),
    }
}

/// Cet ordinateur n'a que cette carte, et les autres programmes en tiennent tant.
fn poser_la_carte(lance: &Lance, lue: CarteLue, autres: u64) {
    let cartes = &lance.etat.moteurs.cartes;
    let (totale, prise) = (lue.memory, autres as f64);
    let memoire = EtatCarte {
        totale,
        libre: totale - prise,
        prise,
    };
    cartes.poser_une_memoire(&lue.id, memoire);
    cartes.poser_un_releve(vec![lue]);
}

/// Celle-ci ne sait pas étudier ni écrire un modèle elle-même.
fn ancienne(octets: u64) -> CarteLue {
    CarteLue {
        compute_cap: Some(6.1),
        ..carte(octets)
    }
}

/// Les disques d'un essai : celui des données et celui des modèles, ou un seul ; et ce qui reste sur chacun.
struct DisquesDits {
    donnees: PathBuf,
    aux_donnees: u64,
    aux_modeles: u64,
    un_seul: bool,
}

impl Disques for DisquesDits {
    fn libre(&self, dossier: &Path) -> std::io::Result<u64> {
        let aux_donnees = dossier.starts_with(&self.donnees);
        Ok(if aux_donnees {
            self.aux_donnees
        } else {
            self.aux_modeles
        })
    }

    fn le_meme(&self, un: &Path, autre: &Path) -> bool {
        self.un_seul || un.starts_with(&self.donnees) == autre.starts_with(&self.donnees)
    }

    fn fixes(&self) -> Vec<PathBuf> {
        Vec::new()
    }
}

impl Essai {
    /// Un serveur dont la première carte a 8 Go, et un llama.cpp d'Axolithe avec ses outils, réglé par `regle`. Tout s'y fait au processeur,
    /// par ces outils.
    async fn nouveau(regle: &Value) -> Essai {
        let essai = Essai::avec_la_fabrique(regle).await;
        essai.sans_la_fabrique();
        essai
    }

    fn sans_la_fabrique(&self) {
        poser_la_carte(&self.lance, ancienne(8 * GO), 0);
    }

    /// Ce qui reste au disque des données et à celui des modèles.
    fn disques(&self, aux_donnees: u64, aux_modeles: u64) {
        self.poser_des_disques(aux_donnees, aux_modeles, false);
    }

    /// Les deux sont le même, et voici ce qui y reste.
    fn un_seul_disque(&self, reste: u64) {
        self.poser_des_disques(reste, reste, true);
    }

    fn poser_des_disques(&self, aux_donnees: u64, aux_modeles: u64, un_seul: bool) {
        self.lance.etat.lab_chat.poser_des_disques(Arc::new(DisquesDits {
            donnees: self.racine.path().join("donnees"),
            aux_donnees,
            aux_modeles,
            un_seul,
        }));
    }

    /// Où est ce qu'entendent les matrices des modèles étudiés.
    fn entendus(&self) -> Vec<PathBuf> {
        let dit = |chemin: &PathBuf| fs::read(chemin).is_ok_and(|lu| lu == faux_atelier::ENTENDU.as_bytes());
        fichiers(self.racine.path()).into_iter().filter(dit).collect()
    }

    /// Rien n'a été demandé à l'outil du moteur, qui y passerait des heures : ni de lire nos textes, ni d'écrire une version.
    fn rien_au_processeur(&self) {
        let lectures = avec_ce_mot(&self.appels("llama-imatrix"), "-m");
        let ecritures = avec_ce_mot(&self.appels("llama-quantize"), "--tensor-type-file");
        assert!(
            lectures.is_empty() && ecritures.is_empty(),
            "{lectures:?} {ecritures:?}"
        );
    }

    /// Étudie ce modèle, jusqu'au bout.
    async fn etudier(&self, demande: &Value) {
        let lancee = self.poster("/api/lab/analysis", demande.clone()).await;
        assert_eq!(lancee.statut, 202, "{}", lancee.corps);
        let fin = self.etudie().await;
        assert_eq!((&fin["state"], &fin["error"]), (&json!("done"), &json!("")), "{fin}");
    }

    /// Écrit la version de cette taille ; elle a suivi la recette.
    async fn reduire(&self, demande: &Value) -> PathBuf {
        let lancee = self.poster("/api/lab/convert", demande.clone()).await;
        assert_eq!(lancee.statut, 202, "{}", lancee.corps);
        let version = self.faite().await;
        assert!(recette_de(&version).is_some(), "{}", version.display());
        version
    }

    /// Le même, dont la carte étudie et écrit elle-même.
    async fn avec_la_fabrique(regle: &Value) -> Essai {
        let racine = axolithe_essais::dossier().unwrap();
        let public = racine.path().join("public");
        fs::create_dir_all(&public).unwrap();
        let lance = Essai::lancer(&racine, public).await;
        let essai = Essai { racine, lance };
        let moteur = essai.moteur();
        fs::create_dir_all(&moteur).unwrap();
        for outil in ["llama-server"].into_iter().chain(faux_atelier::OUTILS) {
            let nom = format!("{outil}{}", std::env::consts::EXE_SUFFIX);
            fs::copy(std::env::current_exe().unwrap(), moteur.join(nom)).unwrap();
        }
        essai.regler(regle);
        essai.avec_python().await;
        essai
    }

    /// Axolithe fermé puis rouvert, sur les mêmes données.
    async fn rouvrir(self) -> Essai {
        let essai = self.rouvrir_avec_la_fabrique().await;
        essai.sans_la_fabrique();
        essai
    }

    async fn rouvrir_avec_la_fabrique(self) -> Essai {
        let Essai { racine, lance } = self;
        lance.etat.arret.annuler();
        lance.fini.await.unwrap();
        drop(lance.verrou);
        let lance = Essai::lancer(&racine, racine.path().join("public")).await;
        let essai = Essai { racine, lance };
        essai.avec_python().await;
        essai
    }

    async fn avec_python(&self) {
        let python = self.moteur().join(format!("python{}", std::env::consts::EXE_SUFFIX));
        let mut reglages = self.lance.etat.moteur_python.reglages_actuels();
        reglages.python = Some(python);
        self.lance.etat.moteur_python.regler(reglages).await;
    }

    async fn lancer(racine: &Dossier, public: PathBuf) -> Lance {
        fs::write(public.join("index.html"), "<!doctype html><title>Axolithe</title>").unwrap();
        for dossier in ["families", "workflows"] {
            fs::create_dir_all(racine.path().join("runner").join(dossier)).unwrap();
        }
        let lance = lancer(Options {
            port: 0,
            dossiers: Dossiers::depuis(racine.path().join("donnees"), None, public),
            coffre: ChoixCoffre::Memoire,
            controle: Default::default(),
        })
        .await
        .unwrap();
        poser_la_carte(&lance, carte(8 * GO), 0);
        lance
    }

    fn moteur(&self) -> PathBuf {
        let builds = self.racine.path().join("donnees").join("engines").join("llama.cpp");
        builds.join("b13712-cpu")
    }

    fn regler(&self, regle: &Value) {
        fs::write(self.moteur().join("faux.json"), regle.to_string()).unwrap();
    }

    /// Les appels à cet outil.
    fn appels(&self, outil: &str) -> Vec<Value> {
        let lus = fs::read_to_string(self.moteur().join("appels.jsonl")).unwrap_or_default();
        let lus = lus.lines().map(|ligne| serde_json::from_str::<Value>(ligne).unwrap());
        // (Le serveur lance aussi son moteur de création avec ce Python.)
        let siens = [json!("runner.to_gguf"), json!("runner.factory")];
        let sien = |appel: &Value| outil != "python" || siens.contains(&appel["args"][2]);
        lus.filter(|appel| appel["outil"] == outil && sien(appel)).collect()
    }

    /// Un original dans un dossier choisi par l'utilisateur, avec un accent.
    fn original(&self, nom: &str) -> PathBuf {
        let dossier = self.racine.path().join("Modèles à moi");
        fs::create_dir_all(&dossier).unwrap();
        fs::write(dossier.join(nom), petit_modele()).unwrap();
        dossier.join(nom)
    }

    /// Un modèle de chat tel que son auteur le publie : deux morceaux et leur description, dans un dossier à son nom.
    fn en_dossier(&self) -> PathBuf {
        let dossier = self.racine.path().join("Modèles à moi").join("Grand-4B-BF16");
        fs::create_dir_all(&dossier).unwrap();
        fs::write(dossier.join("config.json"), "{\"vocab_size\": 900}").unwrap();
        fs::write(dossier.join("tokenizer.json"), "{}").unwrap();
        let mut annonces = serde_json::Map::new();
        let couche = |rang: usize| (format!("model.layers.{rang}.q.weight"), [128, 128]);
        let table = ("model.embed.weight".to_string(), [900, 128]);
        for (rang, siens) in [vec![table, couche(0)], vec![couche(1), couche(2)]].iter().enumerate() {
            let (mut entete, mut place) = (serde_json::Map::new(), 0);
            for (nom, forme) in siens {
                let fin = place + forme[0] * forme[1] * 2;
                let dit = json!({ "dtype": "BF16", "shape": forme, "data_offsets": [place, fin] });
                entete.insert(nom.clone(), dit);
                annonces.insert(
                    nom.clone(),
                    json!(format!("model-0000{}-of-00002.safetensors", rang + 1)),
                );
                place = fin;
            }
            let texte = Value::Object(entete).to_string();
            let mut octets = [&(texte.len() as u64).to_le_bytes()[..], texte.as_bytes()].concat();
            octets.resize(octets.len() + place, 1);
            fs::write(
                dossier.join(format!("model-0000{}-of-00002.safetensors", rang + 1)),
                octets,
            )
            .unwrap();
        }
        let index = json!({ "weight_map": annonces }).to_string();
        fs::write(dossier.join("model.safetensors.index.json"), index).unwrap();
        dossier
    }

    async fn demander(&self, ligne: &str, corps: &str) -> Reponse {
        let mut flux = TcpStream::connect(self.lance.adresse).await.unwrap();
        let demande = format!(
            "{ligne} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\n\r\n{corps}",
            corps.len(),
            self.lance.adresse.port(),
            self.lance.etat.jeton
        );
        flux.write_all(demande.as_bytes()).await.unwrap();
        let mut octets = Vec::new();
        let lu = tokio::time::timeout(AU_PLUS, flux.read_to_end(&mut octets)).await;
        lu.unwrap().unwrap();
        let fin = octets.windows(4).position(|m| m == b"\r\n\r\n").unwrap();
        let tete = String::from_utf8_lossy(&octets[..fin]).to_string();
        assert!(
            !tete.to_ascii_lowercase().contains("transfer-encoding: chunked"),
            "{tete}"
        );
        Reponse {
            statut: tete.split(' ').nth(1).unwrap().parse().unwrap(),
            corps: serde_json::from_slice(&octets[fin + 4..]).unwrap_or(Value::Null),
        }
    }

    async fn poster(&self, chemin: &str, corps: Value) -> Reponse {
        self.demander(&format!("POST {chemin}"), &corps.to_string()).await
    }

    async fn lire(&self, chemin: &str) -> Value {
        self.demander(&format!("GET {chemin}"), "").await.corps
    }

    /// L'état de la conversion, une fois que `vu` le reconnaît.
    async fn conversion(&self, vu: impl Fn(&Value) -> bool) -> Value {
        let debut = Instant::now();
        loop {
            let etat = self.lire("/api/generation/conversion").await;
            if vu(&etat) {
                return etat;
            }
            assert!(debut.elapsed() < AU_PLUS, "{etat}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    async fn finie(&self) -> Value {
        self.conversion(|etat| etat["state"] != "running").await
    }

    /// L'état de l'étude, une fois que `vu` le reconnaît.
    async fn etude(&self, vu: impl Fn(&Value) -> bool) -> Value {
        let debut = Instant::now();
        loop {
            let etat = self.lire("/api/lab/analysis").await;
            if vu(&etat) {
                return etat;
            }
            assert!(debut.elapsed() < AU_PLUS, "{etat}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    async fn etudie(&self) -> Value {
        self.etude(|etat| !["waiting", "running"].contains(&etat["state"].as_str().unwrap()))
            .await
    }

    /// La version que donne la conversion en cours : son nom ne se sait qu'une fois le fichier entier.
    async fn faite(&self) -> PathBuf {
        let finie = self.finie().await;
        assert_eq!(finie["state"], "done", "{finie}");
        PathBuf::from(finie["target"].as_str().unwrap())
    }

    /// Combien de parties la dernière étude a dites.
    async fn dites(&self) -> usize {
        self.lire("/api/lab/analysis").await["parts"].as_array().unwrap().len()
    }

    /// Où se garde ce qui est appris de l'original étudié.
    fn dossier_des_notes(&self) -> PathBuf {
        let lab = self.racine.path().join("donnees").join("lab");
        fs::read_dir(lab).unwrap().next().unwrap().unwrap().path()
    }

    /// Les fichiers qui y sont.
    fn notes(&self) -> Vec<String> {
        noms(&self.dossier_des_notes())
    }
}

/// Tous les fichiers de ce dossier, à toute profondeur.
fn fichiers(dossier: &Path) -> Vec<PathBuf> {
    let entrees = fs::read_dir(dossier).into_iter().flatten().flatten();
    let siens = entrees.flat_map(|entree| match entree.path() {
        dedans if dedans.is_dir() => fichiers(&dedans),
        fichier => vec![fichier],
    });
    siens.collect()
}

/// La recette que cette version dit avoir suivie.
/// Ce que ce fichier dit de lui sous cette clé, quand c'est un texte.
fn dit_de_lui(version: &Path, cle: &str) -> Option<String> {
    let octets = std::fs::read(version).unwrap();
    let place = octets.windows(cle.len()).position(|une| une == cle.as_bytes())? + cle.len() + 4;
    let longueur = u64::from_le_bytes(octets[place..place + 8].try_into().unwrap()) as usize;
    String::from_utf8(octets[place + 8..place + 8 + longueur].to_vec()).ok()
}

fn recette_de(version: &Path) -> Option<axolithe_models::origine::Signature> {
    axolithe_models::origine::marque(version).unwrap().recette
}

fn noms(dossier: &Path) -> Vec<String> {
    let mut noms: Vec<String> = fs::read_dir(dossier)
        .unwrap()
        .map(|entree| entree.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    noms.sort();
    noms
}

/// Sur la carte de 8 Go : l'original tient à 32 K, il lui reste 1 Mio à 128 K, et rien à 256 K. 64 K ne se compte pas. Lire nos textes prend
/// deux Gio à côté de lui, moins pour les relire à chaque partie essayée.
fn regle() -> Value {
    let plein = 8 * 1024 - MARGE;
    json!({ "comptes": {
        "2048": [1024, 1024],
        "1024": [512, 512],
        "32768": [100, 50],
        "131072": [plein - 101, 100],
        "262144": [plein, 100],
    } })
}

/// Le même, dont les versions gardent moins de tokens sûrs : elles ont de quoi apprendre de lui.
fn loin_de_l_original() -> Value {
    let mut regle = regle();
    regle["perdus"] = json!(5);
    regle
}

async fn toutes_les_tailles_d_un_coup() {
    let essai = Essai::nouveau(&regle()).await;
    let original = essai.original("Petit-BF16.gguf");
    let vue = essai.poster("/api/lab/preview", json!({ "path": original })).await;
    assert_eq!(vue.statut, 200, "{}", vue.corps);
    let (file, choisi) = (&vue.corps["file"], &vue.corps["forecast"]);
    for (cle, attendu) in [
        ("kind", json!("llm")),
        ("method", json!("gguf")),
        ("contextMax", json!(faux_atelier::CONTEXTE)),
        ("analysis", json!("none")),
        ("used", json!(false)),
    ] {
        assert_eq!(file[cle], attendu, "{cle} : {file}");
    }
    let dessin = &vue.corps["layers"];
    assert_eq!(dessin["count"], 4);
    let parties = json!([{ "name": "attn_q" }, { "name": "ffn_down" }, { "name": "ffn_up" }]);
    assert_eq!(dessin["parts"], parties);
    let contextes = vue.corps["contexts"].as_array().unwrap();
    let permis: Vec<&Value> = contextes.iter().map(|un| &un["available"]).collect();
    assert_eq!(json!(permis), json!([true, false, true, true, false, false]));
    // Sa carte, à 128 K : la même précision partout, dite « estimation », sans nombre de tokens.
    for (cle, attendu) in [
        ("go", json!(8)),
        ("context", json!(131_072)),
        ("fits", json!(true)),
        ("already", json!(false)),
        ("basis", json!("estimate")),
        ("same", Value::Null),
        ("seconds", Value::Null),
        ("made", Value::Null),
        ("method", json!("gguf")),
        ("cells", json!(vec![[4, 4, 4]; 4])),
    ] {
        assert_eq!(choisi[cle], attendu, "{cle} : {choisi}");
    }
    assert!(choisi["bytes"].as_u64().unwrap() <= 1 << 20, "{choisi}");
    assert_eq!(choisi["disk"]["enough"], json!(true), "{choisi}");
    let blocs = vue.corps["grid"].as_array().unwrap();
    let siens: Vec<&Value> = blocs.iter().map(|bloc| &bloc["context"]).collect();
    assert_eq!(json!(siens), json!([32_768, 131_072, 262_144]));
    assert_eq!(blocs[0]["sizes"][2]["already"], json!(true));
    assert_eq!(blocs[1]["sizes"][2]["bytes"], choisi["bytes"]);
    assert_eq!(blocs[2]["sizes"][2]["fits"], json!(false));
    // Trop de contexte pour sa carte : un plus court ; à une taille choisie, une plus grande.
    let trop = async |go: Option<u64>| {
        let demande = json!({ "path": original, "go": go, "context": 262_144 });
        let vue = essai.poster("/api/lab/preview", demande).await;
        vue.corps["forecast"]["advised"].clone()
    };
    assert_eq!(trop(None).await, json!({ "context": 131_072 }));
    assert_eq!(trop(Some(8)).await, json!({ "go": 9 }));
    // Le moteur n'a été interrogé qu'une fois, la carte cachée : sur ses tenseurs, puis sur le mélange que tout le monde prend.
    let dits = essai.appels("llama-quantize");
    let melanges: BTreeSet<&str> = dits.iter().map(|appel| appel["args"][2].as_str().unwrap()).collect();
    assert_eq!(
        (dits.len(), melanges.len(), melanges.contains("Q4_K_M")),
        (7, 6, true),
        "{dits:?}"
    );
}

async fn ce_qui_est_montre_est_ce_qui_est_ecrit() {
    let essai = Essai::nouveau(&regle()).await;
    let original = essai.original("Petit-BF16.gguf");
    let demande = json!({ "path": original, "go": 8, "context": 131_072 });
    let vue = essai.poster("/api/lab/preview", demande.clone()).await;
    let prevu = vue.corps["forecast"].clone();
    // Pas de version : pas de quoi effacer l'original.
    let garde = essai.poster("/api/lab/original", json!({ "path": original })).await;
    assert_eq!(garde.corps["code"], "conversion-original-garde", "{}", garde.corps);
    let lance = essai.poster("/api/lab/convert", demande.clone()).await;
    assert_eq!(lance.statut, 202, "{}", lance.corps);
    assert!(lance.corps.get("workflowId").is_none());
    let version = essai.faite().await;
    // Ce qu'elle pèse, et rien de plus : personne n'a étudié son original.
    let pese = fs::metadata(&version).unwrap().len();
    let nom = format!("Petit-{}MB.gguf", (pese as f64 / 1e6).round());
    assert_eq!(version, original.with_file_name(&nom));
    // Chaque tenseur au type montré, et le poids dit.
    let ecrits = types_de(&version);
    assert_eq!(ecrits.len(), 14);
    for (nom, genre) in &ecrits {
        let attendu = if nom == "output_norm.weight" { "f32" } else { "q4_K" };
        assert_eq!(genre, attendu, "{nom}");
    }
    let valeurs = 256 * (1024 + 4 * 1280);
    // Son en-tête, et sa marque : de quel original il vient, et pour quoi il est fait.
    let entete = petit_modele().len() as u64 - 2 * valeurs - 1024;
    let marque = fs::metadata(&version).unwrap().len() - prevu["bytes"].as_u64().unwrap() - entete;
    assert!((100..300).contains(&marque), "{marque}");
    assert_eq!(fs::read(&original).unwrap(), petit_modele());
    let apres = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    assert_eq!(apres["forecast"]["made"], json!(version), "{}", apres["forecast"]);
    assert!(apres["forecast"]["seconds"].is_u64());
    let encore = essai.poster("/api/lab/convert", demande).await;
    assert_eq!(encore.corps["code"], "conversion-deja-faite", "{}", encore.corps);

    // « L'utiliser » : le modèle de chat, à ce contexte. Puis l'original peut partir.
    let autre = json!({ "path": original, "target": original });
    let refusee = essai.poster("/api/lab/use", autre).await;
    assert_eq!(refusee.corps["code"], "version-absente", "{}", refusee.corps);
    let demande = json!({ "path": original, "target": version });
    let prise = essai.poster("/api/lab/use", demande).await;
    assert_eq!(prise.statut, 200, "{}", prise.corps);
    assert_eq!(prise.corps["context"], json!(131_072));
    let modeles = essai.lire("/api/models").await;
    assert_eq!(modeles["active"], prise.corps["modelId"], "{modeles}");
    let siens = &modeles["settings"][prise.corps["modelId"].as_str().unwrap()];
    assert_eq!(siens["contextSize"], json!(131_072), "{modeles}");
    let lab = essai.lire("/api/lab").await;
    let ligne = lab["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|file| file["path"] == json!(version));
    assert_eq!(ligne.unwrap()["used"], json!(true), "{lab}");
    let efface = essai.poster("/api/lab/original", json!({ "path": original })).await;
    assert_eq!(efface.corps["freed"], json!(petit_modele().len()), "{}", efface.corps);
    assert_eq!(noms(original.parent().unwrap()), [nom]);
}

/// Un modèle que son auteur ne publie qu'en 8 bits se réduit comme un autre : ce qui y est déjà arrondi s'arrondit encore, et l'outil du moteur,
/// qui le refuse de lui-même, en reçoit la permission.
async fn un_original_en_8_bits_se_reduit_encore() {
    let essai = Essai::nouveau(&regle()).await;
    let original = essai.original("Petit-Q8_0.gguf");
    fs::write(&original, petit_modele_en_huit()).unwrap();
    let demande = json!({ "path": original, "go": 8, "context": 131_072 });
    let vue = essai.poster("/api/lab/preview", demande.clone()).await;
    assert_eq!(vue.statut, 200, "{}", vue.corps);
    assert_eq!(vue.corps["file"]["method"], json!("gguf"), "{}", vue.corps["file"]);
    let lance = essai.poster("/api/lab/convert", demande).await;
    assert_eq!(lance.statut, 202, "{}", lance.corps);
    let version = essai.faite().await;
    let nom = version.file_name().unwrap().to_string_lossy().into_owned();
    assert!(nom.starts_with("Petit-") && !nom.contains("Q8"), "{nom}");
    let ecrits = types_de(&version);
    assert_eq!(
        ecrits.iter().filter(|(_, genre)| genre == "q4_K").count(),
        13,
        "{ecrits:?}"
    );
    let ecritures = avec_ce_mot(&essai.appels("llama-quantize"), "--tensor-type-file");
    let permises = avec_ce_mot(&ecritures, "--allow-requantize");
    assert_eq!((ecritures.len(), permises.len()), (1, 1), "{ecritures:?}");
}

/// Ce que les autres programmes tiennent de la carte se lit avec la prévision ; d'une carte que personne ne sait lire (AMD, Intel, un pilote sans
/// son outil), un Gio d'office. La version qui suit garde cette lecture, quoi qu'ils fassent ensuite : elle s'écrit et se remontre telle que la
/// page l'a dite.
async fn les_autres_programmes_ont_leur_place_et_la_version_la_garde() {
    let mut reglage = regle();
    // À 128 K, à côté d'un Gio pris par eux, il reste un Mio aux poids.
    reglage["comptes"]["131072"] = json!([7 * 1024 - MARGE - 101, 100]);
    let essai = Essai::nouveau(&reglage).await;
    let demande = json!({ "path": essai.original("Petit-BF16.gguf"), "go": 8, "context": 131_072 });
    let prevoir = async |autres: u64| {
        poser_la_carte(&essai.lance, ancienne(8 * GO), autres);
        essai.poster("/api/lab/preview", demande.clone()).await.corps["forecast"].clone()
    };
    let muette = CarteLue {
        id: "GPU-muette".into(),
        ..ancienne(8 * GO)
    };
    essai.lance.etat.moteurs.cartes.poser_un_releve(vec![muette]);
    let d_office = essai.poster("/api/lab/preview", demande.clone()).await.corps["forecast"].clone();
    assert_eq!(d_office["keep"], json!((MARGE + 1024) << 20));
    let (seule, prevue) = (prevoir(0).await, prevoir(GO).await);
    assert!(prevue["bytes"].as_u64() < seule["bytes"].as_u64(), "{seule} {prevue}");
    assert_eq!(prevue["fits"], json!(true), "{prevue}");
    assert_eq!(prevue["keep"], json!((MARGE + 1024) << 20));
    // Un navigateur s'ouvre avant le clic.
    poser_la_carte(&essai.lance, ancienne(8 * GO), GO + GO / 2);
    let lancee = essai.poster("/api/lab/convert", demande.clone()).await;
    assert_eq!(lancee.statut, 202, "{}", lancee.corps);
    let version = essai.faite().await;
    assert_eq!(axolithe_models::origine::marque(&version).unwrap().autres, Some(1024));
    let faite = prevoir(GO + GO / 2).await;
    assert_eq!(
        (&faite["made"], &faite["bytes"]),
        (&json!(version), &prevue["bytes"]),
        "{faite}"
    );
}

async fn rien_ne_reste_d_une_conversion_ratee_ou_arretee() {
    let mut reglage = regle();
    reglage["rate"] = json!(true);
    let essai = Essai::nouveau(&reglage).await;
    let original = essai.original("Petit-BF16.gguf");
    let demande = json!({ "path": original, "go": 8, "context": 131_072 });
    essai.poster("/api/lab/convert", demande.clone()).await;
    let ratee = essai.finie().await;
    assert_eq!(ratee["state"], "error", "{ratee}");
    assert_eq!(ratee["error"], "Petit-BF16.gguf n’a pas pu être converti.");
    assert_eq!(noms(original.parent().unwrap()), ["Petit-BF16.gguf"]);

    reglage["rate"] = json!(false);
    reglage["lenteur"] = json!(300);
    essai.regler(&reglage);
    essai.poster("/api/lab/convert", demande).await;
    // L'avancée se lit dans ce qui est écrit, et le temps qui reste dans ce qui s'écrit depuis le premier octet.
    let avance = essai.conversion(|etat| etat["remaining"].is_u64()).await;
    let ecrits = avance["written"].as_u64();
    assert!(ecrits > Some(0) && ecrits < avance["total"].as_u64(), "{avance}");
    essai.poster("/api/generation/conversion/cancel", json!({})).await;
    assert_eq!(essai.finie().await["state"], "cancelled");
    assert_eq!(noms(original.parent().unwrap()), ["Petit-BF16.gguf"]);
}

/// Ce que le Lab a écrit dans ses notes : jamais un GGUF, une fois le modèle étudié.
fn gguf_dans_les_notes(essai: &Essai) -> usize {
    let notes = essai.racine.path().join("donnees").join("lab");
    let siennes = fs::read_dir(notes).into_iter().flatten().flatten();
    siennes
        .flat_map(|note| noms(&note.path()))
        .filter(|nom| nom.ends_with(".gguf"))
        .count()
}

async fn un_modele_livre_en_dossier_devient_un_gguf() {
    let essai = Essai::nouveau(&regle()).await;
    let dossier = essai.en_dossier();
    let (un, deux) = ("model-00001-of-00002.safetensors", "model-00002-of-00002.safetensors");
    // Le dossier, ou n'importe quel morceau, donne le modèle entier.
    for chemin in [dossier.clone(), dossier.join(deux)] {
        let vue = essai.poster("/api/lab/preview", json!({ "path": chemin })).await;
        assert_eq!(vue.statut, 200, "{}", vue.corps);
        let (file, choisi) = (&vue.corps["file"], &vue.corps["forecast"]);
        for (cle, attendu) in [
            ("kind", json!("llm")),
            ("method", json!("gguf")),
            ("name", json!("Grand-4B-BF16")),
            ("pieces", json!(2)),
            ("path", json!(dossier.join(un))),
            ("contextMax", json!(faux_atelier::CONTEXTE)),
            ("vision", json!(true)),
        ] {
            assert_eq!(file[cle], attendu, "{cle} : {file}");
        }
        // La place des deux fichiers, et de ce qui le fait voir, dite avant.
        let ecrits = petit_modele().len() + petite_vision().len();
        let voulu = choisi["bytes"].as_u64().unwrap() + ecrits as u64 + 2 * GO;
        let marques = choisi["disk"]["needed"].as_u64().unwrap() - voulu;
        assert!(marques < 400, "ce que chacun dit de son original : {marques}, {choisi}");
        // Ses couches s'écrivent après le fichier en 16 bits.
        assert!(
            choisi["written"][0].as_u64().unwrap() > petit_modele().len() as u64,
            "{choisi}"
        );
        // Il ne sert pas tel quel, même là où il tiendrait.
        let tailles = vue.corps["grid"][0]["sizes"].as_array().unwrap();
        assert!(tailles.iter().all(|une| une["already"] == false), "{tailles:?}");
    }
    let passages = essai.appels("python");
    assert_eq!(passages.len(), 1, "étudié une fois : {passages:?}");
    let dits = passages[0]["args"].as_array().unwrap();
    assert_eq!(dits[3], json!(dossier));
    assert_eq!(json!(dits[6..9]), json!([un, deux, "--outline"]));
    assert_eq!(gguf_dans_les_notes(&essai), 0);

    let demande = json!({ "path": dossier.join(un), "go": 8, "context": 131_072 });
    let lance = essai.poster("/api/lab/convert", demande.clone()).await;
    assert_eq!(lance.statut, 202, "{}", lance.corps);
    let version = essai.faite().await;
    let vision = "mmproj-Grand-4B-16bits.gguf";
    let index = "model.safetensors.index.json";
    let version_ = version.file_name().unwrap().to_str().unwrap();
    assert!(version_.starts_with("Grand-4B-"), "{version_}");
    let attendus = [version_, "config.json", vision, un, deux, index, "tokenizer.json"];
    assert_eq!(noms(&dossier), attendus);
    assert_eq!(types_de(&version).len(), 14);
    // À une autre taille, la vision est déjà là : elle ne se réécrit pas.
    let autre = json!({ "path": dossier.join(un), "go": 8, "context": 32_768 });
    essai.poster("/api/lab/convert", autre).await;
    assert_eq!(essai.finie().await["state"], "done");
    let passages = essai.appels("python");
    let parts: Vec<[bool; 2]> = passages
        .iter()
        .map(|appel| [4, 5].map(|rang| appel["args"][rang] != "-"))
        .collect();
    // Décrit, puis sa vision, puis la version, la dernière : coupée, c'est elle qui restait.
    assert_eq!(parts, [[true, true], [false, true], [true, false], [true, false]]);

    let prise = json!({ "path": dossier.join(un), "target": version });
    let prise = essai.poster("/api/lab/use", prise).await;
    assert_eq!(
        (prise.statut, &prise.corps["context"]),
        (200, &json!(131_072)),
        "{}",
        prise.corps
    );
    let modeles = essai.lire("/api/models").await;
    let sien = &modeles["models"][0];
    assert_eq!(sien["projectorPath"], json!(dossier.join(vision)), "{modeles}");
    // L'original parti : ses poids, et rien d'autre.
    let pese: u64 = [un, deux]
        .map(|nom| fs::metadata(dossier.join(nom)).unwrap().len())
        .iter()
        .sum();
    let efface = essai
        .poster("/api/lab/original", json!({ "path": dossier.join(deux) }))
        .await;
    assert_eq!(efface.corps["freed"], json!(pese), "{}", efface.corps);
    assert!(dossier.join("config.json").exists() && !dossier.join(un).exists());
}

/// Un modèle de chat d'un seul tenant, avec ce qui le décrit : la forme de tous les petits.
fn d_un_seul_tenant(dossier: &Path, nom: &str) -> PathBuf {
    fs::create_dir_all(dossier).unwrap();
    let formes = [
        ("model.embed.weight", [40_000, 128]),
        ("model.layers.0.q.weight", [128, 128]),
    ];
    let suite = [
        ("model.layers.1.q.weight", [128, 128]),
        ("model.layers.2.q.weight", [128, 128]),
    ];
    let (mut entete, mut place) = (serde_json::Map::new(), 0);
    for (nom, forme) in formes.into_iter().chain(suite) {
        let fin = place + forme[0] * forme[1] * 2;
        entete.insert(
            nom.into(),
            json!({ "dtype": "BF16", "shape": forme, "data_offsets": [place, fin] }),
        );
        place = fin;
    }
    let texte = Value::Object(entete).to_string();
    let mut octets = [&(texte.len() as u64).to_le_bytes()[..], texte.as_bytes()].concat();
    octets.resize(octets.len() + place, nom.len() as u8);
    fs::write(dossier.join(nom), octets).unwrap();
    dossier.join(nom)
}

fn decrire(dossier: &Path) {
    fs::write(dossier.join("config.json"), "{\"vocab_size\": 40000}").unwrap();
    fs::write(dossier.join("tokenizer.json"), "{}").unwrap();
}

async fn un_modele_en_un_seul_safetensors_garde_son_nom() {
    let essai = Essai::nouveau(&regle()).await;
    let dossier = essai.racine.path().join("Modèles à moi").join("Petit-1B");
    let original = d_un_seul_tenant(&dossier, "model.safetensors");
    decrire(&dossier);
    let demande = |contexte: u32| json!({ "path": original, "go": 8, "context": contexte });
    let vue = essai.poster("/api/lab/preview", demande(131_072)).await.corps;
    assert_eq!(vue["file"]["name"], "Petit-1B", "{vue}");
    essai.poster("/api/lab/convert", demande(131_072)).await;
    let version = essai.faite().await;
    // Sa version est là, et il la reconnaît : son nom n'a pas bougé.
    let vue = essai.poster("/api/lab/preview", demande(131_072)).await.corps;
    assert_eq!(vue["file"]["name"], "Petit-1B", "{vue}");
    assert_eq!(vue["forecast"]["made"], json!(version), "{vue}");
    essai.poster("/api/lab/convert", demande(32_768)).await;
    let autre = essai.faite().await;
    assert_ne!(version, autre);
    let gguf: Vec<String> = noms(&dossier)
        .into_iter()
        .filter(|nom| nom.ends_with(".gguf"))
        .collect();
    let nom = |version: &Path| version.file_name().unwrap().to_string_lossy().into_owned();
    let mut attendus = vec![nom(&version), nom(&autre), "mmproj-Petit-1B-16bits.gguf".to_string()];
    attendus.sort();
    assert_eq!(gguf, attendus);
    let prise = essai
        .poster("/api/lab/use", json!({ "path": original, "target": version }))
        .await;
    assert_eq!(
        (prise.statut, &prise.corps["context"]),
        (200, &json!(131_072)),
        "{}",
        prise.corps
    );
    let efface = essai.poster("/api/lab/original", json!({ "path": original })).await;
    assert!(efface.corps["freed"].is_u64() && !original.exists(), "{}", efface.corps);
}

async fn deux_originaux_du_meme_nom_ont_chacun_leurs_versions() {
    let essai = Essai::nouveau(&regle()).await;
    let un = essai.original("Petit-BF16.gguf");
    let autre = essai.original("Petit-F32.gguf");
    let mut octets = petit_modele();
    *octets.last_mut().unwrap() = 1;
    fs::write(&autre, octets).unwrap();
    let demande = |chemin: &Path| json!({ "path": chemin, "go": 8, "context": 131_072 });
    essai.poster("/api/lab/convert", demande(&un)).await;
    let version = essai.faite().await;
    // La version du premier n'est pas celle du second : il n'est pas converti, et ne s'efface pas.
    let vue = essai.poster("/api/lab/preview", demande(&autre)).await.corps;
    assert_eq!(vue["forecast"]["made"], Value::Null, "{}", vue["forecast"]);
    let garde = essai.poster("/api/lab/original", json!({ "path": autre })).await;
    assert_eq!(garde.corps["code"], "conversion-pas-sa-version", "{}", garde.corps);
    let volee = json!({ "path": autre, "target": version });
    let prise = essai.poster("/api/lab/use", volee).await;
    assert_eq!(prise.corps["code"], "version-absente", "{}", prise.corps);
    // Converti à son tour, il a la sienne, sous un autre nom ; chacun retrouve toujours la sienne.
    essai.poster("/api/lab/convert", demande(&autre)).await;
    let seconde = essai.faite().await;
    assert_ne!(version, seconde);
    for (original, version) in [(&un, &version), (&autre, &seconde)] {
        let vue = essai.poster("/api/lab/preview", demande(original)).await.corps;
        assert_eq!(vue["forecast"]["made"], json!(version), "{}", vue["forecast"]);
    }
    // Coupée, elle ne prouve plus rien.
    fs::remove_file(&seconde).unwrap();
    let entiere = fs::read(&version).unwrap();
    fs::write(&version, &entiere[..entiere.len() - 5_000]).unwrap();
    let garde = essai.poster("/api/lab/original", json!({ "path": un })).await;
    assert_eq!(garde.corps["code"], "conversion-pas-sa-version", "{}", garde.corps);
    fs::write(&version, entiere).unwrap();
    // Entière, mais son original a été remplacé depuis par un autre que l'empreinte ne distingue pas : il reste.
    let dater = |date: std::time::SystemTime| {
        let ouvert = fs::File::options().write(true).open(&un).unwrap();
        ouvert.set_modified(date).unwrap();
    };
    let sienne = fs::metadata(&un).unwrap().modified().unwrap();
    dater(sienne + Duration::from_secs(60));
    let garde = essai.poster("/api/lab/original", json!({ "path": un })).await;
    assert_eq!(garde.corps["code"], "conversion-pas-sa-version", "{}", garde.corps);
    dater(sienne);
    let efface = essai.poster("/api/lab/original", json!({ "path": un })).await;
    assert_eq!(efface.corps["freed"], json!(petit_modele().len()), "{}", efface.corps);
    assert!(autre.exists() && !un.exists());
}

/// Les deux boutons sont côte à côte : l'original parti, sa version sert encore, à son contexte et avec sa vision.
async fn l_utiliser_marche_apres_avoir_supprime_l_original() {
    let essai = Essai::nouveau(&regle()).await;
    let seul = essai.original("Petit-BF16.gguf");
    let dossier = essai.en_dossier();
    for (original, vision) in [
        (seul, String::new()),
        (
            dossier.join("model-00001-of-00002.safetensors"),
            dossier
                .join("mmproj-Grand-4B-16bits.gguf")
                .to_string_lossy()
                .into_owned(),
        ),
    ] {
        let demande = json!({ "path": original, "go": 8, "context": 131_072 });
        essai.poster("/api/lab/convert", demande).await;
        let version = json!(essai.faite().await);
        let efface = essai.poster("/api/lab/original", json!({ "path": original })).await;
        assert_eq!((efface.statut, original.exists()), (200, false), "{}", efface.corps);
        let demande = json!({ "path": original, "target": version });
        let prise = essai.poster("/api/lab/use", demande).await;
        assert_eq!(
            (prise.statut, &prise.corps["context"]),
            (200, &json!(131_072)),
            "{}",
            prise.corps
        );
        let modeles = essai.lire("/api/models").await;
        let siens = modeles["models"].as_array().unwrap();
        let sien = siens.iter().find(|un| un["id"] == prise.corps["modelId"]).unwrap();
        assert_eq!(
            (&sien["modelPath"], &sien["projectorPath"]),
            (&version, &json!(vision)),
            "{modeles}"
        );
        // Un fichier qui n'a pas été fait ici ne passe pas pour une version.
        let autre = original.with_file_name("Un-autre-Q4.gguf");
        fs::write(&autre, petit_modele()).unwrap();
        let demande = json!({ "path": original, "target": autre });
        let refus = essai.poster("/api/lab/use", demande).await;
        assert_eq!(refus.corps["code"], "version-absente", "{}", refus.corps);
    }
}

/// Un petit modèle posé à côté devine ses mots : sa place, lue dans son fichier, se garde d'office. Sans lui, elle va aux poids ; c'est une
/// autre version, qui le sait, et qui ne le lance pas.
async fn ce_qui_devine_a_sa_place_ou_la_rend() {
    let mut reglage = regle();
    // À 128 K, il reste deux Mio aux poids et à lui.
    reglage["comptes"]["131072"] = json!([8 * 1024 - MARGE - 102, 100]);
    let essai = Essai::nouveau(&reglage).await;
    let original = essai.original("Petit-BF16.gguf");
    let seul = essai
        .poster("/api/lab/preview", json!({ "path": original }))
        .await
        .corps;
    assert_eq!(
        (&seul["guess"], &seul["contexts"][2]["guess"]),
        (&Value::Null, &Value::Null)
    );
    let devineur = original.with_file_name("dflash-Petit.gguf");
    fs::write(&devineur, petit_devineur()).unwrap();
    let voir = async |devine: bool| {
        let demande = json!({ "path": original, "go": 8, "context": 131_072, "guess": devine });
        let vue = essai.poster("/api/lab/preview", demande).await.corps;
        assert_eq!(vue["guess"], json!({ "kind": "dflash", "on": devine }), "{vue}");
        let sienne = axolithe_models::gguf::dflash::octets(&devineur, 131_072, 1).unwrap() as u64;
        assert_eq!(vue["contexts"][2]["guess"], json!(sienne));
        let choisi = &vue["forecast"];
        (choisi["bytes"].as_u64().unwrap(), choisi["made"].clone())
    };
    let ((avec, _), (sans, _)) = (voir(true).await, voir(false).await);
    assert!(avec < sans, "{avec} {sans}");
    let (mut versions, mut poids) = (Vec::new(), Vec::new());
    for (devine, regle) in [(true, Value::Null), (false, json!("never"))] {
        let demande = json!({ "path": original, "go": 8, "context": 131_072, "guess": devine });
        let lancee = essai.poster("/api/lab/convert", demande).await;
        assert_eq!(
            (lancee.statut, &lancee.corps["guess"]),
            (202, &json!(devine)),
            "{}",
            lancee.corps
        );
        let version = essai.faite().await;
        assert_eq!(axolithe_models::origine::marque(&version).unwrap().devine, devine);
        let prise = essai
            .poster("/api/lab/use", json!({ "path": original, "target": version }))
            .await;
        assert_eq!(prise.statut, 200, "{}", prise.corps);
        let regles = essai.lire("/api/models").await;
        let sien = prise.corps["modelId"].as_str().unwrap();
        assert_eq!(regles["settings"][sien]["mtp"], regle, "{regles}");
        poids.push(version.metadata().unwrap().len());
        versions.push(json!(version));
    }
    assert!(poids[0] < poids[1], "{poids:?}");
    // Chacune se retrouve sous son choix, et sous lui seul.
    assert_eq!([voir(true).await.1, voir(false).await.1], versions[..]);
    // Un modèle livré en dossier n'a pas d'en-tête : ce que le sien dirait le reconnaît, dans le dossier des devineurs.
    let dossier = essai.en_dossier();
    let seul = essai.poster("/api/lab/preview", json!({ "path": dossier })).await.corps;
    assert_eq!(seul["guess"], Value::Null);
    fs::write(dossier.join("dflash-Grand.gguf"), petit_devineur()).unwrap();
    let avec = essai.poster("/api/lab/preview", json!({ "path": dossier })).await.corps;
    assert_eq!(avec["guess"], json!({ "kind": "dflash", "on": true }), "{avec}");
}

async fn une_etude_incomplete_se_refait() {
    let mut reglage = regle();
    reglage["aveugle"] = json!(true);
    let essai = Essai::nouveau(&reglage).await;
    let dossier = essai.en_dossier();
    let voir = async |essai: &Essai| {
        let vue = essai.poster("/api/lab/preview", json!({ "path": dossier })).await.corps;
        (vue["file"]["vision"].clone(), vue["contexts"][1]["available"].clone())
    };
    assert_eq!(voir(&essai).await, (json!(false), json!(false)));
    // Le petit fichier qui manquait à sa vision arrive : elle se relit.
    reglage["aveugle"] = json!(false);
    essai.regler(&reglage);
    assert_eq!(
        voir(&essai).await,
        (json!(false), json!(false)),
        "rien n'a changé dans le dossier"
    );
    fs::write(dossier.join("preprocessor_config.json"), "{}").unwrap();
    assert_eq!(voir(&essai).await, (json!(true), json!(false)));
    // 64 K n'a pas pu se compter : au prochain lancement, lui seul se redemande.
    reglage["comptes"]["65536"] = json!([200, 50]);
    essai.regler(&reglage);
    assert_eq!(
        voir(&essai).await,
        (json!(true), json!(false)),
        "le moteur a déjà répondu"
    );
    let avant = essai.appels("llama-fit-params").len();
    let reste = essai
        .racine
        .path()
        .join("donnees")
        .join("lab")
        .join("coupee")
        .join("Grand.gguf");
    fs::create_dir_all(reste.parent().unwrap()).unwrap();
    fs::write(&reste, b"GGUF").unwrap();
    let essai = essai.rouvrir().await;
    assert!(!reste.exists(), "ce qu'une étude coupée a laissé");
    assert_eq!(voir(&essai).await, (json!(true), json!(true)));
    assert_eq!(essai.appels("llama-fit-params").len(), avant + 1);
}

async fn une_partie_d_un_autre_modele_n_est_pas_un_modele_de_chat() {
    let essai = Essai::nouveau(&regle()).await;
    let ici = essai.racine.path().join("Modèles à moi");
    // La vision d'un modèle, l'encodeur de texte d'un modèle d'image.
    let encodeur = d_un_seul_tenant(&ici, "qwen_encodeur_bf16.safetensors");
    let vision = ici.join("mmproj-Petit-16bits.gguf");
    fs::write(&vision, petite_vision()).unwrap();
    for chemin in [&encodeur, &vision] {
        let vue = essai.poster("/api/lab/preview", json!({ "path": chemin })).await.corps;
        assert_eq!(vue["file"]["method"], Value::Null, "{vue}");
        let pourquoi = &vue["file"]["why"];
        assert!(pourquoi["title"].is_string() && pourquoi["said"].is_string(), "{vue}");
    }
    // Un dossier qui tient un modèle et sa vision ne donne que le modèle.
    fs::remove_file(&encodeur).unwrap();
    let modele = essai.original("Petit-BF16.gguf");
    let vue = essai.poster("/api/lab/preview", json!({ "path": ici })).await.corps;
    assert_eq!(vue["file"]["path"], json!(modele), "{vue}");
}

async fn d_un_dossier_rien_ne_reste_quand_ca_rate() {
    let mut reglage = regle();
    let essai = Essai::nouveau(&reglage).await;
    let dossier = essai.en_dossier();
    let avant = noms(&dossier);
    let premier = avant.iter().find(|nom| nom.ends_with(".safetensors")).unwrap();
    let demande = json!({ "path": dossier.join(premier), "go": 8, "context": 131_072 });
    // Le convertisseur refuse avant tout calcul : ses mots, et rien d'écrit.
    let dit = "llama.cpp ne sait pas encore convertir l’architecture Neuve. Cherchez sa version .gguf en 16 bits.";
    reglage["refuse"] = json!(dit);
    essai.regler(&reglage);
    let refus = essai.poster("/api/lab/preview", demande.clone()).await;
    assert_eq!(
        (refus.statut / 100, &refus.corps["error"]),
        (4, &json!(dit)),
        "{}",
        refus.corps
    );
    assert!(essai.appels("llama-quantize").is_empty());
    assert_eq!((noms(&dossier), gguf_dans_les_notes(&essai)), (avant.clone(), 0));
    // Le moteur s'arrête au milieu, puis l'utilisateur : le fichier de passage part aussi.
    reglage["refuse"] = Value::Null;
    reglage["rate"] = json!(true);
    essai.regler(&reglage);
    essai.poster("/api/lab/convert", demande.clone()).await;
    let ratee = essai.finie().await;
    assert_eq!(ratee["state"], "error", "{ratee}");
    assert_eq!(noms(&dossier), avant);
    reglage["rate"] = json!(false);
    reglage["lenteur"] = json!(300);
    essai.regler(&reglage);
    essai.poster("/api/lab/convert", demande.clone()).await;
    let seize = petit_modele().len() as u64;
    let avance = essai.conversion(|etat| etat["written"].as_u64() > Some(seize)).await;
    assert!(avance["written"].as_u64() < avance["total"].as_u64(), "{avance}");
    essai.poster("/api/generation/conversion/cancel", json!({})).await;
    assert_eq!(essai.finie().await["state"], "cancelled");
    assert_eq!(noms(&dossier), avant);
}

/// Les étapes d'une étude, dans l'ordre où le fil les dit ; l'avancée ne recule jamais, et les parties dites ensemble y sont toutes.
async fn etapes_dites(fil: &mut axolithe_core::evenements::Suite, toutes: usize) -> Vec<String> {
    let (mut etapes, mut parties): (Vec<String>, usize) = Default::default();
    let mut avance = 0.0;
    while let Ok(recu) = tokio::time::timeout(Duration::from_millis(200), fil.prochain()).await {
        let axolithe_core::evenements::Recu::Evenement(dit) = recu else {
            continue;
        };
        if dit.genre != axolithe_core::evenements::Genre::Etude {
            continue;
        }
        parties += dit.donnees["parts"].as_array().unwrap().len();
        assert!(dit.donnees["done"].as_f64().unwrap() >= avance, "{}", dit.donnees);
        avance = dit.donnees["done"].as_f64().unwrap();
        let etape = dit.donnees["step"].as_str();
        if let Some(etape) = etape.filter(|etape| etapes.last().map(String::as_str) != Some(*etape)) {
            etapes.push(etape.to_string());
        }
    }
    assert_eq!(parties, toutes);
    etapes
}

/// Ce que le fil a dit de la conversion.
async fn conversions_dites(fil: &mut axolithe_core::evenements::Suite) -> Vec<Value> {
    let mut dites = Vec::new();
    while let Ok(recu) = tokio::time::timeout(Duration::from_millis(200), fil.prochain()).await {
        if let axolithe_core::evenements::Recu::Evenement(dit) = recu
            && dit.genre == axolithe_core::evenements::Genre::Conversion
        {
            dites.push(dit.donnees.clone());
        }
    }
    dites
}

/// Chaque tenseur est écrit au type que la page a montré.
fn ecrit_comme_montre(version: &Path, cellules: &Value) {
    let ecrits = types_de(version);
    for (couche, siennes) in cellules.as_array().unwrap().iter().enumerate() {
        for (partie, bits) in ["attn_q", "ffn_down", "ffn_up"].iter().zip(siennes.as_array().unwrap()) {
            let nom = format!("blk.{couche}.{partie}.weight");
            let genre = &ecrits.iter().find(|(sien, _)| *sien == nom).unwrap().1;
            let siens = match genre.as_str() {
                "bf16" => 16,
                autre => autre[1..2].parse().unwrap(),
            };
            assert_eq!(json!(siens), *bits, "{nom} : {genre}");
        }
    }
}

async fn une_etude_dit_chaque_partie_et_change_le_partage() {
    let essai = Essai::nouveau(&regle()).await;
    let original = essai.original("Petit-BF16.gguf");
    let demande = json!({ "path": original, "go": 8, "context": 131_072 });
    essai.poster("/api/lab/preview", demande.clone()).await;
    assert_eq!(essai.lire("/api/lab/analysis").await["state"], "idle");
    let mut fil = essai.lance.etat.fil.suivre(None);
    let lancee = essai.poster("/api/lab/analysis", json!({ "path": original })).await;
    assert_eq!(lancee.statut, 202, "{}", lancee.corps);
    let fin = essai.etudie().await;
    assert_eq!((&fin["state"], &fin["done"]), (&json!("done"), &json!(1.0)), "{fin}");
    // Chaque partie, une fois, dans l'ordre où le moteur l'essaie : la table des tokens, puis les couches.
    let parties = fin["parts"].as_array().unwrap();
    assert_eq!(parties.len(), 13);
    let table = json!({ "layer": null, "part": "token_embd.weight", "weights": 262_144, "changed": 0.7, "bell": null });
    assert_eq!(parties[0], table);
    assert_eq!(parties[12]["layer"], json!(3));
    assert_eq!(
        (&parties[12]["part"], &parties[12]["changed"]),
        (&json!("ffn_up"), &json!(2.5))
    );
    assert_eq!(
        etapes_dites(&mut fil, essai.dites().await).await,
        ["texts", "parts", "weights"]
    );
    assert_eq!(essai.notes(), ["etude.json", "importance.imatrix", "notes.json"]);
    // Les textes sont les nôtres, et la carte n'est montrée qu'à qui ouvre le modèle.
    let lectures = essai.appels("llama-imatrix");
    assert!(
        lectures.iter().skip(1).all(|appel| appel["cartes"] != "-1"),
        "{lectures:?}"
    );
    assert!(
        essai
            .appels("llama-quantize")
            .iter()
            .all(|appel| appel["cartes"] == "-1")
    );

    // Tout est mesuré : la partie qui compte le plus garde plus de bits que celle qui compte le moins.
    let apres = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    assert_eq!(apres["file"]["analysis"], "done");
    let choisi = &apres["forecast"];
    assert_eq!(
        (&choisi["basis"], &choisi["fits"]),
        (&json!("measured"), &json!(true)),
        "{choisi}"
    );
    assert!(choisi["same"].as_u64().unwrap() > 90, "{choisi}");
    let cellules = choisi["cells"].clone();
    assert!(cellules[3][2].as_u64() > cellules[0][0].as_u64(), "{choisi}");
    // La version s'écrit avec ces notes.
    essai.poster("/api/lab/convert", demande).await;
    ecrit_comme_montre(&essai.faite().await, &cellules);
    let ecriture = essai.appels("llama-quantize").pop().unwrap();
    assert_eq!(ecriture["args"][0], "--imatrix", "{ecriture}");
    // L'original parti, ses notes aussi.
    essai.poster("/api/lab/original", json!({ "path": original })).await;
    assert!(noms(&essai.racine.path().join("donnees").join("lab")).is_empty());
}

/// La carte ne le porte pas en 16 bits : une version légère lit nos textes, le moteur choisit, et rien ne prétend avoir comparé.
async fn trop_gros_pour_sa_machine_il_s_etudie_quand_meme() {
    let essai = Essai::nouveau(&regle()).await;
    let petite = ancienne((5 * GO + (3 << 20)) / 2);
    poser_la_carte(&essai.lance, petite, 0);
    let original = essai.original("Petit-BF16.gguf");
    let demande = json!({ "path": original, "go": 8, "context": 131_072 });
    let avant = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    let mut fil = essai.lance.etat.fil.suivre(None);
    essai.poster("/api/lab/analysis", demande.clone()).await;
    let fin = essai.etudie().await;
    let parties = fin["parts"].as_array().unwrap();
    assert_eq!((&fin["state"], parties.len()), (&json!("done"), 13), "{fin}");
    assert!(parties.iter().all(|une| une["changed"].is_null()), "{fin}");
    assert_eq!(
        etapes_dites(&mut fil, essai.dites().await).await,
        ["light", "texts", "weights", "sizes"]
    );
    assert_eq!(essai.notes(), ["etude.json", "importance.imatrix", "notes.json"]);
    // La sonde, qui le refuserait, n'a pas été lancée ; c'est la version légère qui a lu.
    let lectures: Vec<Value> = essai.appels("llama-imatrix");
    let lue = lectures.iter().find(|appel| appel["args"][0] == "-m").unwrap();
    assert!(lue["args"][1].as_str().unwrap().ends_with("-legere.gguf"), "{lue}");
    assert!(
        !lectures
            .iter()
            .any(|appel| appel["args"].as_array().unwrap().contains(&json!("--dkl-probe")))
    );
    let apres = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    let choisi = &apres["forecast"];
    assert_eq!(
        (&apres["file"]["analysis"], &choisi["basis"], &choisi["same"]),
        (&json!("done"), &json!("estimate"), &Value::Null)
    );
    assert!(
        choisi["height"].as_f64() >= avant["forecast"]["height"].as_f64(),
        "{choisi}"
    );
    // Ce que choisirait le moteur, la dernière partie d'abord ; et la place qui restait sert.
    assert!(
        choisi["bytes"].as_u64() > avant["forecast"]["bytes"].as_u64(),
        "{choisi}"
    );
    assert!(
        choisi["cells"][3][2].as_u64() > choisi["cells"][0][0].as_u64(),
        "{choisi}"
    );
    let cellules = choisi["cells"].clone();
    essai.poster("/api/lab/convert", demande).await;
    ecrit_comme_montre(&essai.faite().await, &cellules);
}

async fn livre_en_dossier_il_s_etudie_aussi() {
    let essai = Essai::nouveau(&regle()).await;
    let dossier = essai.en_dossier();
    let avant = noms(&dossier);
    let premier = dossier.join("model-00001-of-00002.safetensors");
    let demande = json!({ "path": premier, "go": 8, "context": 131_072 });
    let mut fil = essai.lance.etat.fil.suivre(None);
    essai.poster("/api/lab/analysis", demande.clone()).await;
    assert_eq!(essai.etudie().await["state"], "done");
    assert_eq!(
        etapes_dites(&mut fil, essai.dites().await).await,
        ["whole", "texts", "parts", "weights"]
    );
    // Le fichier en 16 bits n'a fait que passer.
    assert_eq!((noms(&dossier), gguf_dans_les_notes(&essai)), (avant, 0));
    let vue = essai.poster("/api/lab/preview", demande).await.corps;
    assert_eq!(vue["forecast"]["basis"], "measured", "{vue}");
}

/// Ceux de ses appels qui portent ce mot.
fn avec_ce_mot(appels: &[Value], mot: &str) -> Vec<Value> {
    let dit = |appel: &&Value| appel["args"].as_array().unwrap().contains(&json!(mot));
    appels.iter().filter(dit).cloned().collect()
}

async fn les_cartes_etudient_et_ecrivent_un_modele() {
    let essai = Essai::avec_la_fabrique(&regle()).await;
    // À côté des réponses qu'elle compare (douze octets par mot du vocabulaire et par token : 6 Mio), il ne reste à la carte qu'un Mio et
    // demi : l'original n'y tient pas, une version légère le remplace, et tout est mesuré quand même.
    let petite = carte((5 * GO + (3 << 20)) / 2 + (6 << 20));
    poser_la_carte(&essai.lance, petite, 0);
    let original = essai.original("Petit-BF16.gguf");
    let demande = json!({ "path": original, "go": 8, "context": 131_072 });
    let mut fil = essai.lance.etat.fil.suivre(None);
    essai.poster("/api/lab/analysis", demande.clone()).await;
    let fin = essai.etudie().await;
    let parties = fin["parts"].as_array().unwrap();
    // Chacune se dit deux fois : jugée, puis avec ce que la réponse en sent.
    let (sondees, jugees): (Vec<&Value>, Vec<&Value>) = parties.iter().partition(|une| une["changed"].is_f64());
    assert_eq!(
        (&fin["state"], jugees.len(), sondees.len()),
        (&json!("done"), 13, 13),
        "{fin}"
    );
    assert!(parties.iter().all(|une| une["bell"]["s"] == json!(0.5)), "{fin}");
    assert_eq!(
        etapes_dites(&mut fil, essai.dites().await).await,
        ["light", "texts", "weights", "parts", "sizes"]
    );
    let gardees = [
        "entendu.json",
        "etude.json",
        "importance.imatrix",
        "lecons.npz",
        "notes.json",
        "trouve.lignes",
    ];
    // (Ce qu'entendent ses matrices reste où l'étude l'a écrit : ici, à côté de ses notes.)
    let notes = essai.notes().into_iter();
    let petites: Vec<String> = notes.filter(|nom| !nom.contains("-legere.entendu")).collect();
    assert_eq!(
        (petites, essai.entendus().len()),
        (gardees.map(str::to_string).to_vec(), 1)
    );
    // Rien au processeur : ni lecture des textes, ni version légère.
    let lectures = essai.appels("llama-imatrix");
    assert!(
        lectures.iter().all(|appel| appel["args"][0] == "--help"),
        "{lectures:?}"
    );
    let ecritures = |essai: &Essai| avec_ce_mot(&essai.appels("llama-quantize"), "--tensor-type-file").len();
    assert_eq!(ecritures(&essai), 0);

    let vue = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    let choisi = &vue["forecast"];
    assert_eq!(
        (&vue["file"]["analysis"], &choisi["basis"]),
        (&json!("done"), &json!("measured")),
        "{vue}"
    );
    let cellules = choisi["cells"].clone();
    assert!(cellules[3][2].as_u64() > cellules[0][0].as_u64(), "{choisi}");
    // Chaque taille se range parmi les mélanges connus de l'outil, du plus fidèle au moins fidèle pour ce modèle-ci.
    let connues = vue["known"]["versions"].as_array().unwrap();
    assert_eq!((connues.len(), &connues[0]["name"]), (5, &json!("Q8_0")), "{vue}");
    assert!(
        vue["grid"][0]["sizes"][0]["rank"].is_u64() && vue["kinds"]["langues"] == "aux langues",
        "{vue}"
    );
    assert_eq!(vue["layers"]["changed"][3].as_array().unwrap().len(), 3, "{vue}");
    // (Ici, toutes les sortes perdent autant : chaque partie sert un peu à tout.)
    let sert = json!({ "kind": null, "changed": vue["layers"]["changed"][3][0] });
    assert_eq!(vue["layers"]["serves"][3][0], sert, "{vue}");
    // Garder une sorte de texte d'abord redonne un partage aussitôt. (Ici, toutes perdent autant : le même.)
    let mut gardee = demande.clone();
    gardee["priorities"] = json!({ "en": 3 });
    let gardee = essai.poster("/api/lab/preview", gardee).await.corps;
    assert_eq!(gardee["forecast"]["cells"], cellules, "{gardee}");
    // La version s'écrit avec ce qu'entend chaque matrice, et chaque partie se dit, à son type.
    essai.poster("/api/lab/convert", demande).await;
    let finie = essai.finie().await;
    assert_eq!(
        (&finie["state"], &finie["why"]),
        (&json!("done"), &Value::Null),
        "{finie}"
    );
    // Elle a suivi la recette d'un bout à l'autre : elle en porte le nom, et dit ce qu'elle pèse et ce qu'elle vaut.
    let version = PathBuf::from(finie["target"].as_str().unwrap());
    let nom = version.file_name().unwrap().to_str().unwrap();
    let recette = axolithe_models::lab::chat::notes::recette::recette().signature();
    let numero = recette.numero;
    assert!(nom.starts_with(&format!("Petit-{}-", recette.nom)), "{nom}");
    assert_eq!(axolithe_models::lab::chat::base(nom), Some("Petit"));
    assert_eq!(choisi["name"], json!(recette.nom), "{choisi}");
    let marque = axolithe_models::origine::marque(&version).unwrap();
    assert_eq!(marque.recette, Some(recette));
    // Et qui l'a faite : publiée, elle le dit partout où elle va.
    let faite = ["general.quantized_by", "axolithe.version"].map(|cle| dit_de_lui(&version, cle).unwrap());
    assert_eq!(faite, ["Axolithe", axolithe_core::VERSION]);
    ecrit_comme_montre(&version, &cellules);
    let dites = finie["parts"].as_array().unwrap();
    assert_eq!(
        (dites.len(), &dites[0]["layer"]),
        (types_de(&version).len(), &Value::Null),
        "{finie}"
    );
    let derniere = json!({ "layer": 3, "part": "ffn_up", "type": types_de(&version).last().unwrap().1.to_lowercase() });
    assert_eq!(dites.last(), Some(&derniere));
    assert_eq!((&finie["go"], &finie["context"]), (&json!(8), &json!(131_072)));
    let plans = |essai: &Essai| avec_ce_mot(&essai.appels("python"), "--plan").len();
    assert_eq!((plans(&essai), ecritures(&essai)), (2, 0));
    assert_eq!(noms(version.parent().unwrap()), ["Petit-BF16.gguf", nom]);
    // La version écrite, ce qu'entendaient ses matrices reste pour la suivante : des gigaoctets. La place reprise, une autre taille le fait relire,
    // et rien d'autre ne se perd.
    assert_eq!(essai.entendus().len(), 1);
    assert!(essai.lance.etat.lab_chat.carnet().rendre_la_place(None));
    let petites = [
        "etude.json",
        "importance.imatrix",
        "lecons.npz",
        "notes.json",
        "trouve.lignes",
        "versions",
    ];
    assert_eq!(essai.notes(), petites);
    let notes = || {
        let gardees = fs::read(essai.dossier_des_notes().join("notes.json")).unwrap();
        serde_json::from_slice::<Value>(&gardees).unwrap()
    };
    let avant = notes();
    // Sa fiche dit tout ce qu'on en sait, pour un programme : chaque partie, sorte de texte par sorte de texte.
    let fiche = || {
        let sienne = essai.dossier_des_notes().join("versions").join(format!("{nom}.json"));
        fs::read(sienne).map(|lue| serde_json::from_slice::<Value>(&lue).unwrap())
    };
    let dite = fiche().unwrap();
    assert_eq!(
        (&dite["recette"], &dite["arrondi"]),
        (&json!(numero), &json!("fin")),
        "{dite}"
    );
    assert!(
        dite["prevu"]["all"].as_f64() > Some(0.0) && dite["ordinaire"]["all"].as_f64() > Some(0.0),
        "{dite}"
    );
    let q = dite["parties"]
        .as_array()
        .unwrap()
        .iter()
        .find(|une| une["tenseur"] == "blk.3.ffn_up.weight")
        .unwrap();
    assert!(
        q["erreur"].as_f64() > Some(0.0) && q["perd"].as_f64() > Some(0.0),
        "{q}"
    );
    assert_eq!(q["sortes"].as_object().unwrap().len(), 5, "{q}");
    let autre = json!({ "path": original, "go": 9, "context": 131_072 });
    essai.poster("/api/lab/convert", autre).await;
    assert_eq!(essai.finie().await["state"], "done");
    // (La première étude est revenue lire des versions entières ; celle-ci les a déjà.)
    assert_eq!(avec_ce_mot(&essai.appels("python"), "--study").len(), 3);
    assert!(essai.lance.etat.lab_chat.carnet().rendre_la_place(None));
    assert_eq!(
        (essai.notes(), notes() == avant),
        (petites.map(str::to_string).to_vec(), true)
    );
    // (Une version légère qui lit, et la version.)
    assert_eq!((plans(&essai), ecritures(&essai)), (4, 0));
    // Une étude de la recette d'avant n'a pas essayé tous nos types : elle ne dit plus rien, le modèle est à étudier.
    let mut ancienne = avant;
    ancienne["recette"] = json!(numero - 1);
    fs::write(essai.dossier_des_notes().join("notes.json"), ancienne.to_string()).unwrap();
    let vue = essai
        .poster(
            "/api/lab/preview",
            json!({ "path": original, "go": 8, "context": 131_072 }),
        )
        .await
        .corps;
    assert_ne!(vue["file"]["analysis"], json!("done"), "{vue}");
    assert_ne!(vue["forecast"]["basis"], json!("measured"), "{vue}");
    // La fiche part avec sa version.
    fs::remove_file(&version).unwrap();
    essai.lance.etat.lab_chat.carnet().oublier_les_parties();
    assert!(fiche().is_err());
}

async fn livre_en_dossier_les_cartes_l_ecrivent_d_un_trait() {
    let essai = Essai::avec_la_fabrique(&loin_de_l_original()).await;
    let dossier = essai.en_dossier();
    let premier = dossier.join("model-00001-of-00002.safetensors");
    let demande = json!({ "path": premier, "go": 8, "context": 131_072 });
    let mut fil = essai.lance.etat.fil.suivre(None);
    essai.poster("/api/lab/analysis", demande.clone()).await;
    assert_eq!(essai.etudie().await["state"], "done");
    assert_eq!(
        etapes_dites(&mut fil, essai.dites().await).await,
        ["light", "texts", "weights", "parts", "sizes"]
    );
    let vue = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    // Ni place, ni temps, pour un fichier en 16 bits qui ne s'écrit plus.
    let (choisi, seize) = (&vue["forecast"], petit_modele().len() as u64);
    assert_eq!(choisi["basis"], "measured", "{vue}");
    let voulu = choisi["bytes"].as_u64().unwrap() + petite_vision().len() as u64;
    assert!(
        choisi["disk"]["needed"].as_u64().unwrap() < voulu + seize + place_gardee(voulu),
        "{choisi}"
    );
    // Ses tokens sûrs se prévoient avant même qu'elle soit faite : des versions entières ont été lues.
    assert_eq!(choisi["safe"], json!({ "about": 990 }), "{choisi}");
    essai.poster("/api/lab/convert", demande.clone()).await;
    let version = essai.faite().await;
    // L'original tenait sur la carte : il a répondu pendant l'étude, la version répond à son tour, et ses tokens sûrs sont comptés.
    let vue = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    let faite = &vue["forecast"];
    assert_eq!(faite["made"], json!(version), "{faite}");
    assert_eq!(faite["safe"], json!({ "about": 992, "counted": true }), "{faite}");
    assert_eq!(faite["learnt"], json!(0.07), "{faite}");
    let autres = vue["grid"][0]["sizes"].as_array().unwrap().iter();
    let mut autres = autres.filter(|taille| taille["made"].is_null());
    assert!(
        autres.all(|taille| taille["safe"].is_object() && taille["safe"]["counted"].is_null()),
        "{vue}"
    );
    // Elle apprend tant qu'on la laisse faire ; arrêtée là, elle garde ce qu'elle a appris, se compte, et elle est prête.
    fs::remove_file(&version).unwrap();
    let mut studieuse = loin_de_l_original();
    studieuse["apprend"] = json!(true);
    essai.regler(&studieuse);
    essai.poster("/api/lab/convert", demande.clone()).await;
    let etat = essai
        .conversion(|etat| etat["learning"]["step"].as_u64() > Some(2))
        .await;
    assert_eq!(etat["learning"]["gains"][1][1], json!(0.07), "{etat}");
    let route = "/api/generation/conversion/learning";
    let plus_tard = essai.poster(route, json!({ "until": 900 })).await.corps;
    assert_eq!(plus_tard["learning"]["until"], json!(900), "{plus_tard}");
    essai.poster(route, json!({ "until": 0 })).await;
    let version = essai.faite().await;
    let vue = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    let faite = &vue["forecast"];
    assert_eq!(
        (&faite["learnt"], &faite["safe"]["counted"]),
        (&json!(0.07), &json!(true)),
        "{faite}"
    );
    // Une version qui ne sait pas répondre est faite quand même : ses tokens ne sont pas comptés, la prévision reste.
    fs::remove_file(&version).unwrap();
    let mut muette = loin_de_l_original();
    muette["muette"] = json!(true);
    essai.regler(&muette);
    essai.poster("/api/lab/convert", demande.clone()).await;
    let version = essai.faite().await;
    let vue = essai.poster("/api/lab/preview", demande).await.corps;
    let faite = &vue["forecast"];
    assert_eq!(
        (&faite["made"], &faite["safe"]),
        (&json!(version), &json!({ "about": 990 })),
        "{faite}"
    );
    // Les seuls fichiers entiers en 16 bits qu'aurait lus l'outil du moteur n'ont jamais été écrits.
    let appels = essai.appels("python");
    let en_seize = |appel: &&Value| {
        let dits = appel["args"].as_array().unwrap();
        dits[4] != "-"
            && !["--plan", "--study", "--learn", "--outline"]
                .iter()
                .any(|mot| dits.contains(&json!(mot)))
    };
    assert_eq!(appels.iter().filter(en_seize).count(), 0, "{appels:?}");
}

/// Ce qui doit rester libre à côté de ce qui s'écrit.
fn place_gardee(octets: u64) -> u64 {
    place_voulue(octets, 0) - octets
}

async fn une_version_coupee_avec_axolithe_reprend_ou_elle_en_etait() {
    let essai = Essai::avec_la_fabrique(&regle()).await;
    let original = essai.original("Petit-BF16.gguf");
    let demande = json!({ "path": original, "go": 8, "context": 131_072 });
    let commencee = original.with_file_name("Petit-8Go-128K-estimation.gguf.conversion.part");
    // D'une traite, pour comparer.
    essai.poster("/api/lab/convert", demande.clone()).await;
    let version = essai.faite().await;
    let entiere = fs::read(&version).unwrap();
    fs::remove_file(&version).unwrap();
    let mut lente = regle();
    lente["lenteur"] = json!(60);
    essai.regler(&lente);
    let couper = async |essai: Essai, parties: usize| {
        essai.poster("/api/lab/convert", demande.clone()).await;
        let dites = |etat: &Value| etat["parts"].as_array().is_some_and(|dites| dites.len() >= parties);
        essai.conversion(dites).await;
        essai.rouvrir_avec_la_fabrique().await
    };
    // Axolithe se ferme au milieu : ce qui est écrit reste, la page le sait, et la même demande finit le même fichier, même quand un autre
    // programme a pris de la place entre-temps.
    let essai = couper(essai, 4).await;
    poser_la_carte(&essai.lance, carte(8 * GO), GO);
    let deja = fs::metadata(&commencee).unwrap().len();
    let vue = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    assert_eq!(vue["forecast"]["started"], json!(deja), "{vue}");
    essai.regler(&regle());
    let reprise = essai.poster("/api/lab/convert", demande.clone()).await.corps;
    assert!(deja > 0 && reprise["written"] == json!(deja), "{reprise}");
    let finie = essai.finie().await;
    assert_eq!(finie["state"], "done", "{finie}");
    // (La page qui suit celle-ci voit toutes les parties, celles d'avant comprises.)
    assert_eq!(
        finie["parts"].as_array().unwrap().len(),
        types_de(&version).len(),
        "{finie}"
    );
    assert!(fs::read(&version).unwrap() == entiere, "le même fichier");
    fs::remove_file(&version).unwrap();
    // Redemandée par personne, elle s'efface au lancement d'après.
    essai.regler(&lente);
    let essai = couper(essai, 2).await;
    assert!(commencee.exists());
    let essai = essai.rouvrir_avec_la_fabrique().await;
    assert_eq!(noms(original.parent().unwrap()), ["Petit-BF16.gguf"]);
    // Arrêtée par l'utilisateur, elle ne laisse rien.
    essai.poster("/api/lab/convert", demande.clone()).await;
    essai.conversion(|etat| etat["parts"].is_array()).await;
    essai.poster("/api/generation/conversion/cancel", json!({})).await;
    assert_eq!(essai.finie().await["state"], "cancelled");
    assert_eq!(noms(original.parent().unwrap()), ["Petit-BF16.gguf"]);
}

/// Livré en dossier, il garde son étude et sa version commencée, écrite au milieu de ses fichiers.
async fn commencee_dans_son_dossier_une_version_reprend_aussi() {
    let essai = Essai::avec_la_fabrique(&regle()).await;
    let premier = essai.en_dossier().join("model-00001-of-00002.safetensors");
    let demande = json!({ "path": premier, "go": 8, "context": 131_072 });
    essai.poster("/api/lab/analysis", demande.clone()).await;
    assert_eq!(essai.etudie().await["state"], "done");
    let mut lente = regle();
    lente["lenteur"] = json!(60);
    essai.regler(&lente);
    essai.poster("/api/lab/convert", demande.clone()).await;
    let dites = |etat: &Value| etat["parts"].as_array().is_some_and(|dites| dites.len() >= 4);
    essai.conversion(dites).await;
    let essai = essai.rouvrir_avec_la_fabrique().await;
    let vue = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    assert_eq!(vue["file"]["analysis"], "done", "{vue}");
    assert!(vue["forecast"]["started"].as_u64() > Some(0), "{vue}");
    essai.regler(&regle());
    let reprise = essai.poster("/api/lab/convert", demande).await.corps;
    assert_eq!(reprise["written"], vue["forecast"]["started"], "{reprise}");
    assert!(essai.faite().await.is_file());
}

/// Ce que la page lit d'une version qui n'aura pas le nom de la recette : la raison, quand il y en a une.
async fn pourquoi_sans_recette(essai: &Essai, demande: &Value) -> Option<String> {
    let vue = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    assert_eq!(vue["forecast"]["name"], Value::Null, "{vue}");
    let dite = vue["forecast"]["said"].as_str()?;
    let raison = dite.strip_prefix("Faite par l’outil de llama.cpp : ");
    Some(raison.unwrap_or_else(|| panic!("{dite}")).to_string())
}

async fn une_version_sans_la_recette_dit_pourquoi() {
    let essai = Essai::avec_la_fabrique(&regle()).await;
    let demande = json!({ "path": essai.original("Petit-BF16.gguf"), "go": 8, "context": 131_072 });
    // Les cartes la feront, une fois le modèle étudié : rien à expliquer.
    assert_eq!(pourquoi_sans_recette(&essai, &demande).await, None);
    let (cartes, python) = (&essai.lance.etat.moteurs.cartes, &essai.lance.etat.moteur_python);
    let dit = |raison: &str| Some(raison.to_string());

    cartes.poser_un_releve(Vec::new());
    let sans_carte = dit("cet ordinateur n’a pas de carte NVIDIA.");
    assert_eq!(pourquoi_sans_recette(&essai, &demande).await, sans_carte);

    let mut ancienne = carte(8 * GO);
    ancienne.compute_cap = Some(6.1);
    poser_la_carte(&essai.lance, ancienne, 0);
    let trop_ancienne = dit("la recette d’Axolithe demande une RTX 20 ou plus récente.");
    assert_eq!(pourquoi_sans_recette(&essai, &demande).await, trop_ancienne);
    poser_la_carte(&essai.lance, carte(8 * GO), 0);

    let mut reglages = python.reglages_actuels();
    reglages.python = None;
    python.regler(reglages).await;
    let sans_creation = dit("la recette a besoin de ce qu’installe la création d’images.");
    assert_eq!(pourquoi_sans_recette(&essai, &demande).await, sans_creation);
    essai.avec_python().await;
    assert_eq!(pourquoi_sans_recette(&essai, &demande).await, None);
}

/// Les cartes n'ont nulle part où écrire ce qu'elles entendent. L'outil du moteur, qui n'écrit rien, ne s'y met pas à leur place : il y
/// passerait des heures, pour une étude à refaire dès qu'elles le peuvent.
async fn sans_la_place_d_etudier_par_les_cartes_ce_qui_manque_se_dit() {
    let essai = Essai::avec_la_fabrique(&regle()).await;
    let large = essai.original("Large-BF16.gguf");
    fs::write(&large, faux_atelier::modele_tres_large()).unwrap();
    let demande = json!({ "path": large, "go": 8, "context": 131_072 });
    let refus = essai.poster("/api/lab/analysis", demande.clone()).await.corps;
    assert_eq!(refus["code"], "conversion-place", "{refus}");
    assert!(avec_ce_mot(&essai.appels("llama-imatrix"), "--dkl-probe").is_empty());
    // La page l'annonçait : ce qu'il faut, à côté de ce qui reste.
    let vue = essai.poster("/api/lab/preview", demande).await.corps;
    let place = &vue["study"];
    assert!(place["bytes"].as_u64() > place["free"].as_u64(), "{place}");
}

/// L'outil du moteur étudie à la place des cartes, la page dit pourquoi, et rien ne leur est redemandé avant que ce moteur ne change.
async fn un_moteur_inconnu_se_dit_et_ne_s_essaie_qu_une_fois() {
    let mut reglage = regle();
    reglage["moteur_inconnu"] = json!("ggml_tensor : 376 octets, 336 attendus");
    let essai = Essai::avec_la_fabrique(&reglage).await;
    let demande = json!({ "path": essai.original("Petit-BF16.gguf"), "go": 8, "context": 131_072 });
    essai.poster("/api/lab/analysis", demande.clone()).await;
    let fin = essai.etudie().await;
    assert_eq!((&fin["state"], &fin["error"]), (&json!("done"), &json!("")), "{fin}");
    let inconnu = Some("Axolithe ne connaît pas encore ce moteur-ci.".to_string());
    assert_eq!(pourquoi_sans_recette(&essai, &demande).await, inconnu);
    // Rouvert, il s'en souvient : son étude reste bonne, et la version se fait sans rien demander aux cartes.
    let essai = essai.rouvrir_avec_la_fabrique().await;
    let vue = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    assert_eq!(vue["file"]["analysis"], "done", "{vue}");
    assert_eq!(pourquoi_sans_recette(&essai, &demande).await, inconnu);
    let avant = essai.appels("python").len();
    essai.poster("/api/lab/convert", demande.clone()).await;
    let version = essai.faite().await;
    assert_eq!(axolithe_models::origine::marque(&version).unwrap().recette, None);
    assert_eq!(essai.appels("python").len(), avant);
    // Le moteur se met à jour : les cartes l'essaieront de nouveau, et il n'y a plus rien à expliquer.
    fs::remove_file(&version).unwrap();
    let outil = essai
        .moteur()
        .join(format!("llama-quantize{}", std::env::consts::EXE_SUFFIX));
    let mut neuf = fs::read(&outil).unwrap();
    neuf.push(0);
    fs::write(&outil, neuf).unwrap();
    assert_eq!(pourquoi_sans_recette(&essai, &demande).await, None);
    let vue = essai.poster("/api/lab/preview", demande).await.corps;
    assert_eq!(vue["file"]["analysis"], "none", "{vue}");
}

/// Un llama.cpp qui ne se sert pas des cartes NVIDIA : elles ne peuvent rien y lire.
async fn un_moteur_sans_cuda_se_dit_aussi() {
    let mut reglage = regle();
    reglage["moteur_inconnu"] = json!("sans CUDA");
    let essai = Essai::avec_la_fabrique(&reglage).await;
    let demande = json!({ "path": essai.original("Petit-BF16.gguf"), "go": 8, "context": 131_072 });
    essai.etudier(&demande).await;
    let dit = "ce moteur-ci ne se sert pas des cartes NVIDIA.".to_string();
    assert_eq!(pourquoi_sans_recette(&essai, &demande).await, Some(dit));
}

/// Même la plus légère de ses versions ne tient pas sur la carte : elle ne peut pas lire nos textes. L'outil du moteur l'étudie, son étude
/// est la bonne, et la page dit pourquoi.
async fn trop_gros_pour_les_cartes_l_outil_le_fait_et_la_page_le_dit() {
    let essai = Essai::avec_la_fabrique(&regle()).await;
    poser_la_carte(&essai.lance, carte(5 * GO / 2), 0);
    let demande = json!({ "path": essai.original("Petit-BF16.gguf"), "go": 8, "context": 131_072 });
    let trop_gros = Some("même réduit, ce modèle ne tient pas sur la carte de cet ordinateur.".to_string());
    assert_eq!(pourquoi_sans_recette(&essai, &demande).await, trop_gros);
    essai.etudier(&demande).await;
    let vue = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    assert_eq!(vue["file"]["analysis"], "done", "{vue}");
    assert_eq!(pourquoi_sans_recette(&essai, &demande).await, trop_gros);
    essai.poster("/api/lab/convert", demande).await;
    assert_eq!(recette_de(&essai.faite().await), None);
}

/// La mémoire manque une fois, au milieu d'une étude puis d'une version : un programme neuf reprend où l'autre en était, et personne n'a rien à
/// faire.
async fn la_memoire_manque_une_fois_et_personne_n_a_rien_a_faire() {
    let mut reglage = regle();
    (reglage["manque"], reglage["manque_fois"]) = (json!("memory"), json!(2));
    reglage["manque_a"] = json!("etude");
    let essai = Essai::avec_la_fabrique(&reglage).await;
    let demande = json!({ "path": essai.original("Petit-BF16.gguf"), "go": 8, "context": 131_072 });
    essai.etudier(&demande).await;
    (reglage["manque_a"], reglage["manque_fois"]) = (json!("ecriture"), json!(4));
    essai.regler(&reglage);
    essai.reduire(&demande).await;
    essai.rien_au_processeur();
}

/// La mémoire manque, ou le disque, ou personne ne sait quoi : l'étude s'arrête et le dit. Rien ne part au processeur, et la même demande
/// reprend.
async fn une_etude_qui_rate_s_arrete_le_dit_et_reprend() {
    let essai = Essai::avec_la_fabrique(&regle()).await;
    let demande = json!({ "path": essai.original("Petit-BF16.gguf"), "go": 8, "context": 131_072 });
    for (quoi, dit) in [
        (
            "memory",
            "La mémoire a manqué pour étudier Petit-BF16.gguf : relancez l’analyse, elle reprendra là où elle s’est arrêtée.",
        ),
        (
            "disk",
            "Le disque n’a plus assez de place : libérez-en, puis relancez l’analyse.",
        ),
        ("rien", "Petit-BF16.gguf n’a pas pu être étudié."),
    ] {
        for a in ["etude", "versions"] {
            let mut reglage = regle();
            (reglage["manque"], reglage["manque_a"]) = (json!(quoi), json!(a));
            essai.regler(&reglage);
            essai.poster("/api/lab/analysis", demande.clone()).await;
            let fin = essai.etudie().await;
            assert_eq!(
                (&fin["state"], &fin["error"]),
                (&json!("error"), &json!(dit)),
                "{quoi}, {a} : {fin}"
            );
        }
    }
    essai.rien_au_processeur();
    essai.regler(&regle());
    essai.etudier(&demande).await;
    essai.rien_au_processeur();
    essai.reduire(&demande).await;
}

/// De même pour une version : ce qui en est écrit reste, et la même demande finit le même fichier.
async fn une_version_qui_rate_s_arrete_le_dit_et_reprend() {
    let essai = Essai::avec_la_fabrique(&regle()).await;
    let original = essai.original("Petit-BF16.gguf");
    let demande = json!({ "path": original, "go": 8, "context": 131_072 });
    essai.etudier(&demande).await;
    let version = essai.reduire(&demande).await;
    let entiere = fs::read(&version).unwrap();
    let siens = noms(original.parent().unwrap());
    for (quoi, dit) in [
        (
            "memory",
            "La mémoire a manqué pour écrire cette version : relancez-la, elle reprendra là où elle s’est arrêtée.",
        ),
        (
            "disk",
            "Le disque n’a plus assez de place : libérez-en, puis relancez votre version, elle reprendra là où elle s’est arrêtée.",
        ),
        (
            "rien",
            "Votre version n’a pas pu s’écrire : relancez-la, elle reprendra là où elle s’est arrêtée.",
        ),
    ] {
        fs::remove_file(&version).unwrap();
        let mut reglage = regle();
        (reglage["manque"], reglage["manque_a"]) = (json!(quoi), json!("ecriture"));
        essai.regler(&reglage);
        essai.poster("/api/lab/convert", demande.clone()).await;
        let fin = essai.finie().await;
        assert_eq!(
            (&fin["state"], &fin["error"]),
            (&json!("error"), &json!(dit)),
            "{quoi} : {fin}"
        );
        let vue = essai.poster("/api/lab/preview", demande.clone()).await.corps;
        assert!(vue["forecast"]["started"].as_u64() > Some(0), "{vue}");
        essai.regler(&regle());
        let reprise = essai.poster("/api/lab/convert", demande.clone()).await.corps;
        assert_eq!(reprise["written"], vue["forecast"]["started"], "{reprise}");
        assert_eq!(essai.faite().await, version);
        assert!(fs::read(&version).unwrap() == entiere, "{quoi} : le même fichier");
        assert_eq!(noms(original.parent().unwrap()), siens);
    }
    essai.rien_au_processeur();
    // Une autre demandée à sa place : ce qui en était écrit s'en va.
    fs::remove_file(&version).unwrap();
    let mut reglage = regle();
    (reglage["manque"], reglage["manque_a"]) = (json!("memory"), json!("ecriture"));
    essai.regler(&reglage);
    essai.poster("/api/lab/convert", demande).await;
    assert_eq!(essai.finie().await["state"], "error");
    essai.regler(&regle());
    let autre = json!({ "path": original, "go": 9, "context": 131_072 });
    let autre = essai.reduire(&autre).await;
    let autre = autre.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(noms(original.parent().unwrap()), ["Petit-BF16.gguf".to_string(), autre]);
}

/// Coupée pendant le dernier de ses travaux, la lecture de versions entières : la version légère qui lit est à refaire, rien d'autre. Et
/// rien ne part au processeur.
async fn coupee_pendant_les_versions_entieres_une_etude_reprend() {
    let mut lente = regle();
    lente["lenteur"] = json!(60);
    let essai = Essai::avec_la_fabrique(&lente).await;
    let premier = essai.en_dossier().join("model-00001-of-00002.safetensors");
    let demande = json!({ "path": premier, "go": 8, "context": 131_072 });
    let jusqu_aux_versions = async |essai: &Essai| {
        essai.poster("/api/lab/analysis", demande.clone()).await;
        let etat = essai
            .etude(|etat| etat["step"] == "sizes" || etat["state"] == "error")
            .await;
        assert_eq!(etat["state"], "running", "{etat}");
    };
    // Arrêtée par l'utilisateur, puis coupée avec Axolithe.
    jusqu_aux_versions(&essai).await;
    essai.poster("/api/lab/analysis/cancel", json!({})).await;
    assert_eq!(essai.etudie().await["state"], "cancelled");
    jusqu_aux_versions(&essai).await;
    let essai = essai.rouvrir_avec_la_fabrique().await;
    essai.regler(&regle());
    essai.etudier(&demande).await;
    essai.rien_au_processeur();
    essai.reduire(&demande).await;
}

/// Les données sur un disque presque plein, le modèle sur un autre : ce qu'une étude écrit de gros va près du modèle, y attend une version,
/// et ne change rien à ce que le modèle est. Coupée, elle se retrouve.
async fn le_disque_des_donnees_presque_plein_l_etude_va_au_bout() {
    let mut lente = regle();
    lente["lenteur"] = json!(60);
    let essai = Essai::avec_la_fabrique(&lente).await;
    essai.disques(GO, 100 * GO);
    let dossier = essai.en_dossier();
    let siens = noms(&dossier);
    let demande = json!({ "path": dossier.join("model-00001-of-00002.safetensors"), "go": 8, "context": 131_072 });
    essai.poster("/api/lab/analysis", demande.clone()).await;
    let sondee = |etat: &Value| {
        etat["parts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|une| une["changed"].is_f64())
    };
    essai.etude(sondee).await;
    essai.poster("/api/lab/preview", demande.clone()).await;
    let essai = essai.rouvrir_avec_la_fabrique().await;
    essai.disques(GO, 100 * GO);
    essai.regler(&regle());
    essai.etudier(&demande).await;
    // Rien n'a semblé changer au modèle : il n'a qu'un dossier de notes.
    let lab = noms(&essai.racine.path().join("donnees").join("lab"));
    assert_eq!(lab.len(), 1, "{lab:?}");
    let entendus = essai.entendus();
    assert!(entendus.len() == 1 && entendus[0].starts_with(&dossier), "{entendus:?}");
    // La version s'en sert, et la suivante s'en servira ; l'utilisateur en reprend la place, et plus rien n'en reste.
    let version = essai.reduire(&demande).await;
    assert_eq!(essai.entendus(), entendus);
    let vue = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    let garde = vue["file"]["kept"].clone();
    assert!(garde.as_u64() > Some(0), "{vue}");
    let rendre = async || essai.poster("/api/lab/release", demande.clone()).await.corps["freed"].clone();
    assert_eq!((rendre().await, rendre().await), (garde, json!(0)));
    assert_eq!(essai.entendus(), Vec::<PathBuf>::new());
    let vue = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    assert_eq!(
        (&vue["file"]["kept"], &vue["file"]["analysis"]),
        (&Value::Null, &json!("done"))
    );
    let mut attendus = siens;
    attendus.extend([
        version.file_name().unwrap().to_string_lossy().into_owned(),
        "mmproj-Grand-4B-16bits.gguf".into(),
    ]);
    attendus.sort();
    assert_eq!(noms(&dossier), attendus);
}

/// Coupée, une étude a déjà des gigaoctets sur le disque : ce qu'il lui faut encore, c'est le reste.
async fn reprendre_une_etude_ne_demande_que_la_place_du_reste() {
    let mut lente = regle();
    lente["lenteur"] = json!(60);
    let essai = Essai::avec_la_fabrique(&lente).await;
    let premier = essai.en_dossier().join("model-00001-of-00002.safetensors");
    let demande = json!({ "path": premier, "go": 8, "context": 131_072 });
    let voulue = async |essai: &Essai| {
        let vue = essai.poster("/api/lab/preview", demande.clone()).await.corps;
        vue["study"]["bytes"].as_u64().unwrap()
    };
    let toute = voulue(&essai).await;
    essai.poster("/api/lab/analysis", demande.clone()).await;
    essai.etude(|etat| etat["step"] == "sizes").await;
    let essai = essai.rouvrir_avec_la_fabrique().await;
    // (Ce que la fausse fabrique a écrit pèse une ligne : il en pèse maintenant comme un vrai.)
    let entendu = essai.entendus().remove(0);
    let deja = 900_000;
    fs::File::options()
        .write(true)
        .open(&entendu)
        .unwrap()
        .set_len(deja)
        .unwrap();
    let reste = voulue(&essai).await;
    assert_eq!(reste, toute - deja);
    let etudier = async || essai.poster("/api/lab/analysis", demande.clone()).await.corps["code"].clone();
    essai.un_seul_disque(place_voulue(reste, 0) - 1);
    assert_eq!(etudier().await, json!("conversion-place"));
    essai.un_seul_disque(place_voulue(reste, 0));
    essai.regler(&regle());
    essai.etudier(&demande).await;
}

/// Une autre taille d'un modèle déjà fait n'étudie rien, et ne relit rien. Et une version apprend de son original quand on le demande : quand
/// elle n'a pas pu la première fois, elle dit pourquoi.
async fn une_version_apprend_quand_on_le_redemande() {
    let mut sans = loin_de_l_original();
    sans["sans_lecon"] = json!("memory");
    let essai = Essai::avec_la_fabrique(&sans).await;
    let original = essai.original("Petit-BF16.gguf");
    let demande = json!({ "path": original, "go": 8, "context": 131_072 });
    essai.etudier(&demande).await;
    let etudes = || avec_ce_mot(&essai.appels("python"), "--study").len();
    let avant = etudes();
    let version = essai.reduire(&demande).await;
    essai
        .reduire(&json!({ "path": original, "go": 9, "context": 131_072 }))
        .await;
    assert_eq!(etudes(), avant);
    let vue = async || essai.poster("/api/lab/preview", demande.clone()).await.corps["forecast"].clone();
    let faite = vue().await;
    let dit = faite["unlearnt"].as_str().unwrap_or_default();
    assert!(dit.contains("la mémoire a manqué"), "{faite}");
    assert_eq!(
        (&faite["teachable"], &faite["learnt"]),
        (&json!(true), &Value::Null),
        "{faite}"
    );
    // La mémoire est revenue : elle apprend, sans que rien ne s'étudie ni ne s'écrive de nouveau.
    essai.regler(&loin_de_l_original());
    let ecritures = || avec_ce_mot(&essai.appels("python"), "--plan").len();
    let ecrites = ecritures();
    let lecon = json!({ "path": original, "target": version });
    for appris in [0.07, 1.0 - 0.93 * 0.93] {
        let lancee = essai.poster("/api/lab/learn", lecon.clone()).await;
        assert_eq!(lancee.statut, 202, "{}", lancee.corps);
        assert_eq!(
            (&lancee.corps["target"], &lancee.corps["go"]),
            (&json!(version), &json!(8))
        );
        assert_eq!(essai.faite().await, version);
        let faite = vue().await;
        let sien = faite["learnt"].as_f64().unwrap_or_default();
        assert!((sien - appris).abs() < 1e-9 && faite["unlearnt"].is_null(), "{faite}");
    }
    assert_eq!((etudes(), ecritures()), (avant, ecrites));
    // Une étude d'avant n'a pas gardé ce que l'original répondait : nos textes se relisent une fois, et c'est gardé.
    let carnet = essai.lance.etat.lab_chat.carnet();
    fs::remove_file(essai.dossier_des_notes().join("lecons.npz")).unwrap();
    assert!(carnet.rendre_la_place(None));
    for relues in [1, 1] {
        essai.poster("/api/lab/learn", lecon.clone()).await;
        essai.faite().await;
        assert_eq!(etudes(), avant + relues);
    }
    // Arrêtée avant d'avoir commencé, elle reste ce qu'elle était ; et une version d'un autre modèle n'apprend rien de celui-ci.
    let creation = une_creation(&essai).await.unwrap();
    essai.poster("/api/lab/learn", lecon.clone()).await;
    let attend = "La carte est prise : votre version apprendra ensuite.";
    essai.conversion(|etat| etat["why"] == attend).await;
    essai.poster("/api/generation/conversion/cancel", json!({})).await;
    assert_eq!(essai.faite().await, version);
    drop(creation);
    assert!(vue().await["learnt"].as_f64() > Some(0.0));
    let autre = json!({ "path": original, "target": original });
    assert_eq!(
        essai.poster("/api/lab/learn", autre).await.corps["code"],
        "version-absente"
    );
}

/// Une version qui répond déjà comme l'original n'apprend pas d'office : elle se compare à lui, s'il a pu répondre, et c'est tout. Elle le fait
/// si on le lui demande.
async fn une_version_deja_fidele_n_apprend_que_si_on_le_demande() {
    let essai = Essai::avec_la_fabrique(&regle()).await;
    let premier = essai.en_dossier().join("model-00001-of-00002.safetensors");
    let demande = json!({ "path": premier, "go": 8, "context": 131_072 });
    essai.etudier(&demande).await;
    let version = essai.reduire(&demande).await;
    let vue = async || essai.poster("/api/lab/preview", demande.clone()).await.corps["forecast"].clone();
    let faite = vue().await;
    assert_eq!(
        (&faite["teachable"], &faite["needless"]),
        (&json!(true), &json!(true)),
        "{faite}"
    );
    assert!(faite["learnt"].is_null() && faite["unlearnt"].is_null(), "{faite}");
    assert_eq!(faite["safe"]["counted"], true, "{faite}");
    essai
        .poster("/api/lab/learn", json!({ "path": premier, "target": version }))
        .await;
    essai.faite().await;
    let faite = vue().await;
    assert_eq!(
        (&faite["learnt"], &faite["needless"]),
        (&json!(0.07), &Value::Null),
        "{faite}"
    );
}

/// Une taille d'un modèle dont l'utilisateur a repris la place relit d'abord nos textes : la place que cela prend se dit et se demande avant de
/// commencer.
async fn la_place_de_relire_se_demande_avant_de_commencer() {
    let essai = Essai::avec_la_fabrique(&regle()).await;
    let original = essai.original("Petit-BF16.gguf");
    let demande = json!({ "path": original, "go": 8, "context": 131_072 });
    essai.etudier(&demande).await;
    essai.reduire(&demande).await;
    assert!(essai.lance.etat.lab_chat.carnet().rendre_la_place(None));
    let autre = json!({ "path": original, "go": 9, "context": 131_072 });
    let vue = essai.poster("/api/lab/preview", autre.clone()).await.corps;
    let pese = vue["forecast"]["bytes"].as_u64().unwrap();
    let courte = |vue: &Value| {
        let tailles = vue["grid"][0]["sizes"].as_array().unwrap();
        let sienne = tailles.iter().find(|taille| taille["go"] == 9).unwrap();
        (
            sienne["short"].as_u64().unwrap() > 0,
            vue["forecast"]["disk"]["enough"].clone(),
        )
    };
    // De quoi écrire la version, et rien de plus.
    essai.un_seul_disque(place_voulue(pese, 0) + 1000);
    let vue = essai.poster("/api/lab/preview", autre.clone()).await.corps;
    assert_eq!(courte(&vue), (true, json!(false)), "{vue}");
    let lectures = || avec_ce_mot(&essai.appels("python"), "--study").len();
    let avant = lectures();
    let refus = essai.poster("/api/lab/convert", autre.clone()).await.corps;
    assert_eq!(
        (&refus["code"], lectures()),
        (&json!("conversion-place"), avant),
        "{refus}"
    );
    // La place est sur un autre disque : elle s'y lit, et la version s'écrit ici.
    essai.disques(10 * GO, place_voulue(pese, 0) + 1000);
    let vue = essai.poster("/api/lab/preview", autre.clone()).await.corps;
    assert_eq!(courte(&vue), (false, json!(true)), "{vue}");
    essai.reduire(&autre).await;
}

/// L'étude d'un autre modèle tourne : la version l'attend, et le dit. Elle ne s'écrit pas à moitié sans rien dire.
async fn une_deuxieme_taille_attend_l_etude_d_un_autre_modele() {
    let essai = Essai::avec_la_fabrique(&regle()).await;
    let original = essai.original("Petit-BF16.gguf");
    let demande = json!({ "path": original, "go": 8, "context": 131_072 });
    essai.etudier(&demande).await;
    essai.reduire(&demande).await;
    assert!(essai.lance.etat.lab_chat.carnet().rendre_la_place(None));
    let autre = original.with_file_name("Autre-BF16.gguf");
    let mut octets = petit_modele();
    *octets.last_mut().unwrap() = 1;
    fs::write(&autre, octets).unwrap();
    let mut lente = regle();
    lente["lenteur"] = json!(60);
    essai.regler(&lente);
    essai.poster("/api/lab/analysis", json!({ "path": autre })).await;
    essai.etude(|etat| etat["state"] == "running").await;
    let grande = json!({ "path": original, "go": 9, "context": 131_072 });
    essai.poster("/api/lab/convert", grande).await;
    let attend = "Une autre analyse est en cours : votre version s’écrira ensuite.";
    let etat = essai
        .conversion(|etat| etat["why"].is_string() || etat["state"] != "running")
        .await;
    assert_eq!(etat["why"], json!(attend), "{etat}");
    essai.regler(&regle());
    assert!(recette_de(&essai.faite().await).is_some());
    let etude = essai.lire("/api/lab/analysis").await;
    assert_eq!(
        (&etude["state"], &etude["path"]),
        (&json!("done"), &json!(original)),
        "{etude}"
    );
    let vue = essai.poster("/api/lab/preview", json!({ "path": autre })).await.corps;
    assert_eq!(vue["file"]["analysis"], "done", "{vue}");
    essai.rien_au_processeur();
}

/// Nos textes ne peuvent pas se relire : la version s'arrête et le dit. L'étude déjà faite, elle, ne bouge pas, et rien ne part au
/// processeur.
async fn une_relecture_qui_rate_garde_l_etude() {
    let essai = Essai::avec_la_fabrique(&regle()).await;
    let original = essai.original("Petit-BF16.gguf");
    let demande = json!({ "path": original, "go": 8, "context": 131_072 });
    essai.etudier(&demande).await;
    essai.reduire(&demande).await;
    assert!(essai.lance.etat.lab_chat.carnet().rendre_la_place(None));
    let gardees = || {
        ["notes.json", "importance.imatrix", "trouve.lignes"].map(|nom| {
            let sien = essai.dossier_des_notes().join(nom);
            (
                fs::read(&sien).unwrap(),
                fs::metadata(&sien).unwrap().modified().unwrap(),
            )
        })
    };
    let avant = gardees();
    let mut reglage = regle();
    (reglage["manque"], reglage["manque_a"]) = (json!("memory"), json!("etude"));
    essai.regler(&reglage);
    let grande = json!({ "path": original, "go": 9, "context": 131_072 });
    essai.poster("/api/lab/convert", grande.clone()).await;
    let fin = essai.finie().await;
    let dit = "La mémoire a manqué pour étudier Petit-BF16.gguf : relancez l’analyse, elle reprendra là où elle s’est arrêtée.";
    assert_eq!((&fin["state"], &fin["error"]), (&json!("error"), &json!(dit)), "{fin}");
    essai.rien_au_processeur();
    assert!(gardees() == avant, "l'étude n'a pas bougé");
    essai.regler(&regle());
    essai.reduire(&grande).await;
    assert!(gardees() == avant, "relue, l'étude n'a pas bougé non plus");
}

/// La carte est prise quand la version doit relire nos textes : c'est ce qui se dit, pas qu'elle les relit.
async fn une_relecture_dit_ce_qu_elle_attend() {
    let essai = Essai::avec_la_fabrique(&regle()).await;
    let original = essai.original("Petit-BF16.gguf");
    let demande = json!({ "path": original, "go": 8, "context": 131_072 });
    essai.etudier(&demande).await;
    essai.reduire(&demande).await;
    assert!(essai.lance.etat.lab_chat.carnet().rendre_la_place(None));
    let creation = une_creation(&essai).await.unwrap();
    let grande = json!({ "path": original, "go": 9, "context": 131_072 });
    essai.poster("/api/lab/convert", grande).await;
    essai.etude(|etat| etat["state"] == "waiting").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let etat = essai.lire("/api/generation/conversion").await;
    assert_eq!(
        etat["why"], "La carte est prise : votre version s’écrira ensuite.",
        "{etat}"
    );
    let mut fil = essai.lance.etat.fil.suivre(None);
    drop(creation);
    assert!(recette_de(&essai.faite().await).is_some());
    let relit = "Le modèle relit d’abord quelques textes.";
    let dites = conversions_dites(&mut fil).await;
    assert!(dites.iter().any(|etat| etat["why"] == relit), "{dites:?}");
}

/// Une version se sert de ce qu'entendent les matrices de son modèle : la place qui manque à un autre ne le lui retire pas.
async fn personne_n_efface_ce_dont_une_version_se_sert() {
    let essai = Essai::avec_la_fabrique(&regle()).await;
    let original = essai.original("Petit-BF16.gguf");
    let demande = json!({ "path": original, "go": 8, "context": 131_072 });
    essai.etudier(&demande).await;
    let creation = une_creation(&essai).await.unwrap();
    essai.poster("/api/lab/convert", demande).await;
    // Elle attend la carte.
    essai.conversion(|etat| etat["why"].is_string()).await;
    let carnet = essai.lance.etat.lab_chat.carnet();
    assert!(!carnet.rendre_la_place(None));
    assert_eq!(essai.entendus().len(), 1);
    drop(creation);
    assert!(recette_de(&essai.faite().await).is_some());
    // Elle est écrite : elle le rend, si la place manque encore.
    assert!(carnet.rendre_la_place(None));
    assert_eq!(essai.entendus().len(), 0);
}

/// La version est entière sur le disque, et le moteur tombe net pendant qu'elle répond : elle reste, ses tokens ne sont pas comptés.
async fn une_version_entiere_reste_quand_le_moteur_tombe_en_la_lisant() {
    let mut reglage = regle();
    reglage["tombe"] = json!(true);
    let essai = Essai::avec_la_fabrique(&reglage).await;
    let original = essai.original("Petit-BF16.gguf");
    let demande = json!({ "path": original, "go": 8, "context": 131_072 });
    essai.etudier(&demande).await;
    let version = essai.reduire(&demande).await;
    let plans = avec_ce_mot(&essai.appels("python"), "--plan");
    assert_eq!(plans.len(), 1, "{plans:?}");
    essai.rien_au_processeur();
    let nom = version.file_name().unwrap().to_str().unwrap();
    assert_eq!(noms(original.parent().unwrap()), ["Petit-BF16.gguf", nom]);
    let vue = essai.poster("/api/lab/preview", demande).await.corps;
    let faite = &vue["forecast"];
    assert_eq!(faite["made"], json!(version), "{faite}");
    assert!(
        faite["safe"].is_object() && faite["safe"]["counted"].is_null(),
        "{faite}"
    );
}

/// Arrêtée pendant qu'elle écrit la version légère qui lira nos textes : rien n'en reste, ni elle, ni ce qui se note à côté d'elle.
async fn une_etude_arretee_ne_laisse_aucun_gros_fichier() {
    let mut lente = regle();
    lente["lenteur"] = json!(60);
    let essai = Essai::avec_la_fabrique(&lente).await;
    let premier = essai.en_dossier().join("model-00001-of-00002.safetensors");
    essai.poster("/api/lab/analysis", json!({ "path": premier })).await;
    let notes = || -> Vec<PathBuf> {
        let siens = fichiers(essai.racine.path()).into_iter();
        siens
            .filter(|chemin| chemin.to_string_lossy().contains("-legere."))
            .collect()
    };
    let debut = Instant::now();
    while notes().len() < 3 {
        assert!(debut.elapsed() < AU_PLUS, "{:?}", notes());
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    essai.poster("/api/lab/analysis/cancel", json!({})).await;
    assert_eq!(essai.etudie().await["state"], "cancelled");
    assert_eq!(notes(), Vec::<PathBuf>::new());
}

async fn une_etude_arretee_ou_ratee_reprend_ou_elle_en_etait() {
    let mut reglage = regle();
    // (Assez lente pour qu'une machine chargée l'arrête avant sa dernière partie.)
    reglage["lenteur"] = json!(500);
    let essai = Essai::nouveau(&reglage).await;
    let original = essai.original("Petit-BF16.gguf");
    let demande = json!({ "path": original });
    essai.poster("/api/lab/analysis", demande.clone()).await;
    let encore = essai.poster("/api/lab/analysis", demande.clone()).await;
    assert_eq!(encore.corps["code"], "lab-etude-en-cours", "{}", encore.corps);
    let en_cours = essai.etude(|etat| etat["parts"].as_array().unwrap().len() > 1).await;
    assert_eq!(
        (&en_cours["step"], &en_cours["of"]),
        (&json!("parts"), &json!(13)),
        "{en_cours}"
    );
    assert!(en_cours["remaining"].is_u64(), "{en_cours}");
    let vue = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    assert_eq!(vue["file"]["analysis"], "running");
    essai.poster("/api/lab/analysis/cancel", json!({})).await;
    assert_eq!(essai.etudie().await["state"], "cancelled");
    // Pas de notes à moitié : la page reste à l'estimation. Ce qui est appris attend, rien de gros.
    assert_eq!(essai.notes(), ["en-cours", "etude.json"]);
    // La mémoire manque au milieu : c'est dit, et rien n'est retenu.
    essai.regler(&json!({ "comptes": regle()["comptes"], "rate": true }));
    essai.poster("/api/lab/analysis", demande.clone()).await;
    let ratee = essai.etudie().await;
    assert_eq!(
        ratee["error"],
        "La mémoire a manqué pour étudier Petit-BF16.gguf : relancez l’analyse, elle reprendra là où elle s’est arrêtée.",
        "{ratee}"
    );
    assert_eq!(essai.notes(), ["en-cours", "etude.json"]);
    let vue = essai.poster("/api/lab/preview", demande.clone()).await.corps;
    assert_eq!(
        (&vue["file"]["analysis"], &vue["forecast"]["basis"]),
        (&json!("none"), &json!("estimate"))
    );
    // À la troisième, elle va au bout ; nos textes n'ont été lus qu'une fois.
    essai.regler(&regle());
    essai.poster("/api/lab/analysis", demande).await;
    assert_eq!(essai.etudie().await["state"], "done");
    let lectures = essai.appels("llama-imatrix");
    let dites = |mot: &str| {
        let dit = |appel: &&Value| appel["args"].as_array().unwrap().contains(&json!(mot));
        lectures.iter().filter(dit).count()
    };
    assert_eq!((dites("--no-ppl"), dites("--dkl-probe")), (1, 3), "{lectures:?}");
    assert_eq!(essai.notes(), ["etude.json", "importance.imatrix", "notes.json"]);
}

/// Une création prend la carte.
async fn une_creation(essai: &Essai) -> Option<Place> {
    let demande = Demande::new(Genre::Creation, &[(Lieu::Carte(0), Acces::Seul)], true);
    essai.lance.etat.file.prendre(demande, Politique::SiLibre).await.ok()
}

async fn une_etude_attend_la_carte_et_la_rend() {
    let essai = Essai::nouveau(&regle()).await;
    let original = essai.original("Petit-BF16.gguf");
    let creation = une_creation(&essai).await.unwrap();
    essai.poster("/api/lab/analysis", json!({ "path": original })).await;
    let attend = essai.etude(|etat| etat["state"] == "waiting").await;
    assert_eq!(attend["why"], "La carte est prise : l’analyse commencera ensuite.");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(essai.lire("/api/lab/analysis").await["state"], "waiting");
    let lances = essai.appels("llama-imatrix");
    assert!(lances.iter().all(|appel| appel["args"][0] == "--help"), "{lances:?}");
    drop(creation);
    assert_eq!(essai.etudie().await["state"], "done");
    assert!(une_creation(&essai).await.is_some(), "la carte est rendue");
}

async fn ce_qui_ne_se_peut_pas_dit_pourquoi() {
    let essai = Essai::nouveau(&regle()).await;
    let original = essai.original("Petit-BF16.gguf");
    let refus = async |go: u64, contexte: u32| {
        let demande = json!({ "path": original, "go": go, "context": contexte });
        essai.poster("/api/lab/convert", demande).await.corps["code"].clone()
    };
    assert_eq!(refus(8, 65_536).await, "lab-contexte-pas-compte");
    // Trop petit, ou inutile : la conversion se fait quand même. Le plus léger dans un cas, 8 bits partout dans l'autre.
    for (contexte, attendu) in [(262_144, "q2_K"), (32_768, "q8_0")] {
        let demande = json!({ "path": original, "go": 8, "context": contexte });
        let lance = essai.poster("/api/lab/convert", demande).await;
        assert_eq!(lance.statut, 202, "{}", lance.corps);
        let ecrits = types_de(&essai.faite().await);
        let libres = ecrits.iter().filter(|(nom, _)| nom != "output_norm.weight");
        assert!(libres.clone().all(|(_, genre)| genre == attendu), "{ecrits:?}");
    }
    // Un modèle que ce moteur ne connaît pas : ses mots.
    let neuf = essai.original("Tout-neuf-F16.gguf");
    essai.regler(&json!({ "inconnue": "tout_neuf" }));
    let mut octets = petit_modele();
    *octets.last_mut().unwrap() = 1;
    fs::write(&neuf, octets).unwrap();
    let vue = essai.poster("/api/lab/preview", json!({ "path": neuf })).await;
    let dit = "llama.cpp ne sait pas ouvrir Tout-neuf-F16.gguf : architecture « tout_neuf »";
    assert_eq!((vue.statut, &vue.corps["error"]), (409, &json!(dit)), "{}", vue.corps);
    // Plus de moteur du tout.
    fs::remove_dir_all(essai.moteur()).unwrap();
    let sans = essai.poster("/api/lab/preview", json!({ "path": original })).await;
    assert_eq!(sans.corps["code"], "lab-chat-sans-moteur", "{}", sans.corps);
}
