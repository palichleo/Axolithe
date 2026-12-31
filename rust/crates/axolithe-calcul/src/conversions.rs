//! La conversion en trop. `5*q*1000*L^4/(384*E*1e9*I*1e-8)`, avec `q [kN/m]`, `E [GPa]` et `I [cm4]` : les unités sont parfaites
//! (un nombre n'en a pas), et la flèche sort cent fois trop grande. Un modèle écrit volontiers ainsi, faute d'unités ailleurs.
//!
//! La règle : dans un produit, un nombre qui vaut justement un rapport d'unités de son voisin (ou du résultat) est refusé ; une
//! grande puissance de dix à côté d'une grandeur physique aussi.

use crate::ecrire::au_modele;
use crate::fautes::{Cle, Raison};
use crate::formule::{Bilan, Expr, Operation, Trajet};
use crate::fraction::Fraction;
use crate::sens::constante;
use crate::unites::Unite;

/// À partir de mille, une puissance de dix à côté d'une grandeur est une conversion.
const ZEROS_SUSPECTS: usize = 3;

type Unites<'a> = &'a dyn Fn(&Cle) -> Option<Unite>;

/// La première conversion en trop de `formule`. `sortie` : l'unité de son résultat.
pub fn en_trop(formule: &Expr, sortie: Option<&Unite>, unites: Unites) -> Option<Raison> {
    match formule {
        Expr::Nombre { .. } | Expr::Pi | Expr::Nom(_) | Expr::Cellule(..) => None,
        Expr::Avant { depart, .. } => en_trop(depart.as_deref()?, sortie, unites),
        Expr::Appel(_, a) | Expr::Fonction(_, a) => en_trop(a, None, unites),
        Expr::Pente { corps, variable, .. } => en_trop(corps, None, &sans(variable, unites)),
        Expr::Oppose(a) | Expr::Arrondi { corps: a, .. } => en_trop(a, sortie, unites),
        Expr::Paire(_, a, b) => en_trop(a, None, unites).or_else(|| en_trop(b, None, unites)),
        Expr::Liste(_, tous) => tous.iter().find_map(|un| en_trop(un, sortie, unites)),
        Expr::Ligne { corps, .. } => en_trop(corps, sortie, unites),
        Expr::Colonne { bilan, corps, .. } => en_trop(corps, sortie.filter(|_| *bilan != Bilan::Compte), unites),
        Expr::Parcours(parcours) => {
            let garde = matches!(parcours.trajet, Trajet::Somme | Trajet::Min | Trajet::Max);
            en_trop(
                &parcours.corps,
                sortie.filter(|_| garde),
                &sans(&parcours.plage.variable, unites),
            )
            .or_else(|| en_trop(&parcours.plage.de, None, unites))
            .or_else(|| en_trop(&parcours.plage.a, None, unites))
        }
        Expr::Si(_, a, b) => en_trop(a, sortie, unites).or_else(|| en_trop(b, sortie, unites)),
        Expr::Deux(Operation::Plus | Operation::Moins, a, b) => zero_absolu(a, b, unites)
            .or_else(|| zero_absolu(b, a, unites))
            .or_else(|| en_trop(a, sortie, unites))
            .or_else(|| en_trop(b, sortie, unites)),
        Expr::Deux(Operation::Puissance, a, b) => en_trop(a, None, unites).or_else(|| en_trop(b, None, unites)),
        Expr::Deux(Operation::Fois | Operation::Sur, ..) => un_produit(formule, sortie, unites),
    }
}

/// Là où `variable` a sa propre valeur, une ligne du même nom ne dit rien d'elle.
pub fn sans<'a>(variable: &'a str, unites: Unites<'a>) -> impl Fn(&Cle) -> Option<Unite> + 'a {
    move |cle| {
        if matches!(cle, Cle::Nom(nom) if nom == variable) {
            None
        } else {
            unites(cle)
        }
    }
}

/// `T + 273.15`, quand T est en °C : il se convertit seul.
fn zero_absolu(nombre: &Expr, autre: &Expr, unites: Unites) -> Option<Raison> {
    let (Expr::Nombre { valeur, .. }, Expr::Nom(nom)) = (nombre, autre) else {
        return None;
    };
    let unite = unites(&Cle::Nom(nom.clone())).filter(Unite::est_un_thermometre)?;
    let valeur = valeur.valeur();
    ((valeur - 273.15).abs() < 0.2).then(|| Raison::ConversionEnTrop {
        nombre: au_modele(valeur),
        nom: nom.clone(),
        unite: unite.ecrite,
    })
}

/// Les facteurs d'un produit, ceux d'une division compris.
fn facteurs<'a>(expr: &'a Expr, tous: &mut Vec<&'a Expr>) {
    if let Expr::Deux(Operation::Fois | Operation::Sur, a, b) = expr
        && constante(expr).is_none()
    {
        facteurs(a, tous);
        facteurs(b, tous);
    } else if let Expr::Oppose(a) = expr {
        facteurs(a, tous);
    } else {
        tous.push(expr);
    }
}

