//! Ce que le modèle essaie dans sa maquette (`preview`, `try`) : ses gestes, écrits en mots simples (`click Envoyer`), lus ici puis
//! joués par la page (`routes/apercus/actions/`) ; et ce que chacun a changé, dit en une ligne. « nothing changed » est la réponse
//! qui compte le plus : elle n'est dite que si la page l'a dite.
//!
//! Comme un relevé, ces réponses viennent d'une page où tourne le script de la maquette : rien n'y est cru, chaque texte est tenu
//! sur une ligne et coupé, un genre inconnu est laissé de côté.

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Value, json};

use super::releve::{self, Releve, nombre, propre};

/// Les gestes joués d'un coup, au plus.
const ACTIONS_MAX: usize = 10;
/// Un texte écrit par le modèle, un texte pris dans la maquette, une erreur de script, et toute une ligne, au plus.
const SAISI_MAX: usize = 500;
const DIT_MAX: usize = 60;
const ERREUR_MAX: usize = 160;
const LIGNE_MAX: usize = 320;
/// Les défauts apparus après les gestes, dits au plus.
const DEFAUTS_DITS: usize = 3;
const ATTENTE_MAX: f64 = 10.0;

const FORMES: &str = "click X, type TEXT in X, choose OPTION in X, press KEY, wait SECONDS";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Geste {
    Clic,
    DoubleClic,
    Survoler,
    Cocher,
    Decocher,
    Ecrire,
    Choisir,
    Touche,
    Attendre,
}

/// Un geste : `cible`, l'élément tel qu'on le voit (vide : là où l'on en est) ; `texte`, ce qui s'y écrit, s'y choisit, ou la touche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    /// Tel que le modèle l'a écrit : c'est ce que sa réponse lui redit.
    pub dite: String,
    pub geste: Geste,
    pub cible: String,
    pub texte: String,
    pub ms: u32,
}

/// Sans les guillemets qui l'entourent.
fn nu(texte: &str) -> &str {
    let texte = texte.trim();
    for (ouvre, ferme) in [('"', '"'), ('\'', '\''), ('`', '`'), ('«', '»'), ('“', '”')] {
        if let Some(dedans) = texte.strip_prefix(ouvre).and_then(|reste| reste.strip_suffix(ferme)) {
            return dedans.trim();
        }
    }
    texte
}

/// `ecrite` coupée à son dernier ` mot ` : ce qui est devant, ce qui suit.
fn coupee<'a>(ecrite: &'a str, mots: &[&str]) -> Option<(&'a str, &'a str)> {
    mots.iter()
        .filter_map(|mot| ecrite.rfind(mot).map(|place| (place, mot.len())))
        .max()
        .map(|(place, long)| (nu(&ecrite[..place]), nu(&ecrite[place + long..])))
}

/// Une touche du clavier, plutôt que le nom d'un bouton : une lettre, un nom connu, ou les deux avec `Control+`.
fn est_une_touche(mot: &str) -> bool {
    const TOUCHES: &[&str] = &[
        "enter",
        "return",
        "escape",
        "esc",
        "tab",
        "space",
        "spacebar",
        "backspace",
        "delete",
        "del",
        "home",
        "end",
        "pageup",
        "pagedown",
        "up",
        "down",
        "left",
        "right",
        "arrowup",
        "arrowdown",
        "arrowleft",
        "arrowright",
    ];
    let derniere = mot.rsplit_once('+').map_or(mot, |(_, touche)| touche);
    mot.chars().count() == 1 || derniere.chars().count() == 1 || TOUCHES.contains(&derniere.to_lowercase().as_str())
}

