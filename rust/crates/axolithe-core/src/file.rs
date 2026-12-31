//! La file de travail unique : ce qui tourne sur chaque carte et ailleurs, ce qui attend, ce qui peut s'arrêter.
//! Elle remplace les verrous posés à la main de server.mjs (`runtime.active`, `chat.busy`, `exporting`,
//! `pickingFile`, `closing`…). Chaque travail dit les lieux qu'il tient, en partage ou seul ; deux travaux dont
//! les lieux se gênent ne tournent pas ensemble. Ceux qui attendent sont servis par rang (`Rang`), puis dans leur ordre
//! d'arrivée : un travail qui attend n'est jamais doublé par un plus récent de son rang qui le gênerait. Tout travail
//! tient l'application en partage : l'arrêt et la mise à jour la prennent seuls, ils attendent donc la fin de ce qui tourne
//! et passent avant ce qui arrive après eux.
//!
//! Un lieu peut avoir plusieurs cases, numérotées depuis 0 (les réponses qu'un modèle écrit ensemble). Une seule règle : le
//! rang d'un travail lui donne droit à certaines ; parmi celles qui sont libres, il prend celle qu'il avait si personne n'y est
//! passé, sinon une qui n'a servi à personne, sinon celle qui a servi il y a le plus longtemps (ARCHITECTURE.md § 5).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use serde::Serialize;
use tokio::sync::oneshot;

use crate::annulation::Annulation;

/// Ce qu'un travail tient.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Lieu {
    /// Une carte graphique, par le numéro que le moteur lui donne.
    Carte(u32),
    /// La lecture du film d'une prise par FFmpeg (son onde, sa bande d'images) : une à la fois, quelques secondes.
    Processeur,
    /// L'écriture des fichiers d'une bobine par FFmpeg, à la plus basse priorité : une à la fois, parfois des minutes.
    /// À part du processeur : une lecture de film n'attend jamais derrière un export (ARCHITECTURE.md § 5).
    Encodage,
    /// Le modèle de chat : autant de réponses et de demandes à part (la baguette, un plan) à la fois qu'il a de cases.
    ModeleChat,
    /// Le moteur Python des créations : une demande longue (création, montage) à la fois.
    MoteurCreation,
    /// La dictée : une à la fois.
    Dictee,
    /// La voix : une réplique à la fois.
    Voix,
    /// La fenêtre de choix de fichier du système : une à la fois.
    ChoixFichier,
    /// L'application : tout travail la tient en partage, l'arrêt et la mise à jour seuls.
    Application,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Acces {
    Partage,
    Seul,
    /// Une des `n` cases du lieu : jusqu'à `n` travaux le tiennent ensemble (les réponses d'un modèle) ; un travail qui le
    /// veut seul attend qu'ils aient tous fini. Une reste à ce que l'utilisateur attend : s'il n'en tient aucune, celle où il est
    /// passé en dernier (la 0 avant cela). S'il n'y en a qu'une, elle est à tous.
    Parmi(u16),
    /// L'une d'elles, qui n'a encore servi à personne : ce qui s'y prépare vaut pour tous. Qui irait à cette case sans ce travail
    /// la prend, avec ce qui y est déjà.
    Neuve(u16),
}

impl Acces {
    /// Les cases du lieu ; aucune : il se prend autrement.
    fn cases(self) -> Range<u16> {
        match self {
            Acces::Partage | Acces::Seul => 0..0,
            Acces::Parmi(n) | Acces::Neuve(n) => 0..n.max(1),
        }
    }
}

/// Pour qui un travail se fait, du plus pressé au moins pressé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Rang {
    /// Ce que l'utilisateur attend : sa conversation, une création, un bouton. Le rang de qui n'en dit pas.
    #[default]
    Utilisateur,
    /// Le travail d'un sous-agent, que sa conversation l'attende ou qu'elle ait fini.
    Agent,
    /// Un travail qui sait se refaire (un fichier lu, un titre) : dès qu'un autre rang veut sa place, il reçoit son signal
    /// d'arrêt, et l'autre attend seulement qu'il la rende, même en `SiLibre`.
    Fond,
}

