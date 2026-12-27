//! Un tableau : toutes ses lignes, et les mêmes regroupées (« par année »), en textes alignés.

use super::{Atelier, compte_juste};
use crate::ecrire;
use crate::fautes::{Cle, Raison};
use crate::ligne::{Cellules, Contenu, Lignes};
use crate::nombre::{Nombre, Rendu};
use crate::premier::vers;
use crate::unites::Unite;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Colonne {
    pub cle: Cle,
    pub libelle: String,
    pub aide: String,
    pub unite: String,
    /// Ses cases sont des données : elles se changent une à une.
    pub donnees: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tableau {
    /// Ce que comptent ses lignes (« mois ») ; vide quand elles ont un nom, ou ne disent rien.
    pub compte: String,
    pub colonnes: Vec<Colonne>,
    /// Le nom ou le numéro de la ligne, puis ses cases.
    pub lignes: Vec<Vec<String>>,
    pub groupes: Option<Groupes>,
    /// Le second calcul est d'accord, partout.
    pub juste: bool,
    /// Les données dont il dépend et que personne n'a données.
    pub doutes: Vec<Cle>,
}

/// Les lignes regroupées : le nom d'un groupe (« Année »), et un groupe par ligne.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Groupes {
    pub libelle: String,
    pub lignes: Vec<Vec<String>>,
}

/// Une colonne calculée : ses valeurs en unités de base, et dans la sienne.
struct Faite<'a> {
    cle: Cle,
    nom: &'a str,
    unite: Unite,
    base: Vec<Nombre>,
    vues: Vec<Nombre>,
    decimales: i32,
}

impl Faite<'_> {
    fn dite(&self, vue: Nombre) -> String {
        ecrire::a_decimales(vue, self.decimales, true).texte
    }
}

impl Atelier<'_> {
    pub(super) fn un_tableau(&self, cle: &Cle) -> Result<Tableau, Raison> {
        let Cle::Table(table) = cle else {
            return Err(Raison::EtendueVide);
        };
        let etendue = self.premier.etendue(table)?;
        let siennes = self.sens.colonnes(table);
        let mut faites = Vec::new();
        for (nom, ligne) in &siennes {
            let unite = self.sens.unite(&ligne.cle);
            let base = (0..etendue.lignes)
                .map(|rang| self.premier.case(table, nom, rang))
                .collect::<Result<Vec<_>, _>>()?;
            let vues = base
                .iter()
                .map(|valeur| vers(*valeur, &unite))
                .collect::<Result<Vec<_>, _>>()?;
            let decimales = decimales_de(&vues, &unite);
            faites.push(Faite {
                cle: ligne.cle.clone(),
                nom,
                unite,
                base,
                vues,
                decimales,
            });
        }
        let noms = match self.sens.table(table) {
            Some(Lignes::Nommees(noms)) => noms.clone(),
            _ => (0..etendue.lignes).map(|rang| compter(etendue.de, rang)).collect(),
        };
        let lignes = noms.into_iter().enumerate();
        let lignes = lignes.map(|(rang, nom)| {
            std::iter::once(nom)
                .chain(faites.iter().map(|une| une.dite(une.vues[rang])))
                .collect()
        });
        let juste = faites.iter().all(|une| {
            let siens = une.base.iter().enumerate();
            siens
                .into_iter()
                .all(|(rang, valeur)| compte_juste(*valeur, self.second.case(table, une.nom, rang), &une.unite))
        });
        let toutes: Vec<_> = siennes.iter().map(|(_, ligne)| *ligne).collect();
        Ok(Tableau {
            compte: self.sens.axe(cle).texte,
            colonnes: siennes
                .iter()
                .zip(&faites)
                .map(|((_, ligne), une)| Colonne {
                    cle: une.cle.clone(),
                    libelle: ligne.libelle.clone(),
                    aide: ligne.aide.clone(),
                    unite: une.unite.texte.clone(),
                    donnees: matches!(
                        ligne.contenu,
                        Contenu::Colonne {
                            cellules: Cellules::Valeurs(_),
                            ..
                        }
                    ),
                })
                .collect(),
            lignes: lignes.collect(),
            groupes: self.groupes(table, &faites)?,
            juste,
            doutes: self.doutes(&toutes),
        })
    }

    /// Douze mois font une année : ce qui s'ajoute s'ajoute, le reste garde sa dernière valeur.
    fn groupes(&self, table: &str, faites: &[Faite]) -> Result<Option<Groupes>, Raison> {
        let Some(ligne) = self.sens.ligne(&Cle::Groupe(table.to_owned())) else {
            return Ok(None);
        };
        let Contenu::Groupe { par, sommes } = &ligne.contenu else {
            return Ok(None);
        };
        let combien = faites.first().map_or(0, |une| une.vues.len()).div_ceil(*par);
        let mut lignes = Vec::new();
        for groupe in 0..combien {
            let mut cases = vec![compter(1, groupe)];
            for une in faites {
                let siennes = une.base.chunks(*par).nth(groupe).unwrap_or_default();
                let valeur: Rendu = if sommes.iter().any(|somme| somme == une.nom) {
                    siennes
                        .iter()
                        .try_fold(Nombre::entier(0), |somme, valeur| somme.plus(*valeur))
                } else {
                    siennes.last().copied().ok_or(Raison::EtendueVide)
                };
                cases.push(une.dite(vers(valeur?, &une.unite)?));
            }
            lignes.push(cases);
        }
        Ok(Some(Groupes {
            libelle: ligne.libelle.clone(),
            lignes,
        }))
    }
}

fn compter(de: i64, rang: usize) -> String {
    ecrire::donnee(Nombre::entier(de + i64::try_from(rang).unwrap_or(0)))
}

/// Les mêmes chiffres après la virgule dans toute la colonne : ceux de sa plus grande valeur, moins les zéros que toutes ont.
fn decimales_de(vues: &[Nombre], unite: &Unite) -> i32 {
    let plus_grande = vues.iter().copied().reduce(|a, b| {
        if b.absolu().valeur() > a.absolu().valeur() {
            b
        } else {
            a
        }
    });
    let Some(plus_grande) = plus_grande else { return 0 };
    if unite.dimension.est_de_l_argent() {
        return vues.iter().map(|vue| ecrire::decimales(*vue, unite)).max().unwrap_or(0);
    }
    let au_plus = if plus_grande.en_entier().is_some() && unite.dimension.est_aucune() {
        3
    } else {
        ecrire::decimales(plus_grande, unite)
    };
    let besoin = |vue: &Nombre| {
        let dit = ecrire::a_decimales(*vue, au_plus, false).modele;
        dit.split_once('.')
            .map_or(0, |(_, decimales)| i32::try_from(decimales.len()).unwrap_or(0))
    };
    vues.iter().map(besoin).max().unwrap_or(0)
}