impl Action {
    /// Le geste que `ecrite` demande ; rien : pas compris.
    pub fn lire(ecrite: &str) -> Option<Action> {
        let ecrite: String = ecrite.trim().chars().take(SAISI_MAX).collect();
        let (verbe, reste) = ecrite
            .split_once(char::is_whitespace)
            .map_or((ecrite.as_str(), ""), |(verbe, reste)| (verbe, reste.trim()));
        let verbe = verbe.trim_end_matches(':').to_lowercase();
        const DANS: &[&str] = &[" in ", " into "];
        let action = |geste, cible: &str, texte: &str| {
            Some(Action {
                dite: propre(Some(&Value::from(ecrite.as_str())), DIT_MAX + 20),
                geste,
                cible: nu(cible).to_owned(),
                texte: nu(texte).to_owned(),
                ms: 0,
            })
        };
        let sur = |geste, cible: &str| (!cible.is_empty()).then(|| action(geste, cible, "")).flatten();
        // Écrire ou choisir quelque chose, dans un champ nommé ou là où l'on en est.
        let dans = |geste| match coupee(reste, DANS) {
            Some((texte, cible)) if !cible.is_empty() => action(geste, cible, texte),
            _ => (!reste.is_empty()).then(|| action(geste, "", reste)).flatten(),
        };
        match verbe.as_str() {
            "click" | "tap" => sur(Geste::Clic, reste.strip_prefix("on ").unwrap_or(reste)),
            "double-click" | "doubleclick" | "dblclick" => {
                sur(Geste::DoubleClic, reste.strip_prefix("on ").unwrap_or(reste))
            }
            "hover" => sur(Geste::Survoler, reste.strip_prefix("over ").unwrap_or(reste)),
            "check" => sur(Geste::Cocher, reste),
            "uncheck" => sur(Geste::Decocher, reste),
            "type" | "enter" | "write" => dans(Geste::Ecrire),
            "fill" | "set" => match coupee(reste, if verbe == "set" { &[" to "] } else { &[" with "] }) {
                Some((cible, texte)) => action(Geste::Ecrire, cible, texte),
                None => dans(Geste::Ecrire),
            },
            "choose" | "select" | "pick" => dans(Geste::Choisir),
            "press" => {
                let (touche, cible) = coupee(reste, DANS).unwrap_or((nu(reste), ""));
                if est_une_touche(touche) {
                    action(Geste::Touche, cible, touche)
                } else {
                    sur(Geste::Clic, reste)
                }
            }
            "wait" => {
                // (« wait 2 », « wait for 2 seconds », « wait 500ms » ; sans nombre, une seconde.)
                let ms = reste
                    .split_whitespace()
                    .find_map(|mot| {
                        let (compte, unite) = mot.strip_suffix("ms").map_or((mot, 1000.0), |compte| (compte, 1.0));
                        let compte = compte.trim_end_matches(char::is_alphabetic).parse::<f64>().ok()?;
                        Some(compte * unite)
                    })
                    .unwrap_or(1000.0);
                action(Geste::Attendre, "", "").map(|action| Action {
                    ms: ms.clamp(0.0, ATTENTE_MAX * 1000.0) as u32,
                    ..action
                })
            }
            _ => None,
        }
    }

    /// Tel que la page le joue.
    pub fn json(&self) -> Value {
        let (geste, texte) = match self.geste {
            Geste::Clic => ("clic", ""),
            Geste::DoubleClic => ("clic", "double"),
            Geste::Survoler => ("survoler", ""),
            Geste::Cocher => ("cocher", "oui"),
            Geste::Decocher => ("cocher", "non"),
            Geste::Ecrire => ("ecrire", self.texte.as_str()),
            Geste::Choisir => ("choisir", self.texte.as_str()),
            Geste::Touche => ("touche", self.texte.as_str()),
            Geste::Attendre => ("attendre", ""),
        };
        json!({"geste": geste, "cible": self.cible, "texte": texte, "ms": self.ms})
    }
}

/// Ce que le modèle demande d'essayer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Essai {
    pub actions: Vec<Action>,
    /// Le premier qui n'est pas compris : rien n'est joué après lui.
    pub obscure: Option<String>,
    /// Combien en tout, avec ceux qui ne seront pas joués.
    pub demandees: usize,
    /// L'image d'après le dernier est voulue.
    pub image: bool,
}

