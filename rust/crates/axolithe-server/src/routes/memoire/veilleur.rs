//! Un seul veilleur pour tout le serveur : il lit, du plus ancien au plus récent, les messages inscrits à la fin des réponses,
//! et demande au modèle s'il y a quelque chose à retenir. Un travail de fond : ce que l'utilisateur attend lui reprend la
//! place aussitôt, et le message se relit ensuite. Chez le modèle de la maison, sa question ne travaille pas non plus à côté
//! d'une réponse, tant que son message n'a pas cédé `REGARD`. Rien n'est gardé ici : un arrêt d'Axolithe ne perd rien.

use std::collections::HashMap;
use std::ops::ControlFlow;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::Notify;
use tokio::time::Instant;

use axolithe_agent::passages::demande::{Demander, Echec, EtatModele as EtatDuPassage, Reponse};
use axolithe_agent::passages::memoire::{Panne, retenir};
use axolithe_core::Probleme;
use axolithe_core::file::{Acces, Demande, File, Genre, Lieu, Place, Politique, Rang, Refus};
use axolithe_engines::etat::EtatModele;
use axolithe_store::souvenirs::a_retenir::{self, ALire, Trouve};
use axolithe_store::souvenirs::{self, etapes};

use super::dire;
use crate::etat::Etat;
use crate::routes::tours::{PourUnPassage, cases_du_chat, compte, modele_actuel};

/// Ce que le veilleur attend au plus avant de regarder de nouveau : une question ratée se repose après. Et ce qu'un message
/// cède au plus aux réponses : ensuite sa question travaille à côté d'elles, pour qu'un souvenir finisse toujours par s'écrire.
const REGARD: Duration = Duration::from_secs(30);
/// Un service qui ne répond pas est redemandé de moins en moins souvent : cette attente double, tant de fois au plus.
const DOUBLEMENTS: u32 = 4;

/// Ce que le veilleur sait des questions restées sans réponse d'un service. Rien n'en est gardé : relancé, il les repose.
#[derive(Default)]
struct Veille {
    /// Celles de suite.
    pannes: u32,
    /// Les messages lus depuis le lancement.
    lus: u64,
    /// Pour chaque message sans réponse : combien de fois, et `lus` la dernière.
    rates: HashMap<(String, i64), (usize, u64)>,
    /// Jusqu'à quand le message qu'on lit cède aux réponses ; rien : pas encore commencé.
    cede_jusqu_a: Option<Instant>,
}

impl Veille {
    fn attente(&self) -> Duration {
        REGARD * 2_u32.pow(self.pannes.saturating_sub(1).min(DOUBLEMENTS))
    }

    fn lu(&mut self, message: &ALire) {
        (self.pannes, self.lus, self.cede_jusqu_a) = (0, self.lus + 1, None);
        self.rates.remove(&(message.conversation.clone(), message.rang));
    }

    /// Le service n'a pas répondu pour `message`. Vrai : il a répondu pour un autre depuis la fois d'avant, c'est donc ce message
    /// qu'il refuse.
    fn sans_reponse(&mut self, message: &ALire) -> bool {
        self.pannes += 1;
        let lus = self.lus;
        let (fois, alors) = self
            .rates
            .entry((message.conversation.clone(), message.rang))
            .or_insert((0, lus));
        *fois += 1;
        std::mem::replace(alors, lus) < lus
    }
}

/// Ce qui réveille le veilleur : une réponse finie, un modèle prêt.
#[derive(Default)]
pub struct Reveil(Notify);

impl Reveil {
    pub fn sonner(&self) {
        self.0.notify_one();
    }
}

pub fn au_lancement(etat: &Etat) {
    let etat = etat.clone();
    tokio::spawn(async move {
        let veiller = async {
            let mut veille = Veille::default();
            loop {
                if let Err(probleme) = tout_lire(&etat, &mut veille).await {
                    tracing::warn!("Mémoire : {probleme}");
                }
                let _ = tokio::time::timeout(veille.attente(), etat.a_retenir.0.notified()).await;
            }
        };
        tokio::select! {
            () = veiller => {}
            () = etat.arret.annulee() => {}
        }
    });
}

/// Lit chaque message qui attend, tant qu'un modèle peut répondre.
async fn tout_lire(etat: &Etat, veille: &mut Veille) -> Result<(), Probleme> {
    while pret(etat) && prochain(etat, dehors(etat), veille).await?.is_some() {
        if lire_le_prochain(etat, veille).await?.is_break() {
            break;
        }
    }
    // Plus rien en route (lu, en panne, parti) : le prochain message aura toute sa patience.
    veille.cede_jusqu_a = None;
    Ok(())
}

