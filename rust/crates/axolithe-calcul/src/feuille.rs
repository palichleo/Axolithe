//! La feuille : ses lignes, dans l'ordre, telles que le modèle les a écrites. Ce qu'il envoie ensuite s'y fond : une ligne du
//! même nom est remplacée, une autre s'ajoute. Une ligne fausse n'y entre pas ; les bonnes attendent qu'il la corrige.

use std::cmp::Ordering;

use crate::fautes::{Cle, Faute, Raison};
use crate::fraction::Fraction;
use crate::ligne::{self, Autour, Cellules, Contenu, Ligne, Ordre, Refus, nue};
use crate::nombre::Nombre;
use crate::nombre_ecrit::{Ecrit, nombre_ecrit};
use crate::noms;
use crate::rangs;
use crate::tournures;
use crate::unites::{Lecture, Unite};

/// Les lignes d'une feuille, et les signes d'une ligne, au plus.
pub const LIGNES_MAX: usize = 60;
const SIGNES_MAX: usize = 1200;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Feuille {
    lignes: Vec<Ligne>,
}

/// Une donnée de la feuille : son nom, ou la case d'un tableau (la ligne, à partir de 0).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Place {
    Nom(String),
    Case(String, String, usize),
}

impl Feuille {
    /// `texte` fondu dans cette feuille, et ce qui n'a pas pu l'être.
    pub fn avec(&self, texte: &str) -> (Feuille, Vec<Faute>) {
        let mut feuille = self.clone();
        let mut fautes = Vec::new();
        // La dernière ligne posée : une ligne neuve vient juste après elle, là où le modèle l'a écrite.
        let mut apres: Option<Cle> = None;
        let mut etape: Option<String> = None;
        let mut repondues: Vec<Cle> = Vec::new();
        let texte = rangs::numerotes(&tournures::dites_autrement(texte), self);
        let texte = noms::en_un_seul_mot(&texte, self);
        for (rang, brute) in texte.lines().enumerate() {
            let Some(brute) = nue(brute) else { continue };
            let refusee = |cle: Option<Cle>, raison: Raison| Faute {
                cle: cle.unwrap_or(Cle::Illisible(rang)),
                ligne: brute.to_owned(),
                raison,
            };
            if brute.chars().count() > SIGNES_MAX {
                let raison = Raison::TropGrosse {
                    quoi: "characters in one line",
                    max: SIGNES_MAX,
                };
                fautes.push(refusee(None, raison));
                continue;
            }
            let est_une_etape = |nom: &str| {
                let ligne = feuille.ligne(&Cle::Nom(nom.to_owned()))?;
                Some(matches!(ligne.contenu, Contenu::Etape { .. }))
            };
            let autour = Autour {
                etape: etape.as_deref(),
                est_une_etape: &est_une_etape,
            };
            match ligne::lire(brute, autour, Lecture::Compte) {
                Ok(Ordre::Retirer(noms)) => {
                    for nom in noms {
                        feuille.retirer(&nom);
                    }
                }
                Ok(Ordre::Ligne(mut ligne)) => {
                    let cle = ligne.cle.clone();
                    // Deux `answer:` d'un même envoi : deux phrases de la même réponse.
                    if matches!(cle, Cle::Reponse | Cle::ReponseBrisee | Cle::ReponseSi(_)) {
                        match feuille.ligne(&cle).filter(|_| repondues.contains(&cle)) {
                            Some(avant) => ligne.a_la_suite_de(avant),
                            None => repondues.push(cle.clone()),
                        }
                    }
                    if matches!(ligne.contenu, Contenu::Etape { .. })
                        && let Cle::Nom(nom) = &cle
                    {
                        etape = Some(nom.clone());
                    }
                    if !feuille.poser(*ligne, apres.as_ref()) {
                        fautes.push(refusee(
                            Some(cle),
                            Raison::TropGrosse {
                                quoi: "lines",
                                max: LIGNES_MAX,
                            },
                        ));
                        break;
                    }
                    apres = Some(cle);
                }
                Err(refus) => {
                    let Refus { cle, raison } = *refus;
                    // Un contrôle qui la suit reste le sien.
                    if let Some(Cle::Nom(nom)) = &cle {
                        etape = Some(nom.clone());
                    }
                    fautes.push(refusee(cle, raison));
                }
            }
        }
        (feuille, fautes)
    }

