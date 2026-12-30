//! Les types de llama.cpp : ce que pèse un tenseur écrit ainsi.

/// Un type : son nom (celui que le moteur écrit et relit, sans tenir compte de la casse), les valeurs d'un bloc, ses octets,
/// et les bits que la page dit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Type {
    pub nom: &'static str,
    bloc: u64,
    octets: u64,
    pub bits: u32,
    /// Celui que le moteur prend à sa place quand une ligne n'est pas un nombre entier de blocs.
    secours: Option<&'static str>,
}

const fn un(nom: &'static str, bloc: u64, octets: u64, bits: u32, secours: Option<&'static str>) -> Type {
    Type {
        nom,
        bloc,
        octets,
        bits,
        secours,
    }
}

const TYPES: [Type; 22] = [
    un("f32", 1, 4, 32, None),
    un("f16", 1, 2, 16, None),
    un("bf16", 1, 2, 16, None),
    un("q8_0", 32, 34, 8, None),
    un("q6_K", 256, 210, 6, Some("q8_0")),
    un("q5_1", 32, 24, 5, None),
    un("q5_0", 32, 22, 5, None),
    un("q5_K", 256, 176, 5, Some("q5_1")),
    un("q4_1", 32, 20, 4, None),
    un("q4_0", 32, 18, 4, None),
    un("iq4_nl", 32, 18, 4, None),
    un("q4_K", 256, 144, 4, Some("q5_0")),
    un("iq4_xs", 256, 136, 4, Some("iq4_nl")),
    un("q3_K", 256, 110, 3, Some("q4_0")),
    un("iq3_s", 256, 110, 3, Some("iq4_nl")),
    un("iq3_xxs", 256, 98, 3, Some("iq4_nl")),
    un("q2_K", 256, 84, 2, Some("q4_0")),
    un("iq2_s", 256, 82, 2, Some("iq4_nl")),
    un("iq2_xs", 256, 74, 2, Some("iq4_nl")),
    un("iq2_xxs", 256, 66, 2, Some("iq4_nl")),
    un("iq1_m", 256, 56, 1, Some("iq4_nl")),
    un("iq1_s", 256, 50, 1, Some("iq4_nl")),
];

/// Une même précision partout, de la plus fine à la plus grossière, et ce qu'elle abîme : l'écart entre un poids et ce qu'il en
/// reste, en part de sa taille. Mesuré avec la bibliothèque du moteur sur deux millions de nombres en cloche (27/12/2026) : cela
/// ne dit rien des réponses d'un modèle, seulement l'ordre et la distance entre les précisions.
pub const PARTOUT: [(&str, f64); 6] = [
    ("q8_0", 0.0054),
    ("q6_K", 0.0177),
    ("q5_K", 0.0361),
    ("q4_K", 0.0713),
    ("q3_K", 0.151),
    ("q2_K", 0.297),
];

pub fn du_nom(nom: &str) -> Option<&'static Type> {
    TYPES.iter().find(|un| un.nom.eq_ignore_ascii_case(nom))
}

/// Ce que perd un poids écrit en moyenne sur tant de bits : lu entre les deux précisions voisines de `PARTOUT`.
pub fn perte(bits: f64) -> f64 {
    let points = PARTOUT
        .iter()
        .filter_map(|(nom, perte)| Some((du_nom(nom)?.bits_par_valeur(), *perte)));
    let points: Vec<(f64, f64)> = points.collect();
    // Au-dessus de 8 bits, on approche de l'original, qui ne perd rien.
    if bits > points[0].0 {
        return points[0].1 * ((16.0 - bits) / (16.0 - points[0].0)).max(0.0);
    }
    let (haut, bas) = match points.iter().position(|(siens, _)| *siens <= bits) {
        Some(0) => return points[0].1,
        Some(rang) => (points[rang - 1], points[rang]),
        None => return points.last().map_or(1.0, |(_, perte)| *perte),
    };
    // (Un bit de moins abîme à peu près deux fois plus, où que l'on soit : droite une fois en logarithmes.)
    let part = (haut.0 - bits) / (haut.0 - bas.0);
    haut.1 * (bas.1 / haut.1).powf(part)
}

impl Type {
    /// Celui d'un original : rien ne l'arrondit, ou si peu que ce qu'on en tire n'y perd presque rien de plus. Le bruit des 8 bits est cent
    /// trente fois sous celui de 4 bits, mille six cents fois sous celui de 2 (au milieu de 616 matrices de Qwen 4, mesuré le 29/12/2026).
    pub fn d_un_original(&self) -> bool {
        self.bits >= 8
    }

    /// Les bits d'une valeur, ce que le bloc garde pour lui compris.
    pub fn bits_par_valeur(&self) -> f64 {
        self.octets as f64 * 8.0 / self.bloc as f64
    }

    /// Les octets d'un tenseur de `valeurs` valeurs, en lignes de `ligne` ; rien si une ligne n'y entre pas.
    pub fn octets(&self, valeurs: u64, ligne: u64) -> Option<u64> {
        (ligne > 0 && ligne.is_multiple_of(self.bloc)).then(|| valeurs / self.bloc * self.octets)
    }

    /// Lui, ou celui que le moteur prend à sa place pour des lignes de `ligne` valeurs ; rien : le tenseur reste tel quel.
    pub fn pour(&'static self, ligne: u64) -> Option<&'static Type> {
        let tient = |un: &Type| ligne > 0 && ligne.is_multiple_of(un.bloc);
        if tient(self) {
            return Some(self);
        }
        self.secours.and_then(du_nom).filter(|secours| tient(secours))
    }

    pub fn arrondit(&self) -> bool {
        self.bits < 16
    }
}
