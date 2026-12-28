//! La règle des accords : ce qu'une demande d'un outil d'agent devient (accordée, ou posée à l'utilisateur),
//! d'après le niveau du fournisseur qui répond et ce qui est retenu pour le projet. Rien ici ne lit la base ni la page
//! (le disque dit seulement où un chemin mène vraiment), et rien de ce que le modèle écrit ou qu'un outil lit ne peut accorder quoi que ce soit.
//!
//! Les Autorisations (maquette validée par Léo le 21/12) : un niveau par fournisseur, c'est-à-dire par compte qui
//! reçoit la demande (`Fournisseur`), réglé dans Paramètres › Axolithe :
//! - « Toujours demander » : lire dans le Workspace est libre ; tout le reste se demande (lire ailleurs, écrire, même
//!   dans le Workspace, toute commande, même une qui ne fait que lire) ;
//! - « Dans le Workspace » : lire et écrire y sont libres, une commande qui ne fait que lire
//!   (`axolithe_outils::commande::ne_fait_que_lire`) aussi ; une autre commande et une écriture hors du Workspace se
//!   demandent ;
//! - « Tout autoriser » : rien ne se demande.
//!
//! Lire hors du Workspace, par un outil ou par une commande, n'est libre au deuxième niveau que pour un modèle dont
//! rien ne quitte la maison (`Fournisseur::proche`). Un modèle en ligne le demande une fois par projet : « Autoriser »
//! le retient (`Retenu::LectureDehors`), pour les outils comme pour les commandes qui ne font que lire, et n'ouvre rien
//! d'autre (Léo, 28/12). À « Toujours demander », cet accord ne vaut pas : lire hors du dossier choisi se redemande
//! chaque fois. Relire ce qu'Axolithe a écrit pour la conversation ne se demande jamais (`Workspace::a_soi`).
//!
//! Écrire là où un autre programme lance de lui-même ce qu'il trouve (`.git`, `.vscode`…, `Lieu::SeLance`) se demande à ces
//! deux premiers niveaux, dans le Workspace compris ; aucun dossier accordé ne le couvre. Écrire dans ce
//! qu'Axolithe garde pour vous (vos conversations, sa base, `Lieu::DAxolithe`) aussi.
//!
//! Un serveur du réseau (`\\serveur\partage`) hors du Workspace se demande même pour lire, sauf si vous l'avez nommé :
//! le modèle écrit son adresse, et le joindre l'envoie déjà (`Lieu::Reseau`). Nommé, un modèle en ligne le demande
//! comme le reste de ce qui est hors du Workspace.
//!
//! Beaucoup de fichiers lus par un modèle en ligne (`ask_each_file`) partent chez lui : une seule question, qui dit combien, aux
//! deux premiers niveaux.
//!
//! Une page du web (`webfetch`) : jamais libre à « Toujours demander » ; à « Dans le Workspace », libre si son adresse
//! est déjà dans la conversation (écrite par l'utilisateur, trouvée sur le web ou dans un de ses fichiers, `vues`),
//! demandée sinon : la parade contre un modèle trompé qui glisserait un secret dans une adresse inventée. La question
//! montre le site.
//!
//! Une recherche sur le web (`websearch`) : la requête part chez le service de recherche, pas chez un site choisi par
//! une page. Libre, sauf à « Toujours demander ».
//!
//! Chercher dans vos autres conversations (`recall`) : ce qui est trouvé part chez le modèle. Libre pour un modèle de cet
//! ordinateur ou de la maison, à tous les niveaux ; avec un service en ligne, demandé à « Toujours demander ».
//!
//! Suivre un skill (`skill`) : aux deux premiers niveaux, la question montre son texte entier. Ce que l'utilisateur accepte est ce
//! contenu, où qu'il soit rangé (`axolithe_store::skills`) : il ne se redemande que s'il change.
//!
//! Se servir d'une extension (`use_extension`) : aux deux premiers niveaux, chaque appel se demande ; elle agit au-dehors, et rien
//! n'en est retenu. Ceux d'une même réponse qui se suivent font une seule question, qui les montre tous. Au deuxième niveau, une
//! lecture acceptée continue jusqu'à la fin de la réponse, tant qu'elle ne dit rien de neuf à l'extension (`vues::extension`). À
//! « Tout autoriser », rien ne se demande, l'envoi et la suppression compris (Léo, 27/12).
//!
//! Par défaut : « Dans le Workspace » pour vos LLM locaux et un serveur de la maison ou de cet ordinateur, « Toujours
//! demander » pour un service sur Internet. Une question a trois réponses (Léo, 27/12) : Autoriser, Refuser, et « Ne plus rien
//! demander », qui met ce fournisseur à « Tout autoriser » (`routes::reglage_agent`). « Toujours autoriser » ne se propose plus ; ce
//! qui l'a été vaut encore pour son projet (`Retenu`), et se retire dans le panneau du dossier. Sans Workspace, l'accord de lire ou
//! d'écrire se demande une seule fois par projet (« Autoriser » est retenu). Sauf écrire dans les conversations sans projet
//! (Léo, 28/12) : leurs travaux leur tiennent lieu de dossier (`Workspace::par_travail`), et écrire ailleurs se demande fichier
//! par fichier, sans jamais proposer tout l'ordinateur.