impl Essai {
    pub fn lire(ecrites: &[String], image: bool) -> Essai {
        // (Un petit modèle les écrit parfois l'une sous l'autre, dans un seul texte.)
        let ecrites: Vec<&str> = ecrites
            .iter()
            .flat_map(|ecrite| ecrite.lines())
            .filter(|ecrite| !ecrite.trim().is_empty())
            .collect();
        let mut essai = Essai {
            demandees: ecrites.len(),
            image,
            ..Essai::default()
        };
        for ecrite in ecrites.into_iter().take(ACTIONS_MAX) {
            match Action::lire(ecrite) {
                Some(action) => essai.actions.push(action),
                None => {
                    essai.obscure = Some(propre(Some(&Value::from(ecrite)), DIT_MAX + 20));
                    break;
                }
            }
        }
        essai
    }
}

/// Une chose qu'un geste a changée, ou pourquoi il n'a rien fait. Chacune vient de `routes/apercus/actions/actions.js`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fait {
    genre: String,
    texte: String,
    valeur: String,
    /// Ce qu'il y avait à la place de ce qui n'est pas là.
    parmi: Vec<String>,
    ligne: u32,
    /// Combien d'autres du même genre.
    plus: u32,
    /// Changé sans doute par la page elle-même.
    seul: bool,
}

/// Pourquoi l'essai s'est arrêté.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fin {
    /// Tout a été joué, ou un geste n'a pas trouvé ce qu'il visait : sa réponse le dit.
    Finie,
    Boucle,
    Partie,
    Relancee,
    Temps,
    SansReponse,
}

/// Ce que des gestes joués permettent de dire de la maquette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bilan {
    /// Chacun a changé quelque chose, et son script n'a rien dit.
    Reussi,
    /// Son script a fait une erreur pendant eux, ou ne finit plus.
    Rate,
    /// Un geste sans effet, qui ne trouve rien ou pas joué : rien ne permet de dire.
    Doute,
}

/// Les gestes joués, pour l'application : la marque sous la réponse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Joue {
    /// Tels que le modèle les a écrits, à la suite.
    pub gestes: String,
    pub bilan: Bilan,
}

/// L'image d'après les gestes, le temps que le modèle la voie : son fichier part avec elle. Celle de la conversation reste celle de
/// l'ouverture.
#[derive(Debug, PartialEq, Eq)]
pub struct DePassage(pub PathBuf);

impl Drop for DePassage {
    fn drop(&mut self) {
        // (Déjà partie : rien à faire.)
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Ce que l'essai a donné.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suite {
    pub faits: Vec<Vec<Fait>>,
    pub fin: Fin,
    /// Les défauts qui n'étaient pas là à l'ouverture.
    pub releve: Releve,
    pub image: Result<Arc<DePassage>, String>,
}

impl Fait {
    fn lire(valeur: &Value) -> Option<Fait> {
        let genre = valeur.get("genre")?.as_str()?.to_owned();
        let erreur = genre == "erreur";
        let fait = Fait {
            texte: propre(valeur.get("texte"), DIT_MAX),
            valeur: propre(valeur.get("valeur"), if erreur { ERREUR_MAX } else { DIT_MAX }),
            parmi: valeur
                .get("parmi")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .take(ACTIONS_MAX)
                .map(|un| propre(Some(un), DIT_MAX / 2))
                .filter(|un| !un.is_empty())
                .collect(),
            ligne: nombre(valeur.get("ligne"), 1_000_000),
            plus: nombre(valeur.get("plus"), 10_000),
            seul: valeur.get("seul").and_then(Value::as_bool).unwrap_or(false),
            genre,
        };
        // Un genre inconnu ne se dit pas, donc ne se garde pas.
        (fait.genre == "plusieurs" || fait.dit("").is_some()).then_some(fait)
    }

