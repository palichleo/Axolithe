//! Ce qui ne va pas, et comment le dire au modèle : en anglais, court, avec la ligne et ce qu'il faut écrire à la place.

use std::fmt;

/// Une ligne de la feuille, par ce qui la nomme : la même clé remplace la ligne.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Cle {
    Titre,
    Nom(String),
    /// Le contrôle de cette étape.
    Controle(String),
    Limite(String),
    Courbe(String),
    Table(String),
    Colonne(String, String),
    Groupe(String),
    Reponse,
    ReponseBrisee,
    /// `answer if reste < 0` : la condition telle qu'elle est écrite.
    ReponseSi(String),
    PasRegarde,
    /// Une ligne qui n'a pas pu être lue.
    Illisible(usize),
}

impl Cle {
    /// Une donnée ou une étape, par le nom qu'elle affiche : `q`, ou `T.a` pour une colonne.
    pub fn nommee(nom: &str) -> Cle {
        match nom.split_once('.') {
            Some((table, colonne)) => Cle::Colonne(table.to_owned(), colonne.to_owned()),
            None => Cle::Nom(nom.to_owned()),
        }
    }
}

impl fmt::Display for Cle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cle::Titre => write!(f, "title"),
            Cle::Nom(nom) => write!(f, "{nom}"),
            Cle::Controle(nom) => write!(f, "check {nom}"),
            Cle::Limite(quoi) => write!(f, "limit {quoi}"),
            Cle::Courbe(quoi) => write!(f, "curve {quoi}"),
            Cle::Table(nom) => write!(f, "table {nom}"),
            Cle::Colonne(table, colonne) => write!(f, "{table}.{colonne}"),
            Cle::Groupe(nom) => write!(f, "group {nom}"),
            Cle::Reponse => write!(f, "answer"),
            Cle::ReponseBrisee => write!(f, "answer if broken"),
            Cle::ReponseSi(quand) => write!(f, "answer if {quand}"),
            Cle::PasRegarde => write!(f, "not checked"),
            Cle::Illisible(rang) => write!(f, "line {}", rang + 1),
        }
    }
}

/// Ce qui ferait tomber juste une unité qui ne l'est pas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pistes {
    /// Un nom de la formule, multiplié ou divisé une fois de plus.
    pub manque: Option<String>,
    /// Une unité de la feuille qui dirait ce que la formule donne : « L ».
    pub plutot: Option<String>,
    /// Un nombre nu de la formule, et son unité : « 0.25 », « €/kWh » ; sans elle, rien n'a d'unité.
    pub nu: Option<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Raison {
    // Lire.
    Illisible(String),
    UniteInconnue {
        mot: String,
        proches: Vec<String>,
    },
    UniteIllisible(String),
    UniteAmbigue(String),
    // Comprendre.
    NomInconnu {
        nom: String,
        proche: Option<String>,
    },
    NomReserve(String),
    PasUneFonction(String),
    /// La ligne d'une fonction se lit avec sa variable : `Mx(x)`.
    FonctionSansVariable(String),
    HorsDuTableau(String),
    /// `T.a[9]`, quand le tableau n'a que huit lignes.
    RangAbsent {
        table: String,
        rang: i64,
        de: i64,
        a: i64,
    },
    TableInconnue(String),
    SansDepart(String),
    Boucle(Vec<String>),
    /// `suspect` : de l'autre côté, un nom qui n'a pas d'unité non plus.
    SansUnite {
        nom: String,
        autre: String,
        suspect: Option<String>,
    },
    UnitesDifferentes {
        gauche: String,
        droite: String,
    },
    UniteDuResultat {
        voulue: String,
        trouvee: String,
        pistes: Box<Pistes>,
    },
    ExposantAvecUnite(String),
    /// Le nom de la formule qui a cette unité, et elle.
    PuissanceDUneUnite(Option<(String, String)>),
    /// Une courbe de `nom` selon ce dont il ne dépend pas.
    NeVariePas {
        nom: String,
        variable: String,
        siennes: Vec<String>,
    },
    /// Une courbe qui passe par un tableau ou une fonction.
    VariationCoupee(String),
    FonctionAvecUnite {
        fonction: &'static str,
        trouvee: String,
    },
    ConversionEnTrop {
        nombre: String,
        nom: String,
        unite: String,
    },
    ThermometreDansUnProduit(String),
    CalendrierDifferent {
        gauche: String,
        droite: String,
    },
    CalendrierDuResultat {
        voulue: String,
        trouvee: String,
    },
    /// Des tours pris pour des radians : `P = C*N`.
    ToursNus {
        nom: String,
        unite: String,
    },
    ToursEtRadians,
    // Contrôler.
    ControleSansEtape,
    ControleSansLien(String),
    ControleContredit {
        gauche: String,
        droite: String,
    },
    ReponseInconnue {
        nom: String,
        connus: String,
    },
    ReponseMalFermee,
    /// Rien que des nombres donnés, ou un titre : une feuille vide.
    RienDeCalcule,
    /// `{E} kW`, quand E est en J.
    ReponseAutreUnite {
        dite: String,
        sienne: String,
    },
    // Calculer.
    DivisionParZero,
    RacineDUnNegatif,
    LogarithmeDUnNegatif,
    PuissanceDUnNegatif,
    HorsDeUnAUn,
    TropGrand,
    /// Le second calcul n'est sûr de rien.
    TropImprecis,
    PasEntier(String),
    RacineIntrouvable,
    PlusieursRacines(Vec<String>),
    EtendueVide,
    TropDeLignes {
        lignes: i64,
        max: usize,
    },
    TropDeTermes,
    TropDeCalculs,
    HorsBornes {
        min: Option<String>,
        max: Option<String>,
    },
    PasUnNombre,
    /// L'utilisateur vient de lui donner ce nombre-là.
    VientDeChanger(String),
    /// Il lui faut un nombre qui n'a pas pu se calculer.
    Attend(String),
    // Tenir.
    TropGrosse {
        quoi: &'static str,
        max: usize,
    },
}