mod dehors;

use serde_json::{Value, json};

use axolithe_core::Code;
use axolithe_core::textes::texte;
use axolithe_outils::deplacer::Deplacements;
use axolithe_outils::ecrit::Ecrit;
use axolithe_outils::{Demande, Genre, Lieu, workspace};
use axolithe_store::accords::Retenu;

use dehors::{dehors, une_fois_pour_le_projet};

/// Ce qu'Axolithe fait sans demander, pour un fournisseur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Niveau {
    ToujoursDemander,
    Workspace,
    ToutAutoriser,
}

impl Niveau {
    /// Le mot gardé et lu par la page : `toujours-demander`, `workspace`, `tout-autoriser`.
    pub fn mot(self) -> &'static str {
        match self {
            Niveau::ToujoursDemander => "toujours-demander",
            Niveau::Workspace => "workspace",
            Niveau::ToutAutoriser => "tout-autoriser",
        }
    }

    pub fn depuis(mot: &str) -> Option<Niveau> {
        [Niveau::ToujoursDemander, Niveau::Workspace, Niveau::ToutAutoriser]
            .into_iter()
            .find(|niveau| niveau.mot() == mot)
    }

    /// Le niveau de `fournisseur` dans le réglage `agent` (`niveaux`) ; jamais réglé, ou illisible : son défaut.
    pub fn lu(reglage: Option<&Value>, fournisseur: &Fournisseur) -> Niveau {
        reglage
            .and_then(|reglage| reglage.get("niveaux"))
            .and_then(|niveaux| niveaux.get(&fournisseur.cle))
            .and_then(Value::as_str)
            .and_then(Niveau::depuis)
            .unwrap_or(fournisseur.defaut())
    }
}

/// Le compte par lequel la demande au modèle part : vos LLM locaux (`local`), un fournisseur de la liste (`chatgpt`,
/// `claude`, `openrouter`, même quand il sert le modèle d'un autre), ou un service à son adresse (`service:hôte`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fournisseur {
    pub cle: String,
    /// Sur cet ordinateur ou le réseau de la maison : rien de ce qui lui est envoyé ne part sur Internet.
    pub proche: bool,
}

impl Fournisseur {
    /// La clé de vos LLM locaux.
    pub const LOCAL: &'static str = "local";

    pub fn local() -> Self {
        Fournisseur {
            cle: Self::LOCAL.into(),
            proche: true,
        }
    }

    /// Où part ce qui lui est envoyé : sa clé ; vide quand rien ne quitte la maison.
    pub fn dehors(&self) -> &str {
        if self.proche { "" } else { &self.cle }
    }

    /// Son niveau tant que l'utilisateur ne l'a pas réglé.
    pub fn defaut(&self) -> Niveau {
        if self.proche {
            Niveau::Workspace
        } else {
            Niveau::ToujoursDemander
        }
    }
}