/// Ce qu'est un travail : ce que la page en montre, et ce que les refus disent de qui tient la place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Genre {
    Creation,
    ReponseChat,
    /// Une demande au modèle de chat hors d'une conversation : la baguette, le texte d'un plan, une bobine.
    DemandeChat,
    /// Un fichier lu pour la conversation, en fond.
    LectureFichiers,
    /// Le nom d'une conversation, demandé au modèle en fond.
    Titre,
    /// Ce qu'il y a à retenir dans un message, demandé au modèle en fond.
    Memoire,
    /// La suite que l'utilisateur écrirait sans doute, demandée au modèle en fond : la lecture des souvenirs lui laisse sa
    /// place.
    Proposition,
    /// Ce que toutes les conversations lisent d'abord, lu d'avance par le modèle, en fond.
    Debut,
    ChargementModeleChat,
    ExportBobine,
    LectureFilm,
    /// Un LoRA publié pour un LLM, préparé une fois pour llama.cpp : l'arrêt efface ce qui en est commencé.
    PreparationLora,
    /// Un son apporté de l'ordinateur, converti pour une bobine : l'arrêt l'attend.
    ImportSon,
    Dictee,
    Voix,
    Telechargement,
    InstallationLlama,
    /// Une référence envoyée par la page : l'arrêt attend qu'elle soit gardée en entier.
    ImportReference,
    ChoixFichier,
    Arret,
    MiseAJour,
    Relance,
}

/// Prendre sa place en attendant son tour, ou seulement si elle est libre maintenant (les refus « en cours,
/// attendez » d'aujourd'hui).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Politique {
    Attendre,
    SiLibre,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Demande {
    pub genre: Genre,
    pub lieux: Vec<(Lieu, Acces)>,
    /// Le travail peut être arrêté par l'utilisateur (une création, une réponse) ; sinon il va à sa fin.
    pub annulable: bool,
    pub rang: Rang,
    /// Qui demande (une conversation, une lecture) : il retrouve la case qu'il avait, si personne n'y est passé depuis. Rien :
    /// personne à reconnaître.
    pub qui: Option<String>,
    /// Elle ne travaille pas à côté de ce que l'utilisateur attend du même modèle : elle n'y prend pas de case, rend la sienne
    /// quand cela commence, et ne retient personne d'ici là.
    pub a_l_ecart: bool,
}

impl Demande {
    pub fn a_l_ecart(self) -> Self {
        Demande {
            a_l_ecart: true,
            ..self
        }
    }

    pub fn de_rang(self, rang: Rang) -> Self {
        Demande { rang, ..self }
    }

    pub fn de(self, qui: &str) -> Self {
        Demande {
            qui: Some(qui.to_string()),
            ..self
        }
    }

    pub fn new(genre: Genre, lieux: &[(Lieu, Acces)], annulable: bool) -> Self {
        Demande {
            genre,
            lieux: lieux.to_vec(),
            annulable,
            rang: Rang::default(),
            qui: None,
            a_l_ecart: false,
        }
    }
}

/// Pourquoi la place n'est pas donnée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refus {
    /// Tenue (ou attendue avant) par un travail de ce genre.
    Occupe { par: Genre },
    /// L'application se ferme : plus rien ne commence.
    Fermee,
}

/// Ce que la page voit d'un travail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Vue {
    pub id: u64,
    pub genre: Genre,
    pub etat: EtatTravail,
    pub lieux: Vec<Lieu>,
    pub annulable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EtatTravail {
    EnCours,
    Attente,
}

struct Entree {
    id: u64,
    demande: Demande,
    annulation: Annulation,
    /// Présent tant que le travail attend : le réveil qui lui donne sa case, ou son refus.
    reveil: Option<oneshot::Sender<Result<u16, Refus>>>,
    /// La case qu'il tient ; pendant qu'il attend, celle qu'un travail de fond lui rend.
    case: Option<u16>,
    depuis: Instant,
}