    /// Vrai : elle a trouvé sa place.
    fn poser(&mut self, ligne: Ligne, apres: Option<&Cle>) -> bool {
        if let Some(la) = self.lignes.iter_mut().find(|une| une.cle == ligne.cle) {
            *la = ligne;
            return true;
        }
        if self.lignes.len() >= LIGNES_MAX {
            return false;
        }
        let rang = apres.and_then(|cle| self.lignes.iter().position(|une| une.cle == *cle));
        match rang {
            Some(rang) => self.lignes.insert(rang + 1, ligne),
            None => self.lignes.push(ligne),
        }
        true
    }

    /// Une ligne s'en va par son nom, tel que `Cle` le dit ; une étape emporte son contrôle, un tableau tout ce qu'il tient.
    fn retirer(&mut self, nom: &str) {
        self.lignes.retain(|ligne| match &ligne.cle {
            Cle::Controle(sien) => sien != nom && ligne.cle.to_string() != nom,
            Cle::Colonne(table, _) | Cle::Groupe(table) => {
                *table != nom && format!("table {table}") != nom && ligne.cle.to_string() != nom
            }
            Cle::Table(table) => table != nom && ligne.cle.to_string() != nom,
            Cle::Titre
            | Cle::Nom(_)
            | Cle::Limite(_)
            | Cle::Courbe(_)
            | Cle::Reponse
            | Cle::ReponseBrisee
            | Cle::ReponseSi(_)
            | Cle::PasRegarde
            | Cle::Illisible(_) => ligne.cle.to_string() != nom,
        });
    }

    /// Sans les lignes de ces fautes : ce qui est bon, gardé en attendant.
    pub fn sans(&self, fautes: &[Faute]) -> Feuille {
        Feuille {
            lignes: self
                .lignes
                .iter()
                .filter(|ligne| !fautes.iter().any(|faute| faute.cle == ligne.cle))
                .cloned()
                .collect(),
        }
    }

    pub fn lignes(&self) -> &[Ligne] {
        &self.lignes
    }

    pub fn ligne(&self, cle: &Cle) -> Option<&Ligne> {
        self.lignes.iter().find(|ligne| ligne.cle == *cle)
    }

    pub fn est_vide(&self) -> bool {
        self.lignes.is_empty()
    }

    fn mots(&self, cle: &Cle) -> Option<&str> {
        match &self.ligne(cle)?.contenu {
            Contenu::Mots(mots) => Some(mots.as_str()).filter(|mots| !mots.is_empty()),
            Contenu::MotsSi { .. }
            | Contenu::Donnee { .. }
            | Contenu::Etape { .. }
            | Contenu::Fonction { .. }
            | Contenu::Controle { .. }
            | Contenu::Limite { .. }
            | Contenu::Courbe { .. }
            | Contenu::Table(_)
            | Contenu::Colonne { .. }
            | Contenu::Groupe { .. } => None,
        }
    }

    pub fn titre(&self) -> &str {
        self.mots(&Cle::Titre).unwrap_or_default()
    }

    pub fn reponse(&self) -> Option<&str> {
        self.mots(&Cle::Reponse)
    }

    pub fn reponse_brisee(&self) -> Option<&str> {
        self.mots(&Cle::ReponseBrisee)
    }

    pub fn pas_regarde(&self) -> Option<&str> {
        self.mots(&Cle::PasRegarde)
    }

    /// Ses lignes, telles que le modèle les relirait. Relues, elles font la même feuille.
    pub fn source(&self) -> String {
        let lignes: Vec<&str> = self.lignes.iter().map(|ligne| ligne.source.as_str()).collect();
        lignes.join("\n")
    }

