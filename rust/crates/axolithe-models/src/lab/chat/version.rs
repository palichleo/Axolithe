//! Une version d'un original : ce qu'elle dit d'elle-même dans son en-tête (`origine::Marque`), le nom de son fichier, et comment on la
//! retrouve. C'est sa marque qui la reconnaît, jamais son nom : renommée, elle reste la sienne.

use std::path::{Path, PathBuf};

use super::carnet::CONNUS;
use super::en_court;
use super::fiche::{Sans, Surs};
use super::notes::recette::recette;
use super::original::{Original, Sort};
use super::partage::Plan;
use crate::conversion::en_ecriture;
use crate::gguf::decouper_nom;
use crate::origine::{self, Marque};
use crate::reunis;

/// Une version d'un original, faite ici : son fichier, et ce pour quoi elle est faite.
#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    pub chemin: PathBuf,
    pub marque: Marque,
    /// Ce que pèse son fichier.
    pub octets: u64,
    /// Ses tokens sûrs, quand elle a répondu à côté de son original (`Carnet::fiche`).
    pub surs: Option<Surs>,
    /// Et de combien elle s'en est rapprochée en apprenant de lui, ou pourquoi elle ne l'a pas pu (`Jugee`).
    pub appris: Option<f64>,
    pub sans: Option<Sans>,
}

/// Les GGUF posés à côté de cet original.
fn voisins(chemin: &Path) -> impl Iterator<Item = PathBuf> {
    let entrees = std::fs::read_dir(chemin.parent().unwrap_or(Path::new("")));
    let voisins = entrees.into_iter().flatten().flatten().map(|entree| entree.path());
    voisins.filter(|un| un.extension().is_some_and(|genre| genre.eq_ignore_ascii_case("gguf")))
}

/// Les versions entières de cet original, à côté de lui, quel que soit le nom de leur fichier. `marque` : comment se lit celle d'un fichier.
pub fn versions(chemin: &Path, empreinte: &str, marque: impl Fn(&Path) -> Option<Marque>) -> Vec<Version> {
    let sienne = |chemin: PathBuf| {
        let marque = marque(&chemin).filter(|marque| marque.original == empreinte)?;
        Some(Version {
            octets: chemin.metadata().ok()?.len(),
            chemin,
            marque,
            surs: None,
            appris: None,
            sans: None,
        })
    };
    voisins(chemin).filter_map(sienne).collect()
}

/// Celles que les cartes ont commencé d'écrire, et qu'elles sauront reprendre : ce que leur en-tête dit déjà d'elles.
pub fn commencees(chemin: &Path, empreinte: &str) -> Vec<Marque> {
    let siennes = en_ecriture(chemin.parent().unwrap_or(Path::new("")));
    let siennes = siennes.filter_map(|part| origine::marque_en_cours(&part));
    siennes.filter(|marque| marque.original == empreinte).collect()
}

/// Un fichier au nom d'une version de cet original. Rien ne dit qu'il vient de lui.
pub fn porte_son_nom(chemin: &Path) -> Option<PathBuf> {
    let sien = tige(chemin);
    voisins(chemin).find(|un| {
        let nom = un.file_name().unwrap_or_default().to_string_lossy();
        base(&nom) == Some(&sien)
    })
}

/// Le nom d'un original sans ce qui ne vaudra plus pour sa version : le morceau, la précision. Livré en dossier, c'est celui du
/// dossier.
pub fn tige(chemin: &Path) -> String {
    let nom = chemin.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let safetensors = nom.to_ascii_lowercase().ends_with(".safetensors");
    let tige = match decouper_nom(&nom) {
        Some((tige, _)) => tige.to_string(),
        None if safetensors => reunis::en_fichier(&reunis::identite(chemin).1),
        None => chemin.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
    };
    let majuscules = tige.to_ascii_uppercase();
    let court = ["BF16", "FP16", "F16", "FP32", "F32", "Q8_0"]
        .iter()
        .find_map(|precision| {
            let reste = majuscules.strip_suffix(precision)?;
            reste
                .ends_with(['-', '_', '.'])
                .then(|| tige[..reste.len() - 1].to_string())
        });
    court.filter(|court| !court.is_empty()).unwrap_or(tige)
}

/// Où une version s'écrit : à côté de l'original, d'après ce pour quoi elle est faite. Coupée, elle se retrouve là. Un nom que personne n'a.
pub fn cible(chemin: &Path, marque: &Marque) -> PathBuf {
    let suite = if marque.etudiee { "" } else { "-estimation" };
    let sans = if marque.devine { "" } else { "-sans-devineur" };
    let nom = format!(
        "{}-{}Go-{}{suite}{sans}.gguf",
        tige(chemin),
        marque.go,
        en_court(marque.contexte)
    );
    origine::place(chemin.with_file_name(nom), |_| false)
}

/// Le poids tel que Hugging Face l'affiche : « 8.8GB », « 845MB », en milliards d'octets.
fn poids(octets: u64) -> String {
    match octets {
        1_000_000_000.. => format!("{:.1}GB", octets as f64 / 1e9),
        _ => format!("{}MB", (octets as f64 / 1e6).round().max(1.0)),
    }
}