impl Entree {
    fn en_cours(&self) -> bool {
        self.reveil.is_none()
    }

    /// L'ordre dans lequel ceux qui attendent sont servis.
    fn ordre(&self) -> (Rang, u64) {
        (self.demande.rang, self.id)
    }

    /// Le lieu à cases qu'il veut (un au plus), et ses cases.
    fn cases(&self) -> Option<(Lieu, Range<u16>)> {
        let mut siennes = self.demande.lieux.iter().map(|(lieu, acces)| (*lieu, acces.cases()));
        siennes.find(|(_, cases)| !cases.is_empty())
    }

    /// Il ne prend qu'une case qui n'a servi à personne, et n'y passe pas.
    fn neuve(&self) -> bool {
        let neuve = |(_, acces): &(Lieu, Acces)| matches!(acces, Acces::Neuve(_));
        self.demande.lieux.iter().any(neuve)
    }

    fn veut(&self, lieu: Lieu) -> bool {
        self.demande.lieux.iter().any(|(sien, _)| *sien == lieu)
    }

    /// Un travail de fond laisse sa place à cet autre s'il tient un lieu que l'autre veut.
    fn cede_a(&self, autre: &Entree) -> bool {
        // La proposition se lit à l'instant ; les souvenirs ne pressent pas.
        let plus_presse = autre.demande.rang != Rang::Fond
            || (self.demande.genre == Genre::Memoire && autre.demande.genre == Genre::Proposition);
        self.demande.rang == Rang::Fond
            && plus_presse
            && (genent(&self.demande.lieux, &autre.demande.lieux)
                || autre.cases().is_some_and(|(lieu, _)| self.veut(lieu)))
    }

    /// Cet autre est ce que l'utilisateur attend du modèle dont ce travail, à l'écart, veut une case.
    fn s_ecarte_de(&self, autre: &Entree) -> bool {
        self.demande.a_l_ecart
            && autre.demande.rang == Rang::Utilisateur
            && self.cases().is_some_and(|(lieu, _)| autre.veut(lieu))
    }
}

struct Etat {
    suivant: u64,
    entrees: Vec<Entree>,
    /// Qui est passé le dernier dans chaque case ; celle qui a servi il y a le plus longtemps d'abord.
    passages: Vec<Passage>,
    /// Où l'utilisateur a parlé, conversation par conversation, la dernière à la fin ; un autre a pu passer dans sa case depuis.
    parle: Vec<Passage>,
    /// Les lieux où les questions que personne n'attend ne commencent pas (`retenir_les_questions`).
    retenus: Vec<(u64, Lieu)>,
    fermee: bool,
}

#[derive(Clone)]
struct Passage {
    lieu: Lieu,
    case: u16,
    rang: Rang,
    qui: Option<String>,
}

/// La case où l'utilisateur a parlé en dernier dans une conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Conversation {
    pub case: u16,
    /// L'empreinte de cette conversation (`Case::qui`).
    pub qui: u64,
    /// Elle y est encore ; faux : un autre y est passé depuis.
    pub la: bool,
}

pub struct File {
    etat: Mutex<Etat>,
}

/// Deux travaux se gênent s'ils tiennent un même lieu et que l'un des deux le veut seul (les cases d'un lieu se comptent à
/// part : `Etat::case_de`).
fn genent(un: &[(Lieu, Acces)], autre: &[(Lieu, Acces)]) -> bool {
    un.iter().any(|(lieu, acces)| {
        autre
            .iter()
            .any(|(sien, son_acces)| sien == lieu && (*acces == Acces::Seul || *son_acces == Acces::Seul))
    })
}

