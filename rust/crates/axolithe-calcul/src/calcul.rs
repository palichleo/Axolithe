//! La feuille calculée et contrôlée, en textes prêts à montrer. La page place et aligne : elle ne calcule ni n'arrondit rien.

use std::collections::BTreeSet;

use crate::ecrire::{self, avec_unite};
use crate::fautes::{Cle, Faute, Raison};
use crate::formule::{Comparaison, Expr};
use crate::intervalle::Intervalle;
use crate::ligne::{Contenu, Ligne, Quand};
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

impl Calcul {
    /// Elle a autre chose que des nombres donnés : de quoi la montrer.
    pub fn montre_un_resultat(&self) -> bool {
        self.blocs
            .iter()
            .any(|bloc| !matches!(bloc.corps, Corps::Donnee { .. } | Corps::Fonction { .. }))
    }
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
    fautes.extend(atelier.unites_dites(&blocs));
    fautes.extend(atelier.citations_impossibles(tient));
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
    let mots = sens.ligne(cle)?.contenu.mots()?;
    (!mots.is_empty()).then(|| mots.to_owned())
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
            Contenu::Mots(_)
            | Contenu::MotsSi { .. }
            | Contenu::Controle { .. }
            | Contenu::Colonne { .. }
            | Contenu::Groupe { .. } => (None, None),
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

    /// Un morceau de la réponse qui est un nombre : ce qu'il montre, puis son unité telle qu'elle peut s'écrire.
    fn dire(&self, blocs: &[Bloc], morceau: &Morceau) -> Option<(String, Vec<String>)> {
        let (valeur, unite) = match morceau {
            Morceau::Mots(_) => return None,
            Morceau::Valeur(cle) => (self.citee(blocs, cle)?, self.sens.unite(cle)),
            Morceau::Calcul(texte, formule) => {
                let unite = self.sens.unite(&Cle::Nom(texte.clone()));
                (Grandeur::de(self.premier.formule(formule).ok()?, &unite).ok()?, unite)
            }
        };
        Some((valeur.dite(), vec![valeur.unite.clone(), unite.ecrite, unite.texte]))
    }

    /// Toutes les réponses écrites, celle qui se dit et les autres.
    fn reponses(&self) -> impl Iterator<Item = &Ligne> {
        self.sens.lignes().iter().filter(|ligne| {
            matches!(ligne.cle, Cle::Reponse | Cle::ReponseBrisee | Cle::ReponseSi(_))
                && ligne.contenu.mots().is_some_and(|mots| !mots.is_empty())
        })
    }

    /// Les réponses qui disent une autre unité que celle du nombre qu'elles citent.
    fn unites_dites(&self, blocs: &[Bloc]) -> Vec<Faute> {
        let contredite = |ligne: &Ligne| {
            let morceaux = reponse::morceaux(ligne.contenu.mots()?).ok()?;
            morceaux.windows(2).find_map(|deux| {
                let (_, unites) = self.dire(blocs, deux.first()?)?;
                let Morceau::Mots(suite) = deux.last()? else {
                    return None;
                };
                let dite = reponse::autre_unite(suite, &unites)?.to_owned();
                let sienne = unites.first().cloned().unwrap_or_default();
                Some(Raison::ReponseAutreUnite { dite, sienne })
            })
        };
        self.reponses()
            .filter_map(|ligne| contredite(ligne).map(|raison| faute(ligne, raison)))
            .collect()
    }

    /// Les réponses qui citent un calcul impossible : celle du moment, et partout la ligne qu'un tableau n'a pas.
    fn citations_impossibles(&self, tient: Option<bool>) -> Vec<Faute> {
        let choisie = self.choisie(tient).map(|ligne| &ligne.cle);
        let impossible = |ligne: &Ligne| {
            let morceaux = reponse::morceaux(ligne.contenu.mots()?).ok()?;
            morceaux.iter().find_map(|morceau| {
                let Morceau::Calcul(_, formule) = morceau else {
                    return None;
                };
                let raison = self.premier.formule(formule).err()?;
                let sienne = Some(&ligne.cle) == choisie && !matches!(raison, Raison::Attend(_));
                (sienne || matches!(raison, Raison::RangAbsent { .. })).then_some(raison)
            })
        };
        self.reponses()
            .filter_map(|ligne| impossible(ligne).map(|raison| faute(ligne, raison)))
            .collect()
    }

    /// La réponse du moment : la première dont la condition est vraie, celle d'une limite dépassée, ou celle de tous les jours.
    fn choisie(&self, tient: Option<bool>) -> Option<&Ligne> {
        let vraie = |quand: &Quand| match quand {
            Quand::Tenue => tient != Some(false),
            Quand::Vrai(si) => self.premier.formule(si).is_ok_and(|vaut| !vaut.est_nul()),
        };
        let sous_condition = self
            .reponses()
            .find(|ligne| matches!(&ligne.contenu, Contenu::MotsSi { quand, .. } if vraie(quand)));
        let ecrite = |cle: Cle| self.reponses().find(|ligne| ligne.cle == cle);
        sous_condition
            .or_else(|| ecrite(Cle::ReponseBrisee).filter(|_| tient == Some(false)))
            .or_else(|| ecrite(Cle::Reponse))
    }

    fn repondre(&self, blocs: &[Bloc], tient: Option<bool>) -> (Option<String>, Option<Grand>) {
        let choisie = self.choisie(tient);
        let morceaux = |ligne: &Ligne| {
            let mots = ligne.contenu.mots().unwrap_or_default();
            reponse::morceaux(mots).unwrap_or_default()
        };
        let texte = choisie.and_then(|ligne| reponse::redigee(&morceaux(ligne), |morceau| self.dire(blocs, morceau)));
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
        self.reponses()
            .filter_map(|ligne| {
                let citee = reponse::citer(ligne.contenu.mots()?, &connus)?;
                Some((ligne.cle.clone(), citee))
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
