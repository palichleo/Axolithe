//! La conversation que le modèle a lue, gardée sur le disque pendant qu'une création prend sa carte : rouvert, il la
//! reprend au lieu de tout relire. Une seule à la fois, effacée au lancement et à la fermeture. Qui le fait céder dit
//! laquelle, par sa place ; elle y est rendue, ou à la 0 s'il n'en a plus autant.
//!
//! Gardée seulement quand la garder et la reprendre va plus vite que la relire, d'après ce que ce modèle a montré ici et
//! la vitesse de ce disque, et quand le disque en a la place. Reprise par le même modèle, le même moteur et les mêmes
//! réglages ; au moindre refus du moteur, tout est relu, sans un mot. Ses images sont gardées avec elle.
//!
//! Mesuré le 23/12 sur une RTX 3090 (llama.cpp b13465) : Qwen 3.5 9B, 27 532 jetons, 1,1 Go : gardés en 0,7 s, repris en
//! 0,4 s, et 23 jetons lus au message suivant au lieu de 27 555 (7,9 s). La réponse est la même.
//!
//! La première est toujours essayée, au plus le temps de la relire : ce qu'elle a vraiment pris décide des suivantes.
//! Trop lente, le disque est mesuré à chaque fois jusqu'à ce qu'il aille mieux : pendant que d'autres programmes
//! écrivent, le même va jusqu'à huit fois moins vite (990 à 1 500 Mo/s au calme, 118 à 249 sinon).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use axolithe_core::Annulation;
use axolithe_core::disque::Place;
use axolithe_core::file::Conversation;
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::options::LireDisque;
use super::porte::Porte;

/// Le nom du fichier dans son dossier.
const FICHIER: &str = "conversation.bin";
/// En dessous, relire ne se sent pas : rien n'est essayé.
pub(super) const SENSIBLE: f64 = 1.0;
/// Ce qui reste libre sur le disque, au moins, une fois un fichier gardé : tant de fois ce qu'il pèse, jamais moins que `RESTE`. Une
/// part du disque seule demandait 85 Go de libre à un disque de 1,7 To pour en garder 0,8.
const FOIS: f64 = 10.0;
const RESTE: f64 = 2.0 * 1024.0 * 1024.0 * 1024.0;
/// Ni plus que cette part du disque : un petit n'a pas à en rester vide.
const PART_LIBRE: f64 = 0.05;
/// Écrits pour mesurer le disque.
const ESSAI_DU_DISQUE: usize = 32 * 1024 * 1024;

/// Ce qu'un modèle ouvert fait de sa conversation.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Ouvert {
    /// Ce qui doit être le même pour qu'elle soit reprise.
    pub cle: String,
    /// Ce qui doit être le même pour qu'un début le soit (debut.rs).
    pub modele: String,
    /// La place d'un jeton, en octets.
    pub par_jeton: f64,
    /// Ce qui devine ses mots suivants est ouvert avec lui : sans lui, ou avec lui en plus, le moteur refuse la conversation.
    pub devine: bool,
}

impl Ouvert {
    /// Le même, lu avec ces LoRA (`lora::Charges::empreinte`) : ni sa conversation ni son début ne valent avec d'autres,
    /// ni à une autre force. Vide : sans eux.
    pub(super) fn avec(mut self, loras: &str) -> Self {
        if !loras.is_empty() {
            self.cle.push_str(loras);
            let modele = Sha256::digest(format!("{} {loras}", self.modele));
            self.modele = hex::encode(&modele[..8]);
        }
        self
    }
}

/// Une conversation gardée, et ce que la relire aurait pris.
#[derive(Debug, Clone, PartialEq)]
struct Gardee {
    elle: Conversation,
    cle: String,
    devine: bool,
    relire: Duration,
}

/// Les conversations du modèle de chat sur le disque : une au plus.
pub(super) struct Reprise {
    dossier: PathBuf,
    gardee: Mutex<Option<Gardee>>,
    /// Ce que ce disque a vraiment fait de la dernière, finie ou abandonnée, en octets par seconde ; rien : pas encore vu.
    debit: Mutex<Option<f64>>,
    /// Ce que la dernière gardée pesait de plus que ses jetons : les reprises en arrière d'un modèle hybride.
    en_plus: Mutex<f64>,
    /// `mesurer` ; un essai y met le disque qu'il veut.
    mesurer: fn(&Path) -> std::io::Result<f64>,
    place: LireDisque,
}

