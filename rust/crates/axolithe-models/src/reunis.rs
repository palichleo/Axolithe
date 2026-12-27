//! Un modèle est un ou plusieurs fichiers dont on réunit les en-têtes. Un dépôt officiel en a des dizaines : ses poids en morceaux,
//! un index, sa description, son vocabulaire. N'importe lequel de ses morceaux (`de`), ou son dossier (`dans`), donne ici le modèle
//! entier, qu'il parle, dessine ou filme : aucun nom de modèle, d'architecture ni de fournisseur n'y est écrit.
//!
//! - Ses fichiers : ceux que son index nomme, sinon ceux d'une même série (« 00003-of-00033 »), sinon ceux dont les couches se
//!   suivent sans se répéter (`suites`).
//! - Deux copies d'un même modèle n'en font qu'un, la plus complète (`copies`).
//! - Son nom ne dépend que de lui (`nom`) : un voisin qui arrive ou qui part n'y change rien, ses versions se retrouvent toujours.
//!
//! Seuls les en-têtes sont lus, et quelques valeurs pour comparer deux copies.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

use axolithe_core::{Code, Probleme};
use regex::Regex;
use serde_json::{Map, Value};

use crate::bibliotheque::de_tout_le_monde;
use crate::fichiers::{self, Refus, decrire_tous, tailles};
use crate::rangement;
use crate::registre::ordre_naturel;

mod copies;
mod suites;

pub(crate) use suites::numerotee;

/// Un dépôt range ses modèles un ou deux dossiers plus bas ; au-delà, c'est un disque qu'on a montré.
const PROFONDEUR: usize = 4;
const DOSSIERS: usize = 2_000;

/// Un poids, et dans lequel des fichiers de son modèle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Poids {
    pub nom: String,
    pub genre: String,
    pub forme: Vec<u64>,
    pub piece: usize,
    pub debut: u64,
    pub octets: u64,
}

/// Ce qui empêche de lire un modèle en entier. Un fichier est dit par son nom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Defaut {
    /// Ces morceaux ne sont pas là.
    Absents(Vec<String>),
    /// Il n'a pas la taille que son en-tête dit : un téléchargement arrêté.
    Taille(String),
    Illisible(String),
    /// Deux fichiers tiennent le même poids.
    Double {
        poids: String,
        fichiers: [String; 2],
    },
    /// L'index annonce ce poids dans ce fichier, et il n'y est pas.
    PoidsAbsent {
        poids: String,
        fichier: String,
    },
}

impl Defaut {
    pub fn probleme(&self) -> Probleme {
        match self {
            Defaut::Absents(noms) => match noms.as_slice() {
                [seul] => Probleme::new(Code::ModeleMorceauAbsent).avec("fichier", seul),
                plusieurs => Probleme::new(Code::ModeleMorceauxAbsents)
                    .avec("nombre", plusieurs.len())
                    .avec("fichier", plusieurs.first().map_or("", String::as_str)),
            },
            Defaut::Taille(fichier) => Probleme::new(Code::ModeleMorceauCoupe).avec("fichier", fichier),
            Defaut::Illisible(fichier) => Probleme::new(Code::ModeleMorceauIllisible).avec("fichier", fichier),
            Defaut::Double {
                poids,
                fichiers: [un, autre],
            } => Probleme::new(Code::ModelePoidsDouble)
                .avec("poids", poids)
                .avec("un", un)
                .avec("autre", autre),
            Defaut::PoidsAbsent { poids, fichier } => Probleme::new(Code::ModelePoidsAbsent)
                .avec("poids", poids)
                .avec("fichier", fichier),
        }
    }
}

/// Un modèle entier.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Modele {
    /// Celui de son dossier quand il est en plusieurs morceaux, sinon celui de son fichier.
    pub nom: String,
    /// Le premier d'abord. Ceux qui manquent n'y sont pas : `defaut` les nomme.
    pub fichiers: Vec<PathBuf>,
    pub octets: u64,
    /// Ceux de tous ses fichiers ; vide pour un GGUF, que `gguf` lit.
    pub poids: Vec<Poids>,
    /// Le premier trouvé.
    pub defaut: Option<Defaut>,
    /// Un index annonçait ses morceaux.
    index: bool,
}

