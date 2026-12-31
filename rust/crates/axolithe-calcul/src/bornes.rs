//! Ce qu'une feuille peut demander au plus. Des opérations comptées, jamais du temps : le refus est le même sur toute machine.

use crate::fautes::Raison;

/// Les lignes d'un tableau.
pub const LIGNES_DE_TABLE_MAX: usize = 1200;
/// Les termes d'une somme.
pub const TERMES_MAX: i64 = 100_000;
/// Les opérations d'un calcul entier.
pub const OPERATIONS_MAX: u64 = 3_000_000;
/// Les points d'une courbe.
pub const POINTS_MAX: usize = 241;

/// La place, à partir de 0, de la ligne numérotée `rang` dans un tableau dont la première porte `de`.
pub fn place(table: &str, rang: i64, (de, lignes): (i64, usize)) -> Result<usize, Raison> {
    let place = rang.checked_sub(de).and_then(|place| usize::try_from(place).ok());
    place.filter(|place| *place < lignes).ok_or_else(|| Raison::RangAbsent {
        table: table.to_owned(),
        rang,
        de,
        a: de.saturating_add(i64::try_from(lignes).unwrap_or(i64::MAX)) - 1,
    })
}