/// Pourquoi la demande vous est posée, dit à côté de son titre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raison {
    /// Hors du Workspace.
    Dehors,
    /// Le projet n'a pas de Workspace : tout l'ordinateur.
    SansWorkspace,
    /// Une commande qui ne fait pas que lire : elle peut modifier des fichiers.
    Commande,
    /// Libre au niveau « Dans le Workspace », demandée parce que le fournisseur est à « Toujours demander ».
    Niveau,
    /// Une page dont l'adresse n'est pas dans la conversation, un serveur du réseau : le modèle l'a écrite lui-même.
    Adresse,
    /// Un autre programme peut lancer de lui-même ce qui est écrit là (`.git`, `.vscode`…).
    SeLance,
    /// Ce qu'Axolithe garde pour vous : vos conversations, sa base.
    DAxolithe,
    /// Ces fichiers partent chez le service en ligne qui répond.
    Envoi,
    /// Des passages d'autres conversations partent chez lui.
    Conversations,
    /// Un skill que l'utilisateur n'a pas encore lu, ou qui a changé.
    Skill,
    /// Une extension agit hors d'Axolithe.
    Extension,
    /// Elle dit ne faire que lire : acceptée, elle continuera.
    LectureDExtension,
}

impl Raison {
    fn mot(self) -> &'static str {
        match self {
            Raison::Dehors => "dehors",
            Raison::SansWorkspace => "sans-workspace",
            Raison::Commande => "commande",
            Raison::Niveau => "niveau",
            Raison::Adresse => "adresse",
            Raison::SeLance => "se-lance",
            Raison::DAxolithe => "d-axolithe",
            Raison::Envoi => "envoi",
            Raison::Conversations => "conversations",
            Raison::Skill => "skill",
            Raison::Extension | Raison::LectureDExtension => "extension",
        }
    }
}

/// Ce que l'utilisateur voit dans la zone de demande.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub genre: Genre,
    pub lieu: Lieu,
    /// La commande exacte, le fichier lu ou écrit (son chemin tel que le modèle l'a écrit), ou le site d'une page.
    pub detail: String,
    /// L'adresse entière d'une page, montrée dans sa bulle ; rien pour un autre genre.
    pub adresse: Option<String>,
    pub raison: Raison,
    /// Ce que « Autoriser » retient à lui seul (la demande unique sans Workspace).
    pub retenu_par_autoriser: Option<Retenu>,
    /// Une commande qui peut effacer des fichiers.
    pub supprime: bool,
    /// Une commande lancée pour durer : elle continuera après la réponse.
    pub continue_: bool,
    /// Ce qu’une écriture mettra dans le fichier.
    pub ecrit: Option<Box<Ecrit>>,
    /// D'une liste de déplacements, ce qu'elle dit d'elle-même.
    pub deplacements: Option<Box<Deplacements>>,
}

impl Question {
    /// Ce que la page lit dans l'attente du tour (`kind: "accord"`), sous l'identifiant `id`. `unique` : « Autoriser »
    /// vaut pour tout le projet ; `supprime` : la commande peut effacer des fichiers, absent sinon ; `continue` : elle continuera
    /// après la réponse, absent sinon ; `rangement` : une liste de déplacements, combien ne bougeront pas, et le dossier où tout se passe.
    pub fn json(&self, id: &str, outil: &str) -> Value {
        let mut json = json!({
            "kind": "accord",
            "id": id,
            "outil": outil,
            "genre": match self.genre {
                Genre::Lecture => "lecture",
                Genre::Commande => "commande",
                Genre::Ecriture => "ecriture",
                Genre::Web => "web",
                Genre::Recherche => "recherche",
                Genre::Envoi { .. } => "envoi",
                Genre::Conversations { .. } => "conversations",
                Genre::Skill { .. } => "skill",
                Genre::Extension { .. } => "extension",
            },
            "lieu": match self.lieu {
                Lieu::Dedans => "dedans",
                Lieu::Dehors | Lieu::HorsDesTravaux | Lieu::Reseau | Lieu::SeLance | Lieu::DAxolithe => "dehors",
                Lieu::SansWorkspace => "partout",
            },
            "raison": self.raison.mot(),
            "detail": self.detail,
            "unique": self.retenu_par_autoriser.is_some(),
        });
        if let (Some(adresse), Some(objet)) = (&self.adresse, json.as_object_mut()) {
            objet.insert("adresse".into(), json!(adresse));
        }
        if let Genre::Envoi { fichiers } = self.genre {
            json["fichiers"] = json!(fichiers);
        }
        if let Genre::Conversations { ouvre } = self.genre {
            json["ouvre"] = json!(ouvre);
            json["titre"] = json!(texte(Code::AccordConversationsTitre, &[]));
            json["pourquoi"] = json!(texte(Code::AccordConversationsPourquoi, &[]));
        }
        if let Genre::Skill { .. } = self.genre {
            json["titre"] = json!(texte(Code::AccordSkillTitre, &[]));
            json["pourquoi"] = json!(texte(Code::AccordSkillPourquoi, &[]));
        }
        if let Genre::Extension { appels, se_dit_lecture } = self.genre {
            json["titre"] = json!(match appels {
                1 => texte(Code::AccordExtensionTitre, &[]),
                _ => texte(Code::AccordExtensionPlusieurs, &[("nombre", appels.to_string())]),
            });
            let pourquoi = if se_dit_lecture {
                Code::AccordExtensionLecture
            } else {
                Code::AccordExtensionPourquoi
            };
            let mut pourquoi = texte(pourquoi, &[]);
            if self.raison == Raison::LectureDExtension {
                pourquoi = format!("{pourquoi} {}", texte(Code::AccordExtensionSuite, &[]));
            }
            json["pourquoi"] = json!(pourquoi);
        }
        if self.supprime {
            json["supprime"] = json!(true);
        }
        if self.continue_ {
            json["continue"] = json!(true);
        }
        if let Some(Ecrit { texte, reste }) = self.ecrit.as_deref() {
            json["ecrit"] = json!({ "texte": texte, "reste": reste });
        }
        if let Some(liste) = self.deplacements.as_deref() {
            json["rangement"] = json!({
                "total": liste.total,
                "dossiers": liste.dossiers,
                "pris": liste.pris,
                "absents": liste.absents,
                "refuses": liste.refuses,
                "dossier": liste.dossier,
            });
        }
        json
    }
}