impl Modele {
    pub fn premier(&self) -> &Path {
        self.fichiers.first().map_or(Path::new(""), PathBuf::as_path)
    }

    /// Ce qu'il est, comme s'il tenait dans un seul fichier (`fichiers::decrire`).
    pub fn decrire(&self, formes: bool) -> Result<Value, Refus> {
        decrire_tous(&self.fichiers, formes)
    }

    fn valeurs(&self) -> u64 {
        let comptes = self.poids.iter().map(|un| un.forme.iter().product::<u64>());
        comptes.fold(0, u64::saturating_add)
    }
}

/// Des fichiers qui vont ensemble, par leur chemin depuis leur dossier.
#[derive(Debug, Default)]
struct Groupe {
    noms: Vec<String>,
    absents: Vec<String>,
    /// Le fichier de chaque poids, d'après l'index, et le nom de cet index.
    annonces: BTreeMap<String, String>,
    index: String,
}

fn nom_de(chemin: &Path) -> String {
    chemin.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn a_des_poids(nom: &str) -> bool {
    let nom = nom.to_ascii_lowercase();
    nom.ends_with(".safetensors") || nom.ends_with(".gguf")
}

fn en_blocs(nom: &str) -> bool {
    nom.to_ascii_lowercase().ends_with(".gguf")
}

/// Les fichiers d'un dossier, dans l'ordre naturel de leurs noms.
fn fichiers_de(dossier: &Path) -> Vec<String> {
    let entrees = fs::read_dir(dossier).into_iter().flatten().flatten();
    let mut noms: Vec<String> = entrees
        .filter(|entree| entree.path().is_file())
        .map(|entree| entree.file_name().to_string_lossy().into_owned())
        .collect();
    noms.sort_by(|un, autre| ordre_naturel(un, autre));
    noms
}

/// La table d'un index : le fichier de chaque poids, dans le dossier de l'index ou plus bas, jamais ailleurs.
fn index(chemin: &Path) -> Option<BTreeMap<String, String>> {
    let lu: Value = serde_json::from_slice(&fs::read(chemin).ok()?).ok()?;
    let table = lu.get("weight_map")?.as_object()?;
    let dedans = |nom: &str| {
        Path::new(nom)
            .components()
            .all(|un| matches!(un, Component::Normal(_) | Component::CurDir))
    };
    let siens = table.iter().filter_map(|(poids, fichier)| {
        let fichier = fichier.as_str()?;
        (a_des_poids(fichier) && dedans(fichier)).then(|| (poids.clone(), fichier.to_string()))
    });
    let siens: BTreeMap<String, String> = siens.collect();
    (!siens.is_empty()).then_some(siens)
}

static SERIE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i)^(.*?)(\d+)([-_]of[-_])(\d+)(.*)$").ok());

/// « modele-00003-of-00033.safetensors » : sa série (tout sauf son rang), et son rang.
fn serie(nom: &str) -> Option<((String, String), usize)> {
    let vu = SERIE.as_ref()?.captures(nom)?;
    let rang = vu[2].parse().ok()?;
    Some(((vu[1].to_string(), format!("{}{}{}", &vu[3], &vu[4], &vu[5])), rang))
}

/// Ce fichier est-il un morceau numéroté ?
pub(crate) fn numerote(chemin: &Path) -> bool {
    serie(&nom_de(chemin)).is_some()
}

/// Les noms d'une série entière, comptés de un, ou de zéro quand elle a un morceau zéro.
fn serie_entiere(cle: &(String, String), siens: &BTreeMap<usize, String>) -> Vec<String> {
    let nombre = SERIE.as_ref().and_then(|modele| {
        let vu = modele.captures(siens.values().next()?)?;
        Some((vu[4].parse::<usize>().ok()?, vu[2].len()))
    });
    let Some((nombre, large)) = nombre.filter(|(nombre, _)| (1..=9_999).contains(nombre)) else {
        return siens.values().cloned().collect();
    };
    let debut = usize::from(!siens.contains_key(&0));
    let voulus = (debut..debut + nombre).chain(siens.keys().copied());
    let rangs: BTreeSet<usize> = voulus.collect();
    rangs
        .into_iter()
        .map(|rang| match siens.get(&rang) {
            Some(nom) => nom.clone(),
            None => format!("{}{rang:0large$}{}", cle.0, cle.1),
        })
        .collect()
}

