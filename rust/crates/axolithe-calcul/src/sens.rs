//! Ce que la feuille veut dire, avant tout calcul : chaque nom existe, chaque unité tombe juste, aucune conversion n'est faite
//! deux fois, chaque contrôle passe par une autre route (`analyse`). C'est le premier des contrôles : il ne regarde pas les
//! nombres.

use std::collections::{BTreeMap, BTreeSet};

use crate::fautes::{Cle, Faute, Raison};
use crate::feuille::Feuille;
use crate::formule::{Expr, Operation, Plage};
use crate::fraction::Fraction;
use crate::ligne::{Cellules, Contenu, Ligne, Lignes, Quand};
use crate::unites::{Lecture, Unite};

mod analyse;
mod ordre;
mod retouche;
mod souplesse;
mod variation;

/// La feuille comprise : ses lignes relues dans le bon sens, et l'unité de chaque grandeur.
#[derive(Debug, Clone)]
pub struct Sens {
    lignes: Vec<Ligne>,
    rangs: BTreeMap<Cle, usize>,
    unites: BTreeMap<Cle, Unite>,
    /// L'unité de ce qui est sous une courbe.
    axes: BTreeMap<Cle, Unite>,
    /// Les lignes, chacune après celles dont elle a besoin.
    ordre: Vec<Cle>,
    /// Les formules dont l'unité est posée, pas contrôlée, telles qu'elles ont été écrites.
    posees: BTreeMap<Cle, Expr>,
    /// Les contrôles qui refont la même formule : ils ne prouvent rien.
    redites: BTreeSet<Cle>,
}

/// La feuille comprise, ou toutes ses fautes d'un coup. Les mots du calendrier se comptent d'abord ; si les unités ne tombent pas
/// juste ainsi, ils se mesurent (« 1200 km en 5 jours » : une vitesse).
pub fn comprendre(feuille: &Feuille) -> Result<Sens, Vec<Faute>> {
    let premiere = analyse::essayer(feuille.lignes().to_vec());
    let Err(fautes) = premiere else { return premiere };
    let relues: Result<Vec<Ligne>, Raison> = feuille.relue(Lecture::Temps).into_iter().collect();
    match relues {
        Ok(relues) if relues != feuille.lignes() => analyse::essayer(relues).map_err(|_| fautes),
        _ => Err(fautes),
    }
}

impl Sens {
    /// Une feuille sans rien : de quoi calculer une formule qui n'a que des nombres.
    fn vide() -> Sens {
        Sens {
            lignes: Vec::new(),
            rangs: BTreeMap::new(),
            unites: BTreeMap::new(),
            axes: BTreeMap::new(),
            ordre: Vec::new(),
            posees: BTreeMap::new(),
            redites: BTreeSet::new(),
        }
    }

    /// La formule d'une ligne faite de nombres nus : son unité est celle que le modèle a écrite, personne ne l'a contrôlée.
    pub fn posee(&self, cle: &Cle) -> Option<&Expr> {
        self.posees.get(cle)
    }

    /// Le contrôle de cette étape, s'il passe par une autre route qu'elle.
    pub fn controle(&self, etape: &str) -> Option<(&Expr, &Expr)> {
        let cle = Cle::Controle(etape.to_owned());
        if self.redites.contains(&cle) {
            return None;
        }
        let Contenu::Controle { gauche, droite } = &self.ligne(&cle)?.contenu else {
            return None;
        };
        Some((gauche, droite))
    }

    pub fn lignes(&self) -> &[Ligne] {
        &self.lignes
    }

    /// Les lignes, chacune après celles dont elle a besoin : calculées ainsi, aucune n'en attend une longue suite d'autres.
    pub fn ordre(&self) -> &[Cle] {
        &self.ordre
    }

    pub fn ligne(&self, cle: &Cle) -> Option<&Ligne> {
        self.rangs.get(cle).and_then(|rang| self.lignes.get(*rang))
    }

    pub fn nom(&self, nom: &str) -> Option<&Ligne> {
        self.ligne(&Cle::Nom(nom.to_owned()))
    }

    pub fn colonne(&self, table: &str, colonne: &str) -> Option<&Ligne> {
        self.ligne(&Cle::Colonne(table.to_owned(), colonne.to_owned()))
    }

