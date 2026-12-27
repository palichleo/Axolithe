//! Les unités que le modèle écrit entre crochets : `kN/m`, `cm4`, `% (par an)`, `€/m2`, `L/100km`. Chacune dit sa nature
//! (`dimension`), ce qu'il faut multiplier pour passer aux unités de base, et comment elle s'affiche.
//!
//! Ce qui est entre parenthèses n'est qu'un nom (`(ans)`, `% (par an)`), sauf derrière une barre, où elles regroupent :
//! `J/(mol.K)`. Les mots du calendrier ont deux lectures (`Lecture`) : on compte des mois, ou on mesure un temps.

use crate::angles::{self, Angles};
use crate::calendrier::{Etiquette, Mot};
use crate::dimension::{Dimension, MONNAIES};
use crate::fautes::Raison;
use crate::fraction::Fraction;

#[derive(Debug, Clone, PartialEq)]
pub struct Unite {
    /// Telle qu'elle s'affiche : `kN·m`, `cm⁴`, `% par an`.
    pub texte: String,
    /// Telle que le modèle l'a écrite.
    pub ecrite: String,
    /// Ce qui la multiplie pour passer aux unités de base ; et 1 quand π la multiplie aussi (le degré : π/180).
    pub facteur: Fraction,
    pub pi: bool,
    /// Ce qui s'ajoute ensuite : 273,15 pour °C.
    pub decalage: Fraction,
    pub dimension: Dimension,
    /// Les rapports qu'une formule pourrait refaire à la main : 1000 pour kN, 1000, 3600 et leur rapport pour km/h.
    pub rapports: Vec<Fraction>,
    pub etiquette: Etiquette,
    pub angles: Angles,
}

/// Comment lire « ans », « mois », « jours » : des choses que l'on compte (12 × 20 ans font 240 mois, écrits par celui qui
/// compte), ou un vrai temps, qui se convertit seul en heures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lecture {
    Compte,
    Temps,
}

/// Une unité simple : ses noms (le premier s'affiche), si elle prend un préfixe, son facteur, sa nature.
struct Simple(&'static [&'static str], bool, &'static str, Dimension);

const fn d(exposants: [i16; 7]) -> Dimension {
    Dimension::physique(exposants)
}
const SANS: Dimension = Dimension::AUCUNE;
const TEMPS: Dimension = d([0, 0, 1, 0, 0, 0, 0]);
const FREQUENCE: Dimension = d([0, 0, -1, 0, 0, 0, 0]);
const ENERGIE: Dimension = d([2, 1, -2, 0, 0, 0, 0]);
const PRESSION: Dimension = d([-1, 1, -2, 0, 0, 0, 0]);
const PUISSANCE: Dimension = d([2, 1, -3, 0, 0, 0, 0]);
const LONGUEUR: Dimension = d([1, 0, 0, 0, 0, 0, 0]);
const MASSE: Dimension = d([0, 1, 0, 0, 0, 0, 0]);
const TEMPERATURE: Dimension = d([0, 0, 0, 0, 1, 0, 0]);
const VOLUME: Dimension = d([3, 0, 0, 0, 0, 0, 0]);
const OCTETS: Dimension = Dimension::base(7);

