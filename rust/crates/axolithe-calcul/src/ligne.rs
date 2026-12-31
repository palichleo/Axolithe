//! Une ligne de la feuille : `nom [unité] = nombre ou formule | libellé | aide`, ou une de celles qui commencent par un mot
//! (`check`, `limit`, `curve`, `table`, `group`, `title:`, `answer:`…).

use crate::fautes::{Cle, Raison};
use crate::formule::{Comparaison, Expr, Plage};
use crate::fraction::Fraction;
use crate::lecture::{comparaison, est_reserve, est_un_nom, formule, plage, trace};
use crate::nombre::Nombre;
use crate::nombre_ecrit::{Ecrit, nombre_ecrit};
use crate::unites::{self, Lecture, Unite};

/// Les lignes nommées d'un tableau, au plus.
pub const NOMS_MAX: usize = 60;

#[derive(Debug, Clone, PartialEq)]
pub struct Ligne {
    pub cle: Cle,
    /// Telle que le modèle l'a écrite.
    pub source: String,
    pub libelle: String,
    pub aide: String,
    pub contenu: Contenu,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Contenu {
    /// Un titre, une réponse, ce qui n'a pas été regardé : des mots.
    Mots(String),
    /// Une réponse qui ne se dit pas toujours.
    MotsSi {
        quand: Quand,
        mots: String,
    },
    Donnee {
        valeur: Nombre,
        /// Ses chiffres, tels qu'ils ont été écrits.
        chiffres: String,
        unite: Unite,
        bornes: Option<(Nombre, Nombre)>,
    },
    Etape {
        formule: Expr,
        unite: Option<Unite>,
    },
    Fonction {
        variable: String,
        formule: Expr,
        unite: Option<Unite>,
    },
    Controle {
        gauche: Expr,
        droite: Expr,
    },
    Limite {
        gauche: Expr,
        comparaison: Comparaison,
        droite: Expr,
    },
    Courbe {
        corps: Expr,
        plage: Option<Plage>,
    },
    Table(Lignes),
    Colonne {
        cellules: Cellules,
        unite: Option<Unite>,
    },
    Groupe {
        par: usize,
        sommes: Vec<String>,
    },
}

/// Quand une réponse se dit.
#[derive(Debug, Clone, PartialEq)]
pub enum Quand {
    /// `answer if ok` : aucune limite n'est dépassée.
    Tenue,
    /// `answer if reste < 0` : `if(reste < 0, 1, 0)` vaut 1.
    Vrai(Expr),
}

/// Les lignes d'un tableau.
#[derive(Debug, Clone, PartialEq)]
pub enum Lignes {
    Comptees(Plage),
    Nommees(Vec<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Cellules {
    Formule(Expr),
    /// Une valeur par ligne, chacune une donnée.
    Valeurs(Vec<(Nombre, String)>),
}

fn illisible<T>(dit: impl Into<String>) -> Result<T, Raison> {
    Err(Raison::Illisible(dit.into()))
}

impl Contenu {
    /// Les mots d'une réponse, qu'elle se dise toujours ou non.
    pub fn mots(&self) -> Option<&str> {
        if let Contenu::Mots(mots) | Contenu::MotsSi { mots, .. } = self {
            Some(mots)
        } else {
            None
        }
    }
}

impl Ligne {
    /// Sa phrase après celle d'`avant`, qui a le même nom.
    pub fn a_la_suite_de(&mut self, avant: &Ligne) {
        let (Some(dite), Contenu::Mots(mots) | Contenu::MotsSi { mots, .. }) =
            (avant.contenu.mots(), &mut self.contenu)
        else {
            return;
        };
        let point = if dite.ends_with(['.', '!', '?', '…', ':', ';', ',']) {
            ""
        } else {
            "."
        };
        *mots = format!("{dite}{point} {mots}");
        self.source = format!("{}: {mots}", self.cle);
    }
}

/// Ce que le texte d'un appel demande.
#[derive(Debug, Clone, PartialEq)]
pub enum Ordre {
    Ligne(Box<Ligne>),
    /// `remove: f, curve T.R`.
    Retirer(Vec<String>),
}

/// Une ligne sans son habillage : ni puce, ni clôture de code. Rien : elle ne dit rien.
pub fn nue(ligne: &str) -> Option<&str> {
    let nue = ligne.trim();
    let nue = nue
        .strip_prefix("- ")
        .or_else(|| nue.strip_prefix("* "))
        .unwrap_or(nue)
        .trim();
    (!nue.is_empty() && !nue.starts_with("```") && nue != "---").then_some(nue)
}

/// Le reste d'une ligne qui commence par `mot`, suivi d'un blanc ou de deux points ; pas quand `mot` y est un nom (`limit [mm] =`).
fn apres_le_mot<'a>(ligne: &'a str, mot: &str) -> Option<&'a str> {
    let debut = ligne.get(..mot.len())?;
    let reste = ligne.get(mot.len()..)?;
    if !debut.eq_ignore_ascii_case(mot) || !reste.starts_with([' ', ':', '\t']) {
        return None;
    }
    let suite = reste.trim_start_matches([' ', ':', '\t']);
    (!suite.starts_with(['[', '='])).then_some(suite)
}

/// Le texte de `mot: …`.
fn mots_de<'a>(ligne: &'a str, mot: &str) -> Option<&'a str> {
    let debut = ligne.get(..mot.len())?;
    let reste = ligne.get(mot.len()..)?.trim_start();
    debut
        .eq_ignore_ascii_case(mot)
        .then(|| reste.strip_prefix(':'))
        .flatten()
        .map(str::trim)
}