    pub fn table(&self, table: &str) -> Option<&Lignes> {
        match self.ligne(&Cle::Table(table.to_owned())).map(|ligne| &ligne.contenu) {
            Some(Contenu::Table(lignes)) => Some(lignes),
            _ => None,
        }
    }

    /// Une ligne d'un tableau, par son numéro : son nom, si elle en a un.
    pub fn nom_du_rang(&self, table: &str, rang: i64) -> String {
        let nom = |noms: &Vec<String>| noms.get(usize::try_from(rang).ok()?.checked_sub(1)?).cloned();
        match self.table(table) {
            Some(Lignes::Nommees(noms)) => nom(noms),
            Some(Lignes::Comptees(_)) | None => None,
        }
        .unwrap_or_else(|| rang.to_string())
    }

    /// Les colonnes d'un tableau, dans l'ordre où elles sont écrites : leur nom, leur ligne.
    pub fn colonnes(&self, table: &str) -> Vec<(&str, &Ligne)> {
        let mut siennes = Vec::new();
        for ligne in &self.lignes {
            if let Cle::Colonne(sienne, colonne) = &ligne.cle
                && sienne == table
            {
                siennes.push((colonne.as_str(), ligne));
            }
        }
        siennes
    }

    /// Ce qu'un tableau parcourt : sa première colonne, quand elle avance avec le rang seul (`T.x = k/4`) ou qu'elle est donnée. Une
    /// courbe d'une autre colonne se lit le long d'elle.
    pub fn abscisse(&self, table: &str) -> Option<&str> {
        let Some(Lignes::Comptees(Plage { variable, .. })) = self.table(table) else {
            return None;
        };
        let (nom, ligne) = self.colonnes(table).into_iter().next()?;
        let Contenu::Colonne { cellules, .. } = &ligne.contenu else {
            return None;
        };
        let avance = match cellules {
            Cellules::Valeurs(_) => true,
            Cellules::Formule(formule) => {
                formule.contient(|une| matches!(une, Expr::Nom(nom) if nom == variable))
                    && !formule
                        .contient(|une| matches!(une, Expr::Cellule(..) | Expr::Avant { .. } | Expr::Colonne { .. }))
            }
        };
        avance.then_some(nom)
    }

    /// L'unité dans laquelle cette grandeur se montre : la sienne, ou la plus simple quand la ligne n'en dit rien.
    pub fn unite(&self, cle: &Cle) -> Unite {
        self.unites.get(cle).cloned().unwrap_or_else(Unite::aucune)
    }

    /// La valeur qu'une colonne a avant sa première ligne : `prev(T.R, C)`, écrit une fois dans une colonne du tableau.
    pub fn depart(&self, table: &str, colonne: &str) -> Option<&Expr> {
        let mut trouve = None;
        for formule in self
            .colonnes(table)
            .into_iter()
            .flat_map(|(_, ligne)| ligne.contenu.formules())
        {
            formule.visiter(&mut |une| {
                if let Expr::Avant {
                    table: sienne,
                    colonne: autre,
                    depart: Some(depart),
                } = une
                    && trouve.is_none()
                    && (sienne.as_str(), autre.as_str()) == (table, colonne)
                {
                    trouve = Some(&**depart);
                }
            });
        }
        trouve
    }

    pub fn axe(&self, cle: &Cle) -> Unite {
        self.axes.get(cle).cloned().unwrap_or_else(Unite::aucune)
    }

    /// Tout ce dont une ligne dépend, de proche en proche : des données, des étapes, des colonnes.
    pub fn dependances(&self, ligne: &Ligne) -> BTreeSet<Cle> {
        let (mut trouvees, mut a_voir) = (BTreeSet::new(), vec![ligne]);
        while let Some(ligne) = a_voir.pop() {
            let mut noms = self.attendues(ligne, true);
            if let Cle::Colonne(table, _) = &ligne.cle {
                noms.push(Cle::Table(table.clone()));
            }
            for cle in noms {
                if let Some(ligne) = self.ligne(&cle)
                    && trouvees.insert(cle)
                {
                    a_voir.push(ligne);
                }
            }
        }
        trouvees
    }

