//! La nature de chaque formule : une longueur, une force, des € par mois… Une faute se dit sur la ligne qui la porte, une seule
//! fois : ce qui en dépend se tait.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use super::{Sens, ordre, retouche, souplesse, variation};
use crate::angles::{self, Angles};
use crate::calendrier::{Comptes, Etiquette};
use crate::conversions;
use crate::dimension::Dimension;
use crate::ecrire::au_modele;
use crate::fautes::{Cle, Faute, Pistes, Raison};
use crate::formule::{Bilan, Expr, Operation, Plage};
use crate::fraction::Fraction;
use crate::ligne::{Cellules, Contenu, Ligne, Lignes, Quand};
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
    angles: Angles,
}

impl Genre {
    fn simple(dimension: Dimension) -> Genre {
        Genre {
            dimension: Some(dimension),
            comptes: Comptes::default(),
            thermo: Thermo::Autre,
            angles: angles::AUCUN,
        }
    }

    fn nombre() -> Genre {
        Genre::simple(Dimension::AUCUNE)
    }

    fn de(unite: &Unite) -> Genre {
        Genre {
            dimension: Some(unite.dimension),
            angles: unite.angles,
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
    redites: RefCell<BTreeSet<Cle>>,
    /// Les formules sans leurs conversions faites à la main.
    refaites: RefCell<BTreeMap<Cle, Vec<Expr>>>,
    fautes: RefCell<Vec<Faute>>,
}

pub(super) fn essayer(mut lignes: Vec<Ligne>) -> Result<Sens, Vec<Faute>> {
    variation::resultats_cites(&mut lignes);
    souplesse::nombres_voisins(&mut lignes);
    let posees = souplesse::unites_posees(&mut lignes);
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
        posees,
        redites: BTreeSet::new(),
    };
    sens.ordre = ordre::ordonner(&sens)?;
    let analyse = Analyse {
        sens: &sens,
        genres: RefCell::default(),
        unites: RefCell::default(),
        axes: RefCell::default(),
        redites: RefCell::default(),
        refaites: RefCell::default(),
        fautes: RefCell::default(),
    };
    for ligne in sens.ordre.iter().filter_map(|cle| sens.ligne(cle)) {
        analyse.une_ligne(ligne);
    }
    let (unites, axes) = (analyse.unites.into_inner(), analyse.axes.into_inner());
    let redites = analyse.redites.into_inner();
    let refaites = analyse.refaites.into_inner();
    let mut fautes = analyse.fautes.into_inner();
    // Dites dans l'ordre où le modèle a écrit ses lignes.
    fautes.sort_by_key(|faute| sens.rangs.get(&faute.cle).copied());
    if fautes.is_empty() {
        (sens.unites, sens.axes, sens.redites) = (unites, axes, redites);
        for (cle, formules) in refaites {
            if let Some(ligne) = sens.rangs.get(&cle).and_then(|rang| sens.lignes.get_mut(*rang)) {
                ligne.contenu.refaire(formules);
            }
        }
        sens.deplier_les_courbes();
        Ok(sens)
    } else {
        Err(fautes)
    }
}

impl Sens {
    /// Les courbes d'un résultat, avec les formules telles qu'elles se calculent.
    fn deplier_les_courbes(&mut self) {
        for rang in 0..self.lignes.len() {
            let Some(depliee) = self.lignes[rang]
                .contenu
                .resultat_qui_varie()
                .and_then(|(nom, variable)| variation::depliee(self, nom, variable).ok())
            else {
                continue;
            };
            if let Contenu::Courbe { corps, .. } = &mut self.lignes[rang].contenu {
                *corps = depliee;
            }
        }
    }
}

impl Contenu {
    /// `curve perso, p = 1.5..2.5` : ce résultat, et la donnée qui varie.
    fn resultat_qui_varie(&self) -> Option<(&str, &str)> {
        if let Contenu::Courbe {
            corps: Expr::Nom(nom),
            plage: Some(plage),
        } = self
            && *nom != plage.variable
        {
            Some((nom, &plage.variable))
        } else {
            None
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
            Contenu::MotsSi { quand, mots } => self.une_condition(quand).and_then(|()| self.des_mots(&ligne.cle, mots)),
            Contenu::Donnee { .. } | Contenu::Etape { .. } | Contenu::Colonne { .. } => {
                self.genre_de(&ligne.cle).map(|_| ())
            }
            // Tant que rien ne l'appelle, l'unité de sa variable ne se sait pas : elle se contrôle à l'appel.
            Contenu::Fonction { .. } => Ok(()),
            Contenu::Controle { gauche, droite } => self.un_controle(&ligne.cle, gauche, droite),
            Contenu::Limite { gauche, droite, .. } => self.une_limite(&ligne.cle, gauche, droite),
            Contenu::Courbe { corps, plage } => {
                let varie = ligne.contenu.resultat_qui_varie();
                varie
                    .map_or(Ok(()), |(nom, variable)| {
                        self.une_variation(nom, variable, plage.as_ref())
                    })
                    .and_then(|()| self.une_courbe(&ligne.cle, corps, plage.as_ref()))
            }
            Contenu::Table(lignes) => self.une_table(&ligne.cle, lignes),
            Contenu::Groupe { sommes, .. } => self.un_groupe(&ligne.cle, sommes),
        };
        let dite = dite.and_then(|()| {
            if self.redites.borrow().contains(&ligne.cle) {
                return Ok(());
            }
            let sortie = if let Contenu::Fonction { unite, .. } = &ligne.contenu {
                unite.clone()
            } else {
                self.unite_de(&ligne.cle)
            };
            let unites = |cle: &Cle| self.unite_de(cle);
            let ici = conversions::sans(ligne.variable().unwrap_or_default(), &unites);
            let en_trop = |formule| conversions::en_trop(formule, sortie.as_ref(), &ici);
            let formules = ligne.contenu.formules();
            let Some(raison) = formules.iter().copied().find_map(en_trop) else {
                return Ok(());
            };
            let refaites = formules.into_iter().map(|formule| match en_trop(formule) {
                Some(_) => retouche::sans_conversions(formule, sortie.as_ref(), &ici),
                None => Some(formule.clone()),
            });
            let refaites: Option<Vec<Expr>> = refaites.collect();
            self.refaites
                .borrow_mut()
                .insert(ligne.cle.clone(), refaites.ok_or(raison)?);
            Ok(())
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
            | Contenu::MotsSi { .. }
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
        if let Lignes::Nommees(noms) = lignes
            && let Some(nom) = noms
                .iter()
                .find(|nom| nom.replace(' ', "_").to_lowercase() == colonne.to_lowercase())
        {
            return illisible(format!(
                "{nom} is a row of {table}: give a whole column in one line, like {table}.x [unit] = 800, 350"
            ));
        }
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
                let angles = trouve.angles.posees();
                (Unite::aucune(), Genre { angles, ..trouve })
            }
            None => {
                let unite = self.la_plus_simple(&trouve)?;
                if !trouve.angles.convient(unite.angles, unite.dimension) {
                    return Err(self.tours_nus(formule).into());
                }
                let angles = unite.angles;
                (unite, Genre { angles, ..trouve })
            }
        };
        self.unites.borrow_mut().insert(ligne.cle.clone(), unite);
        Ok(genre)
    }