    /// Les lignes relues avec l'autre sens des mots du calendrier (`Lecture::Temps`).
    pub fn relue(&self, lecture: Lecture) -> Vec<Result<Ligne, Raison>> {
        self.lignes
            .iter()
            .map(|ligne| {
                let etape = if let Cle::Controle(etape) = &ligne.cle {
                    Some(etape.as_str())
                } else {
                    None
                };
                let autour = Autour {
                    etape,
                    est_une_etape: &|_| Some(false),
                };
                match ligne::lire(&ligne.source, autour, lecture) {
                    Ok(Ordre::Ligne(relue)) => Ok(*relue),
                    Ok(Ordre::Retirer(_)) => Ok(ligne.clone()),
                    Err(refus) => Err(refus.raison),
                }
            })
            .collect()
    }

    /// Le nombre de cette donnée avancé d'autant de crans : ce que fait une flèche, ou un nombre que l'on tire. Il s'arrête à ses
    /// bornes.
    pub fn pousser(&self, place: &Place, crans: i64) -> Result<Feuille, Raison> {
        let inconnue = || Raison::NomInconnu {
            nom: String::new(),
            proche: None,
        };
        let (valeur, (min, max)) = match (place, self.ligne(&place.cle()).map(|ligne| &ligne.contenu)) {
            (
                Place::Nom(_),
                Some(Contenu::Donnee {
                    valeur, unite, bornes, ..
                }),
            ) => (*valeur, permises(*bornes, ne_descend_pas(*valeur, unite))),
            (
                Place::Case(_, _, rang),
                Some(Contenu::Colonne {
                    cellules: Cellules::Valeurs(valeurs),
                    unite,
                }),
            ) => {
                let (valeur, _) = valeurs.get(*rang).ok_or_else(inconnue)?;
                let sans_signe = unite.as_ref().is_some_and(|unite| ne_descend_pas(*valeur, unite));
                (*valeur, permises(None, sans_signe))
            }
            _ => return Err(inconnue()),
        };
        if crans == 0 {
            return Ok(self.clone());
        }
        let pas = un_cran(valeur);
        // Sur un multiple du pas : 8 356 va à 9 000, pas à 8 856.
        let voulue = valeur.sur(pas)?.arrondi(0)?.plus(Nombre::entier(crans))?.fois(pas)?;
        let plus_loin = |borne: Option<Nombre>, sens| borne.filter(|borne| voulue.compare(*borne) == sens);
        let arretee = plus_loin(min, Ordering::Less)
            .or(plus_loin(max, Ordering::Greater))
            .unwrap_or(voulue);
        self.changer(place, &crate::ecrire::donnee(arretee))
    }

    /// Le nombre de cette donnée changé en `texte`, tel que vous l'avez tapé. La ligne du modèle garde tout le reste.
    pub fn changer(&self, place: &Place, texte: &str) -> Result<Feuille, Raison> {
        let Some(Ecrit::Nombre { valeur, chiffres, .. }) = nombre_ecrit(texte) else {
            return Err(Raison::PasUnNombre);
        };
        let mut feuille = self.clone();
        let cle = place.cle();
        let inconnue = || Raison::NomInconnu {
            nom: cle.to_string(),
            proche: None,
        };
        let ligne = feuille
            .lignes
            .iter_mut()
            .find(|une| une.cle == cle)
            .ok_or_else(inconnue)?;
        let nouveau = match (&mut ligne.contenu, place) {
            (
                Contenu::Donnee {
                    valeur: ancienne,
                    chiffres: anciens,
                    unite,
                    bornes,
                },
                Place::Nom(_),
            ) => {
                dans_les_bornes(valeur, permises(*bornes, ne_descend_pas(*ancienne, unite)))?;
                (*ancienne, *anciens) = (valeur, chiffres.clone());
                chiffres
            }
            (
                Contenu::Colonne {
                    cellules: Cellules::Valeurs(valeurs),
                    unite,
                },
                Place::Case(_, _, rang),
            ) => {
                let ici = valeurs.get_mut(*rang).ok_or_else(inconnue)?;
                let sans_signe = unite.as_ref().is_some_and(|unite| ne_descend_pas(ici.0, unite));
                dans_les_bornes(valeur, permises(None, sans_signe))?;
                *ici = (valeur, chiffres);
                let tous: Vec<&str> = valeurs.iter().map(|(_, chiffres)| chiffres.as_str()).collect();
                tous.join(", ")
            }
            _ => return Err(inconnue()),
        };
        ligne.source = avec_ce_nombre(&ligne.source, &nouveau);
        Ok(feuille)
    }
}