/// Ce que devient une demande.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Accorde,
    Demander(Question),
}

/// La question à poser, sauf si `retenu` l'est déjà pour le projet ; `unique` : « Autoriser » le retient.
fn demander(demande: &Demande, raison: Raison, retenu: Retenu, unique: bool, retenus: &[Retenu]) -> Decision {
    if retenus.contains(&retenu) {
        return Decision::Accorde;
    }
    Decision::Demander(Question {
        genre: demande.genre,
        lieu: demande.lieu,
        detail: demande.detail.clone(),
        adresse: None,
        raison,
        retenu_par_autoriser: unique.then_some(retenu),
        supprime: demande.supprime,
        continue_: demande.continue_,
        ecrit: demande.ecrit.clone(),
        deplacements: None,
    })
}

/// Écrire ce qui se demande où que ce soit : seul un accord retenu pour ce fichier même y vaut.
fn ce_fichier(demande: &Demande, raison: Raison, retenus: &[Retenu]) -> Decision {
    let fichier = workspace::fichier_a_autoriser(&demande.chemin);
    let retenu = Retenu::EcritureDossier(fichier.to_string_lossy().into_owned());
    demander(demande, raison, retenu, false, retenus)
}

/// Le site d'une page : son hôte, sans `www.` ; l'adresse telle quelle si elle n'en a pas.
pub fn site(adresse: &str) -> String {
    axolithe_outils::web::site(adresse)
}

/// La demande de lire une page : son site retenu, sinon la question qui montre le site.
fn page(demande: &Demande, raison: Raison, retenus: &[Retenu]) -> Decision {
    let site = site(&demande.detail);
    let retenu = Retenu::Site(site.clone());
    match demander(demande, raison, retenu, false, retenus) {
        Decision::Demander(question) => Decision::Demander(Question {
            detail: site,
            adresse: Some(demande.detail.clone()),
            ..question
        }),
        Decision::Accorde => Decision::Accorde,
    }
}

/// La règle. `proche` : rien de ce qui est envoyé au modèle qui répond ne quitte la maison (`Fournisseur::proche`).
/// Pour une page ou un serveur du réseau, `vue` : son adresse est déjà dans la conversation (`vues`).
pub fn decider_vu(niveau: Niveau, proche: bool, demande: &Demande, retenus: &[Retenu], vue: bool) -> Decision {
    // Chercher dans vos conversations ne les envoie nulle part quand le modèle est proche.
    if niveau == Niveau::ToutAutoriser || proche && matches!(demande.genre, Genre::Conversations { .. }) {
        return Decision::Accorde;
    }
    match &demande.deplacements {
        None => decider_un(niveau, proche, demande, retenus, vue),
        Some(liste) => decider_une_liste(niveau, proche, demande, liste, retenus),
    }
}