    fn la_plus_simple(&self, trouve: &Genre) -> Trouve<Unite> {
        let nature = trouve.nature();
        // Celle que la feuille emploie déjà : une courbe du moment se lit en kN·m comme lui, pas en joules.
        let siennes = self.sens.lignes.iter().filter_map(|ligne| ligne.contenu.unite_ecrite());
        let mut memes = siennes.filter(|unite| {
            !nature.est_aucune()
                && unite.dimension == nature
                && !unite.est_un_thermometre()
                && trouve.angles.sont_absents()
                && unite.angles.sont_absents()
                && trouve.comptes.convient(unite.etiquette)
        });
        if let Some(unite) = memes.next() {
            return Ok(unite.clone());
        }
        let dite = nature.unite();
        let simple = match dite.split(" or ").next().unwrap_or_default() {
            "Hz" => trouve.angles.par_seconde(),
            autre => autre,
        };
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
                pistes: Box::new(Pistes {
                    manque: self.manque(formule, unite.dimension.sur(dimension)),
                    plutot: self.employee(dimension),
                    nu: self
                        .nombre_a_mesurer(formule, unite, unite.dimension.sur(dimension))
                        .or_else(|| self.nombre_nu(formule, &unite.ecrite)),
                }),
            });
        }
        if !trouve.comptes.convient(unite.etiquette) {
            return Err(melange(trouve, &unite.ecrite));
        }
        if !trouve.angles.convient(unite.angles, unite.dimension) {
            return Err(self.tours_nus(formule));
        }
        let mut genre = Genre::de(unite);
        if trouve.thermo == Thermo::Ecart {
            genre.thermo = Thermo::Ecart;
        }
        Ok(genre)
    }

    /// Le premier nom de la formule qui compte des tours, ou des périodes.
    fn tours_nus(&self, formule: &Expr) -> Raison {
        let mut trouve = None;
        formule.visiter(&mut |une| {
            if let Expr::Nom(nom) = une
                && trouve.is_none()
                && let Some(unite) = self.unite_de(&Cle::Nom(nom.clone()))
                && !unite.angles.est_un_angle()
            {
                trouve = Some((nom.clone(), unite.ecrite));
            }
        });
        trouve.map_or(Raison::ToursEtRadians, |(nom, unite)| Raison::ToursNus { nom, unite })
    }

    /// Une unité que la feuille emploie déjà, seule, pour cette grandeur.
    fn employee(&self, dimension: Dimension) -> Option<String> {
        let ecrites = self.sens.lignes.iter().filter_map(|ligne| ligne.contenu.unite_ecrite());
        let seules = ecrites.flat_map(|unite| unite.ecrite.split('/'));
        seules
            .filter_map(|une| Some((une, unites::lue(une, Lecture::Compte).ok()?)))
            .find(|(_, unite)| !dimension.est_aucune() && unite.dimension == dimension)
            .map(|(une, _)| une.trim().to_owned())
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

    /// `M*2*pi*1500/60/1000` en kW, quand la feuille compte déjà des tr/min : 1500 en est. Le seul nombre du haut qui n'est pas celui
    /// d'un tour (2π) et ne convertit rien. Un nom sans unité passe avant lui.
    fn nombre_a_mesurer(&self, formule: &Expr, sortie: &Unite, ecart: Dimension) -> Option<(String, String)> {
        let nu = |expr: &Expr| {
            if let Expr::Nom(nom) = expr {
                self.unite_de(&Cle::Nom(nom.clone()))
                    .is_none_or(|unite| unite.texte.is_empty())
            } else {
                false
            }
        };
        let ecrites = self.sens.lignes.iter().filter_map(|ligne| ligne.contenu.unite_ecrite());
        let mesure = ecrites
            .filter(|unite| !ecart.est_aucune() && unite.dimension == ecart && unite.ecrite != sortie.ecrite)
            .find(|_| !formule.contient(nu))?;
        let (mut facteurs, mut a_voir) = (Vec::new(), vec![(formule, true)]);
        while let Some((expr, dessus)) = a_voir.pop() {
            if let Expr::Deux(operation @ (Operation::Fois | Operation::Sur), a, b) = expr {
                a_voir.push((&**b, dessus == (*operation == Operation::Fois)));
                a_voir.push((&**a, dessus));
            } else {
                facteurs.push((expr, dessus));
            }
        }
        let convertit = |nombre: Fraction| [mesure, sortie].iter().any(|unite| unite.rapports.contains(&nombre));
        let mut mesurent = facteurs.iter().enumerate().filter_map(|(rang, (expr, dessus))| {
            let nombre = expr.nombre_seul()?;
            // (« 2*pi » : un tour en radians.)
            let seul = *dessus
                && !facteurs
                    .get(rang + 1)
                    .is_some_and(|(suivant, _)| matches!(suivant, Expr::Pi));
            (seul && !nombre.exact().is_some_and(convertit)).then(|| au_modele(nombre.valeur()))
        });
        let nombre = mesurent.next().filter(|_| mesurent.next().is_none())?;
        Some((nombre, mesure.ecrite.clone()))
    }

    /// `E*0.25`, avec E en kWh et un résultat en € : 0.25 serait en €/kWh. Le premier nombre nu d'un produit, quand toutes ses grandeurs
    /// sont au-dessus de la barre ; celui d'en bas s'il est seul.
    fn nombre_nu(&self, formule: &Expr, voulue: &str) -> Option<(String, String)> {
        // Rien n'a d'unité : le premier nom d'abord.
        let (mut premier, mut mesuree) = (None, false);
        formule.visiter(&mut |une| {
            if let Expr::Nom(nom) = une
                && let Some(unite) = self.unite_de(&Cle::Nom(nom.clone()))
            {
                mesuree |= !unite.texte.is_empty();
                premier.get_or_insert_with(|| nom.clone());
            }
        });
        if !mesuree {
            return premier.map(|nom| (nom, String::new()));
        }
        let (mut nus, mut mesures, mut a_voir) = (Vec::new(), Vec::new(), vec![(formule, true)]);
        while let Some((expr, dessus)) = a_voir.pop() {
            if let Expr::Deux(operation @ (Operation::Fois | Operation::Sur), a, b) = expr {
                a_voir.push((&**b, dessus == (*operation == Operation::Fois)));
                a_voir.push((&**a, dessus));
            } else if let Expr::Nom(nom) = expr {
                let unite = self.unite_de(&Cle::Nom(nom.clone()))?;
                if unite.texte.is_empty() {
                    nus.push((nom.clone(), dessus));
                } else {
                    mesures.push((unite.ecrite, dessus));
                }
            } else if let Expr::Deux(Operation::Plus | Operation::Moins, ..) = expr {
                // « (Th - Tc) » : un écart, en kelvins.
                let unite = self.unite_ecrite(expr).filter(|unite| !unite.texte.is_empty())?;
                let ecart = unite.est_un_thermometre();
                mesures.push((if ecart { "K".into() } else { unite.ecrite }, dessus));
            } else if !matches!(expr, Expr::Pi) {
                nus.push((au_modele(expr.nombre_seul()?.valeur()), dessus));
            }
        }
        if mesures.is_empty() || mesures.iter().any(|(_, dessus)| !dessus) {
            return None;
        }
        let unites: Vec<String> = mesures.into_iter().map(|(unite, _)| unite).collect();
        let unite = unites.join(".");
        if nus.iter().all(|(_, dessus)| !dessus) {
            // « V*(Th - Tc)/860 » : le nombre d'en bas porte l'inverse.
            let (nombre, _) = nus.into_iter().next()?;
            let voulue = if voulue.contains(['/', '.', '*', ' ']) {
                format!("({voulue})")
            } else {
                voulue.to_owned()
            };
            return Some((nombre, format!("{unite}/{voulue}")));
        }
        let unite = if unite.contains(['/', '.', '*', ' ']) {
            format!("({unite})")
        } else {
            unite
        };
        // (1.163 plutôt que 1000 : c'est lui qui mesure quelque chose.)
        let rang = nus.iter().position(|(nombre, dessus)| *dessus && nombre.contains('.'));
        let (nombre, _) = rang
            .map(|rang| nus.swap_remove(rang))
            .or_else(|| nus.into_iter().find(|(_, dessus)| *dessus))?;
        Some((nombre, format!("{voulue}/{unite}")))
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

    fn une_condition(&self, quand: &Quand) -> Trouve<()> {
        match quand {
            Quand::Tenue => Ok(()),
            Quand::Vrai(si) => self.genre(si, &Portee::default()).map(|_| ()),
        }
    }

    fn des_mots(&self, cle: &Cle, mots: &str) -> Trouve<()> {
        if !matches!(cle, Cle::Reponse | Cle::ReponseBrisee | Cle::ReponseSi(_)) {
            return Ok(());
        }
        for morceau in reponse::morceaux(mots)? {
            let cite = match morceau {
                Morceau::Mots(_) => continue,
                Morceau::Valeur(cite) => cite,
                Morceau::Calcul(texte, formule) => {
                    let unite = self.commune(&[&formule])?;
                    // (« {t/60} h », t en minutes : il se convertit seul, comme sur une ligne.)
                    if let Some(raison) = conversions::en_trop(&formule, None, &|cle| self.unite_de(cle)) {
                        return Err(raison.into());
                    }
                    self.unites.borrow_mut().insert(Cle::Nom(texte), unite);
                    continue;
                }
            };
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
        // Une autre route : un parcours que l'une fait et pas l'autre, ou le résultat remis dans son équation.
        let (siens, autres) = (self.sens.parcours(&[formule]), self.sens.parcours(&[gauche, droite]));
        let nouveau = autres.iter().any(|un| !siens.contains(un)) || siens.iter().any(|un| !autres.contains(un));
        if (est_elle(gauche) || est_elle(droite)) && !nouveau {
            // La même formule redite ne prouve rien, et ne gêne pas.
            self.redites.borrow_mut().insert(cle.clone());
            return Ok(());
        }
        let unite = self.commune(&[gauche, droite])?;
        self.unites.borrow_mut().insert(cle.clone(), unite);
        Ok(())
    }

    /// L'unité où se montrent deux choses de même nature : celle de la première qui en a une à elle, sinon la plus simple.
    fn commune(&self, tous: &[&Expr]) -> Trouve<Unite> {
        let genre = self.ensemble(tous, &Portee::default())?;
        match tous.iter().find_map(|expr| self.unite_ecrite(expr)) {
            Some(unite) => Ok(unite),
            None if genre.nature().est_aucune() => Ok(Unite::aucune()),
            // (Un douzième ou douze fois des €/mois n'en sont plus : sans le dire, on ne dit rien de faux.)
            None => self
                .la_plus_simple(&genre)
                .map(|unite| sans_calendrier(&unite).unwrap_or(unite)),
        }
    }

    /// L'unité qu'une chose a déjà : celle d'un nom, d'une fonction, d'un nombre, d'une colonne.
    fn unite_ecrite(&self, expr: &Expr) -> Option<Unite> {
        if let Expr::Nom(nom) | Expr::Appel(nom, _) = expr {
            self.unite_de(&Cle::Nom(nom.clone()))
        } else if let Expr::Cellule(table, colonne) = expr {
            self.unite_de(&Cle::Colonne(table.clone(), colonne.clone()))
        } else if let Expr::Colonne { bilan, table, corps } = expr {
            let sienne = self.unite_ecrite(corps).filter(|_| *bilan != Bilan::Compte)?;
            // Des €/mois ajoutés de mois en mois font des €. (Ajoutés d'un poste à l'autre, ils restent des €/mois.)
            let au_fil_du_temps = *bilan == Bilan::Somme
                && !sienne.etiquette.est_vide()
                && matches!(self.sens.table(table), Some(Lignes::Comptees(_)));
            au_fil_du_temps
                .then(|| sans_calendrier(&sienne))
                .flatten()
                .or(Some(sienne))
        } else if let Expr::Nombre { unite, .. } = expr {
            unite.as_deref().cloned()
        } else if let Expr::Deux(Operation::Plus | Operation::Moins, a, _)
        | Expr::Arrondi { corps: a, .. }
        | Expr::Ligne { corps: a, .. }
        | Expr::Oppose(a) = expr
        {
            self.unite_ecrite(a)
        } else {
            None
        }
    }

    fn une_limite(&self, cle: &Cle, gauche: &Expr, droite: &Expr) -> Trouve<()> {
        let unite = self.commune(&[gauche, droite])?;
        self.unites.borrow_mut().insert(cle.clone(), unite);
        Ok(())
    }

    /// La donnée qui varie garde son unité, et tout ce qui la sépare du résultat se déplie.
    fn une_variation(&self, nom: &str, variable: &str, plage: Option<&Plage>) -> Trouve<()> {
        variation::depliee(self.sens, nom, variable)?;
        if let Some(Plage { de, a, .. }) = plage {
            self.commune(&[&Expr::Nom(variable.to_owned()), a, de])?;
        }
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
                let axe = self.sens.abscisse(table).filter(|axe| axe != colonne);
                let axe = axe.map(|axe| Cle::Colonne(table.clone(), axe.to_owned()));
                let colonne = Cle::Colonne(table.clone(), colonne.clone());
                self.genre_de(&colonne)?;
                let axe = match axe {
                    Some(axe) => {
                        self.genre_de(&axe)?;
                        self.unite_de(&axe).unwrap_or_else(Unite::aucune)
                    }
                    None => self.compteur(table),
                };
                (self.unite_de(&colonne).unwrap_or_else(Unite::aucune), axe)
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
            for bout in [de, a] {
                if self.un_nombre(bout, &Portee::default(), "").is_err() {
                    return illisible(format!(
                        "rows are counted: table {table}: k = 0..20, then {table}.x [unit] = a*k. A curve needs no table: curve f(x), x = 0..a"
                    ));
                }
            }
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
/// « € » pour des €/mois ; rien si ce n'en est pas la même mesure (des €/m²/an).
fn sans_calendrier(unite: &Unite) -> Option<Unite> {
    let nue = unites::lue(unite.ecrite.split('/').next()?, Lecture::Compte).ok()?;
    (nue.dimension == unite.dimension && nue.facteur == unite.facteur).then_some(nue)
}

fn melange(trouve: &Genre, voulue: &str) -> Raison {
    Raison::CalendrierDuResultat {
        voulue: voulue.to_owned(),
        trouvee: trouve.comptes.premiere().dite(),
    }
}
