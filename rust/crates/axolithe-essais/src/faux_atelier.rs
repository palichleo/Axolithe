//! Les outils que llama.cpp range à côté de `llama-server`, joués sans lui : `llama-quantize` décrit et réécrit un petit modèle,
//! `llama-fit-params` dit la place d'un contexte ; `python` est le convertisseur (`runner/to_gguf.py`). Ils écrivent ce qu'écrivent les vrais (b13465). Un programme d'essais se copie
//! sous leur nom ; `faux.json`, posé à côté, les règle :
//!
//! - `comptes` : la place de chaque contexte et celle des calculs, en Mio (`{ "32768": [596, 542] }`) ; un contexte absent : il ne
//!   sait pas le compter ;
//! - `inconnue` : l'architecture qu'il dit ne pas connaître, quel que soit le modèle ;
//! - `aveugle` : la vision ne se convertit pas ;
//! - `refuse` : ce que le convertisseur répond au lieu d'écrire ;
//! - `lenteur` : les millisecondes que prend chaque tenseur à écrire ; `rate` : il s'arrête au milieu.
//!
//! Chaque appel est noté dans `appels.jsonl`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

/// Les types qu'il connaît : leur numéro, les valeurs d'un bloc, ses octets.
const TYPES: [(&str, u32, u64, u64); 9] = [
    ("f32", 0, 1, 4),
    ("f16", 1, 1, 2),
    ("bf16", 30, 1, 2),
    ("q8_0", 8, 32, 34),
    ("q6_K", 14, 256, 210),
    ("q5_K", 13, 256, 176),
    ("q4_K", 12, 256, 144),
    ("q3_K", 11, 256, 110),
    ("q2_K", 10, 256, 84),
];
const BORD: u64 = 32;
/// Le contexte que dit le petit modèle.
pub const CONTEXTE: u32 = 262_144;

#[derive(Debug, Clone)]
struct Tenseur {
    nom: String,
    forme: Vec<u64>,
    genre: &'static str,
}

fn genre(nom: &str) -> Option<(&'static str, u32, u64, u64)> {
    TYPES.into_iter().find(|un| un.0.eq_ignore_ascii_case(nom))
}

impl Tenseur {
    fn octets(&self) -> u64 {
        let (_, _, bloc, octets) = genre(self.genre).unwrap_or(TYPES[0]);
        self.forme.iter().product::<u64>() / bloc * octets
    }

    fn s_arrondit(&self) -> bool {
        self.forme.len() > 1 && self.nom.ends_with(".weight") && !self.nom.contains("_norm")
    }
}

fn mots(texte: &str) -> Vec<u8> {
    [&(texte.len() as u64).to_le_bytes()[..], texte.as_bytes()].concat()
}

/// Une marque telle que l'outil la reçoit (« cle=int:8 »), écrite comme lui.
fn marque(dite: &str) -> Option<Vec<u8>> {
    let (cle, valeur) = dite.split_once('=')?;
    let (genre, valeur) = valeur.split_once(':')?;
    let ecrite = match genre {
        "int" => [&4u32.to_le_bytes()[..], &valeur.parse::<u32>().ok()?.to_le_bytes()].concat(),
        "bool" => [&7u32.to_le_bytes()[..], &[u8::from(valeur == "true")]].concat(),
        _ => [&8u32.to_le_bytes()[..], &mots(valeur)].concat(),
    };
    Some([mots(cle), ecrite].concat())
}

/// Un GGUF entier : son en-tête, puis des zéros.
fn fichier(architecture: &str, tenseurs: &[Tenseur], marques: &[&str]) -> Vec<u8> {
    let marques: Vec<Vec<u8>> = marques.iter().filter_map(|une| marque(une)).collect();
    let mut octets = b"GGUF".to_vec();
    octets.extend(3u32.to_le_bytes());
    octets.extend((tenseurs.len() as u64).to_le_bytes());
    octets.extend((2 + marques.len() as u64).to_le_bytes());
    octets.extend(
        [
            mots("general.architecture"),
            8u32.to_le_bytes().to_vec(),
            mots(architecture),
        ]
        .concat(),
    );
    octets.extend(mots("llama.context_length"));
    octets.extend(4u32.to_le_bytes());
    octets.extend(CONTEXTE.to_le_bytes());
    octets.extend(marques.concat());
    let mut place: u64 = 0;
    for un in tenseurs {
        octets.extend(mots(&un.nom));
        octets.extend((un.forme.len() as u32).to_le_bytes());
        octets.extend(un.forme.iter().flat_map(|cote| cote.to_le_bytes()));
        octets.extend(genre(un.genre).map_or(0, |un| un.1).to_le_bytes());
        octets.extend(place.to_le_bytes());
        place += un.octets().next_multiple_of(BORD);
    }
    let entete = (octets.len() as u64).next_multiple_of(BORD);
    octets.resize((entete + place) as usize, 0);
    octets
}

/// Un modèle de chat en BF16, de quatre couches de trois parties : 2,2 Mo.
pub fn petit_modele() -> Vec<u8> {
    fichier("llama", &tenseurs(), &[])
}