    /// La maquette a répondu au geste ; `voulu` : ce que le modèle a voulu y écrire. Ce qu'elle a sans doute changé d'elle-même
    /// ne répond pas.
    fn repond(&self, voulu: &str) -> bool {
        !self.seul
            && match self.genre.as_str() {
                "erreur" | "rien" | "bouge" | "couvert" | "cache" | "introuvable" | "ferme" | "plusieurs" => false,
                "champ" => !self.valeur.is_empty() || voulu.is_empty(),
                _ => true,
            }
    }

    /// `"Pain", "Lait" (+3 more)`.
    fn liste(&self) -> String {
        let dits: Vec<String> = self.parmi.iter().map(|un| format!("\"{un}\"")).collect();
        format!("{}{}", dits.join(", "), self.encore())
    }

    fn encore(&self) -> String {
        if self.plus > 0 {
            format!(" (+{} more)", self.plus)
        } else {
            String::new()
        }
    }

    /// Le fait, en quelques mots ; `voulu` : ce que le modèle a voulu y écrire.
    fn dit(&self, voulu: &str) -> Option<String> {
        let (texte, valeur) = (format!("\"{}\"", self.texte), format!("\"{}\"", self.valeur));
        let element = format!("<{}>", self.texte);
        let ou = if self.ligne > 0 {
            format!(" (line {})", self.ligne)
        } else {
            String::new()
        };
        let encore = self.encore();
        let etat = matches!(self.valeur.as_str(), "checked" | "unchecked" | "enabled" | "disabled");
        Some(match self.genre.as_str() {
            "erreur" => format!("script error: {}{ou}", self.valeur),
            "question" => format!("it asks {texte} (answer with \"click OK\" or \"click Annuler\")"),
            "alerte" => format!("an alert says {texte}"),
            "reclame" => match self.valeur.as_str() {
                "required" => format!("{texte}{ou} is required"),
                "" => format!("{texte}{ou} is not valid"),
                genre => format!("{texte}{ou} is not a valid {genre}"),
            },
            "lien" => format!("it leads to {}", self.valeur),
            "son" => "it plays a sound".into(),
            "ferme" => format!("it opens {}, which a mockup cannot show", self.valeur),
            "champ" if self.valeur.is_empty() && voulu.is_empty() => "the field is now empty".into(),
            "champ" if self.valeur.is_empty() => "the field stays empty".into(),
            "champ" => format!("the field says {valeur}"),
            "choisi" => format!("it is now {valeur}"),
            "coche" => format!("it is now {}", self.valeur),
            "choix" => format!("its list: {}", self.liste()),
            "pret" => "the field is ready to type in".into(),
            "valeur" if self.valeur.is_empty() => format!("{texte} is now empty{encore}"),
            "valeur" if etat => format!("{texte} is now {}{encore}", self.valeur),
            "valeur" => format!("{texte} is now {valeur}{encore}"),
            "devient" => format!("{texte} becomes {valeur}{ou}{encore}"),
            "vient" => format!("{texte} appears{ou}{encore}"),
            "part" => format!("{texte} goes away{encore}"),
            "passe" => format!("{texte} shows for a moment, then goes{ou}"),
            "ordre" => format!("the order changes: {}", self.liste()),
            "dessin" => format!("{element}{ou} is redrawn{encore}"),
            "parait" => format!("{element} appears{ou}{encore}"),
            "disparait" => format!("{element} goes away{encore}"),
            "aspect" if self.valeur.is_empty() => format!("{element}{ou} looks different{encore}"),
            "aspect" => format!("{element}{ou} looks different (class {valeur}){encore}"),
            "defile" => "the page scrolls".into(),
            "anime" => format!("{element}{ou} is animated"),
            "eclair" => format!("{element}{ou} looks different for a moment"),
            // (Dit d'abord : « nothing changed », devant, ferait corriger un jeu qui marche.)
            "bouge" => format!("cannot be told, {element}{ou} moves by itself; elsewhere, "),
            "couvert" => format!("{element}{ou} covers it, so nobody can click it"),
            "cache" => format!("{texte}{ou} is hidden: do first what shows it"),
            "introuvable" if self.texte.is_empty() => "say in which field: type TEXT in X".into(),
            "introuvable" if self.parmi.is_empty() => format!("no {texte} there"),
            "introuvable" => format!("no {texte} there. It has: {}", self.liste()),
            "rien" => match self.valeur.as_str() {
                "envoi" => "nothing changed: the form was sent, but no script answers it".into(),
                "grise" => "nothing changed: it is disabled".into(),
                "fige" => "nothing changed: it is read-only".into(),
                "survol" => "nothing changed (a CSS :hover cannot be tried)".into(),
                "trop" => "nothing seen to change, but the page is too big to see all of it".into(),
                "cache" => format!("nothing visible changed, only the code of {element}{ou}"),
                _ => "nothing changed".into(),
            },
            _ => return None,
        })
    }
}

/// Ce qu'un geste a donné, en une ligne.
fn ligne(faits: &[Fait], voulu: &str) -> String {
    let bouge = faits.iter().find(|fait| fait.genre == "bouge");
    let mut dit = bouge.and_then(|fait| fait.dit(voulu)).unwrap_or_default();
    let mut avant: Option<&Fait> = None;
    for fait in faits
        .iter()
        .filter(|fait| !matches!(fait.genre.as_str(), "plusieurs" | "bouge"))
    {
        let Some(un) = fait.dit(voulu) else { continue };
        let lien = match avant {
            // Ce que la page a changé d'elle-même se dit à part : ce n'est pas une réponse.
            Some(autre) if fait.seul && autre.seul => ", ",
            _ if fait.seul => " right away. Later, probably by itself: ",
            None if fait.genre == "reclame" => "not sent, ",
            None => "",
            Some(autre) if autre.genre == fait.genre => ", ",
            Some(_) => "; ",
        };
        if dit.chars().count() + un.chars().count() > LIGNE_MAX {
            dit.push_str("; and more");
            break;
        }
        dit.push_str(lien);
        dit.push_str(&un);
        avant = Some(fait);
    }
    if avant.is_none() {
        "the page did not say what changed".into()
    } else {
        dit
    }
}

impl Suite {
    /// Ce que la page a envoyé ; `image` : celle d'après, déjà gardée de passage, ou pourquoi il n'y en a pas.
    pub fn lire(valeur: &Value, image: Result<Arc<DePassage>, String>) -> Suite {
        let faits = valeur.get("faits").and_then(Value::as_array);
        Suite {
            faits: faits
                .into_iter()
                .flatten()
                .take(ACTIONS_MAX)
                .map(|siens| siens.as_array().into_iter().flatten().filter_map(Fait::lire).collect())
                .collect(),
            fin: match valeur["fin"].as_str() {
                Some("finie") => Fin::Finie,
                Some("boucle") => Fin::Boucle,
                Some("partie") => Fin::Partie,
                Some("relancee") => Fin::Relancee,
                Some("temps") => Fin::Temps,
                _ => Fin::SansReponse,
            },
            releve: Releve::lire(&valeur["releve"]),
            image,
        }
    }