#[rustfmt::skip]
const SIMPLES: &[Simple] = &[
    Simple(&["m", "mètre", "mètres", "metre", "metres", "meter", "meters"], true, "1", LONGUEUR),
    Simple(&["g", "gramme", "grammes", "gram", "grams"], true, "0.001", MASSE),
    Simple(&["s", "sec", "seconde", "secondes", "second", "seconds"], true, "1", TEMPS),
    Simple(&["A", "ampère", "ampères"], true, "1", d([0, 0, 0, 1, 0, 0, 0])),
    Simple(&["K", "kelvin", "kelvins"], true, "1", TEMPERATURE),
    Simple(&["mol", "mole", "moles"], true, "1", d([0, 0, 0, 0, 0, 1, 0])),
    Simple(&["cd"], true, "1", d([0, 0, 0, 0, 0, 0, 1])),
    Simple(&["N", "newton", "newtons"], true, "1", d([1, 1, -2, 0, 0, 0, 0])),
    Simple(&["J", "joule", "joules"], true, "1", ENERGIE),
    Simple(&["N·m", "Nm"], true, "1", ENERGIE),
    Simple(&["W", "watt", "watts"], true, "1", PUISSANCE),
    Simple(&["Pa", "pascal", "pascals"], true, "1", PRESSION),
    Simple(&["V", "volt", "volts"], true, "1", d([2, 1, -3, -1, 0, 0, 0])),
    Simple(&["Ω", "Ω", "ohm", "ohms", "Ohm"], true, "1", d([2, 1, -3, -2, 0, 0, 0])),
    Simple(&["F", "farad"], true, "1", d([-2, -1, 4, 2, 0, 0, 0])),
    Simple(&["C", "coulomb"], true, "1", d([0, 0, 1, 1, 0, 0, 0])),
    Simple(&["H", "henry"], true, "1", d([2, 1, -2, -2, 0, 0, 0])),
    Simple(&["Hz", "hertz"], true, "1", d([0, 0, -1, 0, 0, 0, 0])),
    Simple(&["T", "tesla"], true, "1", d([0, 1, -2, -1, 0, 0, 0])),
    Simple(&["Wb"], true, "1", d([2, 1, -2, -1, 0, 0, 0])),
    Simple(&["S", "siemens"], true, "1", d([-2, -1, 3, 2, 0, 0, 0])),
    Simple(&["lm"], true, "1", d([0, 0, 0, 0, 0, 0, 1])),
    Simple(&["lx", "lux"], true, "1", d([-2, 0, 0, 0, 0, 0, 1])),
    Simple(&["L", "l", "litre", "litres", "liter", "liters"], true, "0.001", VOLUME),
    Simple(&["bar", "bars"], true, "1e5", PRESSION),
    Simple(&["Wh"], true, "3600", ENERGIE),
    Simple(&["VA"], true, "1", PUISSANCE),
    Simple(&["var"], true, "1", PUISSANCE),
    Simple(&["cal"], true, "4.184", ENERGIE),
    Simple(&["eV"], true, "1.602176634e-19", ENERGIE),
    Simple(&["t", "tonne", "tonnes"], true, "1000", MASSE),
    Simple(&["o", "octet", "octets", "B", "byte", "bytes"], true, "1", OCTETS),
    Simple(&["bit", "bits"], true, "0.125", OCTETS),
    Simple(&["€", "EUR", "eur", "euro", "euros"], true, "1", Dimension::base(MONNAIES)),
    Simple(&["$", "USD", "dollar", "dollars"], true, "1", Dimension::base(MONNAIES + 1)),
    Simple(&["£", "GBP"], true, "1", Dimension::base(MONNAIES + 2)),
    Simple(&["CHF"], true, "1", Dimension::base(MONNAIES + 3)),
    Simple(&["¥", "JPY"], true, "1", Dimension::base(MONNAIES + 4)),
    Simple(&["min", "minute", "minutes"], false, "60", TEMPS),
    Simple(&["h", "heure", "heures", "hour", "hours"], false, "3600", TEMPS),
    Simple(&["ha", "hectare", "hectares"], false, "10000", d([2, 0, 0, 0, 0, 0, 0])),
    Simple(&["%"], false, "0.01", SANS),
    Simple(&["‰"], false, "0.001", SANS),
    Simple(&["ppm"], false, "1e-6", SANS),
    // (Pas un dixième d'octet.)
    Simple(&["dB"], false, "1", SANS),
    Simple(&["rad", "radian", "radians"], true, "1", SANS),
    Simple(&["tr", "tour", "tours", "rev", "turn", "turns"], false, "1", SANS),
    Simple(&["atm"], false, "101325", PRESSION),
    Simple(&["mmHg"], false, "133.322387415", PRESSION),
    Simple(&["psi"], false, "6894.757293168", PRESSION),
    Simple(&["ch", "cv"], false, "735.49875", PUISSANCE),
    Simple(&["hp"], false, "745.6998715823", PUISSANCE),
    Simple(&["pouce", "pouces", "inch", "in"], false, "0.0254", LONGUEUR),
    Simple(&["ft", "pied", "pieds", "foot", "feet"], false, "0.3048", LONGUEUR),
    Simple(&["mi", "mile", "miles"], false, "1609.344", LONGUEUR),
    Simple(&["kn", "nœud", "nœuds"], false, "0.514444444444444444444", d([1, 0, -1, 0, 0, 0, 0])),
    Simple(&["lb", "lbs"], false, "0.45359237", MASSE),
];
/// Leurs noms plus longs d'abord ne sert à rien : aucun préfixe n'en est un autre, sauf « d » et « da », essayés tous les deux.
const PREFIXES: [(&str, i32); 21] = [
    ("Y", 24),
    ("Z", 21),
    ("E", 18),
    ("P", 15),
    ("T", 12),
    ("G", 9),
    ("M", 6),
    ("k", 3),
    ("h", 2),
    ("da", 1),
    ("d", -1),
    ("c", -2),
    ("m", -3),
    ("µ", -6),
    ("μ", -6),
    ("u", -6),
    ("n", -9),
    ("p", -12),
    ("f", -15),
    ("a", -18),
    ("z", -21),
];
const CALENDRIER: [(Mot, &[&str], &str); 5] = [
    (Mot::Jour, &["j", "jour", "jours", "d", "day", "days"], "86400"),
    (Mot::Semaine, &["semaine", "semaines", "sem", "week", "weeks"], "604800"),
    (Mot::Mois, &["mois", "month", "months"], "2629800"),
    (
        Mot::Trimestre,
        &["trimestre", "trimestres", "quarter", "quarters"],
        "7889400",
    ),
    (
        Mot::An,
        &["an", "ans", "année", "années", "yr", "year", "years"],
        "31557600",
    ),
];