/// Les modèles de `dossier`, sans descendre plus bas : leurs fichiers seulement. `voulu` : s'arrêter à celui de ce fichier, pour ne
/// comparer les autres que s'il le faut.
fn groupes(dossier: &Path, voulu: Option<&str>) -> Vec<Groupe> {
    let noms = fichiers_de(dossier);
    let mut pris: BTreeSet<String> = BTreeSet::new();
    let mut groupes: Vec<Groupe> = Vec::new();
    let est_la = |nom: &String| dossier.join(nom).is_file();
    let index_de = |nom: &String| nom.contains(".index") && nom.ends_with(".json");
    let lus = noms.iter().filter(|nom| index_de(nom));
    for (nom_de_l_index, annonces) in lus.filter_map(|nom| Some((nom, index(&dossier.join(nom))?))) {
        let siens: BTreeSet<&String> = annonces.values().collect();
        let mut siens: Vec<String> = siens.into_iter().cloned().collect();
        siens.sort_by(|un, autre| ordre_naturel(un, autre));
        let (la, absents): (Vec<String>, Vec<String>) = siens.into_iter().partition(est_la);
        // Un index dont rien n'est là est celui d'une version partie ; un autre peut dire les mêmes morceaux.
        if la.is_empty() || la.iter().any(|nom| pris.contains(nom)) {
            continue;
        }
        pris.extend(la.iter().cloned());
        groupes.push(Groupe {
            noms: la,
            absents,
            annonces,
            index: nom_de_l_index.clone(),
        });
    }
    let trouve = |groupes: &[Groupe]| {
        let tient = |groupe: &Groupe| voulu.is_some_and(|voulu| groupe.noms.iter().any(|nom| nom == voulu));
        groupes.iter().any(tient)
    };
    if trouve(&groupes) {
        return groupes;
    }
    let mut series: BTreeMap<(String, String), BTreeMap<usize, String>> = BTreeMap::new();
    let mut seuls: Vec<String> = Vec::new();
    for nom in noms.into_iter().filter(|nom| a_des_poids(nom) && !pris.contains(nom)) {
        match serie(&nom) {
            Some((cle, rang)) => drop(series.entry(cle).or_default().insert(rang, nom)),
            None => seuls.push(nom),
        }
    }
    for (cle, siens) in &series {
        let (la, absents) = serie_entiere(cle, siens).into_iter().partition(est_la);
        groupes.push(Groupe {
            noms: la,
            absents,
            ..Groupe::default()
        });
    }
    if trouve(&groupes) {
        return groupes;
    }
    let (gguf, seuls): (Vec<String>, Vec<String>) = seuls.into_iter().partition(|nom| en_blocs(nom));
    let ensemble = suites::ensemble(dossier, seuls);
    let ensembles = gguf.into_iter().map(|nom| vec![nom]).chain(ensemble);
    groupes.extend(ensembles.map(|noms| Groupe {
        noms,
        ..Groupe::default()
    }));
    groupes
}

/// Le poids de chacun, et ce qui n'y va pas.
fn lire(dossier: &Path, groupe: &Groupe) -> Modele {
    let chemins: Vec<PathBuf> = groupe.noms.iter().map(|nom| dossier.join(nom)).collect();
    let taille = |chemin: &PathBuf| fs::metadata(chemin).map_or(0, |infos| infos.len());
    let mut modele = Modele {
        nom: nom(dossier, groupe),
        octets: chemins.iter().map(taille).sum(),
        defaut: (!groupe.absents.is_empty()).then(|| Defaut::Absents(groupe.absents.clone())),
        index: !groupe.annonces.is_empty(),
        ..Modele::default()
    };
    if groupe.noms.iter().any(|nom| en_blocs(nom)) {
        modele.fichiers = chemins;
        return modele;
    }
    let mut ou: HashMap<String, usize> = HashMap::new();
    let mut defauts = Vec::new();
    for (piece, (nom, chemin)) in groupe.noms.iter().zip(&chemins).enumerate() {
        let Ok(entete) = fichiers::entete(chemin) else {
            defauts.push(Defaut::Illisible(nom.clone()));
            continue;
        };
        if entete.fin != taille(chemin) {
            defauts.push(Defaut::Taille(nom.clone()));
        }
        for (poids, tenseur) in entete.tenseurs {
            if let Some(avant) = ou.insert(poids.clone(), piece) {
                defauts.push(Defaut::Double {
                    poids: poids.clone(),
                    fichiers: [groupe.noms[avant].clone(), nom.clone()],
                });
            }
            modele.poids.push(Poids {
                forme: tailles(&tenseur),
                genre: tenseur.genre,
                piece,
                debut: tenseur.debut,
                octets: tenseur.octets,
                nom: poids,
            });
        }
    }
    let annonce = groupe.annonces.iter().find(|(poids, fichier)| {
        let sien = groupe.noms.iter().position(|nom| nom == *fichier);
        sien.is_some() && ou.get(*poids).copied() != sien
    });
    defauts.extend(annonce.map(|(poids, fichier)| Defaut::PoidsAbsent {
        poids: poids.clone(),
        fichier: fichier.clone(),
    }));
    modele.fichiers = chemins;
    modele.defaut = modele.defaut.or_else(|| defauts.into_iter().next());
    modele
}