pub(super) fn verrou<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// La plus grande vitesse de lecture que ce modèle a montrée, dans ses réponses gardées (jetons lus, secondes…) ou depuis
/// qu'il est ouvert (`vue`) : relire n'est jamais compté plus long qu'il ne sera.
pub(super) fn lecture(reponses: &[[f64; 4]], vue: Option<f64>) -> Option<f64> {
    let vitesses = reponses.iter().map(|[lus, secondes, ..]| lus / secondes);
    vitesses
        .chain(vue)
        .filter(|vitesse| vitesse.is_finite() && *vitesse > 0.0)
        .reduce(f64::max)
}

/// Garder puis reprendre va-t-il plus vite que relire (`relire` secondes) ?
fn vaut(relire: f64, octets: f64, debit: f64) -> bool {
    relire > 2.0 * octets / debit
}

/// Le disque a-t-il la place de `octets` de plus, sans être ensuite presque plein ?
pub(super) fn a_la_place(octets: f64, place: Place) -> bool {
    let reste = (FOIS * octets).max(RESTE).min(place.totale as f64 * PART_LIBRE);
    place.libre as f64 - octets > reste
}

/// Ce que ce disque écrit, en octets par seconde, une fois tout posé dessus.
fn mesurer(dossier: &Path) -> std::io::Result<f64> {
    let chemin = dossier.join("essai.bin");
    let depart = Instant::now();
    let ecrit = std::fs::File::create(&chemin).and_then(|mut fichier| {
        fichier.write_all(&vec![0xA5; ESSAI_DU_DISQUE])?;
        fichier.sync_all()
    });
    let secondes = depart.elapsed().as_secs_f64();
    let efface = std::fs::remove_file(&chemin);
    ecrit.and(efface)?;
    Ok(ESSAI_DU_DISQUE as f64 / secondes.max(0.001))
}

impl Reprise {
    /// Ce qu'un Axolithe fermé d'un coup y a laissé s'en va.
    pub(super) fn new(dossier: PathBuf, place: LireDisque) -> Self {
        let reprise = Reprise {
            dossier,
            gardee: Mutex::new(None),
            debit: Mutex::new(None),
            en_plus: Mutex::new(0.0),
            mesurer,
            place,
        };
        reprise.oublier();
        reprise
    }

    /// Le dossier donné au moteur, créé s'il manque.
    pub(super) fn dossier(&self) -> Option<&Path> {
        std::fs::create_dir_all(&self.dossier).ok()?;
        Some(&self.dossier)
    }

    /// Une conversation attend : le modèle qui la tenait avait-il de quoi deviner ses mots suivants ?
    pub(super) fn devinait(&self) -> Option<bool> {
        verrou(&self.gardee).as_ref().map(|gardee| gardee.devine)
    }

    /// Plus rien n'est gardé, ni sur le disque.
    pub(super) fn oublier(&self) {
        *verrou(&self.gardee) = None;
        match std::fs::remove_file(self.dossier.join(FICHIER)) {
            Err(erreur) if erreur.kind() != std::io::ErrorKind::NotFound => {
                tracing::warn!("Conversation gardée non effacée : {erreur}");
            }
            Ok(()) | Err(_) => {}
        }
        // Son dossier aussi, quand il ne tient rien d'autre (debut.rs).
        let _ = std::fs::remove_dir(&self.dossier);
    }

    /// Ce que ce disque écrit en ce moment, en octets par seconde.
    async fn mesure(&self) -> Option<f64> {
        let (dossier, mesurer) = (self.dossier()?.to_path_buf(), self.mesurer);
        let mesure = tokio::task::spawn_blocking(move || mesurer(&dossier)).await;
        mesure.ok()?.ok()
    }

    /// Garder et reprendre `octets` va-t-il plus vite que relire ? D'après ce que ce disque en a déjà fait ; s'il était
    /// trop lent, d'après ce qu'il fait en ce moment. Jamais vu, on essaie : une sauvegarde trop lente coûte quelques
    /// secondes une fois, une sauvegarde refusée coûte une relecture à chaque création.
    async fn y_gagne(&self, relire: f64, octets: f64) -> Result<(), String> {
        let deja_fait = *verrou(&self.debit);
        if deja_fait.is_none_or(|debit| vaut(relire, octets, debit)) {
            return Ok(());
        }
        let debit = self.mesure().await.unwrap_or(0.0);
        if vaut(relire, octets, debit) {
            return Ok(());
        }
        Err(format!(
            "la relire prend {relire:.1} s, l'écrire et la reprendre plus ({:.0} Mo, sur un disque à {:.0} Mo/s)",
            octets / 1e6,
            debit / 1e6
        ))
    }