/// Ce qu'un mot d'unité veut dire, exposant 1.
#[derive(Clone)]
struct Lu {
    texte: String,
    facteur: Fraction,
    pi: bool,
    decalage: Fraction,
    dimension: Dimension,
    etiquette: Etiquette,
    angles: Angles,
}

/// Les tours, les périodes ou les radians d'une unité simple, par le nom qu'elle affiche.
fn angles_de(nom: &str) -> Angles {
    match nom {
        "tr" => angles::UN_TOUR,
        "Hz" => angles::UNE_PERIODE,
        "rad" => angles::UN_RADIAN,
        _ => angles::AUCUN,
    }
}

fn un_mot(mot: &str, lecture: Lecture) -> Option<Lu> {
    let simple = |texte: String, facteur: Fraction, dimension: Dimension| Lu {
        texte,
        facteur,
        pi: false,
        decalage: Fraction::ZERO,
        dimension,
        etiquette: Etiquette::default(),
        angles: angles::AUCUN,
    };
    if matches!(mot, "°C" | "degC" | "℃" | "°F" | "degF") {
        let celsius = !mot.ends_with('F');
        let (facteur, decalage) = if celsius {
            (Fraction::UN, Fraction::lue("273.15")?)
        } else {
            (Fraction::new(5, 9)?, Fraction::new(45967 * 5, 900)?)
        };
        let texte = if celsius { "°C" } else { "°F" };
        return Some(Lu {
            decalage,
            ..simple(texte.into(), facteur, TEMPERATURE)
        });
    }
    if matches!(mot, "°" | "deg" | "degré" | "degrés" | "degree" | "degrees") {
        return Some(Lu {
            pi: true,
            angles: angles::UN_RADIAN,
            ..simple("°".into(), Fraction::new(1, 180)?, SANS)
        });
    }
    if matches!(mot, "rpm" | "RPM") {
        return Some(Lu {
            angles: angles::UN_TOUR,
            ..simple("tr/min".into(), Fraction::new(1, 60)?, FREQUENCE)
        });
    }
    if let Some((sien, _, secondes)) = CALENDRIER.iter().find(|(_, noms, _)| noms.contains(&mot)) {
        let texte = sien.dit(mot);
        return Some(match lecture {
            Lecture::Compte => Lu {
                etiquette: Etiquette::une(*sien),
                ..simple(texte.into(), Fraction::UN, SANS)
            },
            Lecture::Temps => simple(texte.into(), Fraction::lue(secondes)?, TEMPS),
        });
    }
    if let Some(Simple(noms, _, facteur, dimension)) = SIMPLES.iter().find(|simple| simple.0.contains(&mot)) {
        return Some(Lu {
            angles: angles_de(noms[0]),
            ..simple(noms[0].into(), Fraction::lue(facteur)?, *dimension)
        });
    }
    PREFIXES.iter().find_map(|(prefixe, rang)| {
        let base = mot.strip_prefix(prefixe)?;
        // (Un préfixe ne se met que devant un symbole : « km », jamais « kmètres ».)
        let Simple(noms, _, facteur, dimension) = SIMPLES
            .iter()
            .find(|simple| simple.1 && simple.0.contains(&base) && base.chars().count() <= 3)?;
        let prefixe = if matches!(*prefixe, "u" | "μ") { "µ" } else { prefixe };
        Some(Lu {
            angles: angles_de(noms[0]),
            ..simple(
                format!("{prefixe}{}", noms[0]),
                Fraction::lue(facteur)?.fois(Fraction::entier(10).puissance(*rang)?)?,
                *dimension,
            )
        })
    })
}