impl Place {
    /// La ligne qui la tient.
    pub fn cle(&self) -> Cle {
        match self {
            Place::Nom(nom) => Cle::Nom(nom.clone()),
            Place::Case(table, colonne, _) => Cle::Colonne(table.clone(), colonne.clone()),
        }
    }
}

type Bornes = (Option<Nombre>, Option<Nombre>);

/// Une grandeur (12 kN/m, 6 m) ne passe pas sous zéro, sauf une température, ou si elle y était déjà.
fn ne_descend_pas(ancienne: Nombre, unite: &Unite) -> bool {
    !unite.dimension.est_aucune() && !unite.est_un_thermometre() && !ancienne.est_negatif()
}

fn permises(ecrites: Option<(Nombre, Nombre)>, sans_signe: bool) -> Bornes {
    match ecrites {
        Some((min, max)) => (Some(min), Some(max)),
        None => (sans_signe.then(|| Nombre::entier(0)), None),
    }
}

/// Un cran : autour d'un vingtième du nombre, en 1, 2 ou 5 ; au moins un entier quand il est entier.
fn un_cran(valeur: Nombre) -> Nombre {
    let voulu = valeur.valeur().abs() / 20.0;
    if valeur.en_entier().is_some() && voulu <= 1.0 {
        return Nombre::entier(1);
    }
    let crans = (-30..=30)
        .flat_map(|rang| [1, 2, 5].map(|debut| Fraction::entier(10).puissance(rang)?.fois(Fraction::entier(debut))));
    let loin = |cran: &Fraction| (cran.approchee() / voulu).ln().abs();
    crans
        .flatten()
        .min_by(|a, b| loin(a).total_cmp(&loin(b)))
        .unwrap_or(Fraction::UN)
        .into()
}

fn dans_les_bornes(valeur: Nombre, (min, max): Bornes) -> Result<(), Raison> {
    let dehors = min.is_some_and(|min| valeur.compare(min) == Ordering::Less)
        || max.is_some_and(|max| valeur.compare(max) == Ordering::Greater);
    if !dehors {
        return Ok(());
    }
    let dite = |borne: Nombre| crate::ecrire::donnee(borne);
    Err(Raison::HorsBornes {
        min: min.map(dite),
        max: max.map(dite),
    })
}

/// `source` avec un autre nombre après son `=` : le nom, l'unité, les bornes et les libellés restent à la lettre.
fn avec_ce_nombre(source: &str, nouveau: &str) -> String {
    let (formule, libelles) = source.split_at(source.find('|').unwrap_or(source.len()));
    let Some(egal) = formule.find('=') else {
        return source.to_owned();
    };
    let (gauche, droite) = formule.split_at(egal + 1);
    let bornes = droite.find(" in ").map_or("", |rang| droite[rang..].trim_end());
    let ancien = droite.find(" in ").map_or(droite, |rang| &droite[..rang]);
    // Une unité écrite sans crochets, derrière le nombre.
    let collee = match nombre_ecrit(ancien) {
        Some(Ecrit::Nombre { unite: Some(unite), .. }) => format!(" {unite}"),
        Some(Ecrit::Nombre { unite: None, .. } | Ecrit::Ambigu(_)) | None => String::new(),
    };
    let espace = if libelles.is_empty() { "" } else { " " };
    format!("{gauche} {nouveau}{collee}{bornes}{espace}{libelles}")
}

#[cfg(test)]
#[path = "feuille/essais.rs"]
mod essais;