/// Le nom qu'elle prend une fois entière, prêt à être publié : celui de l'original, la recette quand elle l'a suivie, ce qu'elle pèse, et le
/// mélange connu qu'elle vaut. Hugging Face et llama.cpp lisent le genre d'un fichier à la fin de son nom. Le reste est dans sa marque.
pub fn nom_final(chemin: &Path, marque: &Marque, octets: u64, vaut: Option<&str>) -> PathBuf {
    let recette = marque.recette.as_ref();
    // (Sans la recette, rien ne dit que ce qu'elle vaut est juste.)
    let vaut = vaut.filter(|_| recette.is_some());
    let dits = [
        Some(tige(chemin)),
        recette.map(|suivie| suivie.nom.clone()),
        Some(poids(octets)),
        vaut.map(str::to_string),
    ];
    let dits: Vec<String> = dits.into_iter().flatten().collect();
    origine::place(chemin.with_file_name(format!("{}.gguf", dits.join("-"))), |_| false)
}

/// Le nom du modèle dans celui d'une version, sans rien de ce que `nom_final` y ajoute ; rien quand ce n'en est pas une.
pub fn base(nom: &str) -> Option<&str> {
    let nom = nom.strip_suffix(".gguf")?;
    // (« -2 » : le nom était pris, `origine::place`.)
    let nom = match nom.rsplit_once('-') {
        Some((debut, rang)) if rang.parse::<u32>().is_ok() => debut,
        Some(_) | None => nom,
    };
    let (debut, fin) = nom.rsplit_once('-')?;
    let (debut, pese) = if CONNUS.contains(&fin) {
        debut.rsplit_once('-')?
    } else {
        (debut, fin)
    };
    let nombre = pese.strip_suffix("GB").or_else(|| pese.strip_suffix("MB"))?;
    nombre.parse::<f64>().ok()?;
    let sans = debut
        .strip_suffix(recette().nom.as_str())
        .and_then(|debut| debut.strip_suffix('-'));
    Some(sans.unwrap_or(debut)).filter(|base| !base.is_empty())
}

/// Ce que qui l'écrit met de cette marque dans le fichier, et l'état de son original (`origine::etat`).
pub fn a_marquer(marque: &Marque, etat: &str) -> Vec<(&'static str, String)> {
    let mut dites = vec![
        (origine::FAIT_PAR, "str:Axolithe".to_string()),
        (origine::VERSION, format!("str:{}", axolithe_core::VERSION)),
        (origine::ORIGINAL, format!("str:{}", marque.original)),
        (origine::ETAT, format!("str:{etat}")),
        (origine::TAILLE, format!("int:{}", marque.go)),
        (origine::CONTEXTE, format!("int:{}", marque.contexte)),
        (origine::ETUDIEE, format!("bool:{}", marque.etudiee)),
        (origine::DEVINE, format!("bool:{}", marque.devine)),
    ];
    dites.extend(marque.autres.map(|mio| (origine::AUTRES, format!("int:{mio}"))));
    if let Some(suivie) = &marque.recette {
        dites.push((origine::RECETTE, format!("str:{}", suivie.nom)));
        dites.push((origine::NUMERO, format!("int:{}", suivie.numero)));
    }
    dites
}

/// Ce qu'il y a à écrire de chaque tenseur, son nom et son type ; sans ceux que le moteur écrit toujours pareil.
pub fn types_a_ecrire(original: &Original, plan: &Plan) -> Vec<(String, String)> {
    let siens = original.tenseurs.iter().zip(&plan.types);
    let siens = siens.filter_map(|(un, genre)| {
        let genre = match un.sort {
            Sort::Libre => genre.nom.to_string(),
            Sort::Devine => un
                .devine()
                .map_or_else(|| un.genre.clone(), |genre| genre.nom.to_string()),
            Sort::Garde => un.genre.clone(),
            Sort::Impose(_) => return None,
        };
        Some((un.nom.clone(), genre))
    });
    siens.collect()
}

/// Ce que llama.cpp appelle un modèle écrit dans un mélange de types : le nom que son outil prend, et le numéro que le fichier porte
/// (`llama_ftype`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ensemble {
    pub nom: &'static str,
    pub numero: u32,
}

/// Du plus léger au plus lourd : les bits par poids de chacun, son nom et son numéro. Toujours un type arrondi : l'outil ne lit la liste des
/// types que pour ceux-là.
const ENSEMBLES: [(f64, &str, u32); 13] = [
    (1.5625, "IQ1_S", 24),
    (1.75, "IQ1_M", 31),
    (2.0625, "IQ2_XXS", 19),
    (2.3125, "IQ2_XS", 20),
    (2.5625, "IQ2_S", 28),
    (2.625, "Q2_K", 10),
    (3.0625, "IQ3_XXS", 23),
    (3.4375, "Q3_K_M", 12),
    (4.25, "IQ4_XS", 30),
    (4.5, "Q4_K_M", 15),
    (5.5, "Q5_K_M", 17),
    (6.5625, "Q6_K", 18),
    (f64::INFINITY, "Q8_0", 7),
];

