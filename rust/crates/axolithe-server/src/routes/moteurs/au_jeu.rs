//! La carte rendue quand un autre programme en a besoin (`axolithe_machine::besoin`) et que personne ne se sert de nos moteurs.
//! Une fois par partie : rouvert parce que l'utilisateur écrit, le modèle reste tant que le programme garde l'écran. Le programme
//! fermé ne rouvre rien. Écrire rouvre le modèle, et sa conversation revient du disque (`llama/reprise.rs`).

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use axolithe_core::file::{Acces, Demande, Genre, Lieu, Politique, Rang};
use axolithe_core::{Code, textes};
use axolithe_engines::etat::EtatModele;
use axolithe_engines::llama::Raison;
use axolithe_machine::besoin::{self, Programmes, Siens, Suivi, Vue, juger};
use axolithe_store::preferences;
use axolithe_store::reglages::{self, Cle};

use super::rendre::{Lesquels, rendre};
use crate::etat::Etat;

/// Ce que l'ouverture du modèle de chat a pris, et si un autre programme a sa carte.
#[derive(Debug, Default)]
pub struct Carte(Mutex<Tenue>);

#[derive(Debug, Default, Clone, Copy)]
struct Tenue {
    s_ouvre: Option<Instant>,
    ouverture: Option<Duration>,
    rendue: bool,
}

impl Carte {
    fn tenue<T>(&self, faire: impl FnOnce(&mut Tenue) -> T) -> T {
        faire(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// L'état du modèle de chat vient de changer.
    pub fn suivre(&self, chat: EtatModele) {
        self.tenue(|tenue| match chat {
            EtatModele::Loading => {
                tenue.rendue = false;
                tenue.s_ouvre.get_or_insert_with(Instant::now);
            }
            EtatModele::Ready => {
                tenue.rendue = false;
                if let Some(debut) = tenue.s_ouvre.take() {
                    tenue.ouverture = Some(debut.elapsed());
                }
            }
            EtatModele::Stopped | EtatModele::Stopping | EtatModele::Error => tenue.s_ouvre = None,
        });
    }

    /// Ce que la page en dit, tant que le modèle n'est pas revenu.
    pub fn dite(&self) -> Option<String> {
        self.tenue(|tenue| tenue.rendue)
            .then(|| textes::texte(Code::MoteurCarteRendue, &[]))
    }

    /// Le temps que ce modèle a mis à s'ouvrir : ce qu'il en coûte de le ranger pour rien.
    fn ouverture(&self) -> Option<Duration> {
        self.tenue(|tenue| tenue.ouverture)
    }
}

/// Ce qui se voit de l'autre programme, d'un regard à l'autre.
pub struct Guet {
    suivi: Suivi,
    /// La carte lui a déjà été rendue : le modèle rouvert depuis l'a été par l'utilisateur.
    rendue: bool,
}

impl Guet {
    pub fn new(patience: Duration) -> Guet {
        Guet {
            suivi: Suivi::new(patience),
            rendue: false,
        }
    }

    /// Ce qui se voit à cet instant ; rend la carte s'il le faut et si rien ne travaille. Vrai : elle vient de l'être.
    pub async fn voir(&mut self, etat: &Etat, vue: &Vue, maintenant: Instant) -> bool {
        let vu = juger(vue);
        if !self.suivi.voir(vu, maintenant).rendre {
            self.rendue = false;
            return false;
        }
        let Vue::Programme(programme) = vue else { return false };
        if self.rendue || !vu.rendre {
            return false;
        }
        let a_rendre: Vec<usize> = programme.a_rendre().collect();
        let [chat, creations, dictee, voix] = [0, 1, 2, 3].map(|rang| a_rendre.contains(&rang));
        self.rendue = rendre_au_repos(
            etat,
            Lesquels {
                chat,
                creations,
                dictee,
                voix,
            },
        )
        .await;
        self.rendue
    }
}

/// Les processus de nos moteurs, dans l'ordre où `Guet::voir` les reconnaît.
fn siens(etat: &Etat) -> impl FnOnce() -> Siens + Send + 'static {
    let moteurs = [
        etat.moteurs.chat.processus(),
        etat.moteur_python.moteur().instantane().processus,
        etat.moteurs.dictee.moteur().processus(),
        etat.moteurs.voix.moteur().processus(),
    ];
    move || Programmes::lire().d_ici(&moteurs)
}

/// La carte rendue si rien ne s'en sert, maintenant ou bientôt. L'application est prise en entier, comme pour l'arrêt : tout travail
/// de la file la tient en partage, le plus nouveau aussi, et ce qui arrive entre-temps attend que ce soit fini.
async fn rendre_au_repos(etat: &Etat, lesquels: Lesquels) -> bool {
    let demande =
        Demande::new(Genre::ChargementModeleChat, &[(Lieu::Application, Acces::Seul)], false).de_rang(Rang::Fond);
    let Ok(_place) = etat.file.prendre(demande, Politique::SiLibre).await else {
        return false;
    };
    if servent_bientot(etat).await {
        return false;
    }
    rendre(etat, lesquels, Raison::AutreProgramme).await;
    if lesquels.chat {
        etat.moteurs.carte.tenue(|tenue| tenue.rendue = true);
    }
    tracing::info!("Carte rendue à un autre programme : {lesquels:?}.");
    crate::routes::systeme::dire_statut(etat);
    true
}

/// Ce qui ne tient pas de place dans la file entre deux de ses travaux, et va en reprendre une : une réponse entre deux passages, une
/// lecture entre deux fichiers, une création qui partira seule.
async fn servent_bientot(etat: &Etat) -> bool {
    crate::routes::systeme::hors_de_la_file(etat).await || etat.lectures_en_fond.avancent() || etat.eveil.garde()
}

async fn voulu(etat: &Etat) -> bool {
    let gardees = reglages::lire(&etat.base, Cle::Preferences).await.ok().flatten();
    preferences::rend_la_carte(&preferences::relire(gardees.as_ref()))
}

/// Regarde tant que le modèle de chat est ouvert ici, et que c'est voulu. Fermé, il n'y a rien à rendre : rien n'est lu.
pub fn au_lancement(etat: &Etat) {
    if !besoin::SE_LIT {
        return;
    }
    let etat = etat.clone();
    tokio::spawn(async move {
        let mut guet: Option<Guet> = None;
        loop {
            let attente = guet.as_ref().map_or(besoin::PAS, |guet| guet.suivi.attente());
            tokio::select! {
                () = tokio::time::sleep(attente) => {}
                () = etat.arret.annulee() => return,
            }
            let ouvert = etat.moteurs.chat.etat_seul() == EtatModele::Ready;
            let Some(ouverture) = etat.moteurs.carte.ouverture().filter(|_| ouvert) else {
                continue;
            };
            if !voulu(&etat).await {
                guet = None;
                continue;
            }
            let guet = guet.get_or_insert_with(|| Guet::new(ouverture));
            guet.suivi.patienter(ouverture);
            let vue = besoin::regarder(siens(&etat)).await;
            guet.voir(&etat, &vue, Instant::now()).await;
        }
    });
}
