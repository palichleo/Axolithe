//! La feuille calculée et contrôlée, en textes prêts à montrer. La page place et aligne : elle ne calcule ni n'arrondit rien.

use std::collections::BTreeSet;

use crate::ecrire::{self, avec_unite};
use crate::fautes::{Cle, Faute, Raison};
use crate::formule::{Comparaison, Expr};
use crate::intervalle::Intervalle;
use crate::ligne::{Contenu, Ligne};
use crate::nombre::{Nombre, Rendu};
use crate::premier::{self, Premier};
use crate::reponse::{self, Morceau};
use crate::second::{self, Second};
use crate::sens::Sens;
use crate::unites::Unite;

mod courbe;
mod etape;
mod tableau;

pub use courbe::{Courbe, Point};
pub use tableau::{Colonne, Groupes, Tableau};

/// Une valeur et son unité.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grandeur {
    pub texte: String,
    pub unite: String,
    /// Pour le modèle : `11.5 mm`.
    pub modele: String,
}

impl Grandeur {
    /// D'une valeur en unités de base, montrée dans `unite`.
    fn de(valeur: Nombre, unite: &Unite) -> Result<Grandeur, Raison> {
        let vue = premier::vers(valeur, unite)?;
        let ecrire::Texte { texte, modele } = ecrire::resultat(vue, unite);
        Ok(Grandeur {
            texte,
            modele: format!("{modele} {}", unite.ecrite).trim_end().to_owned(),
            unite: ecrire::accordee(&unite.texte, vue.valeur()),
        })
    }

    pub fn dite(&self) -> String {
        avec_unite(&self.texte, &self.unite)
    }
}

/// Ce que l'on sait d'un résultat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preuve {
    /// Le second calcul tombe sur les mêmes chiffres.
    pub compte: bool,
    pub formule: Recoupement,
    /// Les données dont il dépend et que personne n'a données.
    pub doutes: Vec<Cle>,
    /// Son unité est celle que le modèle a écrite : sa formule n'a que des nombres nus, rien ne la contrôle.
    pub unite_posee: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recoupement {
    /// Aucun contrôle écrit, ou un contrôle trop flou pour trancher.
    Aucun,
    /// L'autre route arrive au même endroit : ce qu'elle a trouvé.
    Fait(Grandeur),
    Contredit {
        gauche: Grandeur,
        droite: Grandeur,
    },
}

/// Le signe d'un résultat à l'écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signe {
    /// Compte juste et formule recoupée.
    Plein,
    /// Compte juste, mais formule pas recoupée, ou un nombre douteux au-dessus.
    Moitie,
    Faux,
}