/// `answer if a > b: …` : quand elle se dit, et ses mots.
fn reponse_si(ligne: &str) -> Option<(&str, &str)> {
    const DEBUT: &str = "answer if ";
    let (debut, suite) = ligne.split_at_checked(DEBUT.len())?;
    let (quand, texte) = suite.split_once(':')?;
    debut.eq_ignore_ascii_case(DEBUT).then(|| (quand.trim(), texte.trim()))
}

/// Une réponse sans le libellé qu'un modèle met parfois au bout : « … par mois | Mensualité ». Un morceau qui cite un nombre en est.
fn sans_libelle(texte: &str) -> &str {
    match texte.rsplit_once(" | ") {
        Some((avant, libelle)) if !libelle.contains('{') => sans_libelle(avant).trim_end(),
        Some(_) | None => texte,
    }
}

/// La formule, le libellé, l'aide.
fn morceaux(ligne: &str) -> (&str, String, String) {
    let mut parts = ligne.splitn(3, '|').map(str::trim);
    let formule = parts.next().unwrap_or_default();
    let mut suite = || parts.next().unwrap_or_default().to_owned();
    (formule, suite(), suite())
}

/// Ce qu'une ligne a autour d'elle, pour un contrôle : l'étape au-dessus, et si un nom est celui d'une étape, d'autre chose, ou de
/// rien.
#[derive(Clone, Copy)]
pub struct Autour<'a> {
    pub etape: Option<&'a str>,
    pub est_une_etape: &'a dyn Fn(&str) -> Option<bool>,
}

/// Une ligne qui n'a pas pu être lue : son nom, quand il se lit, et pourquoi.
#[derive(Debug, Clone, PartialEq)]
pub struct Refus {
    pub cle: Option<Cle>,
    pub raison: Raison,
}

fn refusee<T>(cle: Option<Cle>, raison: Raison) -> Result<T, Box<Refus>> {
    Err(Box::new(Refus { cle, raison }))
}

