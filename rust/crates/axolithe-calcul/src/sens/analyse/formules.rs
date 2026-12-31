//! La nature d'une formule, de proche en proche : ce que deviennent les unités dans une somme, un produit, une puissance, une aire.

use super::{Analyse, Echec, Genre, Memoire, Portee, Thermo, Trouve, illisible};
use crate::angles::{self, Angles};
use crate::dimension::Dimension;
use crate::ecrire::au_modele;
use crate::fautes::{Cle, Raison};
use crate::formule::{Bilan, Condition, Expr, Fonction, Operation, Paire, Parcours, Trajet};
use crate::fraction::Fraction;
use crate::lecture::est_un_nom;
use crate::ligne::Contenu;
use crate::sens::constante;
use crate::unites::Unite;

impl Analyse<'_> {
    /// Une chose, nommée au modèle avec son unité.
    fn dire(&self, expr: &Expr, genre: &Genre) -> String {
        if let Some(nombre) = expr.nombre_seul() {
            return au_modele(nombre.valeur());
        }
        let cle = if let Expr::Nom(nom) = expr {
            Cle::Nom(nom.clone())
        } else if let Expr::Cellule(table, colonne) = expr {
            Cle::Colonne(table.clone(), colonne.clone())
        } else {
            return genre.nature().dite();
        };
        match self.unite_de(&cle).filter(|unite| !unite.ecrite.is_empty()) {
            Some(unite) => format!("{cle} [{}]", unite.ecrite),
            None => format!("{cle} ({})", genre.nature().dite()),
        }
    }

    /// Ce que sont deux choses que l'on ajoute ou compare.
    pub(super) fn accord(&self, a: (&Expr, &Genre), b: (&Expr, &Genre)) -> Result<Genre, Raison> {
        let dimension = match (a.1.dimension, b.1.dimension) {
            (None, dimension) | (dimension, None) => dimension,
            (Some(la), Some(ici)) if la == ici => Some(la),
            _ => return Err(self.desaccord(a, b)),
        };
        let (un, autre) = (a.1, b.1);
        let comptes = un
            .comptes
            .accord(&autre.comptes)
            .ok_or_else(|| Raison::CalendrierDifferent {
                gauche: un.comptes.premiere().dite(),
                droite: autre.comptes.premiere().dite(),
            })?;
        let thermo = match (un.thermo, autre.thermo) {
            (Thermo::Lue, _) | (_, Thermo::Lue) => Thermo::Lue,
            (Thermo::Ecart, _) | (_, Thermo::Ecart) => Thermo::Ecart,
            (Thermo::Autre, Thermo::Autre) => Thermo::Autre,
        };
        let angles = un.angles.accord(autre.angles).ok_or(Raison::ToursEtRadians)?;
        Ok(Genre {
            dimension,
            comptes,
            thermo,
            angles,
        })
    }

    /// Deux natures qui ne vont pas ensemble. Un nombre ou un nom sans unité est le premier suspect.
    fn desaccord(&self, a: (&Expr, &Genre), b: (&Expr, &Genre)) -> Raison {
        let sans_unite = |(expr, genre): (&Expr, &Genre)| {
            let nom = if let Expr::Nom(nom) = expr {
                nom.clone()
            } else {
                au_modele(expr.nombre_seul()?.valeur())
            };
            genre.nature().est_aucune().then_some(nom)
        };
        let (gauche, droite) = (self.dire(a.0, a.1), self.dire(b.0, b.1));
        match (sans_unite(a), sans_unite(b)) {
            (Some(nom), _) => Raison::SansUnite {
                nom,
                autre: droite,
                suspect: self.nu_dans(a.0, b.0),
            },
            (None, Some(nom)) => Raison::SansUnite {
                nom,
                autre: gauche,
                suspect: self.nu_dans(b.0, a.0),
            },
            (None, None) => Raison::UnitesDifferentes { gauche, droite },
        }
    }

    /// « 1 + T.f/fc », avec fc en Hz : ce n'est pas 1 qui manque d'unité, c'est `T.f`. Et dans « 1 + 5000/fc », c'est 5000.
    fn nu_dans(&self, nombre: &Expr, autre: &Expr) -> Option<String> {
        nombre.nombre_seul()?;
        let mut nu = None;
        let mesuree = |expr: &Expr| {
            let Expr::Nom(nom) = expr else { return false };
            self.unite_de(&Cle::Nom(nom.clone()))
                .is_some_and(|unite| !unite.dimension.est_aucune())
        };
        autre.visiter(&mut |une| {
            // « 5000/fc » : c'est 5000 qui n'a pas la sienne.
            if let Expr::Deux(Operation::Sur, a, b) = une
                && nu.is_none()
                && mesuree(b)
            {
                nu = a
                    .nombre_seul()
                    .filter(|n| n.valeur() != 1.0)
                    .map(|n| au_modele(n.valeur()));
            }
            let cle = if let Expr::Nom(nom) = une {
                Cle::Nom(nom.clone())
            } else if let Expr::Cellule(table, colonne) = une {
                Cle::Colonne(table.clone(), colonne.clone())
            } else {
                return;
            };
            if nu.is_none() && self.unite_de(&cle).is_some_and(|unite| unite.texte.is_empty()) {
                nu = Some(cle.to_string());
            }
        });
        nu
    }

    /// La nature d'une formule qui doit être un nombre sans unité.
    pub(super) fn un_nombre(&self, expr: &Expr, portee: &Portee, fonction: &'static str) -> Trouve<()> {
        let genre = self.genre(expr, portee)?;
        if genre.nature().est_aucune() {
            return Ok(());
        }
        let trouvee = self.dire(expr, &genre);
        Err(Raison::FonctionAvecUnite { fonction, trouvee }.into())
    }

    pub(super) fn genre(&self, expr: &Expr, portee: &Portee) -> Trouve<Genre> {
        Ok(match expr {
            Expr::Nombre { unite: Some(unite), .. } => Genre::de(unite),
            Expr::Nombre { valeur, unite: None } => Genre {
                dimension: (!valeur.est_nul()).then_some(Dimension::AUCUNE),
                angles: Angles::du_nombre(valeur.valeur()),
                ..Genre::nombre()
            },
            Expr::Pi => Genre {
                angles: angles::PI,
                ..Genre::nombre()
            },
            Expr::Nom(nom) => match portee.variable(nom) {
                Some(genre) => genre.clone(),
                None if self.sens.table(nom).is_some() => {
                    return illisible(format!("{nom} is a table: use one of its columns, like {nom}.a"));
                }
                None => self.genre_de(&Cle::Nom(nom.clone()))?,
            },
            Expr::Cellule(table, colonne) => {
                let cle = Cle::Colonne(table.clone(), colonne.clone());
                if self.sens.ligne(&cle).is_some() && portee.table != Some(table.as_str()) {
                    return Err(Raison::HorsDuTableau(cle.to_string()).into());
                }
                self.genre_de(&cle)?
            }
            Expr::Avant { table, colonne, depart } => self.avant(table, colonne, depart.as_deref(), portee)?,
            Expr::Appel(nom, argument) => self.appel(nom, argument, portee)?,
            Expr::Fonction(fonction, a) => self.fonction(*fonction, a, portee)?,
            Expr::Paire(Paire::Reste, a, b) => self.ensemble(&[a, b], portee)?,
            Expr::Paire(Paire::Combinaisons | Paire::Pgcd, a, b) => {
                self.un_nombre(a, portee, "this function")?;
                self.un_nombre(b, portee, "this function")?;
                Genre::nombre()
            }
            Expr::Arrondi { corps, unite, .. } => {
                let genre = self.genre(corps, portee)?;
                // Les chiffres se comptent dans l'unité de la ligne : c'est elle que l'on voit. Sans elle, 7,7 L s'arrondiraient en m³ : 0.
                let sienne = genre.dimension.unwrap_or(Dimension::AUCUNE);
                let dite = unite.as_ref().is_some_and(|unite| unite.dimension == sienne);
                let un_nombre = sienne.est_aucune()
                    && unite
                        .as_ref()
                        .is_none_or(|unite| unite.facteur == Fraction::UN && !unite.pi);
                if genre.dimension.is_some() && !dite && !un_nombre {
                    return illisible(
                        "round counts decimals in the unit of its line: put this round on its own line, with its unit",
                    );
                }
                genre
            }
            Expr::Liste(_, tous) => self.ensemble(&tous.iter().collect::<Vec<_>>(), portee)?,
            Expr::Colonne { bilan, table, corps } => {
                let Some(lignes) = self.sens.table(table) else {
                    return Err(Raison::TableInconnue(table.clone()).into());
                };
                let mut dedans = self.portee_de(table, lignes);
                dedans.variables.splice(0..0, portee.variables.iter().cloned());
                let genre = self.genre(corps, &dedans)?;
                if *bilan == Bilan::Compte {
                    Genre::nombre()
                } else {
                    genre
                }
            }
            Expr::Ligne { table, corps, rang } => {
                let Some(lignes) = self.sens.table(table) else {
                    return Err(Raison::TableInconnue(table.clone()).into());
                };
                if !self.genre(rang, portee)?.nature().est_aucune() {
                    return illisible(format!("a row of {table} is a plain number, like [3]"));
                }
                let mut dedans = self.portee_de(table, lignes);
                dedans.variables.splice(0..0, portee.variables.iter().cloned());
                self.genre(corps, &dedans)?
            }
            Expr::Parcours(parcours) => self.parcours(parcours, portee)?,
            Expr::Pente { corps, variable, en } => {
                let (le_long, dedans) = match (en, portee.variable(variable)) {
                    (Some(en), _) => {
                        let genre = self.genre(en, portee)?;
                        (genre.clone(), portee.avec(variable, genre))
                    }
                    (None, Some(genre)) => (genre.clone(), portee.clone()),
                    (None, None) => {
                        return illisible(format!(
                            "{variable} has no value here: write deriv(..., {variable} = 3)"
                        ));
                    }
                };
                let haut = self.genre(corps, &dedans)?;
                Genre::simple(haut.nature().sur(le_long.nature()))
            }
            Expr::Si(condition, a, b) => {
                self.condition(condition, portee)?;
                self.ensemble(&[a, b], portee)?
            }
            Expr::Oppose(a) => self.genre(a, portee)?,
            Expr::Deux(operation, a, b) => self.deux(*operation, a, b, portee)?,
        })
    }

    fn avant(&self, table: &str, colonne: &str, depart: Option<&Expr>, portee: &Portee) -> Trouve<Genre> {
        let cle = Cle::Colonne(table.to_owned(), colonne.to_owned());
        if portee.table != Some(table) {
            return illisible(format!("prev only goes in a column of table {table}"));
        }
        let ecrite = self.sens.ligne(&cle).and_then(|ligne| ligne.contenu.unite_ecrite());
        let su = match self.genres.borrow().get(&cle) {
            Some(Memoire::Su(genre)) => Some(genre.clone()),
            _ => ecrite.map(Genre::de),
        };
        let sien = depart.map(|depart| self.genre(depart, portee)).transpose()?;
        match (su, sien, depart) {
            (Some(su), Some(sien), Some(depart)) => Ok(self.accord(
                (&Expr::Cellule(table.to_owned(), colonne.to_owned()), &su),
                (depart, &sien),
            )?),
            (Some(genre), ..) | (None, Some(genre), _) => Ok(genre),
            (None, None, _) if self.sens.ligne(&cle).is_none() => Err(self.inconnu(&cle.to_string()).into()),
            // Écrite dans une autre colonne : sa nature est aussi celle de cette ligne d'avant.
            (None, None, _) => match self.sens.depart(table, colonne) {
                Some(depart) => self.genre(depart, portee),
                None => Err(Raison::SansDepart(cle.to_string()).into()),
            },
        }
    }

    /// Plusieurs choses de même nature.
    pub(super) fn ensemble(&self, tous: &[&Expr], portee: &Portee) -> Trouve<Genre> {
        let mut commun: Option<(&Expr, Genre)> = None;
        for expr in tous {
            let sien = self.genre(expr, portee)?;
            commun = Some(match commun {
                None => (expr, sien),
                Some((premier, genre)) => (premier, self.accord((premier, &genre), (expr, &sien))?),
            });
        }
        commun.map(|(_, genre)| genre).ok_or(Echec::Dit)
    }

    fn condition(&self, condition: &Condition, portee: &Portee) -> Trouve<()> {
        match condition {
            Condition::Compare(_, a, b) => self.ensemble(&[a, b], portee).map(|_| ()),
            Condition::Et(a, b) | Condition::Ou(a, b) => {
                self.condition(a, portee)?;
                self.condition(b, portee)
            }
            Condition::Non(a) => self.condition(a, portee),
        }
    }

    fn appel(&self, nom: &str, argument: &Expr, portee: &Portee) -> Trouve<Genre> {
        let genre = self.genre(argument, portee)?;
        let Some(ligne) = self.sens.nom(nom) else {
            return Err(self.inconnu(nom).into());
        };
        let Contenu::Fonction {
            variable,
            formule,
            unite,
        } = &ligne.contenu
        else {
            return Err(Raison::PasUneFonction(nom.to_owned()).into());
        };
        if let Some(unite) = unite {
            self.unites.borrow_mut().insert(ligne.cle.clone(), unite.clone());
        }
        let rendu = self
            .genre(formule, &Portee::default().avec(variable, genre))
            .and_then(|trouve| match unite {
                Some(unite) => Ok(self.convertie(formule, &trouve, unite)?),
                None => Ok(trouve),
            });
        // La faute est dans la ligne de la fonction, pas dans celle qui l'appelle.
        rendu.map_err(|echec| {
            if let Echec::Raison(raison) = echec {
                self.faute(ligne, raison);
            }
            Echec::Dit
        })
    }

    fn fonction(&self, fonction: Fonction, a: &Expr, portee: &Portee) -> Trouve<Genre> {
        let dite = match fonction {
            Fonction::Racine => {
                let moitie = Fraction::new(1, 2).unwrap_or(Fraction::UN);
                let nature = self.genre(a, portee)?.nature().puissance(moitie);
                return Ok(Genre::simple(
                    nature.ok_or_else(|| Raison::PuissanceDUneUnite(self.premiere_mesure(a)))?,
                ));
            }
            Fonction::Absolu => return self.genre(a, portee),
            Fonction::Plancher => "floor",
            Fonction::Plafond => "ceil",
            Fonction::Exponentielle => "exp",
            Fonction::Logarithme => "ln",
            Fonction::LogarithmeDecimal => "log10",
            Fonction::Sinus => "sin",
            Fonction::Cosinus => "cos",
            Fonction::Tangente => "tan",
            Fonction::ArcSinus => "asin",
            Fonction::ArcCosinus => "acos",
            Fonction::ArcTangente => "atan",
            Fonction::Factorielle => "factorial",
        };
        self.un_nombre(a, portee, dite)?;
        if matches!(fonction, Fonction::Sinus | Fonction::Cosinus | Fonction::Tangente)
            && !self.genre(a, portee)?.angles.est_un_angle()
        {
            return Err(self.tours_nus(a).into());
        }
        Ok(Genre::nombre())
    }

    fn parcours(&self, parcours: &Parcours, portee: &Portee) -> Trouve<Genre> {
        if !est_un_nom(&parcours.plage.variable) {
            return illisible("the variable of a range is one word");
        }
        let bouts = self.ensemble(&[&parcours.plage.de, &parcours.plage.a], portee)?;
        if parcours.trajet == Trajet::Somme && !bouts.nature().est_aucune() {
            self.un_nombre(&parcours.plage.de, portee, "a sum")?;
            self.un_nombre(&parcours.plage.a, portee, "a sum")?;
        }
        let corps = self.genre(&parcours.corps, &portee.avec(&parcours.plage.variable, bouts.clone()))?;
        Ok(match parcours.trajet {
            Trajet::Somme | Trajet::Min | Trajet::Max => corps,
            Trajet::Aire => Genre::simple(corps.nature().fois(bouts.nature())),
            Trajet::Racine => bouts,
        })
    }

    fn deux(&self, operation: Operation, a: &Expr, b: &Expr, portee: &Portee) -> Trouve<Genre> {
        let (un, autre) = (self.genre(a, portee)?, self.genre(b, portee)?);
        let deux_lues = un.thermo == Thermo::Lue && autre.thermo == Thermo::Lue;
        match operation {
            Operation::Plus if deux_lues => {
                illisible("two temperatures do not add: write a difference in K, like 5 [K]")
            }
            Operation::Plus | Operation::Moins => {
                let genre = self.accord((a, &un), (b, &autre))?;
                let thermo = if deux_lues { Thermo::Ecart } else { genre.thermo };
                Ok(Genre { thermo, ..genre })
            }
            Operation::Fois | Operation::Sur => {
                for (expr, genre) in [(a, &un), (b, &autre)] {
                    if genre.thermo == Thermo::Lue {
                        let nom = if let Expr::Nom(nom) = expr { nom } else { "T" };
                        return Err(Raison::ThermometreDansUnProduit(nom.to_owned()).into());
                    }
                }
                Ok(self.produit(operation == Operation::Sur, (a, &un), (b, &autre)))
            }
            Operation::Puissance => self.puissance((a, &un), b, &autre),
        }
    }

    fn produit(&self, divise: bool, (a, un): (&Expr, &Genre), (b, autre): (&Expr, &Genre)) -> Genre {
        let envers = if divise {
            autre.comptes.puissance(-1)
        } else {
            autre.comptes.clone()
        };
        // Un nombre écrit peut changer des ans en mois : c'est peut-être ce qu'il fait là.
        let comptes = match (self.rapport(a), self.rapport(b)) {
            (_, Some(k)) => un.comptes.par(if divise { 1.0 / k } else { k }),
            (Some(k), None) => envers.par(k),
            (None, None) => un.comptes.fois(&envers),
        };
        let (haut, bas) = (un.nature(), autre.nature());
        let nul = un.dimension.is_none() || !divise && autre.dimension.is_none();
        Genre {
            dimension: (!nul).then(|| if divise { haut.sur(bas) } else { haut.fois(bas) }),
            comptes,
            thermo: Thermo::Autre,
            angles: if divise {
                un.angles.sur(autre.angles)
            } else {
                un.angles.fois(autre.angles)
            },
        }
    }

    /// La première grandeur de `expr`, avec son unité.
    fn premiere_mesure(&self, expr: &Expr) -> Option<(String, String)> {
        let mut trouvee = None;
        expr.visiter(&mut |une| {
            if trouvee.is_none()
                && let Expr::Nom(nom) = une
                && let Some(unite) = self.unite_de(&Cle::Nom(nom.clone()))
                && !unite.dimension.est_aucune()
            {
                trouvee = Some((nom.clone(), unite.ecrite));
            }
        });
        trouvee
    }

    fn puissance(&self, (a, un): (&Expr, &Genre), b: &Expr, autre: &Genre) -> Trouve<Genre> {
        if !autre.nature().est_aucune() {
            return Err(Raison::ExposantAvecUnite(self.dire(b, autre)).into());
        }
        let fixe = constante(b);
        let dimension = match un.dimension {
            Some(nature) if !nature.est_aucune() => {
                let levee = fixe.and_then(|n| nature.puissance(n));
                Some(levee.ok_or_else(|| Raison::PuissanceDUneUnite(self.premiere_mesure(a)))?)
            }
            nature => nature,
        };
        let entier = fixe
            .filter(|n| n.est_entiere())
            .and_then(|n| i32::try_from(n.haut()).ok());
        Ok(Genre {
            dimension,
            comptes: entier.map(|n| un.comptes.puissance(n)).unwrap_or_default(),
            thermo: Thermo::Autre,
            angles: entier.map_or(angles::AUCUN, |n| un.angles.puissance(n)),
        })
    }

    /// Le nombre sans unité qu'est une expression, s'il est écrit : dans la formule, ou dans une donnée sans unité.
    fn rapport(&self, expr: &Expr) -> Option<f64> {
        if let Some(fraction) = constante(expr) {
            return Some(fraction.approchee());
        }
        let Expr::Nom(nom) = expr else { return None };
        if let Contenu::Donnee { valeur, unite, .. } = &self.sens.nom(nom)?.contenu
            && *unite == Unite::aucune()
        {
            Some(valeur.valeur())
        } else {
            None
        }
    }
}