/// Un dossier qui n'est qu'une partie d'un modèle : une description, juste au-dessus, le nomme.
fn partie(dossier: &Path) -> Option<String> {
    let (haut, nom) = (dossier.parent()?, nom_de(dossier));
    let decrit = |sien: &String| {
        let chemin = haut.join(sien);
        let petit = sien.ends_with(".json") && fs::metadata(&chemin).is_ok_and(|infos| infos.len() <= 1 << 20);
        let lu: Option<Value> = petit.then(|| serde_json::from_slice(&fs::read(chemin).ok()?).ok())?;
        lu?.get(&nom).map(|_| ())
    };
    fichiers_de(haut)
        .iter()
        .find_map(decrit)
        .map(|()| format!("{} · {nom}", nom_du_dossier(haut)))
}

/// Le nom d'un dossier de modèle. L'outil de Hugging Face range un dépôt sous son empreinte : `models--Qui--Nom/snapshots/<empreinte>`.
fn nom_du_dossier(dossier: &Path) -> String {
    let nom = nom_de(dossier);
    let empreinte = nom.len() >= 32 && nom.bytes().all(|lettre| lettre.is_ascii_hexdigit());
    let depot = dossier.ancestors().nth(2).filter(|_| empreinte).map(nom_de);
    match depot {
        Some(depot) => depot.rsplit("--").next().unwrap_or(&depot).to_string(),
        None => nom,
    }
}

/// Les mots d'une précision, dans un nom de fichier.
const PRECISIONS: [&str; 5] = ["bf16", "fp16", "f16", "fp32", "f32"];
/// Les deux débuts que tout le monde donne à ses fichiers : le dossier seul dit alors de quel modèle il s'agit.
const ORDINAIRES: [&str; 3] = ["", "model", "diffusion_pytorch_model"];