/// Une liste de déplacements : chacun de ses endroits doit être permis. Une seule question, celle du plus exigeant qui ne l'est
/// pas.
fn decider_une_liste(
    niveau: Niveau,
    proche: bool,
    demande: &Demande,
    liste: &Deplacements,
    retenus: &[Retenu],
) -> Decision {
    let mut un = Demande {
        ecrit: None,
        deplacements: None,
        ..demande.clone()
    };
    let mut questions: Vec<Question> = Vec::new();
    for (chemin, lieu) in &liste.endroits {
        un.lieu = *lieu;
        // Un endroit est un dossier, qui n'existe peut-être pas encore : la règle est celle d'un fichier qu'on y écrirait. Ce
        // qui se lance tout seul, ou est à Axolithe, est nommé lui-même.
        un.chemin = match lieu {
            Lieu::SeLance | Lieu::DAxolithe => chemin.clone(),
            Lieu::Dedans | Lieu::Dehors | Lieu::SansWorkspace | Lieu::HorsDesTravaux | Lieu::Reseau => {
                chemin.join("fichier.txt")
            }
        };
        if let Decision::Demander(question) = decider_un(niveau, proche, &un, retenus, false) {
            questions.push(question);
        }
    }
    let Some(premiere) = questions.first().cloned() else {
        return Decision::Accorde;
    };
    let suffit_une_fois = questions
        .iter()
        .all(|autre| autre.retenu_par_autoriser == premiere.retenu_par_autoriser);
    Decision::Demander(Question {
        ecrit: demande.ecrit.clone(),
        deplacements: demande.deplacements.clone(),
        retenu_par_autoriser: premiere.retenu_par_autoriser.clone().filter(|_| suffit_une_fois),
        ..premiere
    })
}

/// La question de `demande`, dont rien n'est retenu pour le projet.
fn sans_retenir(demande: &Demande, raison: Raison) -> Question {
    Question {
        genre: demande.genre,
        lieu: demande.lieu,
        detail: demande.detail.clone(),
        adresse: None,
        raison,
        retenu_par_autoriser: None,
        supprime: false,
        continue_: false,
        ecrit: demande.ecrit.clone(),
        deplacements: None,
    }
}