/// `ligne`, déjà nue.
pub fn lire(ligne: &str, autour: Autour, lecture: Lecture) -> Result<Ordre, Box<Refus>> {
    let des_mots = |cle: Cle, contenu: Contenu| {
        Ok(Ordre::Ligne(Box::new(Ligne {
            cle,
            source: ligne.to_owned(),
            libelle: String::new(),
            aide: String::new(),
            contenu,
        })))
    };
    let mots = |cle: Cle, texte: &str| des_mots(cle, Contenu::Mots(texte.to_owned()));
    if let Some((quand, texte)) = reponse_si(ligne) {
        let texte = sans_libelle(texte);
        if quand.eq_ignore_ascii_case("broken") {
            return mots(Cle::ReponseBrisee, texte);
        }
        let cle = Cle::ReponseSi(quand.to_owned());
        return match une_condition(quand, lecture) {
            Ok(quand) => des_mots(
                cle,
                Contenu::MotsSi {
                    quand,
                    mots: texte.to_owned(),
                },
            ),
            Err(raison) => refusee(Some(cle), raison),
        };
    }
    if let Some(texte) = mots_de(ligne, "answer") {
        return mots(Cle::Reponse, sans_libelle(texte));
    }
    for (mot, cle) in [("title", Cle::Titre), ("not checked", Cle::PasRegarde)] {
        if let Some(texte) = mots_de(ligne, mot) {
            return mots(cle, texte);
        }
    }
    if let Some(titre) = ligne.strip_prefix('#') {
        return mots(Cle::Titre, titre.trim_start_matches('#').trim());
    }
    if let Some(noms) = mots_de(ligne, "remove") {
        return Ok(Ordre::Retirer(
            noms.split(',').map(|nom| nom.trim().to_owned()).collect(),
        ));
    }
    let (texte, libelle, aide) = morceaux(ligne);
    let (cle, contenu) = une_formule(texte, autour, lecture)?;
    Ok(Ordre::Ligne(Box::new(Ligne {
        cle,
        source: ligne.to_owned(),
        libelle,
        aide,
        contenu,
    })))
}

/// Ce qui suit `answer if`.
fn une_condition(texte: &str, lecture: Lecture) -> Result<Quand, Raison> {
    if texte.eq_ignore_ascii_case("ok") {
        return Ok(Quand::Tenue);
    }
    if !texte.contains(['<', '>', '=', '≤', '≥', '≠']) {
        return illisible("write answer if a > b: ..., or answer if broken: ... for a limit");
    }
    formule(&format!("if({texte}, 1, 0)"), lecture, None).map(Quand::Vrai)
}

type Lue = Result<(Cle, Contenu), Box<Refus>>;

fn une_formule(texte: &str, autour: Autour, lecture: Lecture) -> Lue {
    // La clé d'abord, la formule ensuite : une ligne fausse se nomme quand même.
    fn avec(cle: Cle, contenu: Result<Contenu, Raison>) -> Lue {
        match contenu {
            Ok(contenu) => Ok((cle, contenu)),
            Err(raison) => refusee(Some(cle), raison),
        }
    }
    if let Some(suite) = apres_le_mot(texte, "check") {
        return un_controle(suite, autour, lecture);
    }
    // `check = …` : l'étape du dessus, sans la redire.
    if let Some(suite) = texte
        .strip_prefix("check")
        .and_then(|suite| suite.trim_start().strip_prefix('='))
    {
        let Some(etape) = autour.etape else {
            return refusee(None, Raison::ControleSansEtape);
        };
        return un_controle(&format!("{etape} = {suite}"), autour, lecture);
    }
    if let Some(suite) = apres_le_mot(texte, "limit") {
        let gauche = suite.split(['<', '>', '=', '≤', '≥']).next().unwrap_or_default().trim();
        return avec(Cle::Limite(gauche.to_owned()), une_limite(suite, lecture));
    }
    if let Some(suite) = apres_le_mot(texte, "curve") {
        let quoi = suite.split(',').next().unwrap_or_default().trim();
        let courbe = trace(suite, lecture).map(|(corps, plage)| Contenu::Courbe { corps, plage });
        return avec(Cle::Courbe(quoi.to_owned()), courbe);
    }
    if let Some(suite) = apres_le_mot(texte, "table") {
        let Some((nom, lignes)) = suite.split_once(':') else {
            return refusee(None, Raison::Illisible("write table T: k = 1..n | label".into()));
        };
        let nom = nom.trim();
        if !est_un_nom(nom) {
            return refusee(
                None,
                Raison::Illisible(format!("\"{nom}\" is not a name: write table T: k = 1..n")),
            );
        }
        return avec(
            Cle::Table(nom.to_owned()),
            les_lignes(lignes, lecture).map(Contenu::Table),
        );
    }
    if let Some(suite) = apres_le_mot(texte, "group") {
        let (nom, reste) = suite.split_once(" by ").unwrap_or((suite, ""));
        return avec(Cle::Groupe(nom.trim().to_owned()), un_groupe(nom.trim(), reste));
    }
    une_grandeur(texte, lecture)
}