fn tenseurs() -> Vec<Tenseur> {
    let un = |nom: String, forme: &[u64], genre| Tenseur {
        nom,
        forme: forme.to_vec(),
        genre,
    };
    let couche = |rang: u32| {
        [("attn_q", 256), ("ffn_down", 512), ("ffn_up", 512)]
            .map(|(partie, lignes)| un(format!("blk.{rang}.{partie}.weight"), &[256, lignes], "bf16"))
    };
    let debut = [
        un("output_norm.weight".into(), &[256], "f32"),
        un("token_embd.weight".into(), &[256, 1024], "bf16"),
    ];
    debut.into_iter().chain((0..4).flat_map(couche)).collect()
}

/// Les tenseurs d'un fichier que `petit_modele` ou lui-même a écrit.
fn lire(chemin: &Path) -> Option<Vec<Tenseur>> {
    let octets = std::fs::read(chemin).ok()?;
    let mut place = 8;
    let mut morceau = |longueur: usize| {
        place += longueur;
        octets.get(place - longueur..place)
    };
    let u64_de = |lus: &[u8]| lus.try_into().ok().map(u64::from_le_bytes);
    let u32_de = |lus: &[u8]| lus.try_into().ok().map(u32::from_le_bytes);
    let nombre = u64_de(morceau(8)?)?;
    let paires = u64_de(morceau(8)?)?;
    for _ in 0..paires {
        let cle = u64_de(morceau(8)?)? as usize;
        morceau(cle)?;
        let valeur = match u32_de(morceau(4)?)? {
            7 => 1,
            8 => u64_de(morceau(8)?)? as usize,
            _ => 4,
        };
        morceau(valeur)?;
    }
    let mut tenseurs = Vec::new();
    for _ in 0..nombre {
        let longueur = u64_de(morceau(8)?)? as usize;
        let nom = String::from_utf8_lossy(morceau(longueur)?).into_owned();
        let cotes = u32_de(morceau(4)?)?;
        let forme = (0..cotes).map(|_| u64_de(morceau(8)?)).collect::<Option<_>>()?;
        let numero = u32_de(morceau(4)?)?;
        morceau(8)?;
        let genre = TYPES.into_iter().find(|un| un.1 == numero)?.0;
        tenseurs.push(Tenseur { nom, forme, genre });
    }
    Some(tenseurs)
}

/// Le type de chaque tenseur d'un fichier écrit ici.
pub fn types_de(chemin: &Path) -> Vec<(String, String)> {
    let siens = lire(chemin).unwrap_or_default();
    siens.into_iter().map(|un| (un.nom, un.genre.to_string())).collect()
}

fn ici() -> Option<(String, PathBuf)> {
    let programme = std::env::current_exe().ok()?;
    let nom = programme.file_stem()?.to_string_lossy().into_owned();
    Some((nom, programme.parent()?.to_path_buf()))
}

/// Ce programme a-t-il été copié sous le nom d'un outil ?
pub fn est_un_outil() -> bool {
    ici().is_some_and(|(nom, _)| ["llama-quantize", "llama-fit-params", "python"].contains(&nom.as_str()))
}

fn forme_dite(un: &Tenseur) -> String {
    let cotes: Vec<String> = (0..4)
        .map(|rang| format!("{:>6}", un.forme.get(rang).copied().unwrap_or(1)))
        .collect();
    cotes.join(", ")
}

/// Joue l'outil ; rend son code de sortie.
pub fn jouer() -> u8 {
    let Some((nom, dossier)) = ici() else { return 1 };
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let regle = std::fs::read(dossier.join("faux.json")).unwrap_or_default();
    let regle: Value = serde_json::from_slice(&regle).unwrap_or_default();
    let cartes = std::env::var("CUDA_VISIBLE_DEVICES").unwrap_or_default();
    let appel = json!({ "outil": nom, "args": arguments, "cartes": cartes });
    let journal = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dossier.join("appels.jsonl"));
    if let Ok(mut journal) = journal {
        let _ = writeln!(journal, "{appel}");
    }
    match nom.as_str() {
        "llama-fit-params" => compter(&arguments, &regle),
        "python" => passer(&arguments, &regle),
        _ => arrondir(&arguments, &regle),
    }
}

fn valeur<'a>(arguments: &'a [String], nom: &str) -> Option<&'a str> {
    let rang = arguments.iter().position(|un| un == nom)?;
    arguments.get(rang + 1).map(String::as_str)
}

/// Ce que voit le petit modèle : un tenseur.
pub fn petite_vision() -> Vec<u8> {
    fichier("clip", &tenseurs()[..1], &[])
}