/// Les unités connues qui ressemblent à `mot` : la même à la casse près, ou à une lettre près.
fn proches(mot: &str) -> Vec<String> {
    let bas = mot.to_lowercase();
    let connues = SIMPLES.iter().flat_map(|simple| {
        let nues = simple.0.iter().map(|nom| (*nom).to_owned());
        let avec = PREFIXES
            .iter()
            .filter(|_| simple.1)
            .map(|(prefixe, _)| format!("{prefixe}{}", simple.0[0]));
        nues.chain(avec)
    });
    let mut trouvees: Vec<String> = Vec::new();
    for connue in connues {
        if connue.to_lowercase() == bas && !trouvees.contains(&connue) {
            trouvees.push(connue);
        }
    }
    trouvees.truncate(3);
    trouvees
}

const EXPOSANTS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];

fn exposant_dit(n: i32) -> String {
    let mut dit = String::new();
    if n < 0 {
        dit.push('⁻');
    }
    for chiffre in n.unsigned_abs().to_string().bytes() {
        dit.push(EXPOSANTS[usize::from(chiffre - b'0')]);
    }
    dit
}

/// Le chiffre que vaut un exposant en l'air.
fn en_l_air(c: char) -> Option<char> {
    let rang = EXPOSANTS.iter().position(|e| *e == c)?;
    char::from_digit(u32::try_from(rang).ok()?, 10)
}

struct Lecteur<'a> {
    signes: Vec<char>,
    ici: usize,
    lecture: Lecture,
    entiere: &'a str,
}

/// Une unité qui se construit, facteur par facteur.
struct Somme {
    texte: String,
    facteur: Fraction,
    pi: i32,
    dimension: Dimension,
    rapports: Vec<Fraction>,
    etiquette: Etiquette,
    angles: Angles,
    /// Son seul mot, quand elle n'en a qu'un : lui seul peut avoir un décalage (°C).
    seul: Option<Fraction>,
    mots: usize,
}