    /// Les gestes joués et ce qu'on peut en dire ; `ouverture` : le relevé d'avant eux. Rien : aucun n'a été joué. Attendre
    /// n'est pas un geste sur la maquette : il ne prouve rien et n'enlève rien.
    pub fn joue(&self, essai: &Essai, ouverture: &Releve) -> Option<Joue> {
        // Arrêtée en route, le geste qui se jouait l'a été aussi.
        let en_route = matches!(self.fin, Fin::Boucle | Fin::Partie | Fin::Relancee | Fin::Temps);
        let joues = essai.actions.len().min(self.faits.len() + usize::from(en_route));
        if joues == 0 {
            return None;
        }
        let du_script = |releve: &Releve| releve.defauts.iter().any(|d| d.genre == releve::Genre::Script);
        let rate = self.fin == Fin::Boucle
            || du_script(&self.releve)
            || self.faits.iter().flatten().any(|fait| fait.genre == "erreur");
        let mut sur_elle = essai
            .actions
            .iter()
            .zip(&self.faits)
            .filter(|(action, _)| action.geste != Geste::Attendre)
            .peekable();
        let tous = self.fin == Fin::Finie && self.faits.len() == essai.demandees && !du_script(ouverture);
        let bilan = if rate {
            Bilan::Rate
        } else if tous
            && sur_elle.peek().is_some()
            && sur_elle.all(|(action, faits)| faits.iter().any(|fait| fait.repond(&action.texte)))
        {
            Bilan::Reussi
        } else {
            Bilan::Doute
        };
        let dites: Vec<&str> = essai.actions[..joues]
            .iter()
            .map(|action| action.dite.as_str())
            .collect();
        Some(Joue {
            gestes: dites.join(", "),
            bilan,
        })
    }