    /// Un autre est passé à la place de cette conversation (une question de fond, quand le modèle n'en a qu'une) : le moteur l'a
    /// mise en mémoire vive, et l'y reprend quand sa dernière `demande` lui est refaite. Pas s'il lui reste à en relire assez pour
    /// que cela se sente : la création attend. (Un modèle hybride ne repart que de ses points de reprise : 8 720 jetons sur
    /// 19 840, 4,5 s, le 27/12.)
    pub(super) async fn ramener(
        &self,
        porte: &Porte,
        place: u16,
        demande: &Value,
        ouvert: &Ouvert,
        lecture: f64,
    ) -> Result<(), String> {
        let en_plus = *verrou(&self.en_plus);
        let assez = |repris: f64, total: f64| {
            let octets = total * ouvert.par_jeton + en_plus;
            (total - repris) / lecture <= SENSIBLE
                && (self.place)(&self.dossier).is_ok_and(|place| a_la_place(octets, place))
        };
        // Ce qui l'occupe s'en va d'abord : le moteur ne cherche en mémoire vive que pour une place qui ne lui ressemble pas.
        if porte.ranger(place).await && porte.revenir(place, demande, assez).await {
            Ok(())
        } else {
            Err("un autre est passé à sa place ; l'y faire revenir se sentirait, ou le disque n'a pas la place".into())
        }
    }

    /// Garde la conversation que ce moteur tient à cette place, s'il y gagne ; à appeler juste avant de l'arrêter. Rend ce qui
    /// est gardé ; sinon pourquoi rien ne l'est, pour le journal. `lecture` : les jetons qu'il lit par seconde.
    pub(super) async fn garder(
        &self,
        porte: &Porte,
        elle: Conversation,
        ouvert: &Ouvert,
        lecture: f64,
    ) -> Result<String, String> {
        let place = elle.case;
        let jetons = porte.jetons(place).await?;
        let (relire, octets) = (jetons / lecture, jetons * ouvert.par_jeton + *verrou(&self.en_plus));
        if relire <= SENSIBLE {
            return Err(format!(
                "ses {jetons:.0} jetons se relisent en {relire:.1} s, à {lecture:.0} par seconde"
            ));
        }
        if octets <= 0.0 {
            return Err("ce que pèse un de ses jetons n'est pas connu".into());
        }
        if !(self.place)(&self.dossier).is_ok_and(|place| a_la_place(octets, place)) {
            return Err(format!("pas la place sur le disque pour {:.0} Mo", octets / 1e6));
        }
        self.y_gagne(relire, octets).await?;
        self.dossier().ok_or("son dossier ne peut pas être créé")?;
        // Plus long que relire : il n'y gagne rien, et la création attend.
        let relire = Duration::from_secs_f64(relire);
        let depart = Instant::now();
        let garde = porte.action("save", place, FICHIER).timeout(relire).send().await;
        let garde = garde.is_ok_and(|reponse| reponse.status().is_success());
        let pris = depart.elapsed().as_secs_f64().max(0.001);
        *verrou(&self.debit) = Some(octets / pris);
        if !garde {
            return Err(format!("{:.0} Mo pas écrits en {pris:.1} s", octets / 1e6));
        }
        let mut poids = octets;
        if let Ok(infos) = std::fs::metadata(self.dossier.join(FICHIER)) {
            poids = infos.len() as f64;
            *verrou(&self.en_plus) = (poids - jetons * ouvert.par_jeton).max(0.0);
            *verrou(&self.debit) = Some(poids / pris);
        }
        *verrou(&self.gardee) = Some(Gardee {
            elle,
            cle: ouvert.cle.clone(),
            devine: ouvert.devine,
            relire,
        });
        Ok(format!(
            "{jetons:.0} jetons, {:.0} Mo écrits en {pris:.1} s",
            poids / 1e6
        ))
    }