/// Ce que le fichier dira à qui ne lit pas sa marque : le mélange connu qu'il vaut (`nommer::Niveau`), sinon le premier qui n'est pas plus
/// léger.
pub fn ensemble(original: &Original, plan: &Plan, vaut: Option<&str>) -> Ensemble {
    let valeurs: u64 = original.tenseurs.iter().map(|un| un.valeurs).sum();
    let bits = plan.octets as f64 * 8.0 / valeurs.max(1) as f64;
    let au_poids = ENSEMBLES.partition_point(|(siens, ..)| *siens < bits);
    let connu = ENSEMBLES.iter().position(|(_, nom, _)| Some(*nom) == vaut);
    let (_, nom, numero) = ENSEMBLES[connu.unwrap_or(au_poids).min(ENSEMBLES.len() - 1)];
    Ensemble { nom, numero }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::gguf::lecteur::fabrique::{gguf, paire_texte, paire_u32};
    use crate::origine::Signature;

    #[test]
    fn une_version_se_reconnait_a_sa_marque_quel_que_soit_son_nom() {
        let dossier = tempfile::tempdir().unwrap();
        let ici = |nom: &str| dossier.path().join(nom);
        let faite = |nom: &str, original: &str, recette: &[(&str, u32)]| {
            let mut paires = vec![
                paire_texte("general.architecture", "llama"),
                paire_texte(origine::ORIGINAL, original),
                paire_u32(origine::TAILLE, 8),
                paire_u32(origine::CONTEXTE, 32_768),
                (origine::ETUDIEE.to_string(), 7, vec![1]),
            ];
            for (nom, numero) in recette {
                paires.push(paire_texte(origine::RECETTE, nom));
                paires.push(paire_u32(origine::NUMERO, *numero));
            }
            std::fs::write(ici(nom), gguf(3, &paires, &[])).unwrap();
        };
        std::fs::write(ici("m-BF16.gguf"), gguf(3, &[], &[])).unwrap();
        faite("un nom à moi.GGUF", "le mien", &[("NATTE", 3)]);
        faite("m-8.8GB.gguf", "un autre", &[]);
        let siennes = versions(&ici("m-BF16.gguf"), "le mien", origine::marque);
        let recette = Signature {
            nom: "NATTE".into(),
            numero: 3,
        };
        assert_eq!(siennes.len(), 1);
        assert_eq!(siennes[0].chemin, ici("un nom à moi.GGUF"));
        assert_eq!(siennes[0].marque.recette, Some(recette));
        // Le même nom, et rien qui dise qu'elle vient de lui.
        assert_eq!(porte_son_nom(&ici("m-BF16.gguf")), Some(ici("m-8.8GB.gguf")));
    }

    #[test]
    fn une_version_porte_un_nom_a_publier_et_le_module_sait_le_relire() {
        let recette = recette().signature();
        let marque = |recette: Option<&Signature>| Marque {
            original: "empreinte".into(),
            go: 8,
            contexte: 32_768,
            etudiee: true,
            devine: true,
            autres: None,
            recette: recette.cloned(),
        };
        let nom = |original: &str, recette, octets, vaut| {
            let nomme = nom_final(&Path::new("d").join(original), &marque(recette), octets, vaut);
            nomme.file_name().unwrap().to_string_lossy().into_owned()
        };
        let (original, suivie) = ("Qwen3.5-16B-BF16.gguf", &recette.nom);
        let attendus = [
            (
                nom(original, Some(&recette), 8_812_345_678, Some("Q3_K_M")),
                format!("Qwen3.5-16B-{suivie}-8.8GB-Q3_K_M.gguf"),
            ),
            // Elle ne vaut aucun mélange connu ; ou elle n'a pas suivi la recette : rien n'est promis.
            (
                nom(original, Some(&recette), 5_100_000_000, None),
                format!("Qwen3.5-16B-{suivie}-5.1GB.gguf"),
            ),
            (
                nom(original, None, 8_812_345_678, Some("Q4_K_M")),
                "Qwen3.5-16B-8.8GB.gguf".to_string(),
            ),
            (
                nom(original, None, 845_400_000, None),
                "Qwen3.5-16B-845MB.gguf".to_string(),
            ),
        ];
        for (nomme, attendu) in &attendus {
            assert_eq!(nomme, attendu);
            assert_eq!(base(nomme), Some("Qwen3.5-16B"), "{nomme}");
        }
        assert_eq!(base(&format!("m-{suivie}-5.1GB-Q2_K-2.gguf")), Some("m"));
        // Le nom d'un autre : rien n'en est retiré.
        for autre in [
            "Qwen3.5-4B-Q4_K_M.gguf",
            "Qwen3.5-4B-24Go-128K.gguf",
            "Llama-3-8B.gguf",
            "8.8GB.gguf",
        ] {
            assert_eq!(base(autre), None, "{autre}");
        }
    }
}