fn un_controle(suite: &str, autour: Autour, lecture: Lecture) -> Lue {
    // Une étape seule à gauche, là ou à venir : c'est elle, où que soit la ligne. Une donnée (`C = sum(…)`) : l'étape du dessus.
    let nomme = suite.split('=').next().map(str::trim).filter(|nom| est_un_nom(nom));
    let etape = nomme
        .filter(|nom| (autour.est_une_etape)(nom) != Some(false))
        .or(autour.etape)
        .or(nomme);
    let lu = comparaison(suite, lecture);
    let cle = |nom: &str| Some(Cle::Controle(nom.to_owned()));
    match lu {
        Ok((gauche, Comparaison::Egal, droite)) => match etape {
            Some(etape) => Ok((Cle::Controle(etape.to_owned()), Contenu::Controle { gauche, droite })),
            None => refusee(None, Raison::ControleSansEtape),
        },
        Ok(_) => refusee(
            etape.and_then(cle),
            Raison::Illisible("a check is an equality: check a = b".into()),
        ),
        Err(raison) => refusee(etape.and_then(cle), raison),
    }
}

fn une_limite(suite: &str, lecture: Lecture) -> Result<Contenu, Raison> {
    // `limit f <= 20 mm` : l'unité sans ses crochets, juste après un nombre seul.
    let (gauche, signe, droite) = match comparaison(suite, lecture) {
        Ok(lue) => lue,
        Err(raison) => {
            let refaite = suite
                .rfind(['<', '>', '=', '≤', '≥'])
                .and_then(|rang| suite.split_at_checked(rang + suite[rang..].chars().next()?.len_utf8()))
                .and_then(|(debut, nombre)| match nombre_ecrit(nombre) {
                    Some(Ecrit::Nombre {
                        chiffres,
                        unite: Some(unite),
                        ..
                    }) => Some(format!("{debut} {chiffres} [{unite}]")),
                    Some(Ecrit::Nombre { unite: None, .. } | Ecrit::Ambigu(_)) | None => None,
                });
            comparaison(&refaite.ok_or_else(|| raison.clone())?, lecture).map_err(|_| raison)?
        }
    };
    if matches!(signe, Comparaison::Egal | Comparaison::Different) {
        return illisible("a limit is <= or >=");
    }
    Ok(Contenu::Limite {
        gauche,
        comparaison: signe,
        droite,
    })
}

fn les_lignes(texte: &str, lecture: Lecture) -> Result<Lignes, Raison> {
    if texte.contains("..") || texte.contains('…') {
        let (_, bouts) = texte.split_once('=').unwrap_or(("", texte));
        return plage(texte, lecture).map(Lignes::Comptees).map_err(|raison| {
            // « f = 0..5000 25 » : un pas.
            let fin = bouts.split_once("..").map_or("", |(_, fin)| fin.trim());
            let pas = fin.contains(|c: char| c.is_whitespace() || c == '/') && !fin.contains(['*', '+', '(']);
            if pas {
                Raison::Illisible("no step here, rows are counted: k = 0..20, then T.x [unit] = 25*k. A curve needs no table: curve f(x), x = 0..5000".into())
            } else {
                raison
            }
        });
    }
    let noms: Vec<String> = texte
        .split(',')
        .map(|nom| nom.trim().to_owned())
        .filter(|nom| !nom.is_empty())
        .collect();
    if noms.is_empty() {
        return illisible("write table T: k = 1..n, or the names of its rows: table B: Rent, Food");
    }
    if noms.len() > NOMS_MAX {
        return Err(Raison::TropGrosse {
            quoi: "named rows",
            max: NOMS_MAX,
        });
    }
    Ok(Lignes::Nommees(noms))
}

fn un_groupe(table: &str, reste: &str) -> Result<Contenu, Raison> {
    let ecrire = || illisible("write group T by 12: sum T.a, T.b | Year");
    let (par, sommes) = reste.split_once(':').unwrap_or((reste, ""));
    let Ok(par) = par.trim().parse::<usize>() else {
        return ecrire();
    };
    if !(2..=1000).contains(&par) || !est_un_nom(table) {
        return ecrire();
    }
    let sommes = sommes.trim();
    let sommes = sommes.strip_prefix("sum").unwrap_or(sommes);
    let mut colonnes = Vec::new();
    for nom in sommes.split([',', ' ']).filter(|nom| !nom.is_empty()) {
        let colonne = nom
            .strip_prefix(table)
            .and_then(|reste| reste.strip_prefix('.'))
            .unwrap_or(nom);
        if !est_un_nom(colonne) {
            return ecrire();
        }
        colonnes.push(colonne.to_owned());
    }
    Ok(Contenu::Groupe { par, sommes: colonnes })
}