/// `-s -m runner.to_gguf DOSSIER MODELE VISION MORCEAU… [--outline]`
fn passer(arguments: &[String], regle: &Value) -> u8 {
    let [_, _, module, _, modele, vision, ..] = arguments else {
        return 2;
    };
    if module != "runner.to_gguf" {
        return 1;
    }
    if let Some(dit) = regle["refuse"].as_str() {
        eprintln!("{dit}");
        return 1;
    }
    let origine = valeur(arguments, "--print").map(|dite| format!("axolithe.original=str:{dite}"));
    let marques: Vec<&str> = origine.iter().map(String::as_str).collect();
    let voit = vision != "-" && regle["aveugle"] != true;
    let entier = fichier("llama", &tenseurs(), &marques);
    let yeux = fichier("clip", &tenseurs()[..1], &marques);
    for (chemin, octets) in [(modele, entier), (vision, yeux)] {
        let voulu = chemin != "-" && (chemin != vision || voit);
        if voulu && std::fs::write(chemin, octets).is_err() {
            return 1;
        }
    }
    println!("{}", json!({ "vision": voit }));
    0
}

fn compter(arguments: &[String], regle: &Value) -> u8 {
    let contexte = valeur(arguments, "-c").unwrap_or_default();
    let Some([place, calcul]) = regle["comptes"][contexte].as_array().map(Vec::as_slice) else {
        eprintln!("error: failed to fit params");
        return 1;
    };
    eprintln!(
        "0.00.109.000 I llama_fit_params: printing estimated memory in MiB to stdout (device, model, context, compute) ..."
    );
    println!("Host 2 {place} {calcul} ");
    0
}

fn arrondir(arguments: &[String], regle: &Value) -> u8 {
    let libres: Vec<&str> = {
        let mut restent = arguments.iter().map(String::as_str).peekable();
        let mut libres = Vec::new();
        while let Some(un) = restent.next() {
            match un {
                "--dry-run" => {}
                _ if un.starts_with("--") => {
                    restent.next();
                }
                _ => libres.push(un),
            }
        }
        libres
    };
    let Some(tenseurs) = libres.first().and_then(|chemin| lire(Path::new(chemin))) else {
        eprintln!("llama_model_quantize: failed to quantize: failed to load model");
        return 1;
    };
    if let Some(architecture) = regle["inconnue"].as_str() {
        eprintln!("llama_model_quantize: failed to quantize: unknown model architecture: '{architecture}'");
        return 1;
    }
    let mio = |octets: u64| octets as f64 / 1024.0 / 1024.0;
    let nombre = tenseurs.len();
    let dire = |rang: usize, un: &Tenseur, suite: &str| {
        let (nom, forme, sien) = (&un.nom, forme_dite(un), un.genre);
        let rang = rang + 1;
        eprintln!("[{rang:>4}/{nombre:>4}] {nom:<36} - [{forme}], type = {sien:>6}, {suite}");
    };
    if arguments.iter().any(|un| un == "--dry-run") {
        for (rang, un) in tenseurs.iter().enumerate() {
            let taille = mio(un.octets());
            let vers = Tenseur {
                genre: "q8_0",
                ..un.clone()
            };
            let suite = if un.s_arrondit() {
                format!("size = {taille:.2} MiB -> {:.2} MiB (q8_0)", mio(vers.octets()))
            } else {
                format!("size = {taille:.2} MiB")
            };
            dire(rang, un, &suite);
        }
        return 0;
    }
    let liste = valeur(arguments, "--tensor-type-file").map(std::fs::read_to_string);
    let liste = liste.and_then(Result::ok).unwrap_or_default();
    // Chaque motif désigne un seul tenseur : « ^blk\.0\.ffn_up\.weight$=q4_K ».
    let choisi = |nom: &str| {
        liste.split_whitespace().find_map(|ligne| {
            let (motif, voulu) = ligne.split_once('=')?;
            let sien = motif.trim_start_matches('^').trim_end_matches('$').replace('\\', "");
            (sien == nom).then(|| genre(voulu)).flatten()
        })
    };
    let [_, sortie, ensemble] = libres[..] else { return 1 };
    let ecrits: Vec<Tenseur> = tenseurs
        .iter()
        .map(|un| {
            let voulu = choisi(&un.nom).or_else(|| genre(ensemble)).filter(|_| un.s_arrondit());
            Tenseur {
                genre: voulu.map_or(un.genre, |voulu| voulu.0),
                ..un.clone()
            }
        })
        .collect();
    let mut restent = arguments.iter();
    let mut marques: Vec<&str> = Vec::new();
    while let Some(un) = restent.next() {
        if un == "--override-kv" {
            marques.extend(restent.next().map(String::as_str));
        }
    }
    let tout = fichier("llama", &ecrits, &marques);
    let Ok(mut fichier) = std::fs::File::create(sortie) else {
        return 1;
    };
    let morceau = tout.len().div_ceil(nombre);
    for (rang, un) in tenseurs.iter().enumerate() {
        if regle["rate"] == true && rang == nombre / 2 {
            eprintln!("llama_model_quantize: failed to quantize: basic_ios::clear: iostream error");
            return 1;
        }
        std::thread::sleep(Duration::from_millis(regle["lenteur"].as_u64().unwrap_or(0)));
        let lu = &tout[(rang * morceau).min(tout.len())..((rang + 1) * morceau).min(tout.len())];
        if fichier.write_all(lu).and_then(|()| fichier.flush()).is_err() {
            return 1;
        }
        dire(rang, un, &format!("converting to {} size = …", ecrits[rang].genre));
    }
    0
}