/// Le message que peut lire un modèle qui répond `dehors` ; aucun, et rien n'attend plus, quand la mémoire est éteinte.
async fn prochain(etat: &Etat, dehors: String, veille: &Veille) -> Result<Option<ALire>, Probleme> {
    let rates = veille.rates.clone();
    let combien = move |conversation: &str, rang: i64| rates.get(&(conversation.to_owned(), rang)).map_or(0, |un| un.0);
    let prochain = move |connexion: &mut _| match souvenirs::allumee(connexion)? {
        true => a_retenir::prochain(connexion, &dehors, combien),
        false => a_retenir::vider(connexion).map(|()| None),
    };
    etat.base.faire(prochain).await
}

/// Le service en ligne qui reçoit ce qu'on demande au modèle du moment ; vide : rien ne quitte la maison.
fn dehors(etat: &Etat) -> String {
    let connexion = etat.distants.modele.connexion();
    connexion.map_or_else(String::new, |une| compte(&une).dehors().to_string())
}

/// Le modèle du moment, tant que ce qu'on lui demande part au même endroit : l'utilisateur peut en choisir un autre entre deux
/// questions.
struct AuMemeEndroit<'a> {
    modele: PourUnPassage,
    etat: &'a Etat,
    dehors: &'a str,
}

impl Demander for AuMemeEndroit<'_> {
    fn etat(&self) -> EtatDuPassage {
        self.modele.etat()
    }

    /// Rien ne presse : une question attend sa place derrière tous les autres, et ce n'est pas un essai raté.
    async fn attendre(&self, corps: &Value) {
        self.modele.attendre_sa_place(corps).await;
    }

    async fn demander(&self, mut corps: Value, bref: bool) -> Result<Reponse, Echec> {
        if dehors(self.etat) != self.dehors {
            return Err(Echec::Autre("un autre modèle a été choisi".into()));
        }
        // En flux au moteur de cet ordinateur : arrêtée, il la lâche au mot ou à la bouchée de lecture suivante ; attendue
        // entière, il ne regarde qu'une fois par seconde si quelqu'un l'écoute encore.
        if self.modele.etat.local {
            corps["stream"] = json!(true);
            corps["return_progress"] = json!(true);
        }
        self.modele.demander(corps, bref).await
    }
}

fn pret(etat: &Etat) -> bool {
    etat.distants.modele.connexion().is_some() || etat.moteurs.chat.etat_seul() == EtatModele::Ready
}

/// La place d'une question. Le modèle à la `maison`, elle reste à l'écart de ce que l'utilisateur en attend jusqu'à ce que son
/// message ait cédé `REGARD` ; ensuite elle travaille à côté. Chez un service en ligne rien ne se partage, et une question
/// arrêtée serait payée deux fois.
async fn sa_place(
    file: &Arc<File>,
    cases: &[(Lieu, Acces)],
    maison: bool,
    veille: &mut Veille,
) -> Result<Place, Refus> {
    let demande = Demande::new(Genre::Memoire, cases, true)
        .de_rang(Rang::Fond)
        .de("memoire");
    if maison {
        let fin = *veille.cede_jusqu_a.get_or_insert_with(|| Instant::now() + REGARD);
        if Instant::now() < fin {
            let a_l_ecart = file.prendre(demande.clone().a_l_ecart(), Politique::Attendre);
            if let Ok(place) = tokio::time::timeout_at(fin, a_l_ecart).await {
                return place;
            }
        }
    }
    file.prendre(demande, Politique::Attendre).await
}