/// `nom [unité] = …`, `f(x) [unité] = …`, `T.a [unité] = …`.
fn une_grandeur(texte: &str, lecture: Lecture) -> Lue {
    let Some((gauche, droite)) = couper_a_l_egal(texte) else {
        return refusee(None, Raison::Illisible("write name [unit] = number or formula | label, or start with title:, check, limit, curve, table, group, answer:".into()));
    };
    let (gauche, droite) = (gauche.trim(), droite.trim());
    let (nom, unite) = match gauche.split_once('[') {
        Some((nom, unite)) => match unite.trim_end().strip_suffix(']') {
            Some(unite) => (nom.trim(), Some(unite.trim())),
            None => return refusee(None, Raison::Illisible("a [ is never closed".into())),
        },
        None => (gauche, None),
    };
    let (nom, variable) = match nom.split_once('(') {
        Some((nom, reste)) => match reste.trim_end().strip_suffix(')').map(str::trim) {
            Some(variable) if est_un_nom(variable) => (nom.trim(), Some(variable.to_owned())),
            _ => {
                return refusee(
                    None,
                    Raison::Illisible("a function has one variable: f(x) = ...".into()),
                );
            }
        },
        None => (nom, None),
    };
    if let Some((table, colonne)) = nom.split_once('.')
        && variable.is_none()
        && est_un_nom(table)
        && est_un_nom(colonne)
    {
        let cle = Cle::Colonne(table.to_owned(), colonne.to_owned());
        return match une_colonne(droite, unite, lecture) {
            Ok(contenu) => Ok((cle, contenu)),
            Err(raison) => refusee(Some(cle), raison),
        };
    }
    if !est_un_nom(nom) {
        let propose: String = nom
            .split(|c: char| !c.is_alphanumeric())
            .filter(|mot| !mot.is_empty())
            .collect::<Vec<_>>()
            .join("_");
        let suite = if est_un_nom(&propose) {
            format!(", like {propose}")
        } else {
            String::new()
        };
        return refusee(
            None,
            Raison::Illisible(format!("\"{nom}\" is not a name: use one word{suite}")),
        );
    }
    let cle = Cle::Nom(nom.to_owned());
    if est_reserve(nom) {
        return refusee(Some(cle), Raison::NomReserve(nom.to_owned()));
    }
    let contenu = match variable {
        Some(variable) => une_unite(unite, lecture).and_then(|unite| {
            Ok(Contenu::Fonction {
                formule: formule(droite, lecture, unite.as_ref())?,
                variable,
                unite,
            })
        }),
        None => une_valeur(droite, unite, lecture),
    };
    match contenu {
        Ok(contenu) => Ok((cle, contenu)),
        Err(raison) => refusee(Some(cle), raison),
    }
}

/// Le `=` qui suit le nom : pas celui d'un `<=`.
fn couper_a_l_egal(texte: &str) -> Option<(&str, &str)> {
    let rang = texte.find('=')?;
    let avant = &texte[..rang];
    if avant.ends_with(['<', '>', '!']) {
        return None;
    }
    // (`:=`, une habitude de certains modèles.)
    Some((avant.strip_suffix(':').unwrap_or(avant), &texte[rang + 1..]))
}

fn une_unite(unite: Option<&str>, lecture: Lecture) -> Result<Option<Unite>, Raison> {
    unite
        .filter(|unite| !unite.is_empty())
        .map(|unite| unites::lue(unite, lecture))
        .transpose()
}