    /// Les parcours de ces formules, ceux des fonctions qu'elles appellent compris.
    fn parcours<'a>(&'a self, exprs: &[&'a Expr]) -> Vec<&'a Expr> {
        let (mut trouves, mut a_voir, mut vues) = (Vec::new(), exprs.to_vec(), BTreeSet::new());
        while let Some(expr) = a_voir.pop() {
            trouves.extend(expr.parcours());
            expr.visiter(&mut |une| {
                if let Expr::Appel(nom, _) = une
                    && vues.insert(nom.clone())
                    && let Some(ligne) = self.nom(nom)
                {
                    a_voir.extend(ligne.contenu.formules());
                }
            });
        }
        trouves
    }
}

impl Expr {
    /// Les lignes qu'elle nomme elle-même ; `avant` : aussi celles dont elle ne lit que la ligne d'avant. Une variable à elle
    /// (`x = 0..L`) n'en est pas une, même quand une ligne porte ce nom.
    fn nommees(&self, avant: bool, liees: &[&str]) -> Vec<Cle> {
        let mut noms = Vec::new();
        self.nommer(avant, &mut liees.to_vec(), &mut noms);
        noms
    }

    fn nommer<'a>(&'a self, avant: bool, liees: &mut Vec<&'a str>, noms: &mut Vec<Cle>) {
        if let Expr::Nom(nom) = self {
            if !liees.contains(&nom.as_str()) {
                noms.push(Cle::Nom(nom.clone()));
            }
        } else if let Expr::Appel(nom, _) = self {
            noms.push(Cle::Nom(nom.clone()));
        } else if let Expr::Cellule(table, colonne) = self {
            noms.push(Cle::Colonne(table.clone(), colonne.clone()));
        } else if let Expr::Avant { table, colonne, .. } = self
            && avant
        {
            noms.push(Cle::Colonne(table.clone(), colonne.clone()));
        }
        // (Les bouts d'un parcours se lisent autour de lui, son corps avec sa variable.)
        let (variable, corps) = if let Expr::Parcours(parcours) = self {
            (Some(parcours.plage.variable.as_str()), Some(&parcours.corps))
        } else if let Expr::Pente {
            variable,
            corps,
            en: Some(_),
        } = self
        {
            (Some(variable.as_str()), Some(&**corps))
        } else {
            (None, None)
        };
        let mut enfants: Vec<&Expr> = Vec::new();
        self.enfants(&mut |enfant| enfants.push(enfant));
        for enfant in enfants {
            let dedans = variable.filter(|_| corps.is_some_and(|corps: &Expr| std::ptr::eq(corps, enfant)));
            liees.extend(dedans);
            enfant.nommer(avant, liees, noms);
            if dedans.is_some() {
                liees.pop();
            }
        }
    }
}

impl Ligne {
    /// La variable de ses formules, qui n'est pas une autre ligne : celle d'une fonction, d'une courbe.
    fn variable(&self) -> Option<&str> {
        match &self.contenu {
            Contenu::Fonction { variable, .. }
            | Contenu::Courbe {
                plage: Some(Plage { variable, .. }),
                ..
            } => Some(variable),
            Contenu::Mots(_)
            | Contenu::MotsSi { .. }
            | Contenu::Donnee { .. }
            | Contenu::Etape { .. }
            | Contenu::Controle { .. }
            | Contenu::Limite { .. }
            | Contenu::Courbe { plage: None, .. }
            | Contenu::Table(_)
            | Contenu::Colonne { .. }
            | Contenu::Groupe { .. } => None,
        }
    }
}

impl Sens {
    /// Les lignes que celle-ci nomme.
    fn attendues(&self, ligne: &Ligne, avant: bool) -> Vec<Cle> {
        let mut liees: Vec<&str> = ligne.variable().into_iter().collect();
        if let Cle::Colonne(table, _) = &ligne.cle
            && let Some(Lignes::Comptees(Plage { variable, .. })) = self.table(table)
        {
            liees.push(variable);
        }
        ligne
            .contenu
            .formules()
            .into_iter()
            .flat_map(|formule| formule.nommees(avant, &liees))
            .collect()
    }
}