impl Raison {
    /// Ce que le modèle en lit.
    pub fn au_modele(&self) -> String {
        match self {
            Raison::Illisible(dit) => dit.clone(),
            Raison::UniteInconnue { mot, proches } if proches.is_empty() => {
                format!("unknown unit {mot}. If it only names what is counted, put it in parentheses: [({mot})]")
            }
            Raison::UniteInconnue { mot, proches } => {
                format!("unknown unit {mot}. Did you mean {}?", proches.join(" or "))
            }
            Raison::UniteIllisible(unite) => {
                format!("[{unite}] is not a unit. Write it like [kN/m], [m2], [% (a year)]")
            }
            Raison::UniteAmbigue(unite) => format!("[{unite}] has two meanings: use parentheses, like [W/(m2.K)]"),
            Raison::NomInconnu { nom, .. } if nom == "e" => "e is not defined: write exp(x)".into(),
            Raison::NomInconnu {
                nom,
                proche: Some(proche),
            } => format!("{nom} is not defined. Did you mean {proche}?"),
            Raison::NomInconnu { nom, proche: None } => {
                format!("{nom} is not defined: add its line, {nom} [unit] = ...")
            }
            Raison::NomReserve(nom) => format!("{nom} is already the name of a function: choose another name"),
            Raison::PasUneFonction(nom) => format!("{nom} is not a function: write {nom}*(...)"),
            Raison::FonctionSansVariable(nom) => format!("{nom} is a function: write {nom}(x)"),
            Raison::HorsDuTableau(cellule) => {
                format!(
                    "{cellule} has one value per row: write last({cellule}), sum({cellule}), max({cellule}), or one row: {cellule}[2]"
                )
            }
            Raison::RangAbsent { table, rang, de, a } => format!("{table} has no row {rang}: they go from {de} to {a}"),
            Raison::TableInconnue(nom) => {
                format!("there is no table {nom}: add its line, table {nom}: k = 1..n | label")
            }
            Raison::SansDepart(cellule) => {
                format!("there is no row before the first one: write its value once, like prev({cellule}, 0)")
            }
            Raison::Boucle(noms) => format!("these depend on each other: {}", noms.join(", ")),
            Raison::SansUnite { nom, autre, suspect } => {
                let suite = match suspect {
                    Some(suspect) => format!("Give {suspect} its unit"),
                    None => format!("Give it one, like {nom} [unit]"),
                };
                format!("{nom} has no unit, the other side is {autre}. {suite}")
            }
            Raison::UnitesDifferentes { gauche, droite } => {
                format!("cannot add or compare {gauche} and {droite}")
            }
            Raison::UniteDuResultat {
                voulue,
                trouvee,
                pistes,
            } => {
                let Pistes { manque, plutot, nu } = &**pistes;
                let suite = match (manque, nu) {
                    (Some(nom), _) => format!(". Is {nom} missing, or one too many?"),
                    (None, Some((nom, unite))) if unite.is_empty() => {
                        format!(". Give {nom} its unit, and every quantity too")
                    }
                    (None, Some((nombre, unite))) => {
                        format!(". Is {nombre} in {unite}? Then write that unit: {nombre} [{unite}]")
                    }
                    (None, None) => String::new(),
                };
                let plutot = plutot.as_ref().map_or(String::new(), |unite| {
                    let debut = if suite.is_empty() { ". Write" } else { " Or write" };
                    format!("{debut} [{unite}] if that is what this line is")
                });
                format!("the formula gives {trouvee}, not [{voulue}]{suite}{plutot}")
            }
            Raison::ExposantAvecUnite(trouvee) => format!("an exponent must be a plain number, this one is {trouvee}"),
            Raison::PuissanceDUneUnite(prise) => {
                let suite = prise
                    .as_ref()
                    .map(|(nom, unite)| format!(". Is {nom} really in [{unite}]?"))
                    .unwrap_or_default();
                format!("a quantity with a unit needs a fixed exponent, like 2 or 1/2{suite}")
            }
            Raison::NeVariePas { nom, variable, siennes } => format!(
                "{nom} does not depend on {variable}: draw it along one of its data ({})",
                siennes.join(", ")
            ),
            Raison::VariationCoupee(par) => {
                format!(
                    "this curve goes through {par}: write one formula, f(x) = ..., then curve f(x), x = 0..5 [unit]"
                )
            }
            Raison::FonctionAvecUnite { fonction, trouvee } => {
                format!("{fonction} needs a plain number, this is {trouvee}")
            }
            Raison::ConversionEnTrop { nombre, nom, unite } => format!(
                "{nom} is in {unite} and converts by itself: remove {nombre}. If {nombre} is a real quantity, give it its own line"
            ),
            Raison::ThermometreDansUnProduit(nom) => format!(
                "{nom} is in °C: for a difference write it in K, for a temperature add a line {nom}k [K] = {nom} and use it"
            ),
            Raison::CalendrierDifferent { gauche, droite } => {
                format!("one side is {gauche}, the other {droite}: multiply or divide one of them first")
            }
            Raison::CalendrierDuResultat { voulue, trouvee } => {
                format!("the formula gives something {trouvee}, not [{voulue}]: multiply or divide by the right number")
            }
            Raison::ToursNus { nom, unite } if unite.contains("Hz") => {
                format!("{nom} is in {unite}: an angular speed is 2*pi*{nom}")
            }
            Raison::ToursNus { nom, unite } => format!(
                "{nom} is in {unite}, it counts turns: write 2*pi*{nom} where a formula needs radians, or give the other quantity per turn, like [mm/tr]"
            ),
            Raison::ToursEtRadians => "one side counts turns, the other radians: a turn is 2*pi rad".into(),
            Raison::ControleSansEtape => "a check goes right after the line it checks".into(),
            Raison::ControleSansLien(nom) => format!("this check does not use {nom}, the line above it"),
            Raison::ControleContredit { gauche, droite } => {
                format!("the two ways disagree: {gauche} and {droite}. One of them is wrong")
            }
            Raison::ReponseInconnue { nom, connus } => format!("{{{nom}}} is not in the worksheet. Known: {connus}"),
            Raison::ReponseMalFermee => "a { is never closed".into(),
            Raison::RienDeCalcule => {
                "nothing is calculated yet: add a line with a formula, like total [€] = a + b".into()
            }
            Raison::ReponseAutreUnite { dite, sienne } => {
                format!(
                    "a value in {sienne} is followed by {dite}. Give it its own line in [{dite}], then cite its name"
                )
            }
            Raison::DivisionParZero => "division by zero".into(),
            Raison::RacineDUnNegatif => "square root of a negative number".into(),
            Raison::LogarithmeDUnNegatif => "logarithm of zero or of a negative number".into(),
            Raison::PuissanceDUnNegatif => "a negative number to a power that is not whole".into(),
            Raison::HorsDeUnAUn => "asin and acos need a number from -1 to 1".into(),
            Raison::TropGrand => "the result is too large".into(),
            Raison::TropImprecis => "the result cannot be trusted: too many digits are lost".into(),
            Raison::PasEntier(dit) => format!("a whole number is needed here, this is {dit}"),
            Raison::RacineIntrouvable => "no solution in this range: widen it, or check the equation".into(),
            Raison::PlusieursRacines(ou) => {
                format!(
                    "several solutions in this range, near {}: narrow it to one",
                    ou.join(", ")
                )
            }
            Raison::EtendueVide => "the range goes backwards or is empty".into(),
            Raison::TropDeLignes { lignes, max } => {
                format!("the table would have {lignes} rows, at most {max}: use a larger step")
            }
            Raison::TropDeTermes => "too many terms in this sum".into(),
            Raison::TropDeCalculs => "too much to compute: simplify, or use fewer rows".into(),
            Raison::HorsBornes { min, max } => match (min, max) {
                (Some(min), Some(max)) => format!("it must stay from {min} to {max}"),
                (Some(min), None) => format!("it cannot go below {min}"),
                (None, Some(max)) => format!("it cannot go above {max}"),
                (None, None) => "out of range".into(),
            },
            Raison::PasUnNombre => "this is not a number".into(),
            Raison::VientDeChanger(nombre) => {
                format!("the user has just changed it to {nombre}. Keep their value, or ask them")
            }
            Raison::Attend(nom) => format!("it needs {nom}, which has no value"),
            Raison::TropGrosse { quoi, max } => format!("too many {quoi}, at most {max}"),
        }
    }
}

/// Une faute, avec la ligne qui la porte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Faute {
    pub cle: Cle,
    /// La ligne, telle que le modèle l'a écrite.
    pub ligne: String,
    pub raison: Raison,
}

/// Une ligne recopiée au modèle, au plus.
const LIGNE_MAX: usize = 120;

impl Faute {
    pub fn au_modele(&self) -> String {
        let formule = self.ligne.split('|').next().unwrap_or_default().trim();
        let mut dite: String = formule.chars().take(LIGNE_MAX).collect();
        if dite.len() < formule.len() {
            dite.push('…');
        }
        if dite.is_empty() {
            dite = self.cle.to_string();
        }
        let raison = self.raison.au_modele();
        let point = if raison.ends_with('?') { "" } else { "." };
        format!("- {dite}: {raison}{point}")
    }
}