impl Etat {
    /// La case où `entree` irait sans ceux que `partis` désigne (0 quand son lieu n'a pas de cases) ; sinon le genre de qui
    /// l'en empêche, qui travaille ou attend avant lui.
    fn case_de(&self, entree: &Entree, partis: impl Fn(&Entree) -> bool) -> Result<u16, Genre> {
        let question = matches!(entree.demande.genre, Genre::Titre | Genre::Memoire | Genre::Proposition);
        if question && self.retenus.iter().any(|(_, lieu)| entree.veut(*lieu)) {
            return Err(Genre::Creation);
        }
        // Qui attend à l'écart ne prendra rien avant la fin de ce qu'il laisse passer : il ne retient personne.
        let ecarte = |autre: &Entree| !autre.en_cours() && self.entrees.iter().any(|un| autre.s_ecarte_de(un));
        let devant = || {
            self.entrees.iter().filter(|autre| {
                let avant = autre.en_cours() || autre.ordre() < entree.ordre() && !ecarte(autre);
                autre.id != entree.id && avant && !partis(autre)
            })
        };
        let genants =
            devant().filter(|autre| genent(&autre.demande.lieux, &entree.demande.lieux) || entree.s_ecarte_de(autre));
        // Ce qui tourne est nommé avant ce qui attend.
        if let Some(genant) = genants.min_by_key(|autre| (!autre.en_cours(), autre.id)) {
            return Err(genant.demande.genre);
        }
        let Some((lieu, cases)) = entree.cases() else {
            return Ok(0);
        };
        let siens: Vec<&Entree> = devant().filter(|autre| autre.veut(lieu)).collect();
        let tenue = |case: u16| siens.iter().find(|autre| autre.case == Some(case));
        // Un service peut en vouloir moins qu'il n'en écrit déjà : jamais plus de travaux que de cases.
        let reste = siens.len() < usize::from(cases.end);
        // L'utilisateur en garde une : il la tient, ou personne d'autre ne prend celle où il est passé en dernier.
        let en_tient = siens
            .iter()
            .any(|autre| autre.en_cours() && autre.demande.rang == Rang::Utilisateur);
        let gardee = entree.demande.rang != Rang::Utilisateur && !entree.neuve() && cases.len() > 1 && !en_tient;
        let gardee = gardee.then(|| self.case_de_l_utilisateur(lieu));
        let permise = |case: &u16| gardee != Some(*case);
        let passage = |case: u16| self.passages.iter().position(|un| un.lieu == lieu && un.case == case);
        let permise = |case: &u16| permise(case) && !(entree.neuve() && passage(*case).is_some());
        let libres = cases
            .clone()
            .filter(|case| reste && permise(case) && tenue(*case).is_none());
        let qui = &entree.demande.qui;
        let sienne = |ici: Option<usize>| qui.is_some() && ici.is_some_and(|ici| self.passages[ici].qui == *qui);
        libres
            .min_by_key(|case| {
                let ici = passage(*case);
                (!sienne(ici), ici.map_or(0, |ici| ici + 1), *case)
            })
            .ok_or_else(|| {
                let tenant = cases.clone().filter(permise).find_map(tenue).or(siens.first());
                tenant.map_or(entree.demande.genre, |autre| autre.demande.genre)
            })
    }

    /// La case où `entree` irait si rien ne s'y préparait, et l'arrêt de ce qui s'y prépare.
    fn case_preparee(&self, entree: &Entree) -> Option<(u16, Annulation)> {
        let prepare = |autre: &Entree| autre.neuve() && autre.cede_a(entree);
        let case = self.case_de(entree, prepare).ok()?;
        let mut autres = self.entrees.iter().filter(|autre| autre.en_cours() && prepare(autre));
        let tenant = autres.find(|autre| autre.case == Some(case))?;
        Some((case, tenant.annulation.clone()))
    }

    /// Où l'utilisateur est passé en dernier ; la 0 avant cela.
    fn case_de_l_utilisateur(&self, lieu: Lieu) -> u16 {
        let sienne = |un: &&Passage| un.lieu == lieu && un.rang == Rang::Utilisateur;
        self.passages.iter().rev().find(sienne).map_or(0, |un| un.case)
    }

