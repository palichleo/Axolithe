//! Les couches d'un modèle, trouvées par la forme de son fichier, sans liste de noms : ce qui revient, avec le même nom au
//! numéro près et la même forme, dans trois couches au moins (la règle de `fichiers::convertis`). La page en dessine une
//! colonne par couche, et dit lesquelles restent sur la carte.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::Serialize;

use crate::fichiers::Converti;

/// Une couche de moins ne se dessine pas : un modèle en a trois au moins.
const COUCHES: usize = 3;
/// Une matrice plus petite d'un côté n'est pas une partie à elle seule.
const PETITE: u64 = 256;

/// Une partie, présente dans chaque couche.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Partie {
    /// Le nom que le fichier lui donne (« attn.wq »).
    pub name: String,
    /// Ses bits une fois convertie.
    pub bits: u32,
}

/// Ce qui n'est dans aucune couche : l'entrée, la sortie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Reste {
    pub bytes: u64,
    pub converted: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Couches {
    pub count: usize,
    pub parts: Vec<Partie>,
    /// Les octets de chaque partie dans l'original, couche par couche (0 : cette couche ne l'a pas).
    pub cells: Vec<Vec<u64>>,
    /// Les bits de chaque couche une fois convertie, en moyenne de ses parties.
    pub bits: Vec<f64>,
    /// Les octets que la conversion a écrits quand chaque couche l'est en entier.
    pub written: Vec<u64>,
    pub rest: Reste,
    /// L'ordre où le moteur garde les couches sur la carte (`runner/models/pool.py`, `spread`) : réparties, le reste du
    /// modèle avant elles.
    pub order: Vec<usize>,
    /// Le poids entier de chaque couche une fois convertie, ses petites parties comprises.
    #[serde(skip)]
    pub converties: Vec<u64>,
}

/// « blocks.12.attn.wq.weight » : ce qui la précède, son numéro, ce qui la suit.
fn numerotee(nom: &str) -> Option<(&str, usize, &str)> {
    let (mut debut, mut reste) = (0, nom);
    loop {
        let point = reste.find('.')?;
        let suite = &reste[point + 1..];
        let chiffres = suite.find('.')?;
        if let (true, Ok(numero)) = (debut + point > 0, suite[..chiffres].parse()) {
            return Some((&nom[..debut + point], numero, &suite[chiffres + 1..]));
        }
        debut += point + 1;
        reste = suite;
    }
}

/// La place de chaque couche lue à l'envers en binaire (0, 32, 16, 8…) : quel qu'en soit le nombre gardé, elles sont
/// espacées.
fn reparties(couches: usize) -> Vec<usize> {
    let chiffres = (usize::BITS - couches.saturating_sub(1).leading_zeros()).max(1);
    let mut ordre: Vec<usize> = (0..couches).collect();
    ordre.sort_by_key(|place| place.reverse_bits() >> (usize::BITS - chiffres));
    ordre
}

/// Une partie d'une suite de blocs : le début de son nom, sa fin, sa forme.
type Sorte<'a> = (&'a str, &'a str, &'a [u64]);

impl Couches {
    /// Les couches de la plus lourde suite de blocs du fichier ; rien quand il n'en a pas.
    pub fn trouver(tenseurs: &[Converti]) -> Option<Couches> {
        // Pour chacune, les couches qui l'ont et ses octets.
        let mut parties: HashMap<Sorte<'_>, (BTreeSet<usize>, u64)> = HashMap::new();
        for un in tenseurs {
            let grande = un.forme.len() == 2 && un.forme.iter().all(|cote| *cote >= PETITE);
            if let Some((blocs, numero, partie)) = numerotee(&un.nom).filter(|_| grande)
                && let Some(partie) = partie.strip_suffix(".weight")
            {
                let vue = parties.entry((blocs, partie, &un.forme)).or_default();
                vue.0.insert(numero);
                vue.1 += un.avant;
            }
        }
        parties.retain(|_, (couches, _)| couches.len() >= COUCHES);
        let mut poids: BTreeMap<&str, u64> = BTreeMap::new();
        for ((blocs, ..), (_, octets)) in &parties {
            *poids.entry(blocs).or_default() += octets;
        }
        let blocs = poids.into_iter().max_by_key(|(_, octets)| *octets)?.0;
        let noms: BTreeSet<&str> = parties
            .keys()
            .filter(|(siens, ..)| *siens == blocs)
            .map(|(_, partie, _)| *partie)
            .collect();
        let noms: Vec<&str> = noms.into_iter().collect();
        let dedans = || {
            let mut ecrits = 0;
            tenseurs.iter().filter_map(move |un| {
                ecrits += un.apres;
                let (siens, numero, partie) = numerotee(&un.nom)?;
                (siens == blocs).then_some((numero, partie, un, ecrits))
            })
        };
        let count = dedans().map(|(numero, ..)| numero + 1).max()?;
        // Un numéro sans suite ferait une grille immense : ce n'est pas une suite de couches.
        if count > tenseurs.len() {
            return None;
        }
        let mut cells = vec![vec![0; noms.len()]; count];
        let (mut converties, mut written) = (vec![0; count], vec![0; count]);
        let mut parts: Vec<Partie> = noms
            .iter()
            .map(|nom| Partie {
                name: (*nom).to_string(),
                bits: 16,
            })
            .collect();
        let (mut avant, mut apres) = (0, 0);
        for (numero, partie, un, ecrits) in dedans() {
            avant += un.avant;
            apres += un.apres;
            converties[numero] += un.apres;
            written[numero] = ecrits;
            let rang = partie
                .strip_suffix(".weight")
                .and_then(|partie| noms.iter().position(|nom| *nom == partie));
            if let Some(rang) = rang {
                cells[numero][rang] = un.avant;
                parts[rang].bits = bits_de(un);
            }
        }
        let moyenne = |cases: &Vec<u64>| {
            let pese: u64 = cases.iter().sum();
            let bits = cases
                .iter()
                .zip(&parts)
                .map(|(octets, partie)| *octets as f64 * f64::from(partie.bits));
            match pese {
                0 => 16.0,
                _ => (10.0 * bits.sum::<f64>() / pese as f64).round() / 10.0,
            }
        };
        let bits = cells.iter().map(moyenne).collect();
        let total = |octets: fn(&Converti) -> u64| tenseurs.iter().map(octets).sum::<u64>();
        Some(Couches {
            count,
            parts,
            cells,
            bits,
            written,
            rest: Reste {
                bytes: total(|un| un.avant) - avant,
                converted: total(|un| un.apres) - apres,
            },
            order: reparties(count),
            converties,
        })
    }

    /// Combien de couches, dans leur ordre, tiennent dans `place` octets avec le reste du modèle.
    pub fn sur_la_carte(&self, place: u64) -> usize {
        let mut pris = self.rest.converted;
        self.order
            .iter()
            .take_while(|couche| {
                pris = pris.saturating_add(self.converties[**couche]);
                pris <= place
            })
            .count()
    }
}

/// Les bits d'un tenseur converti : 8 pour ceux que la conversion réécrit, 32 pour ce qui l'était déjà, 16 sinon.
fn bits_de(un: &Converti) -> u32 {
    let valeurs = un
        .forme
        .iter()
        .fold(1u64, |total, taille| total.saturating_mul(*taille));
    match un.en_entiers {
        true => 8,
        false if un.apres >= valeurs.saturating_mul(4) => 32,
        false => 16,
    }
}