impl Contenu {
    /// L'unité que la ligne annonce.
    fn unite_ecrite(&self) -> Option<&Unite> {
        match self {
            Contenu::Donnee { unite, .. } => Some(unite),
            Contenu::Etape { unite, .. } | Contenu::Fonction { unite, .. } | Contenu::Colonne { unite, .. } => {
                unite.as_ref()
            }
            Contenu::Mots(_)
            | Contenu::MotsSi { .. }
            | Contenu::Controle { .. }
            | Contenu::Limite { .. }
            | Contenu::Courbe { .. }
            | Contenu::Table(_)
            | Contenu::Groupe { .. } => None,
        }
    }

    /// Les mêmes, dans le même ordre, chacune remplacée par la sienne.
    fn refaire(&mut self, formules: Vec<Expr>) {
        let siennes: Vec<&mut Expr> = match self {
            Contenu::Etape { formule, .. }
            | Contenu::Fonction { formule, .. }
            | Contenu::Colonne {
                cellules: Cellules::Formule(formule),
                ..
            } => vec![formule],
            Contenu::Controle { gauche, droite } | Contenu::Limite { gauche, droite, .. } => vec![gauche, droite],
            Contenu::Courbe { corps, plage } => {
                let bouts = plage.iter_mut().flat_map(|plage| [&mut plage.de, &mut plage.a]);
                std::iter::once(corps).chain(bouts).collect()
            }
            Contenu::Table(Lignes::Comptees(Plage { de, a, .. })) => vec![de, a],
            Contenu::MotsSi {
                quand: Quand::Vrai(si), ..
            } => vec![si],
            Contenu::Mots(_)
            | Contenu::MotsSi {
                quand: Quand::Tenue, ..
            }
            | Contenu::Donnee { .. }
            | Contenu::Groupe { .. }
            | Contenu::Table(Lignes::Nommees(_))
            | Contenu::Colonne { .. } => vec![],
        };
        for (la, neuve) in siennes.into_iter().zip(formules) {
            *la = neuve;
        }
    }

    /// Les formules qu'une ligne tient.
    pub fn formules(&self) -> Vec<&Expr> {
        match self {
            Contenu::Etape { formule, .. } | Contenu::Fonction { formule, .. } => vec![formule],
            Contenu::Controle { gauche, droite } | Contenu::Limite { gauche, droite, .. } => vec![gauche, droite],
            Contenu::Courbe { corps, plage } => {
                let bouts = plage.iter().flat_map(|plage| [&plage.de, &plage.a]);
                std::iter::once(corps).chain(bouts).collect()
            }
            Contenu::Table(Lignes::Comptees(Plage { de, a, .. })) => vec![de, a],
            Contenu::Colonne {
                cellules: Cellules::Formule(formule),
                ..
            } => vec![formule],
            Contenu::MotsSi {
                quand: Quand::Vrai(si), ..
            } => vec![si],
            Contenu::Mots(_)
            | Contenu::MotsSi {
                quand: Quand::Tenue, ..
            }
            | Contenu::Donnee { .. }
            | Contenu::Groupe { .. }
            | Contenu::Table(Lignes::Nommees(_))
            | Contenu::Colonne {
                cellules: Cellules::Valeurs(_),
                ..
            } => vec![],
        }
    }
}

/// Une expression sans aucun nom, comptée d'avance : `1/12`, `10^3`.
pub fn constante(expr: &Expr) -> Option<Fraction> {
    if let Expr::Oppose(dedans) = expr {
        return constante(dedans)?.oppose();
    }
    let Expr::Deux(operation, a, b) = expr else {
        return expr.nombre_seul()?.exact();
    };
    let (a, b) = (constante(a)?, constante(b)?);
    match operation {
        Operation::Plus => a.plus(b),
        Operation::Moins => a.moins(b),
        Operation::Fois => a.fois(b),
        Operation::Sur => a.sur(b),
        Operation::Puissance => {
            let n = b.est_entiere().then(|| i32::try_from(b.haut()).ok()).flatten()?;
            a.puissance(n)
        }
    }
}

#[cfg(test)]
#[path = "sens/essais.rs"]
mod essais;