    /// Rend au moteur qui vient de s'ouvrir avec `places` places la conversation gardée, si c'est bien la sienne ; elle n'est
    /// plus sur le disque ensuite, reprise ou non. Dit où elle est ; rien : pas reprise. Le journal dit ce qu'il en est.
    pub(super) async fn rendre(
        &self,
        porte: &Porte,
        places: u16,
        ouvert: Option<&Ouvert>,
        arret: &Annulation,
    ) -> Option<Conversation> {
        let gardee = verrou(&self.gardee).take()?;
        let place = if gardee.elle.case < places { gardee.elle.case } else { 0 };
        let depart = Instant::now();
        let rendue = if ouvert.is_none_or(|ouvert| ouvert.cle != gardee.cle) {
            Err("le modèle, son moteur ou ses réglages ont changé")
        } else {
            tokio::select! {
                rendue = porte.action("restore", place, FICHIER).timeout(gardee.relire).send() => match rendue {
                    Ok(reponse) if reponse.status().is_success() => Ok(()),
                    Ok(_) => Err("le moteur l'a refusée"),
                    Err(_) => Err("le moteur a mis plus de temps que pour la relire"),
                },
                () = arret.annulee() => Err("arrêté entre-temps"),
            }
        };
        self.oublier();
        let pris = depart.elapsed().as_secs_f64();
        match rendue {
            Ok(()) => tracing::info!("Conversation rendue au modèle après la création (place {place}) en {pris:.1} s."),
            Err(raison) => tracing::info!("Conversation pas rendue au modèle après la création : {raison}."),
        }
        rendue.ok().map(|()| Conversation {
            case: place,
            la: true,
            ..gardee.elle
        })
    }
}

#[cfg(test)]
mod essais {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    #[test]
    fn gardee_seulement_quand_relire_couterait_plus() {
        // 25 000 jetons lus à 1 500 par seconde, 640 Mo : un disque rapide, un lent.
        let (relire, octets) = (25_000.0 / 1_500.0, 640e6);
        assert!(vaut(relire, octets, 2e9));
        assert!(vaut(relire, octets, 100e6));
        assert!(!vaut(relire, octets, 50e6));
    }

    #[test]
    fn la_plus_grande_vitesse_montree() {
        assert_eq!(lecture(&[], None), None);
        assert_eq!(lecture(&[[100.0, 0.0, 10.0, 1.0]], None), None);
        let reponses = [
            [50.0, 0.5, 200.0, 4.0],
            [20_000.0, 10.0, 200.0, 4.0],
            [900.0, 1.0, 10.0, 1.0],
        ];
        assert_eq!(lecture(&reponses, None), Some(2_000.0));
        assert_eq!(lecture(&reponses, Some(3_000.0)), Some(3_000.0));
        assert_eq!(lecture(&[], Some(3_000.0)), Some(3_000.0));
    }

    #[test]
    fn le_disque_se_mesure_et_sa_place_se_lit() {
        let dossier = tempfile::tempdir().unwrap();
        assert!(mesurer(dossier.path()).unwrap() > 0.0);
        assert_eq!(std::fs::read_dir(dossier.path()).unwrap().count(), 0, "l'essai s'en va");
        let place = axolithe_core::disque::place(dossier.path()).unwrap();
        assert!(!a_la_place(1e18, place));
    }

    /// Un gros disque à 5 % de libre garde la conversation ; un petit aussi, tant qu'il lui en reste 5 % ; presque plein, aucun.
    #[test]
    fn ce_qui_reste_libre_se_mesure_a_ce_qui_s_ecrit() {
        let place = |libre: f64, totale: f64| Place {
            libre: (libre * 1e9) as u64,
            totale: (totale * 1e9) as u64,
        };
        for (octets, libre, totale, tient) in [
            (0.8, 85.0, 1_700.0, true),
            (0.8, 9.0, 1_700.0, true),
            (0.8, 8.0, 1_700.0, false),
            (0.8, 5.0, 64.0, true),
            (0.8, 3.5, 64.0, false),
            (0.0, 3.0, 1_700.0, true),
            (0.0, 2.0, 1_700.0, false),
        ] {
            assert_eq!(
                a_la_place(octets * 1e9, place(libre, totale)),
                tient,
                "{octets} {libre} {totale}"
            );
        }
    }