    /// Donne leur place à ceux qui attendent, dans leur ordre. À qui n'est retenu que par des travaux de fond, ils la
    /// rendent : les derniers partis d'abord, pas un de plus qu'il n'en faut.
    fn servir(&mut self) {
        let mut attendent: Vec<usize> = (0..self.entrees.len())
            .filter(|position| !self.entrees[*position].en_cours())
            .collect();
        attendent.sort_by_key(|position| self.entrees[*position].ordre());
        for position in &attendent {
            self.entrees[*position].case = None;
        }
        for position in attendent {
            let entree = &self.entrees[position];
            if let Some((case, prepare)) = self.case_preparee(entree) {
                prepare.annuler();
                self.entrees[position].case = Some(case);
                continue;
            }
            if let Ok(case) = self.case_de(entree, |_| false) {
                self.donner(position, case);
                continue;
            }
            // Celle qu'on va lui rendre : qui attend après lui n'y compte pas.
            let rendue = loop {
                let part = |autre: &Entree| autre.cede_a(entree) && autre.annulation.est_annulee();
                if let Ok(case) = self.case_de(entree, part) {
                    break Some(case);
                }
                let cede = |autre: &&Entree| autre.en_cours() && autre.cede_a(entree) && !part(autre);
                match self.entrees.iter().rev().find(cede) {
                    Some(autre) => autre.annulation.annuler(),
                    None => break None,
                }
            };
            self.entrees[position].case = rendue;
        }
    }

    fn donner(&mut self, position: usize, case: u16) {
        let entree = &mut self.entrees[position];
        let Some(reveil) = entree.reveil.take() else { return };
        entree.case = Some(case);
        entree.depuis = Instant::now();
        // Parti entre-temps : sa garde rend la place.
        let _ = reveil.send(Ok(case));
        self.passer(position);
        // Ce qui s'écarte de lui s'arrête, sans qu'il l'attende.
        let donne = &self.entrees[position];
        for autre in &self.entrees {
            if autre.en_cours() && autre.s_ecarte_de(donne) {
                autre.annulation.annuler();
            }
        }
    }

    /// Ce travail passe dans sa case, ou en sort : c'est la dernière qui a servi.
    fn passer(&mut self, position: usize) {
        let entree = &self.entrees[position];
        let (Some(case), Some((lieu, _))) = (entree.case.filter(|_| entree.en_cours()), entree.cases()) else {
            return;
        };
        if entree.neuve() {
            return;
        }
        let passage = Passage {
            lieu,
            case,
            rang: entree.demande.rang,
            qui: entree.demande.qui.clone(),
        };
        if passage.rang == Rang::Utilisateur && passage.qui.is_some() {
            self.parle.retain(|un| (un.lieu, &un.qui) != (lieu, &passage.qui));
            self.parle.push(passage.clone());
        }
        self.passages.retain(|un| (un.lieu, un.case) != (lieu, case));
        self.passages.push(passage);
    }
}

impl File {
    #[allow(clippy::new_ret_no_self, reason = "une file se partage toujours")]
    pub fn new() -> Arc<File> {
        Arc::new(File {
            etat: Mutex::new(Etat {
                suivant: 1,
                entrees: Vec::new(),
                passages: Vec::new(),
                parle: Vec::new(),
                retenus: Vec::new(),
                fermee: false,
            }),
        })
    }