impl Lecteur<'_> {
    fn voir(&self) -> Option<char> {
        self.signes.get(self.ici).copied()
    }

    fn sauter_les_blancs(&mut self) {
        while self.voir().is_some_and(char::is_whitespace) {
            self.ici += 1;
        }
    }

    fn mal_ecrite(&self) -> Raison {
        Raison::UniteIllisible(self.entiere.to_owned())
    }

    /// Un exposant : `^2`, `2`, `-1`, `²`. Sans lui, 1.
    fn exposant(&mut self) -> Result<i32, Raison> {
        let mut dit = String::new();
        if self.voir() == Some('^') {
            self.ici += 1;
        }
        while let Some(c) = self.voir() {
            let suit = |rang: usize| self.signes.get(self.ici + rang).copied();
            match c {
                '-' | '⁻' if dit.is_empty() && suit(1).is_some_and(|c| c.is_ascii_digit() || en_l_air(c).is_some()) =>
                {
                    dit.push('-');
                }
                c if c.is_ascii_digit() => dit.push(c),
                c => match en_l_air(c) {
                    Some(chiffre) => dit.push(chiffre),
                    None => break,
                },
            }
            self.ici += 1;
        }
        if dit.is_empty() {
            return Ok(1);
        }
        dit.parse()
            .ok()
            .filter(|n: &i32| (1..=12).contains(&n.abs()))
            .ok_or_else(|| self.mal_ecrite())
    }

    /// Ce qui est entre deux parenthèses, la première déjà vue.
    fn entre_parentheses(&mut self) -> Result<String, Raison> {
        self.ici += 1;
        let (debut, mut ouvertes) = (self.ici, 1);
        while let Some(c) = self.voir() {
            ouvertes += match c {
                '(' => 1,
                ')' => -1,
                _ => 0,
            };
            self.ici += 1;
            if ouvertes == 0 {
                return Ok(self.signes[debut..self.ici - 1].iter().collect());
            }
        }
        Err(self.mal_ecrite())
    }

    fn lire(&mut self) -> Result<Somme, Raison> {
        let mut somme = Somme {
            texte: String::new(),
            facteur: Fraction::UN,
            pi: 0,
            dimension: SANS,
            rapports: Vec::new(),
            etiquette: Etiquette::default(),
            angles: angles::AUCUN,
            seul: None,
            mots: 0,
        };
        // `signe` : -1 derrière une barre, pour le seul facteur qui la suit.
        let (mut signe, mut barre) = (1, false);
        loop {
            self.sauter_les_blancs();
            let Some(c) = self.voir() else { break };
            match c {
                '(' => {
                    let dedans = self.entre_parentheses()?;
                    self.parenthese(&mut somme, &dedans, signe)?;
                }
                c if c.is_ascii_digit() => {
                    // « L/100km » : cent fois ce qui suit.
                    let debut = self.ici;
                    while self.voir().is_some_and(|c| c.is_ascii_digit()) {
                        self.ici += 1;
                    }
                    let dit: String = self.signes[debut..self.ici].iter().collect();
                    let n = Fraction::lue(&dit)
                        .filter(|n| !n.est_nulle())
                        .ok_or_else(|| self.mal_ecrite())?;
                    somme.facteur = n
                        .puissance(signe)
                        .and_then(|n| somme.facteur.fois(n))
                        .ok_or_else(|| self.mal_ecrite())?;
                    somme.rapports.push(n);
                    somme.texte.push_str(&dit);
                    // (Un « 1 » seul au-dessus de la barre : « 1/s ».)
                    self.sauter_les_blancs();
                    if self.voir() == Some('/') && signe == 1 {
                        self.ici += 1;
                        somme.texte.push('/');
                        (signe, barre) = (-1, true);
                    } else {
                        somme.texte.push('\u{202f}');
                    }
                    continue;
                }
                _ => {
                    let debut = self.ici;
                    while self
                        .voir()
                        .is_some_and(|c| c.is_alphabetic() || "°%‰€$£¥µΩ℃".contains(c))
                    {
                        self.ici += 1;
                    }
                    let mot: String = self.signes[debut..self.ici].iter().collect();
                    if mot.is_empty() {
                        return Err(self.mal_ecrite());
                    }
                    // « € par mois ».
                    if matches!(mot.as_str(), "par" | "per") && signe == 1 {
                        if somme.texte.is_empty() {
                            somme.texte.push('1');
                        }
                        somme.texte = somme.texte.trim_end_matches('·').to_owned() + "/";
                        (signe, barre) = (-1, true);
                        continue;
                    }
                    let exposant = self.exposant()?;
                    self.ajouter(&mut somme, &mot, exposant, signe)?;
                }
            }
            signe = 1;
            self.sauter_les_blancs();
            match self.voir() {
                None => break,
                Some('/') => {
                    self.ici += 1;
                    (signe, barre) = (-1, true);
                    somme.texte.push('/');
                }
                Some('(') => somme.texte.push(' '),
                Some(c) => {
                    if ".*·⋅×".contains(c) {
                        self.ici += 1;
                    }
                    // « W/m2.K » : le K est-il dessus ou dessous ? À celui qui l'écrit de le dire.
                    if barre {
                        return Err(Raison::UniteAmbigue(self.entiere.to_owned()));
                    }
                    somme.texte.push('·');
                }
            }
        }
        if signe == -1 || somme.texte.is_empty() {
            return Err(self.mal_ecrite());
        }
        Ok(somme)
    }

    fn parenthese(&self, somme: &mut Somme, dedans: &str, signe: i32) -> Result<(), Raison> {
        let nom = dedans.trim();
        if nom.is_empty() {
            return Err(self.mal_ecrite());
        }
        if signe == -1
            && let Ok(groupe) = lue(nom, self.lecture)
        {
            let rate = || self.mal_ecrite();
            somme.facteur = somme.facteur.sur(groupe.facteur).ok_or_else(rate)?;
            somme.pi -= i32::from(groupe.pi);
            somme.dimension = somme.dimension.sur(groupe.dimension);
            somme.etiquette = somme.etiquette.sur(groupe.etiquette);
            somme.angles = somme.angles.sur(groupe.angles);
            somme.rapports.extend(groupe.rapports);
            somme.mots += 2;
            somme.texte.push_str(&if groupe.texte.contains(['·', '/']) {
                format!("({})", groupe.texte)
            } else {
                groupe.texte
            });
            return Ok(());
        }
        somme.mots += 2;
        somme.texte.push_str(nom);
        Ok(())
    }

    fn ajouter(&self, somme: &mut Somme, mot: &str, exposant: i32, signe: i32) -> Result<(), Raison> {
        let Some(lu) = un_mot(mot, self.lecture) else {
            let proches = proches(mot);
            // « €/personne » : ce que l'on compte, comme « €/(personne) ». (« % sur an » n'est pas une unité.)
            if signe == -1 && exposant == 1 && proches.is_empty() && est_une_chose(mot) {
                somme.mots += 2;
                somme.texte.push_str(mot);
                return Ok(());
            }
            return Err(Raison::UniteInconnue {
                mot: mot.to_owned(),
                proches,
            });
        };
        let rate = || self.mal_ecrite();
        let entier = Fraction::entier(i128::from(exposant * signe));
        let sien = lu.facteur.puissance(exposant).ok_or_else(rate)?;
        somme.facteur = sien
            .puissance(signe)
            .and_then(|f| somme.facteur.fois(f))
            .ok_or_else(rate)?;
        somme.pi += i32::from(lu.pi) * exposant * signe;
        somme.dimension = somme.dimension.fois(lu.dimension.puissance(entier).ok_or_else(rate)?);
        somme.etiquette = somme.etiquette.fois(lu.etiquette.puissance(exposant * signe));
        somme.angles = somme.angles.fois(lu.angles.puissance(exposant * signe));
        somme.rapports.push(sien);
        somme.rapports.push(lu.facteur);
        somme.mots += 1;
        somme.seul = (exposant * signe == 1).then_some(lu.decalage);
        somme.texte.push_str(&lu.texte);
        if exposant != 1 {
            somme.texte.push_str(&exposant_dit(exposant));
        }
        Ok(())
    }
}