/// Le nom d'un modèle, d'après ses seuls fichiers. Un nom qui dit quelque chose est gardé ; « model » ne dit rien, le dossier parle
/// pour lui, et ce qui le distingue d'un autre « model » du même dossier suit. Un GGUF garde toujours le sien.
fn nom(dossier: &Path, groupe: &Groupe) -> String {
    let fichier = groupe.noms.first().map(String::as_str).unwrap_or_default();
    let numero = serie(fichier).map(|(cle, _)| cle);
    let tige = |nom: &str| {
        Path::new(nom)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    let bords = |nom: &str| nom.trim_matches(['-', '_', '.', ' ']).to_string();
    let coupe = groupe.noms.len() + groupe.absents.len() > 1;
    // Ce qui précède le numéro d'un morceau, et ce qui suit le nombre (« .fp16 »).
    let de_la_serie = numero.as_ref().map(|(debut, suite)| {
        let suite = tige(suite.trim_start_matches(|lettre: char| !matches!(lettre, '.')));
        format!("{debut}.{suite}").replace(".safetensors", "")
    });
    let sien = match (&de_la_serie, groupe.index.is_empty()) {
        _ if en_blocs(fichier) => return bords(&numero.map_or(tige(fichier), |(debut, _)| debut)),
        // Réunis par leurs couches, sans rien qui les nomme ensemble.
        (None, true) if coupe => String::new(),
        (None, true) => tige(fichier),
        (Some(sien), true) => sien.clone(),
        (_, false) => [".safetensors", ".index", ".json"]
            .iter()
            .fold(groupe.index.clone(), |nom, mot| nom.replace(mot, "")),
    };
    let sien = bords(&sien);
    let mots = sien.split(['-', '_', '.', ' ']).filter(|mot| !mot.is_empty());
    let (precisions, autres): (Vec<&str>, Vec<&str>) =
        mots.partition(|mot| PRECISIONS.contains(&mot.to_lowercase().as_str()));
    let decrit = || fichiers_de(dossier).iter().any(|nom| nom.ends_with(".json"));
    if !de_tout_le_monde(&autres.join("-")) || !coupe && !decrit() {
        return sien;
    }
    let mut dit = vec![partie(dossier).unwrap_or_else(|| nom_du_dossier(dossier))];
    let debut = autres.join("_").to_lowercase();
    dit.extend((!ORDINAIRES.contains(&debut.as_str())).then_some(debut));
    dit.extend(precisions.into_iter().map(str::to_string));
    if numero.is_some() && groupe.index.is_empty() {
        dit.push(format!("{} morceaux", groupe.noms.len() + groupe.absents.len()));
    }
    dit.join(" · ")
}

/// Ce nom, tel qu'il commence celui d'un fichier.
pub(crate) fn en_fichier(nom: &str) -> String {
    nom.replace(" morceaux", "").replace(" · ", "-")
}

/// Le groupe dont ce fichier est un morceau, dans son dossier.
fn sien(dossier: &Path, voulu: String) -> Groupe {
    let siens = groupes(dossier, Some(&voulu));
    let sien = siens.into_iter().find(|groupe| groupe.noms.contains(&voulu));
    sien.unwrap_or_else(|| Groupe {
        noms: vec![voulu],
        ..Groupe::default()
    })
}

/// Le premier fichier du modèle dont `chemin` est un morceau, et son nom, sans lire ses poids.
pub(crate) fn identite(chemin: &Path) -> (PathBuf, String) {
    let dossier = chemin.parent().unwrap_or(Path::new(""));
    let groupe = sien(dossier, nom_de(chemin));
    let premier = groupe
        .noms
        .first()
        .map_or(chemin.to_path_buf(), |nom| dossier.join(nom));
    (premier, nom(dossier, &groupe))
}

/// Le modèle dont `chemin` est un morceau, ou le seul fichier.
pub fn de(chemin: &Path) -> Modele {
    let dossier = chemin.parent().unwrap_or(Path::new(""));
    lire(dossier, &sien(dossier, nom_de(chemin)))
}

/// Les modèles de `dossier` et des siens, chacun une fois.
pub fn dans(dossier: &Path) -> Vec<Modele> {
    parmi(dossier, |_| true)
}

/// Les mêmes, dans les seuls dossiers que `garde` retient : les en-têtes des autres ne sont pas lus.
pub fn parmi(dossier: &Path, garde: impl Fn(&Path) -> bool) -> Vec<Modele> {
    let mut a_voir = vec![(dossier.to_path_buf(), 0)];
    let mut modeles: Vec<Modele> = Vec::new();
    let mut vus = 0;
    while let Some((ici, profondeur)) = a_voir.pop() {
        vus += 1;
        let siens = if garde(&ici) { groupes(&ici, None) } else { Vec::new() };
        modeles.extend(siens.iter().map(|groupe| lire(&ici, groupe)));
        if profondeur >= PROFONDEUR || vus + a_voir.len() >= DOSSIERS {
            continue;
        }
        // Un lien vers un dossier pourrait tourner en rond.
        let entrees = fs::read_dir(&ici).into_iter().flatten().flatten();
        let dossiers = entrees.filter(|entree| entree.file_type().is_ok_and(|genre| genre.is_dir()));
        a_voir.extend(dossiers.map(|entree| (entree.path(), profondeur + 1)));
    }
    let mut modeles = copies::sans(modeles);
    modeles.sort_by(|un, autre| {
        let profond = |modele: &Modele| modele.premier().components().count();
        profond(un)
            .cmp(&profond(autre))
            .then_with(|| ordre_naturel(&un.premier().to_string_lossy(), &autre.premier().to_string_lossy()))
    });
    modeles
}

/// Le modèle que font ces fichiers-là, nommés un par un : un morceau rangé à part, que seule la fiche de sa famille sait chercher.
/// Aucun autre fichier n'est regardé, et rien n'est déduit de leurs noms.
pub fn avec(chemins: &[PathBuf]) -> Modele {
    let groupe = Groupe {
        noms: chemins
            .iter()
            .map(|chemin| chemin.to_string_lossy().into_owned())
            .collect(),
        ..Groupe::default()
    };
    // (Un chemin entier joint à un dossier reste lui-même.)
    let mut modele = lire(Path::new(""), &groupe);
    modele.nom = modele
        .premier()
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    modele
}

/// Ce que `spec`, un composant d'une famille, demande encore de ces fichiers réunis : la première demande de sa signature.
fn manquant<'a>(spec: &'a Map<String, Value>, fichiers: &[PathBuf]) -> Option<&'a Value> {
    remplit(spec, fichiers, spec.get("signature")).err()?
}