    /// Ce que le modèle en lit, après le relevé de l'ouverture : une ligne par geste, puis les défauts apparus. `suite` absente :
    /// la page n'a rien dit des gestes, ou il n'y en avait aucun à jouer.
    pub fn dite(suite: Option<&Suite>, essai: &Essai) -> String {
        let fin = suite.map_or(
            if essai.actions.is_empty() {
                Fin::Finie
            } else {
                Fin::SansReponse
            },
            |suite| suite.fin,
        );
        let mut lignes = vec!["What you tried:".to_owned()];
        let mut joues = 0;
        for (action, faits) in essai.actions.iter().zip(suite.iter().flat_map(|suite| &suite.faits)) {
            joues += 1;
            let combien = faits
                .iter()
                .find(|fait| fait.genre == "plusieurs")
                .map_or(0, |fait| fait.plus);
            let premier = if combien > 1 {
                format!(" (first of {combien})")
            } else {
                String::new()
            };
            lignes.push(format!(
                "{joues}. {}{premier}: {}",
                action.dite,
                ligne(faits, &action.texte)
            ));
        }
        let arret = match fin {
            Fin::Finie => None,
            Fin::Boucle => Some(
                "its script never ends (an infinite loop), so the page was stopped. Fix it, then call preview again.",
            ),
            Fin::Partie => Some("it tries to open another page (location). Keep it all in one page."),
            Fin::Relancee => Some("the page starts again from scratch (a reload)"),
            Fin::Temps => Some("it took too long, so the page was closed"),
            Fin::SansReponse => Some("the page did not answer"),
        };
        let mut suivante = essai.actions.get(joues).map(|action| &action.dite);
        let mut dite = suivante.and(arret).map(str::to_owned);
        if suivante.is_none() && fin == Fin::Finie {
            suivante = essai.obscure.as_ref();
            dite = suivante.map(|_| format!("not understood. Write {FORMES}."));
        }
        if let (Some(action), Some(dite)) = (suivante, dite) {
            joues += 1;
            lignes.push(format!("{joues}. {action}: {dite}"));
        }
        let reste = essai.demandees.saturating_sub(joues);
        if reste > 0 {
            let borne = if joues == ACTIONS_MAX {
                format!(", {ACTIONS_MAX} at most")
            } else {
                String::new()
            };
            lignes.push(format!("Not tried: {reste} more{borne}."));
        }
        if let Some(Suite { releve, .. }) = suite
            && !releve.defauts.is_empty()
        {
            let nouveaux = releve.defauts.len();
            let s = if nouveaux > 1 { "s" } else { "" };
            lignes.push(format!("After that, {nouveaux} new problem{s}:"));
            lignes.extend(releve.lignes(DEFAUTS_DITS));
        }
        lignes.join("\n")
    }
}

#[cfg(test)]
mod essais;