/// Des mots en minuscules, sans rien qui les combine : « kNmm », « MPA » sont des unités mal écrites.
fn est_une_chose(texte: &str) -> bool {
    texte.chars().count() > 2
        && texte
            .chars()
            .all(|c| c.is_lowercase() || matches!(c, ' ' | '-' | '\'' | '’'))
}

/// Comment se lit une unité telle qu'un modèle l'écrit.
pub fn lue(texte: &str, lecture: Lecture) -> Result<Unite, Raison> {
    let ecrite = texte.trim();
    // « [-] », « [1] » : sans unité.
    if matches!(ecrite, "-" | "–" | "—" | "1") {
        return Ok(Unite::aucune());
    }
    // « n [4] = 4 » : un nombre à la place de l'unité multiplierait tout par quatre, sans rien dire.
    if ecrite.starts_with(|c: char| c.is_ascii_digit())
        && !ecrite.contains(|c: char| c.is_alphabetic() || "%‰°€$£¥".contains(c))
    {
        return Err(Raison::UniteIllisible(ecrite.to_owned()));
    }
    let dedans = ecrite.strip_prefix('(').and_then(|suite| suite.strip_suffix(')'));
    // « (kΩ) » : une vraie unité, même entre parenthèses.
    if let Some(Ok(unite)) = dedans.map(|dedans| au_mot(dedans.trim(), lecture))
        && !unite.dimension.est_aucune()
    {
        return Ok(unite);
    }
    match au_mot(ecrite, lecture) {
        // « pots », « dB » : ce que l'on compte, si cela ne ressemble à aucune unité.
        Err(Raison::UniteInconnue { proches, .. }) if proches.is_empty() && est_une_chose(ecrite) => {
            au_mot(&format!("({ecrite})"), lecture)
        }
        lue => lue,
    }
}

fn au_mot(ecrite: &str, lecture: Lecture) -> Result<Unite, Raison> {
    // « /mois ».
    let par = ecrite.starts_with('/').then(|| format!("1{ecrite}"));
    let ecrite = par.as_deref().unwrap_or(ecrite);
    let mut lecteur = Lecteur {
        signes: ecrite.chars().collect(),
        ici: 0,
        lecture,
        entiere: ecrite,
    };
    let somme = lecteur.lire()?;
    if !matches!(somme.pi, 0 | 1) {
        return Err(Raison::UniteIllisible(ecrite.to_owned()));
    }
    let mut rapports = somme.rapports;
    rapports.push(somme.facteur);
    // « ω = π·N/30 », la formule des livres quand N est en tr/min.
    let minute = Fraction::entier(60);
    if somme.angles.ont_des_tours()
        && rapports
            .iter()
            .any(|rapport| *rapport == minute || Fraction::UN.sur(*rapport) == Some(minute))
    {
        rapports.push(Fraction::entier(30));
    }
    rapports.sort_by(|a, b| a.approchee().total_cmp(&b.approchee()));
    rapports.dedup();
    rapports.retain(|rapport| *rapport != Fraction::UN);
    Ok(Unite {
        texte: somme.texte.trim_end().to_owned(),
        ecrite: ecrite.to_owned(),
        facteur: somme.facteur,
        pi: somme.pi == 1,
        decalage: somme.seul.filter(|_| somme.mots == 1).unwrap_or(Fraction::ZERO),
        dimension: somme.dimension,
        rapports,
        etiquette: somme.etiquette,
        angles: somme.angles,
    })
}