/// Ces fichiers réunis ont-ils tout ce que `demandes` veut ? Sinon la première qui manque, ou rien d'un fichier illisible.
fn remplit<'a>(
    spec: &Map<String, Value>,
    fichiers: &[PathBuf],
    demandes: Option<&'a Value>,
) -> Result<(), Option<&'a Value>> {
    let mut decrit = decrire_tous(fichiers, true).map_err(|_| None)?;
    let mut formes = match decrit.get_mut("shapes").map(Value::take) {
        Some(Value::Object(formes)) => formes,
        _ => return Err(None),
    };
    formes.insert("__metadata__".into(), decrit["metadata"].take());
    let tenseurs = rangement::renommes(spec, &formes).ok_or(None)?;
    rangement::manque(&tenseurs, demandes).map_or(Ok(()), |manque| Err(Some(manque)))
}

/// Un index est-il rangé à côté de ce fichier ?
fn annonce(chemin: &Path) -> bool {
    let voisins = fs::read_dir(chemin.parent().unwrap_or(Path::new("")));
    voisins.into_iter().flatten().flatten().any(|voisin| {
        let nom = voisin.file_name().to_string_lossy().into_owned();
        nom.contains(".index") && nom.ends_with(".json")
    })
}

/// Est-ce un morceau, d'après son nom ou l'index rangé avec lui ? Sans lire aucun poids.
pub fn morceau(chemin: &Path) -> bool {
    numerote(chemin) || annonce(chemin)
}

/// Le modèle que `chemin` donne à ce composant d'une famille : le fichier lui-même quand il suffit, sinon tous ses morceaux.
///
/// Une demande de la signature peut dire comment son morceau se présente quand il est rangé à part (`apart`) : il est alors
/// cherché dans le dossier du modèle et plus bas, jamais ailleurs, et pris s'il n'y en a qu'un. De deux versions différentes,
/// rien ne dirait laquelle va avec lui.
pub fn pour(spec: &Map<String, Value>, chemin: &Path) -> Modele {
    let coupe = morceau(chemin);
    let mut modele = if coupe {
        de(chemin)
    } else {
        avec(&[chemin.to_path_buf()])
    };
    let mut manque = manquant(spec, &modele.fichiers);
    if manque.is_some() && !coupe {
        let entier = de(chemin);
        if entier.fichiers.len() > 1 {
            modele = entier;
            manque = manquant(spec, &modele.fichiers);
        }
    }
    let Some(a_part) = manque
        .and_then(|manque| manque.get("apart"))
        .filter(|_| modele.defaut.is_none())
    else {
        return modele;
    };
    let dossier = modele.premier().parent().unwrap_or(Path::new("")).to_path_buf();
    let autres = dans(&dossier).into_iter().filter(|autre| {
        autre.defaut.is_none()
            && !autre.fichiers.iter().any(|fichier| modele.fichiers.contains(fichier))
            && !en_blocs(&nom_de(autre.premier()))
            && remplit(spec, &autre.fichiers, Some(a_part)).is_ok()
    });
    if let [sien] = autres.collect::<Vec<_>>().as_slice() {
        let tous: Vec<PathBuf> = modele.fichiers.iter().chain(&sien.fichiers).cloned().collect();
        let nom = std::mem::take(&mut modele.nom);
        modele = Modele { nom, ..avec(&tous) };
    }
    modele
}

#[cfg(test)]
mod essais;