impl Preuve {
    pub fn signe(&self) -> Signe {
        match &self.formule {
            Recoupement::Contredit { .. } => Signe::Faux,
            Recoupement::Fait(_) if self.compte && self.doutes.is_empty() && !self.unite_posee => Signe::Plein,
            Recoupement::Fait(_) | Recoupement::Aucun => Signe::Moitie,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bloc {
    pub cle: Cle,
    pub libelle: String,
    pub aide: String,
    pub corps: Corps,
}

/// Une valeur qui n'a pas pu se faire garde sa raison.
#[derive(Debug, Clone, PartialEq)]
pub enum Corps {
    Donnee {
        symbole: Option<String>,
        valeur: Grandeur,
        /// Personne ne l'a donnée : « Non vérifié ».
        douteuse: bool,
    },
    Fonction {
        tex: String,
    },
    Etape {
        /// `M=\dfrac{qL^{2}}{8}`
        tex: String,
        /// `\dfrac{15\times 6^{2}}{8}`, quand ces nombres-là donnent bien ce résultat-là.
        nombres: Option<String>,
        /// Sinon, le calcul en unités de base, avec son résultat.
        detail: Option<String>,
        valeur: Result<Grandeur, Raison>,
        preuve: Box<Preuve>,
    },
    Limite {
        tex: String,
        borne: Result<Grandeur, Raison>,
        tient: Option<bool>,
        /// Où l'on en est de la limite : 0,58 pour 11,5 mm sur 20.
        part: Option<f64>,
    },
    Courbe(Result<Courbe, Raison>),
    Tableau(Result<Tableau, Raison>),
}

/// Le nombre que la carte montre en grand : le premier que la réponse cite.
#[derive(Debug, Clone, PartialEq)]
pub struct Grand {
    pub cle: Cle,
    pub libelle: String,
    pub valeur: Grandeur,
    /// Sa limite, s'il en a une : ce qu'elle vaut, si elle tient, où l'on en est.
    pub limite: Option<(Grandeur, bool, Option<f64>)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Calcul {
    pub titre: String,
    pub blocs: Vec<Bloc>,
    /// Rien : elle cite un nombre qui n'a pas pu se calculer, ou il n'y en a pas.
    pub reponse: Option<String>,
    /// Toutes les limites tiennent ; rien sans limite.
    pub tient: Option<bool>,
    pub pas_regarde: Option<String>,
    pub grand: Option<Grand>,
    /// Les données que personne n'a données.
    pub douteuses: BTreeSet<Cle>,
    /// Les phrases de la réponse où un nombre est recopié, réécrites avec son nom.
    pub citations: Vec<(Cle, String)>,
    /// Ce qui n'a pas pu se calculer ou se contredit, avec sa ligne. Vide : la feuille peut se montrer.
    pub fautes: Vec<Faute>,
}

struct Atelier<'a> {
    sens: &'a Sens,
    premier: Premier<'a>,
    second: Second<'a>,
    /// Le second calcul, sans perdre ce que les arrondis retirent : pour comparer deux routes.
    large: Option<Second<'a>>,
    douteuses: &'a BTreeSet<Cle>,
}

/// Calcule et contrôle. `douteuses` : les données que personne n'a données.
pub fn calculer(sens: &Sens, douteuses: &BTreeSet<Cle>) -> Calcul {
    let controles = sens
        .lignes()
        .iter()
        .any(|ligne| matches!(ligne.contenu, Contenu::Controle { .. }));
    let atelier = Atelier {
        sens,
        premier: Premier::calculer(sens),
        second: Second::calculer(sens, false),
        large: controles.then(|| Second::calculer(sens, true)),
        douteuses,
    };
    let mut fautes = Vec::new();
    let mut blocs = Vec::new();
    for ligne in sens.lignes() {
        let (corps, raison) = atelier.un_bloc(ligne);
        if let Some(raison) = raison {
            fautes.push(faute(ligne, raison));
        }
        blocs.extend(corps.map(|corps| Bloc {
            cle: ligne.cle.clone(),
            libelle: ligne.libelle.clone(),
            aide: ligne.aide.clone(),
            corps,
        }));
    }
    let limites = blocs.iter().filter_map(|bloc| {
        if let Corps::Limite { tient, .. } = bloc.corps {
            Some(tient)
        } else {
            None
        }
    });
    // Une seule qui ne se sait pas : rien ne se dit.
    let tient = limites.reduce(|a, b| Some(a? && b?)).flatten();
    let (reponse, grand) = atelier.repondre(&blocs, tient);
    Calcul {
        douteuses: douteuses.clone(),
        citations: atelier.citations(&blocs),
        titre: mots(sens, &Cle::Titre).unwrap_or_default(),
        blocs,
        reponse,
        tient,
        pas_regarde: mots(sens, &Cle::PasRegarde),
        grand,
        fautes,
    }
}

fn faute(ligne: &Ligne, raison: Raison) -> Faute {
    Faute {
        cle: ligne.cle.clone(),
        ligne: ligne.source.clone(),
        raison,
    }
}

fn mots(sens: &Sens, cle: &Cle) -> Option<String> {
    let Contenu::Mots(mots) = &sens.ligne(cle)?.contenu else {
        return None;
    };
    (!mots.is_empty()).then(|| mots.clone())
}

/// Le second calcul est d'accord : le nombre est dedans, et l'écart ne se verrait pas à l'écran.
fn compte_juste(valeur: Nombre, second: Option<Intervalle>, unite: &Unite) -> bool {
    let (Ok(ici), Some(Ok(la))) = (
        premier::vers(valeur, unite),
        second.map(|second| second::vers(second, unite)),
    ) else {
        return false;
    };
    let v = ici.valeur();
    let marge = 1e-12 * v.abs();
    let visible = 10f64.powi(-ecrire::decimales(ici, unite));
    la.bas() - marge <= v && v <= la.haut() + marge && la.largeur() <= (0.02 * visible).max(1e-11 * v.abs())
}

/// Ce que l'on borne d'abord, puis la borne : `L/300 >= f` se lit `f <= L/300`.
fn orientee<'e>(gauche: &'e Expr, signe: Comparaison, droite: &'e Expr) -> (&'e Expr, Comparaison, &'e Expr) {
    if matches!(gauche, Expr::Nom(_)) || !matches!(droite, Expr::Nom(_)) {
        return (gauche, signe, droite);
    }
    let envers = match signe {
        Comparaison::Inferieur => Comparaison::Superieur,
        Comparaison::InferieurOuEgal => Comparaison::SuperieurOuEgal,
        Comparaison::Superieur => Comparaison::Inferieur,
        Comparaison::SuperieurOuEgal => Comparaison::InferieurOuEgal,
        Comparaison::Egal | Comparaison::Different => signe,
    };
    (droite, envers, gauche)
}

impl Atelier<'_> {
    /// Ce qu'une ligne montre, et ce qui ne va pas.
    fn un_bloc(&self, ligne: &Ligne) -> (Option<Corps>, Option<Raison>) {
        match &ligne.contenu {
            Contenu::Mots(_) | Contenu::Controle { .. } | Contenu::Colonne { .. } | Contenu::Groupe { .. } => {
                (None, None)
            }
            Contenu::Donnee { valeur, unite, .. } => {
                let nom = ligne.cle.to_string();
                let corps = Corps::Donnee {
                    symbole: crate::dessin::symbole(&nom),
                    valeur: Grandeur {
                        texte: ecrire::donnee(*valeur),
                        unite: ecrire::accordee(&unite.texte, valeur.valeur()),
                        modele: format!("{} {}", ecrire::au_modele(valeur.valeur()), unite.ecrite)
                            .trim_end()
                            .to_owned(),
                    },
                    douteuse: self.douteuses.contains(&ligne.cle),
                };
                (Some(corps), None)
            }
            Contenu::Fonction { variable, formule, .. } => (
                Some(Corps::Fonction {
                    tex: self.fonction(&ligne.cle, variable, formule),
                }),
                None,
            ),
            Contenu::Etape { formule, .. } => self.une_etape(ligne, formule),
            Contenu::Limite {
                gauche,
                comparaison,
                droite,
            } => self.une_limite(&ligne.cle, (gauche, *comparaison, droite)),
            Contenu::Courbe { corps, plage } => dite(self.une_courbe(&ligne.cle, corps, plage.as_ref()), Corps::Courbe),
            Contenu::Table(_) => dite(self.un_tableau(&ligne.cle), Corps::Tableau),
        }
    }

    fn une_limite(
        &self,
        cle: &Cle,
        (gauche, signe, droite): (&Expr, Comparaison, &Expr),
    ) -> (Option<Corps>, Option<Raison>) {
        let tex = format!(
            "{}{}{}",
            self.dessin().tracer(gauche),
            crate::dessin::comparaison(signe),
            self.dessin().tracer(droite)
        );
        let (quoi, signe, borne) = orientee(gauche, signe, droite);
        let unite = self.sens.unite(cle);
        let (quoi, borne) = (self.premier.formule(quoi), self.premier.formule(borne));
        let montree = borne.clone().and_then(|borne| Grandeur::de(borne, &unite));
        let (mut tient, mut part) = (None, None);
        if let (Ok(quoi), Ok(borne)) = (&quoi, &borne) {
            tient = Some(premier::tient(signe, quoi.compare(*borne)));
            // Deux températures n'ont pas de part, ni une borne nulle.
            let positifs = quoi.valeur() >= 0.0 && borne.valeur() > 0.0;
            part = (positifs && !unite.est_un_thermometre()).then(|| quoi.valeur() / borne.valeur());
        }
        let raison = quoi
            .err()
            .or(borne.err())
            .filter(|raison| !matches!(raison, Raison::Attend(_)));
        (
            Some(Corps::Limite {
                tex,
                borne: montree,
                tient,
                part,
            }),
            raison,
        )
    }

    /// Les données dont ces lignes dépendent, et que personne n'a données.
    fn doutes(&self, lignes: &[&Ligne]) -> Vec<Cle> {
        if self.douteuses.is_empty() {
            return Vec::new();
        }
        let siennes: BTreeSet<Cle> = lignes.iter().flat_map(|ligne| self.sens.dependances(ligne)).collect();
        siennes.intersection(self.douteuses).cloned().collect()
    }

    /// La valeur d'un nom ou d'une limite, pour la réponse.
    fn citee(&self, blocs: &[Bloc], cle: &Cle) -> Option<Grandeur> {
        match &blocs.iter().find(|bloc| bloc.cle == *cle)?.corps {
            Corps::Donnee { valeur, .. } => Some(valeur.clone()),
            Corps::Etape { valeur, .. } | Corps::Limite { borne: valeur, .. } => valeur.clone().ok(),
            Corps::Fonction { .. } | Corps::Courbe(_) | Corps::Tableau(_) => None,
        }
    }

    fn repondre(&self, blocs: &[Bloc], tient: Option<bool>) -> (Option<String>, Option<Grand>) {
        let ligne = |cle: Cle| {
            self.sens
                .ligne(&cle)
                .filter(|ligne| matches!(&ligne.contenu, Contenu::Mots(mots) if !mots.is_empty()))
        };
        let (tenue, brisee) = (ligne(Cle::Reponse), ligne(Cle::ReponseBrisee));
        let choisie = if tient == Some(false) { brisee.or(tenue) } else { tenue };
        let morceaux = |ligne: &Ligne| {
            let Contenu::Mots(mots) = &ligne.contenu else {
                return Vec::new();
            };
            reponse::morceaux(mots).unwrap_or_default()
        };
        let dire = |morceau: &Morceau| {
            let (valeur, unite) = match morceau {
                Morceau::Mots(_) => return None,
                Morceau::Valeur(cle) => (self.citee(blocs, cle)?, self.sens.unite(cle)),
                Morceau::Calcul(texte, formule) => {
                    let unite = self.sens.unite(&Cle::Nom(texte.clone()));
                    (Grandeur::de(self.premier.formule(formule).ok()?, &unite).ok()?, unite)
                }
            };
            Some((valeur.dite(), vec![valeur.unite.clone(), unite.ecrite, unite.texte]))
        };
        let texte = choisie.and_then(|ligne| reponse::redigee(&morceaux(ligne), dire));
        let premier_cite = choisie.and_then(|ligne| {
            morceaux(ligne).into_iter().find_map(|morceau| {
                if let Morceau::Valeur(cle @ Cle::Nom(_)) = morceau {
                    Some(cle)
                } else {
                    None
                }
            })
        });
        let derniere = || {
            blocs
                .iter()
                .rev()
                .find(|bloc| matches!(bloc.corps, Corps::Etape { .. }))
                .map(|bloc| bloc.cle.clone())
        };
        let grand = premier_cite.or_else(derniere).and_then(|cle| self.grand(blocs, cle));
        (texte, grand)
    }

    fn grand(&self, blocs: &[Bloc], cle: Cle) -> Option<Grand> {
        let bloc = blocs.iter().find(|bloc| bloc.cle == cle)?;
        let limite = blocs.iter().find_map(|autre| {
            let Corps::Limite {
                borne: Ok(borne),
                tient: Some(tient),
                part,
                ..
            } = &autre.corps
            else {
                return None;
            };
            let Contenu::Limite {
                gauche,
                comparaison,
                droite,
            } = &self.sens.ligne(&autre.cle)?.contenu
            else {
                return None;
            };
            let (quoi, ..) = orientee(gauche, *comparaison, droite);
            matches!(quoi, Expr::Nom(nom) if Cle::Nom(nom.clone()) == cle).then(|| (borne.clone(), *tient, *part))
        });
        Some(Grand {
            valeur: self.citee(blocs, &cle)?,
            libelle: bloc.libelle.clone(),
            cle,
            limite,
        })
    }

    /// Les phrases de la réponse, leurs nombres recopiés remplacés par le nom de la valeur.
    fn citations(&self, blocs: &[Bloc]) -> Vec<(Cle, String)> {
        let nu = |texte: &str| texte.replace(|c: char| c.is_whitespace(), "");
        let connus: Vec<(String, String, String)> = blocs
            .iter()
            .filter_map(|bloc| {
                Some((
                    nu(&self.citee(blocs, &bloc.cle)?.texte),
                    bloc.cle.to_string(),
                    bloc.libelle.clone(),
                ))
            })
            .collect();
        [Cle::Reponse, Cle::ReponseBrisee]
            .into_iter()
            .filter_map(|cle| {
                let citee = reponse::citer(&mots(self.sens, &cle)?, &connus)?;
                Some((cle, citee))
            })
            .collect()
    }
}

/// Un bloc fait ou manqué, et sa raison quand elle est à lui.
fn dite<T>(rendu: Result<T, Raison>, corps: impl Fn(Result<T, Raison>) -> Corps) -> (Option<Corps>, Option<Raison>) {
    let raison = rendu
        .as_ref()
        .err()
        .filter(|raison| !matches!(raison, Raison::Attend(_)))
        .cloned();
    (Some(corps(rendu)), raison)
}

/// La valeur, en unités de base, si les deux calculs la donnent.
fn valeur_de(rendu: &Rendu) -> Option<Nombre> {
    rendu.as_ref().ok().copied()
}

#[cfg(test)]
mod essais;