/// Une unité telle qu'elle s'affiche : `kg.m/s2` devient `kg·m/s²`.
pub fn affichee(ecrite: &str) -> String {
    let simple = ecrite.split(" or ").next().unwrap_or_default();
    lue(simple, Lecture::Compte).map_or_else(|_| simple.to_owned(), |unite| unite.texte)
}

impl Unite {
    /// Celle d'un nombre sans unité.
    pub fn aucune() -> Unite {
        Unite {
            texte: String::new(),
            ecrite: String::new(),
            facteur: Fraction::UN,
            pi: false,
            decalage: Fraction::ZERO,
            dimension: SANS,
            rapports: Vec::new(),
            etiquette: Etiquette::default(),
            angles: angles::AUCUN,
        }
    }

    /// Un pourcentage : « 100 » ou « 1200 » à côté de lui dans une formule le compte deux fois.
    pub fn est_un_pourcentage(&self) -> bool {
        self.dimension.est_aucune() && self.facteur == Fraction::new(1, 100).unwrap_or(Fraction::UN)
    }

    /// Une température lue sur un thermomètre, qui ne se multiplie pas.
    pub fn est_un_thermometre(&self) -> bool {
        !self.decalage.est_nulle()
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn u(texte: &str) -> Unite {
        lue(texte, Lecture::Compte).unwrap_or_else(|raison| panic!("{texte} : {raison:?}"))
    }
    fn f(texte: &str) -> Fraction {
        Fraction::lue(texte).unwrap()
    }

    #[test]
    fn se_lit_s_affiche_et_se_convertit() {
        for (ecrite, texte, facteur, nature) in [
            ("kN/m", "kN/m", "1000", "N/m"),
            ("kN.m", "kN·m", "1000", "J or N.m"),
            ("kN*m", "kN·m", "1000", "J or N.m"),
            ("kN·m", "kN·m", "1000", "J or N.m"),
            ("kN m", "kN·m", "1000", "J or N.m"),
            ("GPa", "GPa", "1e9", "Pa"),
            ("MPa", "MPa", "1e6", "Pa"),
            ("mPa.s", "mPa·s", "0.001", "kg/(m.s)"),
            ("cm4", "cm⁴", "1e-8", "m4"),
            ("cm^4", "cm⁴", "1e-8", "m4"),
            ("cm⁴", "cm⁴", "1e-8", "m4"),
            ("m/s2", "m/s²", "1", "m/s2"),
            ("m.s-2", "m·s⁻²", "1", "m/s2"),
            ("m s⁻²", "m·s⁻²", "1", "m/s2"),
            ("1/s", "1/s", "1", "Hz"),
            ("µm", "µm", "1e-6", "m"),
            ("um", "µm", "1e-6", "m"),
            ("nF", "nF", "1e-9", "F"),
            ("kohm", "kΩ", "1000", "ohm"),
            ("kΩ", "kΩ", "1000", "ohm"),
            ("kWh", "kWh", "3600000", "J or N.m"),
            ("L", "L", "0.001", "m3"),
            ("cl", "cL", "0.00001", "m3"),
            ("m3/h", "m³/h", "", "m3/s"),
            ("€", "€", "1", "€"),
            ("EUR/m2", "€/m²", "1", "€/m2"),
            ("k€", "k€", "1000", "€"),
            ("%", "%", "0.01", "1"),
            ("% (par an)", "% par an", "0.01", "1"),
            ("(ans)", "ans", "1", "1"),
            ("€ (HT)", "€ HT", "1", "€"),
            ("€/(planche)", "€/planche", "1", "€"),
            ("J/(mol.K)", "J/(mol·K)", "1", "m2.kg/(s2.K.mol)"),
            ("W/(m2.K)", "W/(m²·K)", "1", "kg/(s3.K)"),
            ("J/mol/K", "J/mol/K", "1", "m2.kg/(s2.K.mol)"),
            ("€/(m2)", "€/m²", "1", "€/m2"),
            ("min", "min", "60", "s"),
            ("tr/min", "tr/min", "", "Hz"),
            ("rpm", "tr/min", "", "Hz"),
            ("hPa", "hPa", "100", "Pa"),
            ("daN", "daN", "10", "N"),
            ("ha", "ha", "10000", "m2"),
            ("t", "t", "1000", "kg"),
            ("litres", "L", "0.001", "m3"),
        ] {
            let lue = u(ecrite);
            assert_eq!(lue.texte, texte, "{ecrite}");
            assert_eq!(lue.dimension.unite(), nature, "{ecrite}");
            if !facteur.is_empty() {
                assert_eq!(lue.facteur, f(facteur), "{ecrite}");
            }
        }
        assert_eq!(u("km/h").facteur, Fraction::new(5, 18).unwrap());
        assert_eq!(u("L/100km").texte, "L/100\u{202f}km");
        assert_eq!(u("L/100 km").facteur, f("1e-8"));
        assert!(u("°").pi && u("deg").facteur == Fraction::new(1, 180).unwrap());
    }

    #[test]
    fn les_rapports_disent_ce_qu_une_formule_pourrait_refaire() {
        assert!(u("kN/m").rapports.contains(&f("1000")));
        let vitesse = u("km/h").rapports;
        assert!(
            vitesse.contains(&f("1000"))
                && vitesse.contains(&f("3600"))
                && vitesse.contains(&Fraction::new(5, 18).unwrap())
        );
        assert!(u("cm4").rapports.contains(&f("1e-8")) && u("cm4").rapports.contains(&f("0.01")));
        assert!(u("L/100km").rapports.contains(&f("100")));
        assert!(u("m/s2").rapports.is_empty());
    }

    #[test]
    fn une_temperature_se_decale_seulement_quand_elle_est_seule() {
        assert_eq!(u("°C").decalage, f("273.15"));
        assert!(u("°C").est_un_thermometre());
        assert_eq!(u("W/(m2.°C)").decalage, Fraction::ZERO);
        assert_eq!(u("J/°C").decalage, Fraction::ZERO);
        // 212 °F : 100 °C.
        let fahrenheit = u("°F");
        let bouillant = f("212")
            .fois(fahrenheit.facteur)
            .unwrap()
            .plus(fahrenheit.decalage)
            .unwrap();
        assert_eq!(bouillant, f("373.15"));
    }

    #[test]
    fn le_calendrier_se_compte_ou_se_mesure() {
        assert_eq!(u("mois").dimension, Dimension::AUCUNE);
        assert_eq!(u("€/mois").texte, "€/mois");
        assert_eq!(lue("j", Lecture::Temps).unwrap().facteur, f("86400"));
        assert_eq!(lue("an", Lecture::Temps).unwrap().dimension, TEMPS);
    }

    #[test]
    fn lit_ce_que_l_on_ecrit_d_habitude() {
        for (ecrite, texte, nature) in [
            ("(kΩ)", "kΩ", u("kΩ").dimension),
            ("€ par kWh", "€/kWh", u("€/kWh").dimension),
            ("par mois", "1/mois", Dimension::AUCUNE),
            ("pots de peinture", "pots de peinture", Dimension::AUCUNE),
            ("dB", "dB", Dimension::AUCUNE),
            // Ce que l'on compte, sous la barre.
            ("€/person", "€/person", u("€").dimension),
            ("(€/person)", "€/person", u("€").dimension),
            ("kNm", "kN·m", u("kN.m").dimension),
        ] {
            let lue = u(ecrite);
            assert_eq!((lue.texte.as_str(), lue.dimension), (texte, nature), "{ecrite}");
        }
        assert_eq!(u("% par an").texte, u("%/an").texte);
        assert_eq!(u("-"), Unite::aucune());
    }

    #[test]
    fn dit_ce_qui_ne_va_pas() {
        let rate = |texte: &str| lue(texte, Lecture::Compte).unwrap_err();
        assert_eq!(
            rate("planches/m2"),
            Raison::UniteInconnue {
                mot: "planches".into(),
                proches: vec![]
            }
        );
        assert_eq!(
            rate("KN/m"),
            Raison::UniteInconnue {
                mot: "KN".into(),
                proches: vec!["kN".into(), "kn".into()]
            }
        );
        assert!(matches!(rate("kNmm"), Raison::UniteInconnue { .. }));
        assert_eq!(rate("W/m2.K"), Raison::UniteAmbigue("W/m2.K".into()));
        for texte in [
            "4", "100", "1/100", "10^3", "", "/", "m/", "m^99", "m^0", "(", "()", "m)", "0m", "m//s", "10²³",
        ] {
            assert!(lue(texte, Lecture::Compte).is_err(), "{texte}");
        }
    }
}