    fn verrou(&self) -> MutexGuard<'_, Etat> {
        // Chaque changement est fait en entier sous ce verrou : repris tel quel après une panique ailleurs.
        self.etat.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Prend une place pour `demande` ; la place est rendue quand elle est lâchée.
    pub async fn prendre(self: &Arc<Self>, mut demande: Demande, politique: Politique) -> Result<Place, Refus> {
        if !demande.lieux.iter().any(|(lieu, _)| *lieu == Lieu::Application) {
            demande.lieux.push((Lieu::Application, Acces::Partage));
        }
        let annulation = Annulation::new();
        let qui = demande.qui.as_deref().map(empreinte);
        let rang = demande.rang;
        let (envoi, reception) = oneshot::channel();
        let id = {
            let mut etat = self.verrou();
            if etat.fermee {
                return Err(Refus::Fermee);
            }
            let id = etat.suivant;
            let entree = Entree {
                id,
                demande,
                annulation: annulation.clone(),
                reveil: Some(envoi),
                case: None,
                depuis: Instant::now(),
            };
            if politique == Politique::SiLibre {
                // Un travail de fond lui laisserait sa place : il ne fait refuser que ses pareils.
                etat.case_de(&entree, |autre| autre.cede_a(&entree))
                    .map_err(|par| Refus::Occupe { par })?;
            }
            etat.suivant += 1;
            etat.entrees.push(entree);
            etat.servir();
            id
        };
        let mut garde = Garde {
            file: self.clone(),
            id,
            active: true,
        };
        // Un réveil perdu (la file lâchée) vaut une fermeture.
        let numero = reception.await.unwrap_or(Err(Refus::Fermee))?;
        garde.active = false;
        Ok(Place {
            file: self.clone(),
            id,
            case: Case { numero, qui, rang },
            annulation,
        })
    }

    /// Plus rien ne commence : ce qui attend reçoit `Fermee`, ce qui tourne va à sa fin (ou s'arrête si on l'annule).
    pub fn fermer(&self) {
        let mut etat = self.verrou();
        etat.fermee = true;
        etat.entrees.retain_mut(|entree| match entree.reveil.take() {
            Some(reveil) => {
                let _ = reveil.send(Err(Refus::Fermee));
                false
            }
            None => true,
        });
    }

    /// Le signal d'arrêt donné à tout ce qui tourne et peut s'arrêter (une fermeture qui n'attend pas une création).
    pub fn annuler_tout(&self) {
        for entree in self
            .verrou()
            .entrees
            .iter()
            .filter(|entree| entree.en_cours() && entree.demande.annulable)
        {
            entree.annulation.annuler();
        }
    }

    /// Ce qui tourne et ce qui attend, dans l'ordre d'arrivée.
    pub fn vue(&self) -> Vec<Vue> {
        self.verrou()
            .entrees
            .iter()
            .map(|entree| Vue {
                id: entree.id,
                genre: entree.demande.genre,
                etat: if entree.en_cours() {
                    EtatTravail::EnCours
                } else {
                    EtatTravail::Attente
                },
                lieux: entree
                    .demande
                    .lieux
                    .iter()
                    .map(|(lieu, _)| *lieu)
                    .filter(|lieu| *lieu != Lieu::Application)
                    .collect(),
                annulable: entree.demande.annulable,
            })
            .collect()
    }

    /// Ce qui tourne, avec depuis combien de millisecondes, pour le journal et l'arrêt.
    pub fn en_cours(&self) -> Vec<(Genre, u128)> {
        self.verrou()
            .entrees
            .iter()
            .filter(|entree| entree.en_cours())
            .map(|entree| (entree.demande.genre, entree.depuis.elapsed().as_millis()))
            .collect()
    }

    /// Combien le tiennent ou l'attendent.
    pub fn combien(&self, lieu: Lieu) -> usize {
        self.verrou().entrees.iter().filter(|entree| entree.veut(lieu)).count()
    }

    /// Où est la conversation `voulue` ; sans elle, ou jamais vue, celle où l'utilisateur a parlé en dernier.
    pub fn conversation(&self, lieu: Lieu, voulue: Option<&str>) -> Option<Conversation> {
        let etat = self.verrou();
        let siennes = || etat.parle.iter().rev().filter(|un| un.lieu == lieu);
        let elle = siennes().find(|un| voulue.is_some() && un.qui.as_deref() == voulue);
        let elle = elle.or_else(|| siennes().next())?;
        let y_est = |un: &Passage| (un.lieu, un.case, &un.qui) == (lieu, elle.case, &elle.qui);
        Some(Conversation {
            case: elle.case,
            qui: empreinte(elle.qui.as_deref()?),
            la: etat.passages.iter().any(y_est),
        })
    }

