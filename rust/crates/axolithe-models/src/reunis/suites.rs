//! Des morceaux sans index ni numéro : ils sont du même modèle quand leurs couches se suivent. La même partie (même nom au numéro
//! près, même forme) est dans chacun, pour d'autres couches, et à eux tous elles vont de la première à la dernière sans trou. Deux
//! modèles posés dans le même dossier n'y sont jamais pris l'un pour l'autre : leurs parties n'ont pas les mêmes noms, ou ce sont
//! les mêmes couches.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::SystemTime;

use crate::fichiers::{self, tailles};

/// « blocks.12.attn.wq.weight » : ce qui la précède, son numéro, ce qui la suit.
pub(crate) fn numerotee(nom: &str) -> Option<(&str, usize, &str)> {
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

/// Une partie : ce qui précède son numéro, ce qui le suit, sa forme.
type Partie = (String, String, Vec<u64>);

/// Ce qu'un fichier tient, pour le comparer aux autres.
#[derive(Debug, Default)]
struct Tenu {
    noms: HashSet<String>,
    parties: BTreeMap<Partie, BTreeSet<usize>>,
    /// Chaque forme de ce qui n'est dans aucune couche.
    hors: Vec<Vec<u64>>,
}

impl Tenu {
    fn lire(chemin: &Path) -> Option<Tenu> {
        let mut tenu = Tenu::default();
        for (nom, tenseur) in fichiers::entete(chemin).ok()?.tenseurs {
            let forme = tailles(&tenseur);
            match numerotee(&nom) {
                Some((blocs, numero, partie)) => {
                    let cle = (blocs.to_string(), partie.to_string(), forme);
                    tenu.parties.entry(cle).or_default().insert(numero);
                }
                None => tenu.hors.push(forme),
            }
            tenu.noms.insert(nom);
        }
        Some(tenu)
    }

    /// Une partie que les deux ont, chacun pour ses couches, et rien en double.
    fn se_suit(&self, autre: &Tenu) -> bool {
        let suite = |(partie, siennes): (&Partie, &BTreeSet<usize>)| {
            autre
                .parties
                .get(partie)
                .is_some_and(|les_leurs| siennes.is_disjoint(les_leurs))
        };
        self.parties.iter().any(suite) && self.noms.is_disjoint(&autre.noms)
    }

    /// Des couches sans trou depuis la première, pour chaque suite.
    fn entier<'a>(tenus: impl Iterator<Item = &'a Tenu>) -> bool {
        let mut suites: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
        for ((blocs, ..), numeros) in tenus.flat_map(|tenu| &tenu.parties) {
            suites.entry(blocs).or_default().extend(numeros);
        }
        suites
            .values()
            .all(|numeros| numeros.last().is_some_and(|dernier| dernier + 1 == numeros.len()))
    }

    /// Le côté qui revient le plus dans ses couches : la largeur du modèle.
    fn largeur<'a>(tenus: impl Iterator<Item = &'a Tenu>) -> Option<u64> {
        let mut cotes: HashMap<u64, usize> = HashMap::new();
        for ((.., forme), numeros) in tenus.flat_map(|tenu| &tenu.parties) {
            for cote in forme {
                *cotes.entry(*cote).or_default() += numeros.len();
            }
        }
        cotes
            .into_iter()
            .max_by_key(|(cote, fois)| (*fois, *cote))
            .map(|(cote, _)| cote)
    }
}

type Marque = (u64, Option<SystemTime>);
type Lus = HashMap<PathBuf, (Marque, Arc<Tenu>)>;

/// Les fichiers déjà lus : la liste du Lab demande chacun de ses voisins pour chacun d'eux.
static LUS: LazyLock<Mutex<Lus>> = LazyLock::new(Mutex::default);

fn tenu(chemin: PathBuf) -> Option<Arc<Tenu>> {
    let infos = fs::metadata(&chemin).ok()?;
    let marque = (infos.len(), infos.modified().ok());
    let lus = || LUS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((sienne, tenu)) = lus().get(&chemin)
        && *sienne == marque
    {
        return Some(tenu.clone());
    }
    let tenu = Arc::new(Tenu::lire(&chemin)?);
    let mut lus = lus();
    // Assez pour tous les dossiers d'un ordinateur ; au-delà, on repart de rien plutôt que de tout garder.
    if lus.len() >= 1_000 {
        lus.clear();
    }
    lus.insert(chemin, (marque, tenu.clone()));
    Some(tenu)
}

/// Les fichiers `noms` de `dossier`, réunis par modèle.
pub(super) fn ensemble(dossier: &Path, noms: Vec<String>) -> Vec<Vec<String>> {
    if noms.len() < 2 {
        return noms.into_iter().map(|nom| vec![nom]).collect();
    }
    let tenus: Vec<Option<Arc<Tenu>>> = noms.iter().map(|nom| tenu(dossier.join(nom))).collect();
    let mut lots: Vec<Vec<usize>> = (0..noms.len()).map(|rang| vec![rang]).collect();
    let de = |lot: &[usize]| {
        lot.iter()
            .filter_map(|rang| tenus[*rang].as_deref())
            .collect::<Vec<_>>()
    };
    let vont = |lot: &[usize], autre: &[usize]| {
        let (siens, les_leurs) = (de(lot), de(autre));
        let distincts = siens
            .iter()
            .all(|un| les_leurs.iter().all(|autre| un.noms.is_disjoint(&autre.noms)));
        distincts && siens.iter().any(|un| les_leurs.iter().any(|autre| un.se_suit(autre)))
    };
    let mut rang = 0;
    while rang < lots.len() {
        match (rang + 1..lots.len()).find(|autre| vont(&lots[rang], &lots[*autre])) {
            Some(autre) => {
                let siens = lots.remove(autre);
                lots[rang].extend(siens);
            }
            None => rang += 1,
        }
    }
    // À eux tous, il manque une couche : rien ne dit qu'ils vont ensemble.
    let mut finis: Vec<Vec<usize>> = Vec::new();
    for lot in lots {
        if lot.len() > 1 && !Tenu::entier(de(&lot).into_iter()) {
            finis.extend(lot.into_iter().map(|rang| vec![rang]));
        } else {
            finis.push(lot);
        }
    }
    // Un modèle coupé ainsi a aussi son entrée et sa sortie à part : des fichiers sans aucune couche, à sa largeur.
    let coupes: Vec<usize> = (0..finis.len()).filter(|lot| finis[*lot].len() > 1).collect();
    if let [coupe] = coupes[..]
        && let Some(largeur) = Tenu::largeur(de(&finis[coupe]).into_iter())
    {
        let (mut avec, mut autres) = (std::mem::take(&mut finis[coupe]), Vec::new());
        finis.remove(coupe);
        for lot in finis {
            let sien = de(&lot).iter().any(|tenu| {
                let a_sa_largeur = tenu.hors.iter().all(|forme| forme.contains(&largeur));
                tenu.parties.is_empty() && !tenu.hors.is_empty() && a_sa_largeur
            });
            let distinct = de(&avec)
                .iter()
                .all(|un| de(&lot).iter().all(|autre| un.noms.is_disjoint(&autre.noms)));
            if sien && distinct {
                avec.extend(lot)
            } else {
                autres.push(lot)
            }
        }
        finis = autres;
        finis.push(avec);
    }
    let nommer = |mut lot: Vec<usize>| {
        lot.sort_unstable();
        lot.into_iter().map(|rang| noms[rang].clone()).collect()
    };
    finis.into_iter().map(nommer).collect()
}
