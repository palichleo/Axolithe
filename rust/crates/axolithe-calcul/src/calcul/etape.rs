//! Une étape : sa formule, ses nombres, son résultat, et ce que l'on en sait.

use std::collections::BTreeMap;

use super::{Atelier, Corps, Grandeur, Preuve, Recoupement, compte_juste, valeur_de};
use crate::dessin::{self, Dessin, Valeurs};
use crate::ecrire;
use crate::fautes::{Cle, Raison};
use crate::formule::Expr;
use crate::ligne::{Contenu, Ligne};
use crate::nombre::Nombre;
use crate::premier::{self, Premier};
use crate::unites::Unite;

/// Deux routes qui diffèrent de moins que cela, en proportion, sont la même.
const PAREIL: f64 = 1e-7;
/// Un contrôle plus flou que cela ne contrôle rien.
const FLOU: f64 = 1e-3;

impl Atelier<'_> {
    pub(super) fn dessin(&self) -> Dessin<'_> {
        Dessin {
            colonne: &|_, colonne| colonne.to_owned(),
            rang: &|_, rang| rang.to_string(),
            valeur: None,
        }
    }

    /// Le nom d'une colonne tel qu'il se lit : son libellé.
    fn libelle(&self, table: &str, colonne: &str) -> String {
        let libelle = self
            .sens
            .colonne(table, colonne)
            .map(|ligne| ligne.libelle.clone())
            .filter(|libelle| !libelle.is_empty());
        libelle.unwrap_or_else(|| colonne.to_owned())
    }

    fn tracer(&self, expr: &Expr, valeur: Option<Valeurs>) -> String {
        Dessin {
            colonne: &|table, colonne| self.libelle(table, colonne),
            rang: &|table, rang| self.sens.nom_du_rang(table, rang),
            valeur,
        }
        .tracer(expr)
    }

    pub(super) fn fonction(&self, cle: &Cle, variable: &str, formule: &Expr) -> String {
        let nu = |nom: &str| dessin::symbole(nom).unwrap_or_else(|| dessin::mots(nom));
        format!(
            "{}\\left({}\\right)={}",
            nu(&cle.to_string()),
            nu(variable),
            self.tracer(formule, None)
        )
    }

    pub(super) fn une_etape(&self, ligne: &Ligne, formule: &Expr) -> (Option<Corps>, Option<Raison>) {
        let nom = ligne.cle.to_string();
        let unite = self.sens.unite(&ligne.cle);
        let posee = self.sens.posee(&ligne.cle);
        let formule = posee.unwrap_or(formule);
        let rendu = self.premier.nom(&nom);
        let valeur = rendu.clone().and_then(|valeur| Grandeur::de(valeur, &unite));
        let recoupement = self.recouper(&nom);
        let contredit = match &recoupement {
            Recoupement::Contredit { gauche, droite } => Some(Raison::ControleContredit {
                gauche: gauche.modele.clone(),
                droite: droite.modele.clone(),
            }),
            Recoupement::Aucun | Recoupement::Fait(_) => None,
        };
        let raison = valeur
            .as_ref()
            .err()
            .filter(|raison| !matches!(raison, Raison::Attend(_)))
            .cloned()
            .or(contredit);
        let preuve = Preuve {
            compte: valeur_de(&rendu).is_some_and(|valeur| compte_juste(valeur, self.second.nom(&nom), &unite)),
            formule: recoupement,
            doutes: self.doutes(&[ligne]),
            unite_posee: posee.is_some(),
        };
        let (nombres, detail) = match rendu {
            Ok(rendu) => self.nombres(formule, rendu, &unite),
            Err(_) => (None, None),
        };
        let symbole = dessin::symbole(&nom);
        let dessinee = self.tracer(formule, None);
        let corps = Corps::Etape {
            // (Un nom en toutes lettres est déjà à gauche, dans le libellé.)
            tex: symbole.map_or(dessinee.clone(), |symbole| format!("{symbole}={dessinee}")),
            nombres,
            detail,
            valeur,
            preuve: Box::new(preuve),
        };
        (Some(corps), raison)
    }

    /// L'autre route de cette étape, si le modèle en a écrit une.
    fn recouper(&self, nom: &str) -> Recoupement {
        let cle = Cle::Controle(nom.to_owned());
        let Some((gauche, droite)) = self.sens.controle(nom) else {
            return Recoupement::Aucun;
        };
        let (Ok(a), Ok(b)) = (self.premier.formule(gauche), self.premier.formule(droite)) else {
            return Recoupement::Aucun;
        };
        let unite = self.sens.unite(&cle);
        let (Ok(dite), Ok(autre)) = (Grandeur::de(a, &unite), Grandeur::de(b, &unite)) else {
            return Recoupement::Aucun;
        };
        let grand = a.valeur().abs().max(b.valeur().abs());
        if (a.valeur() - b.valeur()).abs() <= PAREIL * grand {
            return Recoupement::Fait(autre);
        }
        // Un arrondi d'un seul côté les sépare : l'intervalle qui garde ce qu'il a retiré doit les réunir.
        let Some((Ok(x), Ok(y))) = self
            .large
            .as_ref()
            .map(|large| (large.formule(gauche), large.formule(droite)))
        else {
            return Recoupement::Aucun;
        };
        if !x.touche(y) {
            Recoupement::Contredit {
                gauche: dite,
                droite: autre,
            }
        } else if x.largeur().max(y.largeur()) <= FLOU * grand {
            Recoupement::Fait(autre)
        } else {
            Recoupement::Aucun
        }
    }

    /// La formule avec ses nombres. Dans les unités que l'on voit, si elles donnent bien ce résultat ; sinon en unités de base.
    fn nombres(&self, formule: &Expr, rendu: Nombre, unite: &Unite) -> (Option<String>, Option<String>) {
        let mut noms = Vec::new();
        let mut simple = true;
        formule.visiter(&mut |une| match une {
            Expr::Nom(nom) => noms.push(nom.clone()),
            // Une somme, une colonne, une fonction : leurs nombres ne tiennent pas dans une formule.
            Expr::Cellule(..)
            | Expr::Avant { .. }
            | Expr::Appel(..)
            | Expr::Colonne { .. }
            | Expr::Ligne { .. }
            | Expr::Parcours(_)
            | Expr::Pente { .. }
            | Expr::Nombre { unite: Some(_), .. } => simple = false,
            Expr::Nombre { unite: None, .. }
            | Expr::Pi
            | Expr::Fonction(..)
            | Expr::Paire(..)
            | Expr::Arrondi { .. }
            | Expr::Liste(..)
            | Expr::Si(..)
            | Expr::Oppose(_)
            | Expr::Deux(..) => {}
        });
        if !simple || noms.is_empty() {
            return (None, None);
        }
        let mut vues = BTreeMap::new();
        for nom in noms {
            let sienne = self.sens.unite(&Cle::Nom(nom.clone()));
            let Ok(vue) = self.premier.nom(&nom).and_then(|valeur| premier::vers(valeur, &sienne)) else {
                return (None, None);
            };
            vues.insert(nom, (vue, sienne));
        }
        let refaite = Premier::avec_ces_valeurs(
            self.sens,
            vues.iter().map(|(nom, (vue, _))| (nom.clone(), *vue)).collect(),
        )
        .formule(formule);
        let voulue = premier::vers(rendu, unite);
        let pareille = matches!((&refaite, &voulue), (Ok(a), Ok(b)) if (a.valeur() - b.valeur()).abs() <= PAREIL * b.valeur().abs());
        if pareille {
            let montrer = |cle: &Cle| {
                let (vue, sienne) = vues.get(&cle.to_string())?;
                Some(dessin::nombre(&self.vue(cle, *vue, sienne)))
            };
            return (Some(self.tracer(formule, Some(&montrer))), None);
        }
        let montrer = |cle: &Cle| Some(en_base(self.premier.nom(&cle.to_string()).ok()?.valeur()));
        let nature = unite.dimension.unite();
        let suite = if unite.dimension.est_aucune() {
            String::new()
        } else {
            format!("\\ {}", dessin::mots(&crate::unites::affichee(&nature)))
        };
        (
            None,
            Some(format!(
                "{}={}{suite}",
                self.tracer(formule, Some(&montrer)),
                en_base(rendu.valeur())
            )),
        )
    }

    /// Une donnée garde tous ses chiffres ; un résultat, ceux que l'on voit.
    fn vue(&self, cle: &Cle, vue: Nombre, unite: &Unite) -> String {
        match self.sens.ligne(cle).map(|ligne| &ligne.contenu) {
            Some(Contenu::Donnee { valeur, .. }) => ecrire::donnee(*valeur),
            _ => ecrire::resultat(vue, unite).texte,
        }
    }
}

/// Un nombre en unités de base : `15\,420`, `210\cdot 10^{9}`.
fn en_base(valeur: f64) -> String {
    let dit = |valeur: f64| dessin::nombre(&ecrire::en_francais(&ecrire::au_modele(valeur)));
    if valeur == 0.0 || (1e-3..1e6).contains(&valeur.abs()) {
        return dit(valeur);
    }
    let mut rang = 0i32;
    let mut mantisse = valeur;
    while mantisse.abs() >= 1e3 {
        (mantisse, rang) = (mantisse / 1e3, rang + 3);
    }
    while mantisse.abs() < 1.0 {
        (mantisse, rang) = (mantisse * 1e3, rang - 3);
    }
    format!("{}\\cdot 10^{{{rang}}}", dit(mantisse))
}
