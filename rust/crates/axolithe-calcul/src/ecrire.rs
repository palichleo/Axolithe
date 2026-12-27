//! Un nombre écrit pour vous (« 1 264,64 ») ou pour le modèle (`1264.64`). La page ne met jamais un nombre en forme : elle
//! montre ces textes.

use crate::fraction::Fraction;
use crate::nombre::Nombre;
use crate::unites::Unite;

/// Un nombre exact se montre en entier jusqu'à tant de chiffres.
const CHIFFRES_ENTIERS: usize = 9;
/// Au moins tant de chiffres utiles : « 14,4 », « 0,283 ».
const CHIFFRES_UTILES: i32 = 3;
/// Au-delà, ou en deçà, une puissance de dix.
const GRAND: f64 = 1e15;
const PETIT: f64 = 1e-6;
/// Entre les milliers, et entre un nombre et son unité : des blancs où la ligne ne se coupe pas.
const MILLIERS: char = '\u{202f}';
const INSECABLE: char = '\u{a0}';

/// `chiffres` (`-1264.64`) avec une virgule et des milliers.
pub fn en_francais(chiffres: &str) -> String {
    let (signe, nu) = chiffres.strip_prefix('-').map_or(("", chiffres), |nu| ("−", nu));
    let (entiers, decimales) = nu.split_once('.').unwrap_or((nu, ""));
    let mut dit = String::from(signe);
    for (rang, chiffre) in entiers.chars().enumerate() {
        // (« 8356 » s'écrit « 8 356 », comme les plus grands.)
        if rang > 0 && (entiers.len() - rang) % 3 == 0 {
            dit.push(MILLIERS);
        }
        dit.push(chiffre);
    }
    if !decimales.is_empty() {
        dit.push(',');
        dit.push_str(decimales);
    }
    dit
}

/// Une donnée, avec tous ses chiffres.
pub fn donnee(valeur: Nombre) -> String {
    match valeur.exact() {
        Some(exact) => en_francais(&fixe(
            valeur,
            exact.decimales().and_then(|n| i32::try_from(n).ok()).unwrap_or(12),
        )),
        None => en_puissance(&format!("{:e}", valeur.valeur())),
    }
}

/// `6.62607015e-34` : « 6,62607015 × 10⁻³⁴ ».
fn en_puissance(dit: &str) -> String {
    let (mantisse, rang) = dit.split_once('e').unwrap_or((dit, "0"));
    format!("{} × 10{}", en_francais(sans_zeros(mantisse)), en_l_air(rang))
}

/// Pour le modèle : jusqu'à six chiffres utiles, sans rien entre les milliers.
pub fn au_modele(valeur: f64) -> String {
    if valeur == 0.0 {
        return "0".into();
    }
    let rang = rang_de(valeur);
    if !(-5..15).contains(&rang) {
        return format!("{valeur:.3e}");
    }
    sans_zeros(&format!("{valeur:.*}", usize::try_from((5 - rang).max(0)).unwrap_or(0))).to_owned()
}

/// Le rang de son premier chiffre : 0 pour 5, 2 pour 200, -1 pour 0,3.
fn rang_de(valeur: f64) -> i32 {
    // (Par son écriture : un logarithme se trompe d'un rang près de 1000.)
    let dit = format!("{valeur:e}");
    dit.split_once('e').and_then(|(_, rang)| rang.parse().ok()).unwrap_or(0)
}

fn sans_zeros(dit: &str) -> &str {
    if dit.contains('.') {
        dit.trim_end_matches('0').trim_end_matches('.')
    } else {
        dit
    }
}

/// À `decimales` chiffres après la virgule, zéros compris.
fn fixe(nombre: Nombre, decimales: i32) -> String {
    let taille = usize::try_from(decimales.max(0)).unwrap_or(0);
    let exact = nombre.exact().and_then(|exact| exact.arrondie(decimales));
    let Some(exact) = exact else {
        let dit = format!("{:.taille$}", nombre.valeur());
        // « -0.00 » est un zéro.
        return if dit.bytes().any(|c| matches!(c, b'1'..=b'9')) {
            dit
        } else {
            dit.trim_start_matches('-').to_owned()
        };
    };
    let echelle = Fraction::entier(10).puissance(decimales.max(0)).unwrap_or(Fraction::UN);
    let Some(monte) = exact.fois(echelle).map(Fraction::haut) else {
        return format!("{:.taille$}", nombre.valeur());
    };
    let mut chiffres = format!("{:0>1$}", monte.unsigned_abs(), taille + 1);
    if taille > 0 {
        chiffres.insert(chiffres.len() - taille, '.');
    }
    if monte < 0 { format!("-{chiffres}") } else { chiffres }
}

/// Combien de chiffres après la virgule montrer d'un résultat.
pub fn decimales(nombre: Nombre, unite: &Unite) -> i32 {
    if unite.dimension.est_de_l_argent() && unite.facteur == Fraction::UN {
        return if nombre.en_entier().is_some() { 0 } else { 2 };
    }
    // Un nombre sans unité, exact et court : tous ses chiffres.
    if unite.texte.is_empty()
        && let Some(exact) = nombre.exact()
        && let Some(siennes) = exact.decimales().and_then(|n| usize::try_from(n).ok())
        && (exact.plancher().unsigned_abs().to_string().len() + siennes) <= CHIFFRES_ENTIERS
    {
        return i32::try_from(siennes).unwrap_or(0);
    }
    if nombre.valeur() == 0.0 {
        return 0;
    }
    let mut voulues = (CHIFFRES_UTILES - 1 - rang_de(nombre.valeur())).clamp(0, 12);
    // Sans unité, « 5,996 » ne se dit pas « 6 », ni une probabilité de 0,9999 « 1 » : assez de chiffres pour le voir.
    if unite.dimension.est_aucune() && nombre.valeur().abs() < 10.0 && nombre.en_entier().is_none() {
        while voulues < 6 && !sans_zeros(&fixe(nombre, voulues)).contains('.') {
            voulues += 1;
        }
    }
    voulues
}

