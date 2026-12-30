//! Changer un texte ou une couleur à la main dans une maquette : la page dit ce que l'utilisateur a retouché, compté depuis la
//! version ouverte, et les fichiers se récrivent ici, sans rien toucher d'autre. Ce qu'elle dit vient du cadre où tourne le
//! script de la maquette : rien n'en est cru. Une couleur se relit comme une couleur, un texte s'écrit comme du texte, et un
//! endroit est l'une des balises ou des règles que la copie marquait (`marques`), dans les fichiers de cette version.

use std::collections::BTreeMap;
use std::ops::Range;

use serde::Deserialize;

mod css;
mod html;
pub mod marques;
mod script;

/// Les retouches d'une séance, au plus, et le texte que porte chacune : faites à la main, elles sont bien moins nombreuses.
pub const RETOUCHES_MAX: usize = 500;
const TEXTE_MAX: usize = 20_000;
/// Ce que l'agent en lit, au plus : le reste est compté.
const DITES: usize = 5;
const DIT_MAX: usize = 60;

/// Les fichiers d'une version, par leur nom depuis le dossier de la maquette.
pub type Fichiers = BTreeMap<String, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Propriete {
    Texte,
    Fond,
}

impl Propriete {
    fn css(self) -> &'static str {
        match self {
            Propriete::Texte => "color",
            Propriete::Fond => "background-color",
        }
    }
}

/// Où une couleur s'écrit : la règle de style dont l'accolade est là, ou l'attribut `style` de la balise de la page.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum Cible {
    Regle { fichier: String, regle: usize },
    Balise { balise: usize },
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "quoi", rename_all = "lowercase")]
pub enum Retouche {
    /// Un texte : `balise`, la place de l'élément qui le porte (rien : un script a fait l'élément) ; `rang`, combien de textes
    /// pareils y sont avant lui ; `avant` et `apres`, sans les blancs qui l'entourent.
    Texte {
        #[serde(default)]
        balise: Option<usize>,
        #[serde(default)]
        rang: usize,
        avant: String,
        apres: String,
    },
    /// Une couleur, écrite `#rrggbb` ; `alpha` : sa transparence gardée ; `nom` : ce qu'elle colore, pour l'agent.
    Couleur {
        cible: Cible,
        propriete: Propriete,
        avant: String,
        apres: String,
        alpha: f64,
        nom: String,
    },
}

/// Pourquoi les retouches ne se font pas ; rien n'est alors écrit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refus {
    /// Le texte n'est pas dans le fichier : la page le fabrique par script.
    Script,
    /// Un endroit que la copie ne marquait pas, ou une valeur qui n'en est pas une.
    Impossible,
}

/// Les places que les retouches désignent, comptées depuis la version ouverte, et où elles en sont après les précédentes.
struct Places(BTreeMap<(String, usize), usize>);

impl Places {
    fn ici(&self, fichier: &str, place: usize) -> Result<usize, Refus> {
        let la = self.0.get(&(fichier.to_owned(), place));
        la.copied().ok_or(Refus::Impossible)
    }

    /// Écrit `texte` à la place de `ou` dans `fichier`, et suit ce que cela déplace.
    fn ecrire(&mut self, fichiers: &mut Fichiers, fichier: &str, ou: Range<usize>, texte: &str) -> Result<(), Refus> {
        let contenu = fichiers.get_mut(fichier).ok_or(Refus::Impossible)?;
        let (avant, apres) = (ou.len(), texte.len());
        let fin = ou.end;
        contenu.replace_range(ou, texte);
        for ((sien, _), ici) in &mut self.0 {
            if sien == fichier && *ici >= fin {
                *ici = *ici + apres - avant;
            }
        }
        Ok(())
    }
}

