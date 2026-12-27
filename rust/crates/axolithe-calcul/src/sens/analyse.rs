//! La nature de chaque formule : une longueur, une force, des € par mois… Une faute se dit sur la ligne qui la porte, une seule
//! fois : ce qui en dépend se tait.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::BTreeMap;

use super::{Sens, ordre};
use crate::calendrier::{Comptes, Etiquette};
use crate::conversions;
use crate::dimension::Dimension;
use crate::ecrire::au_modele;
use crate::fautes::{Cle, Faute, Raison};
use crate::formule::{Expr, Plage};
use crate::fraction::Fraction;
use crate::ligne::{Cellules, Contenu, Ligne, Lignes};
use crate::nombre::Nombre;
use crate::reponse::{self, Morceau};
use crate::unites::{self, Lecture, Unite};

mod formules;

/// Une température lue sur un thermomètre, un écart entre deux, ou autre chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Thermo {
    Autre,
    Lue,
    Ecart,
}

#[derive(Debug, Clone, PartialEq)]
struct Genre {
    /// Rien : zéro, qui va avec tout.
    dimension: Option<Dimension>,
    comptes: Comptes,
    thermo: Thermo,
}

impl Genre {
    fn simple(dimension: Dimension) -> Genre {
        Genre {
            dimension: Some(dimension),
            comptes: Comptes::default(),
            thermo: Thermo::Autre,
        }
    }

    fn nombre() -> Genre {
        Genre::simple(Dimension::AUCUNE)
    }

    fn de(unite: &Unite) -> Genre {
        Genre {
            dimension: Some(unite.dimension),
            comptes: unite.etiquette.into(),
            thermo: if unite.est_un_thermometre() {
                Thermo::Lue
            } else {
                Thermo::Autre
            },
        }
    }

    fn nature(&self) -> Dimension {
        self.dimension.unwrap_or(Dimension::AUCUNE)
    }
}

/// Pourquoi une formule n'a pas de nature.
enum Echec {
    Raison(Raison),
    /// La faute est sur une autre ligne, et déjà dite.
    Dit,
}

impl From<Raison> for Echec {
    fn from(raison: Raison) -> Self {
        Echec::Raison(raison)
    }
}

fn illisible<T>(dit: impl Into<String>) -> Trouve<T> {
    Err(Raison::Illisible(dit.into()).into())
}

type Trouve<T> = Result<T, Echec>;

/// Où se lit une formule : les variables qui y ont une valeur, et le tableau dont elle est une ligne.
#[derive(Clone, Default)]
struct Portee<'a> {
    variables: Vec<(String, Genre)>,
    table: Option<&'a str>,
}

impl Portee<'_> {
    fn avec(&self, nom: &str, genre: Genre) -> Self {
        let mut autre = self.clone();
        autre.variables.push((nom.to_owned(), genre));
        autre
    }

    fn variable(&self, nom: &str) -> Option<&Genre> {
        self.variables
            .iter()
            .rev()
            .find(|(sien, _)| sien == nom)
            .map(|(_, genre)| genre)
    }
}

#[derive(Clone)]
enum Memoire {
    EnCours,
    Su(Genre),
    Rate,
}

struct Analyse<'a> {
    sens: &'a Sens,
    genres: RefCell<BTreeMap<Cle, Memoire>>,
    unites: RefCell<BTreeMap<Cle, Unite>>,
    axes: RefCell<BTreeMap<Cle, Unite>>,
    fautes: RefCell<Vec<Faute>>,
}