fn decider_un(niveau: Niveau, proche: bool, demande: &Demande, retenus: &[Retenu], vue: bool) -> Decision {
    let toujours_demander = niveau == Niveau::ToujoursDemander;
    // Au-dessus de « Toujours demander », un modèle proche lit partout ; un modèle en ligne, dans le Workspace.
    let lit_librement = !toujours_demander && (proche || demande.lieu == Lieu::Dedans);
    match (demande.genre, demande.lieu) {
        (Genre::Web, _) if toujours_demander => page(demande, Raison::Niveau, retenus),
        (Genre::Web, _) if vue => Decision::Accorde,
        (Genre::Web, _) => page(demande, Raison::Adresse, retenus),
        (Genre::Recherche, _) if toujours_demander => {
            demander(demande, Raison::Niveau, Retenu::Recherche, false, retenus)
        }
        (Genre::Recherche, _) => Decision::Accorde,
        (Genre::Conversations { .. }, _) if toujours_demander => {
            demander(demande, Raison::Conversations, Retenu::Conversations, false, retenus)
        }
        (Genre::Conversations { .. }, _) => Decision::Accorde,
        // Déjà lu et accepté tel qu'il est, à tous les niveaux (`skills`).
        (Genre::Skill { .. }, _) if vue => Decision::Accorde,
        // Son accord ne vaut pas pour un projet : il est gardé avec son contenu.
        (Genre::Skill { .. }, _) => Decision::Demander(sans_retenir(demande, Raison::Skill)),
        // Ce qu'elle fait se passe ailleurs, et ce qu'elle en dit ne se vérifie pas.
        (Genre::Extension { .. }, _) if toujours_demander => {
            Decision::Demander(sans_retenir(demande, Raison::Extension))
        }
        (Genre::Extension { .. }, _) if vue => Decision::Accorde,
        (Genre::Extension { se_dit_lecture, .. }, _) => Decision::Demander(sans_retenir(
            demande,
            if se_dit_lecture {
                Raison::LectureDExtension
            } else {
                Raison::Extension
            },
        )),
        // Des centaines de fichiers d'un coup : demandé chaque fois, même dans le Workspace, et jamais retenu.
        (Genre::Envoi { .. }, _) => Decision::Demander(sans_retenir(demande, Raison::Envoi)),
        // Le Workspace choisi est autorisé à la lecture : rien ne s'y demande, à aucun niveau.
        (Genre::Lecture, Lieu::Dedans) => Decision::Accorde,
        (Genre::Lecture, Lieu::Dehors | Lieu::SansWorkspace | Lieu::HorsDesTravaux) if lit_librement => {
            Decision::Accorde
        }
        (Genre::Lecture, Lieu::Reseau) if vue && lit_librement => Decision::Accorde,
        // Un modèle en ligne, ailleurs que dans le Workspace ou sur un serveur que vous avez nommé. Un dossier accordé
        // par une version d'avant vaut encore.
        (Genre::Lecture, Lieu::Dehors | Lieu::Reseau)
            if !toujours_demander && (demande.lieu == Lieu::Dehors || vue) =>
        {
            match dehors(demande, None, Retenu::LectureDossier, retenus) {
                Decision::Accorde => Decision::Accorde,
                Decision::Demander(_) => une_fois_pour_le_projet(demande, retenus),
            }
        }
        (Genre::Lecture, Lieu::Dehors | Lieu::Reseau | Lieu::SeLance | Lieu::DAxolithe) => {
            dehors(demande, None, Retenu::LectureDossier, retenus)
        }
        (Genre::Lecture, Lieu::SansWorkspace | Lieu::HorsDesTravaux) => {
            demander(demande, Raison::SansWorkspace, Retenu::LecturePartout, true, retenus)
        }
        (Genre::Commande, _) if demande.lecture_seule && lit_librement => Decision::Accorde,
        (Genre::Commande, _) => {
            let retenu = Retenu::Commande(demande.detail.clone());
            // Elle ne modifie rien : c'est ce qu'elle lit qui la fait demander, au même accord que les outils.
            if demande.lecture_seule && !toujours_demander && !retenus.contains(&retenu) {
                return une_fois_pour_le_projet(demande, retenus);
            }
            let raison = if demande.lecture_seule {
                Raison::Niveau
            } else {
                Raison::Commande
            };
            demander(demande, raison, retenu, false, retenus)
        }
        (Genre::Ecriture, Lieu::SeLance) => ce_fichier(demande, Raison::SeLance, retenus),
        (Genre::Ecriture, Lieu::DAxolithe) => ce_fichier(demande, Raison::DAxolithe, retenus),
        (Genre::Ecriture, Lieu::Dedans) if !toujours_demander => Decision::Accorde,
        (Genre::Ecriture, Lieu::Dedans) => demander(demande, Raison::Niveau, Retenu::EcritureDedans, false, retenus),
        (Genre::Ecriture, Lieu::Dehors | Lieu::Reseau) => {
            dehors(demande, Some(&Retenu::EcritureDehors), Retenu::EcritureDossier, retenus)
        }
        // Les travaux tiennent lieu de dossier : ailleurs, chaque fichier se demande, sauf dans un dossier accordé.
        (Genre::Ecriture, Lieu::HorsDesTravaux) => dehors(demande, None, Retenu::EcritureDossier, retenus),
        (Genre::Ecriture, Lieu::SansWorkspace) => {
            demander(demande, Raison::SansWorkspace, Retenu::EcriturePartout, true, retenus)
        }
    }
}

/// La réponse de l'utilisateur dans la zone de demande.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choix {
    Autoriser,
    Refuser,
    /// Sans réponse : le dossier ou un niveau vient de changer (`Boucle::revoir`), la demande est jugée de nouveau.
    Revoir,
}

impl Choix {
    /// Tel que la page le dit : `allow`, `deny` ; `retry`, un dossier introuvable qu'il faut regarder de nouveau.
    pub fn depuis(mot: &str) -> Option<Choix> {
        match mot {
            "allow" => Some(Choix::Autoriser),
            "deny" => Some(Choix::Refuser),

            "retry" => Some(Choix::Revoir),
            _ => None,
        }
    }
}

/// Ce que la réponse `choix` à `question` donne : accordé ou non, et ce qui est retenu pour le projet. « Revoir » n'accorde rien : la
/// conduite juge de nouveau.
pub fn repondre(question: &Question, choix: Choix) -> (bool, Option<Retenu>) {
    match choix {
        Choix::Refuser | Choix::Revoir => (false, None),
        Choix::Autoriser => (true, question.retenu_par_autoriser.clone()),
    }
}

#[cfg(test)]
mod essais;