/// Fait les retouches, dans l'ordre, sur les fichiers de la version ouverte ; `page` : celle qu'on a retouchée.
pub fn appliquer(fichiers: &mut Fichiers, page: &str, retouches: &[Retouche]) -> Result<(), Refus> {
    if retouches.len() > RETOUCHES_MAX || !fichiers.contains_key(page) {
        return Err(Refus::Impossible);
    }
    // Chaque place désignée doit être une de celles de la version ouverte.
    let balises = html::places_des_balises(&fichiers[page]);
    let mut places = Places(BTreeMap::new());
    for retouche in retouches {
        match retouche {
            Retouche::Texte {
                balise: Some(place), ..
            }
            | Retouche::Couleur {
                cible: Cible::Balise { balise: place },
                ..
            } => {
                if !balises.contains(place) {
                    return Err(Refus::Impossible);
                }
                places.0.insert((page.to_owned(), *place), *place);
            }
            Retouche::Couleur {
                cible: Cible::Regle { fichier, regle },
                ..
            } => {
                let contenu = fichiers.get(fichier).ok_or(Refus::Impossible)?;
                if !css::regles_du_fichier(fichier, contenu).contains(regle) {
                    return Err(Refus::Impossible);
                }
                places.0.insert((fichier.clone(), *regle), *regle);
            }
            Retouche::Texte { balise: None, .. } => {}
        }
    }
    for retouche in retouches {
        match retouche {
            Retouche::Texte {
                balise,
                rang,
                avant,
                apres,
            } => {
                if avant.trim().is_empty() || avant.len() > TEXTE_MAX || apres.len() > TEXTE_MAX {
                    return Err(Refus::Impossible);
                }
                let dans_la_page = match balise {
                    Some(balise) => {
                        let ici = places.ici(page, *balise)?;
                        html::texte(&fichiers[page], ici, *rang, avant, apres)
                            .map(|(ou, mis)| (page.to_owned(), ou, mis))
                    }
                    None => None,
                };
                let (fichier, ou, mis) = dans_la_page
                    .or_else(|| script::texte_de_script(fichiers, page, avant, apres))
                    .ok_or(Refus::Script)?;
                places.ecrire(fichiers, &fichier, ou, &mis)?;
            }
            Retouche::Couleur {
                cible,
                propriete,
                apres,
                alpha,
                ..
            } => {
                let couleur = couleur_ecrite(apres, *alpha).ok_or(Refus::Impossible)?;
                let (fichier, (ou, mis)) = match cible {
                    Cible::Balise { balise } => {
                        let ici = places.ici(page, *balise)?;
                        let fait = html::couleur(&fichiers[page], ici, propriete.css(), &couleur);
                        (page, fait.ok_or(Refus::Impossible)?)
                    }
                    Cible::Regle { fichier, regle } => {
                        let ici = places.ici(fichier, *regle)?;
                        let contenu = &fichiers[fichier.as_str()];
                        (
                            fichier.as_str(),
                            css::colorer(contenu, ici + 1, propriete.css(), &couleur),
                        )
                    }
                };
                places.ecrire(fichiers, fichier, ou, &mis)?;
            }
        }
    }
    Ok(())
}

/// La couleur telle qu'elle s'écrit : `#rrggbb`, ou `rgba(…)` quand elle laisse voir ce qui est derrière.
fn couleur_ecrite(hexa: &str, alpha: f64) -> Option<String> {
    let chiffres = hexa.strip_prefix('#').filter(|chiffres| chiffres.len() == 6)?;
    let octet = |rang: usize| u8::from_str_radix(chiffres.get(rang..rang + 2)?, 16).ok();
    let (rouge, vert, bleu) = (octet(0)?, octet(2)?, octet(4)?);
    if !(0.0..=1.0).contains(&alpha) {
        return None;
    }
    Some(if alpha < 1.0 {
        let alpha = (alpha * 1000.0).round() / 1000.0;
        format!("rgba({rouge}, {vert}, {bleu}, {alpha})")
    } else {
        format!("#{rouge:02x}{vert:02x}{bleu:02x}")
    })
}

/// Un texte tenu sur une ligne, coupé, sans guillemets qui fermeraient la citation.
fn cite(texte: &str) -> String {
    let une_ligne = texte.split_whitespace().collect::<Vec<_>>().join(" ").replace('"', "'");
    match une_ligne.char_indices().nth(DIT_MAX) {
        Some((coupe, _)) => format!("{}…", &une_ligne[..coupe]),
        None => une_ligne,
    }
}

/// Ce que l'agent lit des retouches d'une séance, en peu de mots.
pub fn resume(retouches: &[Retouche]) -> String {
    let une = |retouche: &Retouche| match retouche {
        Retouche::Texte { avant, apres, .. } => format!("text \"{}\" → \"{}\"", cite(avant), cite(apres)),
        Retouche::Couleur {
            propriete,
            avant,
            apres,
            nom,
            ..
        } => {
            let quoi = match propriete {
                Propriete::Texte => "color",
                Propriete::Fond => "background",
            };
            format!("{quoi} of {}: {} → {}", cite(nom), cite(avant), cite(apres))
        }
    };
    let mut dites: Vec<String> = retouches.iter().take(DITES).map(une).collect();
    if retouches.len() > DITES {
        dites.push(format!("and {} more", retouches.len() - DITES));
    }
    dites.join("; ")
}

#[cfg(test)]
mod essais;