pub(super) fn essayer(mut lignes: Vec<Ligne>) -> Result<Sens, Vec<Faute>> {
    unites_des_limites(&mut lignes);
    let rangs = lignes
        .iter()
        .enumerate()
        .map(|(rang, ligne)| (ligne.cle.clone(), rang))
        .collect();
    let mut sens = Sens {
        lignes,
        rangs,
        unites: BTreeMap::new(),
        axes: BTreeMap::new(),
        ordre: Vec::new(),
    };
    sens.ordre = ordre::ordonner(&sens)?;
    let analyse = Analyse {
        sens: &sens,
        genres: RefCell::default(),
        unites: RefCell::default(),
        axes: RefCell::default(),
        fautes: RefCell::default(),
    };
    for ligne in sens.ordre.iter().filter_map(|cle| sens.ligne(cle)) {
        analyse.une_ligne(ligne);
    }
    let (unites, axes) = (analyse.unites.into_inner(), analyse.axes.into_inner());
    let mut fautes = analyse.fautes.into_inner();
    // Dites dans l'ordre où le modèle a écrit ses lignes.
    fautes.sort_by_key(|faute| sens.rangs.get(&faute.cle).copied());
    if fautes.is_empty() {
        (sens.unites, sens.axes) = (unites, axes);
        Ok(sens)
    } else {
        Err(fautes)
    }
}

/// « limit V >= 1300 », avec `V [€]` : 1 300 €. Un nombre nu n'y a qu'un sens possible, l'unité de ce qu'il borne.
fn unites_des_limites(lignes: &mut [Ligne]) {
    let ecrites: BTreeMap<String, Unite> = lignes
        .iter()
        .filter_map(|ligne| Some((ligne.cle.to_string(), ligne.contenu.unite_ecrite()?.clone())))
        .collect();
    for ligne in lignes {
        let Contenu::Limite { gauche, droite, .. } = &mut ligne.contenu else {
            continue;
        };
        let (nombre, autre) = if matches!(droite, Expr::Nombre { .. }) {
            (droite, gauche)
        } else {
            (gauche, droite)
        };
        if let (
            Expr::Nombre {
                unite: unite @ None, ..
            },
            Expr::Nom(nom),
        ) = (nombre, autre)
        {
            *unite = ecrites
                .get(nom)
                .filter(|unite| !unite.texte.is_empty())
                .cloned()
                .map(Box::new);
        }
    }
}