    /// Ce que les cases de `lieu` avaient servi n'y est plus (un modèle rouvert), sauf la conversation qui vient de lui être
    /// rendue.
    pub fn vider(&self, lieu: Lieu, sauf: Option<Conversation>) {
        let mut etat = self.verrou();
        let rendue = |un: &Passage| {
            let sauf = sauf.filter(|sauf| un.lieu == lieu && un.qui.as_deref().map(empreinte) == Some(sauf.qui))?;
            Some(Passage {
                case: sauf.case,
                ..un.clone()
            })
        };
        let rendue = etat.parle.iter().find_map(rendue);
        etat.parle.retain(|un| un.lieu != lieu);
        etat.passages.retain(|un| un.lieu != lieu);
        etat.parle.extend(rendue.clone());
        etat.passages.extend(rendue);
    }

    /// Tant que ceci est tenu, aucune question que personne n'attend (un titre, un souvenir) ne commence dans ce lieu : elles
    /// gardent leur tour.
    pub fn retenir_les_questions(self: &Arc<Self>, lieu: Lieu) -> Retenue {
        let mut etat = self.verrou();
        let id = etat.suivant;
        etat.suivant += 1;
        etat.retenus.push((id, lieu));
        Retenue { file: self.clone(), id }
    }

    fn liberer(&self, id: u64) {
        let mut etat = self.verrou();
        let Some(position) = etat.entrees.iter().position(|entree| entree.id == id) else {
            return;
        };
        etat.passer(position);
        etat.entrees.remove(position);
        etat.servir();
    }
}

/// Les questions que personne n'attend, retenues : lâchée, elles reprennent leur tour.
pub struct Retenue {
    file: Arc<File>,
    id: u64,
}

impl Drop for Retenue {
    fn drop(&mut self) {
        let mut etat = self.file.verrou();
        etat.retenus.retain(|(id, _)| *id != self.id);
        etat.servir();
    }
}

/// Rend la place d'une demande abandonnée pendant qu'elle attendait (la page partie, un délai passé).
struct Garde {
    file: Arc<File>,
    id: u64,
    active: bool,
}

impl Drop for Garde {
    fn drop(&mut self) {
        if self.active {
            self.file.liberer(self.id);
        }
    }
}

/// La case d'un travail, et pour qui il s'y fait : ce que le modèle de cet ordinateur doit savoir pour ne rien relire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Case {
    /// 0 pour qui tient son lieu autrement.
    pub numero: u16,
    /// L'empreinte de qui demande (`Demande::de`), la même tant qu'Axolithe est ouvert ; rien : personne à reconnaître.
    pub qui: Option<u64>,
    pub rang: Rang,
}

/// Ce qui reconnaît `qui`, tant qu'Axolithe est ouvert.
pub fn empreinte(qui: &str) -> u64 {
    let mut empreinte = DefaultHasher::new();
    qui.hash(&mut empreinte);
    empreinte.finish()
}

/// Une case se compare aussi par son seul numéro.
impl PartialEq<u16> for Case {
    fn eq(&self, numero: &u16) -> bool {
        self.numero == *numero
    }
}

/// Une place tenue : rendue quand elle est lâchée.
pub struct Place {
    file: Arc<File>,
    id: u64,
    case: Case,
    annulation: Annulation,
}

impl Place {
    /// La case tenue.
    pub fn case(&self) -> Case {
        self.case
    }

    /// Le signal d'arrêt de ce travail, que le travail lit ou attend.
    pub fn annulation(&self) -> &Annulation {
        &self.annulation
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.file.liberer(self.id);
    }
}

impl std::fmt::Debug for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Place").field("id", &self.id).finish()
    }
}

#[cfg(test)]
mod essais;