/// Les grandeurs qu'un facteur apporte, avec leur nom : `q`, `(q + g)`, `L^4`.
fn voisins(expr: &Expr, unites: Unites, tous: &mut Vec<(String, Unite)>) {
    let cle = if let Expr::Nom(nom) | Expr::Appel(nom, _) = expr {
        Cle::Nom(nom.clone())
    } else if let Expr::Cellule(table, colonne) | Expr::Avant { table, colonne, .. } = expr {
        Cle::Colonne(table.clone(), colonne.clone())
    } else if let Expr::Nombre {
        valeur,
        unite: Some(unite),
    } = expr
    {
        // `5 [%]/100` : un nombre écrit avec son unité est une grandeur comme une autre. (« 1 [tr/min] » n'est qu'une unité.)
        if valeur.exact() != Some(Fraction::UN) {
            let nom = format!("{} [{}]", au_modele(valeur.valeur()), unite.ecrite);
            tous.push((nom, (**unite).clone()));
        }
        return;
    } else {
        if let Expr::Deux(Operation::Plus | Operation::Moins, a, b) = expr {
            voisins(a, unites, tous);
            voisins(b, unites, tous);
        } else if let Expr::Deux(Operation::Puissance, a, _)
        | Expr::Oppose(a)
        | Expr::Colonne { corps: a, .. }
        | Expr::Ligne { corps: a, .. } = expr
        {
            voisins(a, unites, tous);
        }
        return;
    };
    tous.extend(unites(&cle).map(|unite| (cle.to_string(), unite)));
}

/// Un nombre d'un produit, et ce qu'il pourrait bien être.
struct Suspect {
    nombre: Fraction,
    envers: Option<Fraction>,
}

impl Suspect {
    /// Le rapport d'une unité, dans un sens ou dans l'autre.
    fn est_un_rapport_de(&self, unite: &Unite) -> bool {
        unite
            .rapports
            .iter()
            .any(|rapport| *rapport == self.nombre || Some(*rapport) == self.envers)
    }

    /// Le rapport entre deux unités, celle d'un voisin et celle du résultat : 10 entre des cm et des mm, 12 entre des ans et des mois.
    fn passe_de_l_une_a_l_autre(&self, unite: &Unite, sortie: &Unite) -> bool {
        let rapport = unite
            .facteur
            .sur(sortie.facteur)
            .filter(|rapport| *rapport != Fraction::UN);
        rapport.is_some() && (rapport == Some(self.nombre) || rapport == self.envers)
    }

    /// Lui ou son inverse, quand l'un des deux est entier.
    fn entier(&self) -> Option<i128> {
        [Some(self.nombre), self.envers]
            .into_iter()
            .flatten()
            .find(|n| n.est_entiere())
            .map(Fraction::haut)
    }

    /// « 1200 » à côté d'un pourcentage : 100 et 12, multipliés d'avance.
    fn cache_un_cent(&self, unite: &Unite) -> bool {
        unite.est_un_pourcentage() && self.entier().is_some_and(|n| n % 100 == 0)
    }

    fn est_une_grande_puissance_de_dix(&self) -> bool {
        let Some(dit) = self.entier().map(|n| n.to_string()) else {
            return false;
        };
        let zeros = dit.len() - 1;
        zeros >= ZEROS_SUSPECTS && dit.trim_end_matches('0') == "1"
    }
}

fn un_produit(produit: &Expr, sortie: Option<&Unite>, unites: Unites) -> Option<Raison> {
    let (mut tous, mut autour) = (Vec::new(), Vec::new());
    facteurs(produit, &mut tous);
    for facteur in &tous {
        voisins(facteur, unites, &mut autour);
    }
    let sortie = sortie.map(|unite| ("the result".to_owned(), unite.clone()));
    let physique = |unite: &Unite| !unite.dimension.est_aucune() && !unite.dimension.est_de_l_argent();
    for nombre in tous.iter().filter_map(|facteur| constante(facteur)) {
        if nombre == Fraction::UN || nombre.est_nulle() || nombre.est_negative() {
            continue;
        }
        let suspect = Suspect {
            nombre,
            envers: Fraction::UN.sur(nombre),
        };
        let coupable = autour
            .iter()
            .find(|(_, unite)| {
                // (Un nombre sans unité n'en a aucune à convertir : le coupable est alors le résultat.)
                let ailleurs = !unite.texte.is_empty()
                    && sortie
                        .as_ref()
                        .is_some_and(|(_, sortie)| suspect.passe_de_l_une_a_l_autre(unite, sortie));
                suspect.est_un_rapport_de(unite) || suspect.cache_un_cent(unite) || ailleurs
            })
            .or_else(|| sortie.as_ref().filter(|(_, unite)| suspect.est_un_rapport_de(unite)))
            .or_else(|| {
                autour
                    .iter()
                    .find(|(_, unite)| suspect.est_une_grande_puissance_de_dix() && physique(unite))
            });
        if let Some((nom, unite)) = coupable {
            return Some(Raison::ConversionEnTrop {
                nombre: au_modele(nombre.approchee()),
                nom: nom.clone(),
                unite: unite.ecrite.clone(),
            });
        }
    }
    let autres = tous.into_iter().filter(|facteur| constante(facteur).is_none());
    autres.into_iter().find_map(|facteur| en_trop(facteur, None, unites))
}