impl Analyse<'_> {
    fn faute(&self, ligne: &Ligne, raison: Raison) {
        let mut fautes = self.fautes.borrow_mut();
        if !fautes.iter().any(|faute| faute.cle == ligne.cle) {
            fautes.push(Faute {
                cle: ligne.cle.clone(),
                ligne: ligne.source.clone(),
                raison,
            });
        }
    }

    fn une_ligne(&self, ligne: &Ligne) {
        let dite = match &ligne.contenu {
            Contenu::Mots(mots) => self.des_mots(&ligne.cle, mots),
            Contenu::Donnee { .. } | Contenu::Etape { .. } | Contenu::Colonne { .. } => {
                self.genre_de(&ligne.cle).map(|_| ())
            }
            // Tant que rien ne l'appelle, l'unité de sa variable ne se sait pas : elle se contrôle à l'appel.
            Contenu::Fonction { .. } => Ok(()),
            Contenu::Controle { gauche, droite } => self.un_controle(&ligne.cle, gauche, droite),
            Contenu::Limite { gauche, droite, .. } => self.une_limite(&ligne.cle, gauche, droite),
            Contenu::Courbe { corps, plage } => self.une_courbe(&ligne.cle, corps, plage.as_ref()),
            Contenu::Table(lignes) => self.une_table(&ligne.cle, lignes),
            Contenu::Groupe { sommes, .. } => self.un_groupe(&ligne.cle, sommes),
        };
        let dite = dite.and_then(|()| {
            let sortie = if let Contenu::Fonction { unite, .. } = &ligne.contenu {
                unite.clone()
            } else {
                self.unite_de(&ligne.cle)
            };
            let unites = |cle: &Cle| self.unite_de(cle);
            let ici = conversions::sans(ligne.variable().unwrap_or_default(), &unites);
            let en_trop = |formule| conversions::en_trop(formule, sortie.as_ref(), &ici);
            match ligne.contenu.formules().into_iter().find_map(en_trop) {
                Some(raison) => Err(raison.into()),
                None => Ok(()),
            }
        });
        if let Err(Echec::Raison(raison)) = dite {
            self.faute(ligne, raison);
        }
    }

    fn unite_de(&self, cle: &Cle) -> Option<Unite> {
        self.unites.borrow().get(cle).cloned()
    }

    /// La nature d'une ligne qui a une valeur. Sa faute, s'il y en a une, se dit ici.
    fn genre_de(&self, cle: &Cle) -> Trouve<Genre> {
        let connue = self.genres.borrow().get(cle).cloned();
        match connue {
            Some(Memoire::Su(genre)) => return Ok(genre),
            Some(Memoire::Rate) => return Err(Echec::Dit),
            Some(Memoire::EnCours) => return Err(Raison::Boucle(vec![cle.to_string()]).into()),
            None => {}
        }
        let Some(ligne) = self.sens.ligne(cle) else {
            return Err(self.inconnu(&cle.to_string()).into());
        };
        self.genres.borrow_mut().insert(cle.clone(), Memoire::EnCours);
        let genre = self.genre_de_ligne(ligne);
        let (memoire, rendu) = match genre {
            Ok(genre) => (Memoire::Su(genre.clone()), Ok(genre)),
            Err(echec) => {
                if let Echec::Raison(raison) = echec {
                    self.faute(ligne, raison);
                }
                // Son unité écrite suffit à contrôler les lignes qui s'en servent : toutes les fautes se disent ainsi d'un coup.
                match ligne
                    .contenu
                    .unite_ecrite()
                    .filter(|_| !matches!(ligne.contenu, Contenu::Fonction { .. }))
                {
                    Some(unite) => {
                        self.unites.borrow_mut().insert(cle.clone(), unite.clone());
                        (Memoire::Su(Genre::de(unite)), Ok(Genre::de(unite)))
                    }
                    None => (Memoire::Rate, Err(Echec::Dit)),
                }
            }
        };
        self.genres.borrow_mut().insert(cle.clone(), memoire);
        rendu
    }

    fn genre_de_ligne(&self, ligne: &Ligne) -> Trouve<Genre> {
        match &ligne.contenu {
            Contenu::Donnee {
                unite, valeur, bornes, ..
            } => {
                self.unites.borrow_mut().insert(ligne.cle.clone(), unite.clone());
                if let Some((min, max)) = bornes
                    && (valeur.compare(*min) == Ordering::Less || valeur.compare(*max) == Ordering::Greater)
                {
                    let dite = |borne: &Nombre| Some(au_modele(borne.valeur()));
                    return Err(Raison::HorsBornes {
                        min: dite(min),
                        max: dite(max),
                    }
                    .into());
                }
                Ok(Genre::de(unite))
            }
            Contenu::Etape { formule, unite } => {
                self.avec_son_unite(ligne, formule, unite.as_ref(), &Portee::default())
            }
            Contenu::Colonne { cellules, unite } => self.une_colonne(ligne, cellules, unite.as_ref()),
            Contenu::Fonction { .. } => Err(Raison::FonctionSansVariable(ligne.cle.to_string()).into()),
            Contenu::Mots(_)
            | Contenu::Controle { .. }
            | Contenu::Limite { .. }
            | Contenu::Courbe { .. }
            | Contenu::Table(_)
            | Contenu::Groupe { .. } => illisible(format!("{} is not a value", ligne.cle)),
        }
    }

    fn une_colonne(&self, ligne: &Ligne, cellules: &Cellules, unite: Option<&Unite>) -> Trouve<Genre> {
        let Cle::Colonne(table, colonne) = &ligne.cle else {
            return Err(Echec::Dit);
        };
        let Some(lignes) = self.sens.table(table) else {
            return Err(Raison::TableInconnue(table.clone()).into());
        };
        match cellules {
            Cellules::Valeurs(valeurs) => {
                if let Lignes::Nommees(noms) = lignes
                    && noms.len() != valeurs.len()
                {
                    return illisible(format!("{} numbers for {} rows", valeurs.len(), noms.len()));
                }
                let unite = unite.cloned().unwrap_or_else(Unite::aucune);
                let genre = Genre::de(&unite);
                self.unites.borrow_mut().insert(ligne.cle.clone(), unite);
                Ok(genre)
            }
            Cellules::Formule(formule) => {
                // Une colonne se lit elle-même, à la ligne d'avant : son unité écrite se sait d'avance.
                if let Some(unite) = unite {
                    self.genres
                        .borrow_mut()
                        .insert(ligne.cle.clone(), Memoire::Su(Genre::de(unite)));
                }
                let genre = self.avec_son_unite(ligne, formule, unite, &self.portee_de(table, lignes))?;
                // Sans unité écrite, `prev` s'est fié à la valeur de départ : elle doit être de même nature.
                if let Some(depart) = self.sens.depart(table, colonne) {
                    let sien = self.genre(depart, &self.portee_de(table, lignes))?;
                    self.accord(
                        (&Expr::Cellule(table.clone(), colonne.clone()), &genre),
                        (depart, &sien),
                    )?;
                }
                Ok(genre)
            }
        }
    }

    /// Dans une ligne d'un tableau : son compteur, et ses colonnes.
    fn portee_de<'b>(&self, table: &'b str, lignes: &Lignes) -> Portee<'b> {
        let portee = Portee {
            variables: Vec::new(),
            table: Some(table),
        };
        match lignes {
            Lignes::Comptees(Plage { variable, .. }) => portee.avec(variable, Genre::nombre()),
            Lignes::Nommees(_) => portee,
        }
    }

    /// La nature d'une formule, tenue à l'unité que sa ligne annonce ; sans elle, la plus simple.
    fn avec_son_unite(&self, ligne: &Ligne, formule: &Expr, unite: Option<&Unite>, portee: &Portee) -> Trouve<Genre> {
        let trouve = self.genre(formule, portee)?;
        let (unite, genre) = match unite {
            Some(unite) => {
                let genre = self.convertie(formule, &trouve, unite)?;
                let mut unite = unite.clone();
                // Un écart entre deux températures se dit en °C sans le décalage du thermomètre.
                if genre.thermo == Thermo::Ecart {
                    unite.decalage = Fraction::ZERO;
                }
                (unite, genre)
            }
            None if trouve.nature().est_aucune() => {
                if !trouve.comptes.convient(Etiquette::default()) {
                    return Err(melange(&trouve, "").into());
                }
                (Unite::aucune(), trouve)
            }
            None => (self.la_plus_simple(&trouve)?, trouve),
        };
        self.unites.borrow_mut().insert(ligne.cle.clone(), unite);
        Ok(genre)
    }

    fn la_plus_simple(&self, trouve: &Genre) -> Trouve<Unite> {
        let nature = trouve.nature();
        let dite = nature.unite();
        let simple = dite.split(" or ").next().unwrap_or_default();
        unites::lue(simple, Lecture::Compte)
            .or_else(|_| illisible(format!("the result is {}: give it a unit in brackets", nature.dite())))
    }

    /// Ce que devient une nature quand elle se montre dans `unite`.
    fn convertie(&self, formule: &Expr, trouve: &Genre, unite: &Unite) -> Result<Genre, Raison> {
        if let Some(dimension) = trouve.dimension
            && dimension != unite.dimension
        {
            return Err(Raison::UniteDuResultat {
                voulue: unite.ecrite.clone(),
                trouvee: dimension.dite(),
                manque: self.manque(formule, unite.dimension.sur(dimension)),
            });
        }
        if !trouve.comptes.convient(unite.etiquette) {
            return Err(melange(trouve, &unite.ecrite));
        }
        let mut genre = Genre::de(unite);
        if trouve.thermo == Thermo::Ecart {
            genre.thermo = Thermo::Ecart;
        }
        Ok(genre)
    }

    /// Le nom de la formule qui, multiplié ou divisé une fois de plus, ferait tomber l'unité juste.
    fn manque(&self, formule: &Expr, ecart: Dimension) -> Option<String> {
        let mut trouve = None;
        formule.visiter(&mut |une| {
            if let Expr::Nom(nom) = une
                && trouve.is_none()
                && let Some(unite) = self.unite_de(&Cle::Nom(nom.clone()))
                && !unite.dimension.est_aucune()
                && (unite.dimension == ecart || Dimension::AUCUNE.sur(unite.dimension) == ecart)
            {
                trouve = Some(nom.clone());
            }
        });
        trouve
    }

    fn inconnu(&self, nom: &str) -> Raison {
        let bas = nom.to_lowercase();
        let proche = self
            .sens
            .rangs
            .keys()
            .filter(|cle| matches!(cle, Cle::Nom(_) | Cle::Colonne(..)));
        Raison::NomInconnu {
            nom: nom.to_owned(),
            proche: proche.map(Cle::to_string).find(|sien| sien.to_lowercase() == bas),
        }
    }

    fn des_mots(&self, cle: &Cle, mots: &str) -> Trouve<()> {
        if !matches!(cle, Cle::Reponse | Cle::ReponseBrisee) {
            return Ok(());
        }
        for morceau in reponse::morceaux(mots)? {
            let Morceau::Valeur(cite) = morceau else { continue };
            match self.sens.ligne(&cite).map(|ligne| &ligne.contenu) {
                Some(Contenu::Fonction { .. }) => return Err(Raison::FonctionSansVariable(cite.to_string()).into()),
                Some(_) => {}
                None => {
                    let connus = self
                        .sens
                        .rangs
                        .keys()
                        .filter(|cle| matches!(cle, Cle::Nom(_) | Cle::Limite(_)));
                    return Err(Raison::ReponseInconnue {
                        nom: cite.to_string(),
                        connus: connus.map(|cle| format!("{{{cle}}}")).collect::<Vec<_>>().join(" "),
                    }
                    .into());
                }
            }
        }
        Ok(())
    }

    fn un_controle(&self, cle: &Cle, gauche: &Expr, droite: &Expr) -> Trouve<()> {
        let Cle::Controle(etape) = cle else {
            return Err(Echec::Dit);
        };
        let Some(Contenu::Etape { formule, .. }) = self.sens.nom(etape).map(|ligne| &ligne.contenu) else {
            return Err(Raison::ControleSansEtape.into());
        };
        let est_elle = |une: &Expr| matches!(une, Expr::Nom(nom) if nom == etape);
        if !gauche.contient(est_elle) && !droite.contient(est_elle) {
            return Err(Raison::ControleSansLien(etape.clone()).into());
        }
        let unite = self.commune(&[gauche, droite])?;
        self.unites.borrow_mut().insert(cle.clone(), unite);
        // Une autre route : un parcours que l'une fait et pas l'autre, ou le résultat remis dans son équation.
        let (siens, autres) = (self.sens.parcours(&[formule]), self.sens.parcours(&[gauche, droite]));
        let nouveau = autres.iter().any(|un| !siens.contains(un)) || siens.iter().any(|un| !autres.contains(un));
        if (est_elle(gauche) || est_elle(droite)) && !nouveau {
            return Err(Raison::ControlePareil.into());
        }
        Ok(())
    }

    /// L'unité où se montrent deux choses de même nature : celle de la première qui en a une à elle, sinon la plus simple.
    fn commune(&self, tous: &[&Expr]) -> Trouve<Unite> {
        let genre = self.ensemble(tous, &Portee::default())?;
        match tous.iter().find_map(|expr| self.unite_ecrite(expr)) {
            Some(unite) => Ok(unite),
            None if genre.nature().est_aucune() => Ok(Unite::aucune()),
            None => self.la_plus_simple(&genre),
        }
    }

    /// L'unité qu'une chose a déjà : celle d'un nom, d'une fonction, d'un nombre.
    fn unite_ecrite(&self, expr: &Expr) -> Option<Unite> {
        if let Expr::Nom(nom) | Expr::Appel(nom, _) = expr {
            self.unite_de(&Cle::Nom(nom.clone()))
        } else if let Expr::Nombre { unite, .. } = expr {
            unite.as_deref().cloned()
        } else {
            None
        }
    }

    fn une_limite(&self, cle: &Cle, gauche: &Expr, droite: &Expr) -> Trouve<()> {
        let unite = self.commune(&[gauche, droite])?;
        self.unites.borrow_mut().insert(cle.clone(), unite);
        Ok(())
    }

    fn une_courbe(&self, cle: &Cle, corps: &Expr, plage: Option<&Plage>) -> Trouve<()> {
        let (unite, axe) = match (plage, corps) {
            (Some(Plage { variable, de, a }), _) => {
                // (Le bout le plus loin d'abord : « 0..L » se lit dans l'unité de L.)
                let axe = self.commune(&[a, de])?;
                let portee = Portee::default().avec(variable, self.ensemble(&[de, a], &Portee::default())?);
                let genre = self.genre(corps, &portee)?;
                let unite = match self.unite_ecrite(corps) {
                    Some(unite) => unite,
                    None if genre.nature().est_aucune() => Unite::aucune(),
                    None => self.la_plus_simple(&genre)?,
                };
                (unite, axe)
            }
            (None, Expr::Cellule(table, colonne)) => {
                let colonne = Cle::Colonne(table.clone(), colonne.clone());
                self.genre_de(&colonne)?;
                (
                    self.unite_de(&colonne).unwrap_or_else(Unite::aucune),
                    self.compteur(table),
                )
            }
            (None, _) => return illisible("write curve f(x), x = 0..L, or curve T.a"),
        };
        self.unites.borrow_mut().insert(cle.clone(), unite);
        self.axes.borrow_mut().insert(cle.clone(), axe);
        Ok(())
    }

    /// Ce que comptent les lignes d'un tableau : des mois, quand il va jusqu'à `n [(mois)]`.
    fn compteur(&self, table: &str) -> Unite {
        let nomme = match self.sens.table(table) {
            Some(Lignes::Comptees(Plage { a: Expr::Nom(nom), .. })) => self.unite_de(&Cle::Nom(nom.clone())),
            _ => None,
        };
        nomme.unwrap_or_else(Unite::aucune)
    }

    fn une_table(&self, cle: &Cle, lignes: &Lignes) -> Trouve<()> {
        let Cle::Table(table) = cle else { return Err(Echec::Dit) };
        if self.sens.colonnes(table).is_empty() {
            return illisible(format!("add its columns: {table}.a [unit] = ... | label"));
        }
        if let Lignes::Comptees(Plage { de, a, .. }) = lignes {
            self.un_nombre(de, &Portee::default(), "a range of rows")?;
            self.un_nombre(a, &Portee::default(), "a range of rows")?;
            self.axes.borrow_mut().insert(cle.clone(), self.compteur(table));
        }
        Ok(())
    }

    fn un_groupe(&self, cle: &Cle, sommes: &[String]) -> Trouve<()> {
        let Cle::Groupe(table) = cle else {
            return Err(Echec::Dit);
        };
        if self.sens.table(table).is_none() {
            return Err(Raison::TableInconnue(table.clone()).into());
        }
        match sommes
            .iter()
            .find(|colonne| self.sens.colonne(table, colonne).is_none())
        {
            Some(colonne) => Err(self.inconnu(&format!("{table}.{colonne}")).into()),
            None => Ok(()),
        }
    }
}

/// Des ans et des mois mêlés, ou pas ceux que la ligne annonce.
fn melange(trouve: &Genre, voulue: &str) -> Raison {
    Raison::CalendrierDuResultat {
        voulue: voulue.to_owned(),
        trouvee: trouve.comptes.premiere().dite(),
    }
}