/// Pose la question pour le prochain message, et écrit ce qui y est trouvé. `Break` : plus rien à demander pour l'instant.
async fn lire_le_prochain(etat: &Etat, veille: &mut Veille) -> Result<ControlFlow<()>, Probleme> {
    let maison = dehors(etat).is_empty();
    let Ok(place) = sa_place(&etat.file, &cases_du_chat(etat), maison, veille).await else {
        return Ok(ControlFlow::Break(()));
    };
    // Le modèle a pu partir pendant l'attente.
    if !pret(etat) {
        return Ok(ControlFlow::Break(()));
    }
    // Lu une fois la place obtenue : il a pu être modifié, ou d'autres souvenirs écrits, depuis.
    let ici = dehors(etat);
    let Some(message) = prochain(etat, ici.clone(), veille).await? else {
        return Ok(ControlFlow::Break(()));
    };
    let (fournisseur, vue) = modele_actuel(etat).await?;
    let modele = AuMemeEndroit {
        modele: PourUnPassage {
            fournisseur,
            etat: EtatDuPassage {
                pret: true,
                vision: vue.vision,
                local: vue.local,
            },
            case: place.case(),
        },
        etat,
        dehors: &ici,
    };
    let (trouves, panne) = tokio::select! {
        lu = retenir(&modele, &message, None) => lu,
        // Un autre veut la place : ce n'était pas un essai.
        () = place.annulation().annulee() => return Ok(ControlFlow::Continue(())),
    };
    drop(place);
    let Some(panne) = panne else {
        veille.lu(&message);
        ecrire(etat, message, trouves, false).await?;
        return Ok(ControlFlow::Continue(()));
    };
    // Le modèle parti en route, ou un autre choisi, ce message n'y est pour rien.
    if pret(etat) && dehors(etat) == ici {
        // Ni quand il répond trop tard parce qu'il travaille pour d'autres.
        let occupe = panne == Panne::SansReponse(Echec::Delai) && etat.file.combien(Lieu::ModeleChat) > 0;
        // Ni quand un service refuse ou ne se joint pas : il se relira.
        let un_service = panne != Panne::Illisible && etat.distants.modele.connexion().is_some();
        let compte = !occupe && (!un_service || veille.sans_reponse(&message));
        tracing::info!("Message non lu par la mémoire : {panne:?}, modèle occupé : {occupe}, un essai : {compte}");
        if compte {
            ecrire(etat, message, trouves, true).await?;
        }
    }
    Ok(ControlFlow::Break(()))
}

/// Écrit ce que `message` a donné ; `coupe` : les questions n'ont pas toutes eu leur réponse.
async fn ecrire(etat: &Etat, message: ALire, trouves: Vec<Trouve>, coupe: bool) -> Result<(), Probleme> {
    let reponses = etat
        .base
        .faire(move |connexion| {
            let ecrits = match coupe {
                true => a_retenir::rater(connexion, &message, &trouves)?,
                false => a_retenir::noter(connexion, &message, &trouves)?,
            };
            if !ecrits || trouves.is_empty() {
                return Ok(None);
            }
            // La réponse à ce message, et celles d'où venait ce qui vient de changer.
            let mut touchees = vec![(message.conversation, message.rang)];
            for ancien in trouves.iter().filter_map(|trouve| trouve.remplace.as_deref()) {
                touchees.extend(etapes::touchees(connexion, ancien)?);
            }
            touchees.sort();
            touchees.dedup();
            etapes::dites(connexion, touchees).map(Some)
        })
        .await?;
    if let Some(reponses) = reponses {
        dire(etat, reponses);
    }
    Ok(())
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Une question cède aux réponses `REGARD` en tout pour un message, puis travaille à côté et rien ne l'arrête plus. Le
    /// message suivant a toute sa patience ; chez un service en ligne, elle ne cède pas.
    #[tokio::test(start_paused = true)]
    async fn un_message_ne_cede_pas_sans_fin() {
        let file = File::new();
        let cases = [(Lieu::ModeleChat, Acces::Parmi(2))];
        let reponse = async || {
            let demande = Demande::new(Genre::ReponseChat, &cases, true);
            file.prendre(demande, Politique::SiLibre).await.unwrap()
        };
        // Ce que la question a attendu, une réponse en cours, et si la réponse suivante l'arrête.
        let posee = async |veille: &mut Veille, maison: bool| {
            let tenue = reponse().await;
            let debut = Instant::now();
            let question = sa_place(&file, &cases, maison, veille).await.unwrap();
            let attendu = debut.elapsed().as_secs();
            drop(tenue);
            let _suivante = reponse().await;
            (attendu, question.annulation().est_annulee())
        };
        let regard = REGARD.as_secs();
        let mut veille = Veille::default();
        assert_eq!(posee(&mut veille, true).await, (regard, false));
        assert_eq!(posee(&mut veille, true).await, (0, false), "le même message");
        // Posée quand rien ne se répond, sa patience finie : la réponse qui arrive ne l'arrête pas non plus.
        let question = sa_place(&file, &cases, true, &mut veille).await.unwrap();
        let suivante = reponse().await;
        assert!(!question.annulation().est_annulee());
        drop((question, suivante));
        veille.lu(&ALire {
            conversation: String::new(),
            rang: 0,
            le: String::new(),
            projet: String::new(),
            message: Value::Null,
            avant: Vec::new(),
            gardes: Vec::new(),
        });
        assert_eq!(posee(&mut veille, true).await, (regard, false), "le suivant");
        assert_eq!(posee(&mut Veille::default(), false).await, (0, false), "en ligne");
    }
}