/// `C [F] = 33 nF` : l'unité entre crochets, et celle que le nombre porte. Le nombre dit vrai : 33 farads seraient un milliard de fois
/// trop.
fn une_seule(entre: Option<Unite>, portee: Option<Unite>) -> Result<Option<Unite>, Raison> {
    let (Some(entre), Some(portee)) = (&entre, &portee) else {
        return Ok(entre.or(portee));
    };
    let une_chose = portee.dimension.est_aucune() && portee.facteur == Fraction::UN && !portee.pi;
    let pareilles = (entre.facteur, entre.pi, entre.decalage) == (portee.facteur, portee.pi, portee.decalage);
    if une_chose || entre.dimension == portee.dimension && pareilles {
        // « n [mois] = 48 mensualités », « M [€/mois] = 150 € ».
        return Ok(Some(entre.clone()));
    }
    if entre.dimension == portee.dimension && entre.etiquette == portee.etiquette {
        return Ok(Some(portee.clone()));
    }
    illisible(format!(
        "two units, [{}] and {}: keep the right one",
        entre.ecrite, portee.ecrite
    ))
}

/// Une donnée quand il n'y a qu'un nombre, une étape sinon.
fn une_valeur(droite: &str, unite: Option<&str>, lecture: Lecture) -> Result<Contenu, Raison> {
    let (nombre, bornes) = match droite.split_once(" in ") {
        Some((nombre, bornes)) => (nombre.trim(), Some(bornes.trim())),
        None => (droite, None),
    };
    match nombre_ecrit(nombre) {
        Some(Ecrit::Ambigu(raison)) => return illisible(raison),
        Some(Ecrit::Nombre {
            valeur,
            chiffres,
            unite: collee,
        }) => {
            // `q = 12 kN/m` : l'unité sans ses crochets, si c'en est une.
            let collee = collee.map(|unite| unites::lue(&unite, lecture)).transpose()?;
            let unite = une_seule(une_unite(unite, lecture)?, collee)?.unwrap_or_else(Unite::aucune);
            return Ok(Contenu::Donnee {
                valeur,
                chiffres,
                unite,
                bornes: bornes.map(les_bornes).transpose()?,
            });
        }
        None => {}
    }
    if bornes.is_some() {
        return illisible("only a number can have bounds: n = 20 in 1..50");
    }
    let unite = une_unite(unite, lecture)?;
    let formule = formule(droite, lecture, unite.as_ref())?;
    Ok(Contenu::Etape { formule, unite })
}

fn les_bornes(texte: &str) -> Result<(Nombre, Nombre), Raison> {
    let lue = texte.split_once("..").and_then(|(min, max)| {
        let nombre = |texte: &str| match nombre_ecrit(texte) {
            Some(Ecrit::Nombre {
                valeur, unite: None, ..
            }) => Some(valeur),
            Some(Ecrit::Nombre { unite: Some(_), .. } | Ecrit::Ambigu(_)) | None => None,
        };
        Some((nombre(min)?, nombre(max)?))
    });
    match lue {
        Some((min, max)) if min.compare(max) == std::cmp::Ordering::Less => Ok((min, max)),
        _ => illisible("write the bounds like n = 20 in 1..50"),
    }
}

fn une_colonne(droite: &str, unite: Option<&str>, lecture: Lecture) -> Result<Contenu, Raison> {
    let unite = une_unite(unite, lecture)?;
    // Plusieurs nombres : une valeur par ligne. Un seul : la même partout.
    let morceaux: Vec<&str> = droite.split([',', ';']).map(str::trim).collect();
    // (« 1,3 + 0,1*i » : une formule, ses virgules sont des décimales.)
    if morceaux.len() > 1 && !droite.contains(['(', '*', '+']) {
        let mut valeurs = Vec::new();
        for morceau in morceaux {
            match nombre_ecrit(morceau) {
                Some(Ecrit::Nombre {
                    valeur,
                    chiffres,
                    unite: None,
                }) => valeurs.push((valeur, chiffres)),
                Some(Ecrit::Nombre { unite: Some(_), .. } | Ecrit::Ambigu(_)) | None => {
                    return illisible(format!(
                        "\"{morceau}\" is not a number: a column has one number per row, like 800, 350. The names of the rows go in the table line: table B: Rent, Food"
                    ));
                }
            }
        }
        return Ok(Contenu::Colonne {
            cellules: Cellules::Valeurs(valeurs),
            unite,
        });
    }
    let cellules = Cellules::Formule(formule(droite, lecture, unite.as_ref())?);
    Ok(Contenu::Colonne { cellules, unite })
}

#[cfg(test)]
#[path = "ligne/essais.rs"]
mod essais;