/// Un résultat, dans son unité : ses chiffres pour vous et pour le modèle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texte {
    pub texte: String,
    pub modele: String,
}

/// `nombre`, déjà dans son unité, à tant de `decimales` ; `zeros` : gardés, pour qu'une colonne s'aligne.
pub fn a_decimales(nombre: Nombre, decimales: i32, zeros: bool) -> Texte {
    let valeur = nombre.valeur();
    // (Une colonne et des centimes gardent leurs chiffres : « 0,00 ».)
    if valeur.abs() >= GRAND || valeur != 0.0 && valeur.abs() < PETIT && !zeros {
        let modele = format!("{valeur:.2e}");
        return Texte {
            texte: en_puissance(&modele),
            modele,
        };
    }
    let dit = fixe(nombre, decimales);
    let dit = if zeros { dit.as_str() } else { sans_zeros(&dit) };
    Texte {
        texte: en_francais(dit),
        modele: dit.to_owned(),
    }
}

pub fn resultat(nombre: Nombre, unite: &Unite) -> Texte {
    // Des centimes gardent leurs deux chiffres : « 12,50 € ».
    a_decimales(nombre, decimales(nombre, unite), unite.dimension.est_de_l_argent())
}

fn en_l_air(rang: &str) -> String {
    let haut = |c: char| match c {
        '-' => '⁻',
        _ => ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'][c.to_digit(10).map_or(0, |n| n as usize)],
    };
    rang.chars().map(haut).collect()
}

/// « 1 an », « 20 ans ».
pub fn accordee(unite: &str, valeur: f64) -> String {
    let un_mot = matches!(unite, "an" | "jour" | "semaine");
    format!("{unite}{}", if un_mot && valeur.abs() >= 2.0 { "s" } else { "" })
}

/// Un nombre et son unité, que la ligne ne sépare pas : « 14,4 mm », « 3,4 % ».
pub fn avec_unite(texte: &str, unite: &str) -> String {
    if unite.is_empty() {
        texte.to_owned()
    } else if unite == "°" {
        format!("{texte}{unite}")
    } else {
        format!("{texte}{INSECABLE}{unite}")
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::unites::{Lecture, lue};

    fn n(texte: &str) -> Nombre {
        let (signe, nu) = texte.strip_prefix('-').map_or((false, texte), |nu| (true, nu));
        let nombre = Nombre::from(Fraction::lue(nu).unwrap());
        if signe { nombre.oppose() } else { nombre }
    }
    fn dit(nombre: Nombre, unite: &str) -> String {
        let unite = if unite.is_empty() {
            Unite::aucune()
        } else {
            lue(unite, Lecture::Compte).unwrap()
        };
        resultat(nombre, &unite).texte.replace(MILLIERS, " ")
    }

    #[test]
    fn un_resultat_garde_trois_chiffres_utiles_et_toute_sa_partie_entiere() {
        for (nombre, unite, voulu) in [
            ("67.5", "kN.m", "67,5"),
            ("54", "kN.m", "54"),
            ("14.425049", "mm", "14,4"),
            ("20", "mm", "20"),
            ("0.28333", "%", "0,283"),
            ("1539.2", "Hz", "1 539"),
            ("74700.6", "m", "74 701"),
            ("999.96", "m", "1 000"),
            ("9.996", "m", "10"),
            ("0.0190123", "m", "0,019"),
            ("1264.64", "€", "1 264,64"),
            ("12.5", "€", "12,50"),
            ("1200", "€", "1 200"),
            ("0.004", "€", "0,00"),
            ("5.99609", "", "5,99609"),
            ("5.99609375", "", "5,99609375"),
            ("-3.14159265358", "", "−3,14"),
            ("0", "m", "0"),
        ] {
            assert_eq!(dit(n(nombre), unite), voulu, "{nombre} {unite}");
        }
        assert_eq!(dit(Nombre::ordinaire(5.996_09).unwrap(), ""), "5,996");
        assert_eq!(dit(Nombre::ordinaire(0.999_93).unwrap(), "%"), "0,9999");
        assert_eq!(dit(Nombre::ordinaire(-1e-13).unwrap(), "€"), "0");
        assert_eq!(dit(Nombre::ordinaire(1.234e-9).unwrap(), "m"), "1,23 × 10⁻⁹");
        assert_eq!(dit(Nombre::ordinaire(6.02e23).unwrap(), ""), "6,02 × 10²³");
    }

    #[test]
    fn une_donnee_garde_tous_ses_chiffres() {
        assert_eq!(donnee(n("8356")), "8\u{202f}356");
        assert_eq!(donnee(n("1234567.891")), "1\u{202f}234\u{202f}567,891");
        assert_eq!(donnee(n("0.05")), "0,05");
        assert_eq!(donnee(n("-3.4")), "−3,4");
        assert_eq!(donnee(Nombre::lu("6.62607015e-34").unwrap()), "6,62607015 × 10⁻³⁴");
    }

    #[test]
    fn le_modele_lit_des_nombres_sans_blanc_ni_virgule() {
        for (valeur, voulu) in [
            (11.54004, "11.54"),
            (1264.64, "1264.64"),
            (54.0, "54"),
            (0.000_123_456_7, "0.000123457"),
            (1e-8, "1.000e-8"),
            (0.0, "0"),
            (1000.0, "1000"),
            (220_000.0, "220000"),
        ] {
            assert_eq!(au_modele(valeur), voulu);
        }
    }
}