    /// Un moteur qui tient 13 000 jetons, et garde ou reprend sa conversation dans ce dossier. `lent` : il n'écrit pas
    /// dans le temps donné.
    async fn moteur(dossier: PathBuf, lent: Arc<AtomicBool>) -> u16 {
        use axum::routing::{get, post};
        let slots = serde_json::json!([{ "is_processing": false, "n_prompt_tokens": 13_000 }]).to_string();
        let slot = move |uri: axum::http::Uri| async move {
            let fichier = dossier.join(FICHIER);
            let fait = if uri.query() == Some("action=save") {
                if lent.load(Ordering::SeqCst) {
                    std::future::pending::<()>().await;
                }
                std::fs::write(&fichier, "la conversation").is_ok()
            } else {
                fichier.is_file()
            };
            if fait {
                axum::http::StatusCode::OK
            } else {
                axum::http::StatusCode::BAD_REQUEST
            }
        };
        let routes = axum::Router::new()
            .route("/slots", get(|| async { slots }))
            .route("/slots/0", post(slot));
        let ecoute = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = ecoute.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(ecoute, routes).await });
        port
    }

    /// Des créations de suite sur la carte du modèle, rouvert après chacune : un disque occupé un moment ne le prive pas
    /// de sa conversation à toutes les suivantes.
    #[tokio::test]
    async fn un_disque_occupe_un_moment_ne_prive_pas_de_reprise() {
        const OCCUPE: fn(&Path) -> std::io::Result<f64> = |_| Ok(118e6);
        const CALME: fn(&Path) -> std::io::Result<f64> = |_| Ok(1e9);
        const TOTALE: u64 = 500_000_000_000;
        let racine = tempfile::tempdir().unwrap();
        // Le disque de l'essai, pas celui de l'ordinateur : presque plein, il ne garderait rien.
        let disque = |libre: u64| -> LireDisque { Arc::new(move |_| Ok(Place { libre, totale: TOTALE })) };
        let mut reprise = Reprise::new(racine.path().join("gardee"), disque(TOTALE / 2));
        let lent = Arc::new(AtomicBool::new(false));
        let port = moteur(reprise.dossier().unwrap().to_path_buf(), lent.clone()).await;
        let client = axolithe_net::client_local().unwrap();
        let porte = Porte {
            client,
            port,
            cle: String::new(),
        };
        // Comme Qwen 4 : un demi-Go à écrire. Lu assez vite pour que l'essai n'attende pas : 1,1 s à relire.
        let ouvert = Ouvert {
            cle: "qwen".to_string(),
            modele: String::new(),
            par_jeton: 40_000.0,
            devine: false,
        };
        let (lecture, arret) = (12_000.0, Annulation::new());
        let elle = Conversation {
            case: 0,
            qui: 7,
            la: true,
        };
        // Jamais vu : essayé, même sur un disque occupé.
        reprise.mesurer = OCCUPE;
        assert!(
            reprise.garder(&porte, elle, &ouvert, lecture).await.is_ok(),
            "la première"
        );
        assert!(reprise.rendre(&porte, 1, Some(&ouvert), &arret).await.is_some());
        // Il a déjà fait mieux : le mauvais moment ne compte pas.
        *verrou(&reprise.debit) = Some(1.3e9);
        assert!(
            reprise.garder(&porte, elle, &ouvert, lecture).await.is_ok(),
            "déjà fait"
        );
        assert!(reprise.rendre(&porte, 1, Some(&ouvert), &arret).await.is_some());
        // Trop lente : abandonnée, puis plus essayée tant que le disque est occupé.
        lent.store(true, Ordering::SeqCst);
        *verrou(&reprise.debit) = Some(1.3e9);
        assert!(
            !reprise.garder(&porte, elle, &ouvert, lecture).await.is_ok(),
            "abandonnée"
        );
        lent.store(false, Ordering::SeqCst);
        assert!(
            !reprise.garder(&porte, elle, &ouvert, lecture).await.is_ok(),
            "encore occupé"
        );
        assert!(
            !reprise.rendre(&porte, 1, Some(&ouvert), &arret).await.is_some(),
            "rien à reprendre"
        );
        // De nouveau au calme : gardée, et reprise.
        reprise.mesurer = CALME;
        assert!(reprise.garder(&porte, elle, &ouvert, lecture).await.is_ok(), "au calme");
        assert!(reprise.rendre(&porte, 1, Some(&ouvert), &arret).await.is_some());
        // Presque plein : il n'y écrit rien.
        reprise.place = disque(5_000_000_000);
        assert!(
            !reprise.garder(&porte, elle, &ouvert, lecture).await.is_ok(),
            "presque plein"
        );
    }

    #[test]
    fn ce_qui_restait_d_avant_s_en_va() {
        let racine = tempfile::tempdir().unwrap();
        let dossier = racine.path().join("conversation-gardee");
        std::fs::create_dir_all(&dossier).unwrap();
        std::fs::write(dossier.join(FICHIER), "d'avant").unwrap();
        let reprise = Reprise::new(dossier.clone(), Arc::new(axolithe_core::disque::place));
        assert!(!dossier.exists());
        assert_eq!(reprise.dossier(), Some(dossier.as_path()));
        assert!(dossier.exists());
    }
}
