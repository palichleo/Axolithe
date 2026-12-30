//! Les outils que llama.cpp range à côté de `llama-server`, joués sans lui : `llama-quantize` décrit et réécrit un petit modèle,
//! `llama-fit-params` dit la place d'un contexte, `llama-imatrix` lit des textes puis essaie chaque tenseur ; `python` est le
//! convertisseur (`runner/to_gguf.py`) et la fabrique (`runner/factory`), qui étudie et écrit un modèle sur les cartes. Copié
//! sous leur nom ; `faux.json`, posé à côté, les règle :
//!
//! - `comptes` : la place de chaque contexte et celle des calculs, en Mio (`{ "32768": [596, 542] }`), sur la carte qu'il voit ou au
//!   processeur ; un contexte absent : il ne sait pas le compter ;
//! - `inconnue` : l'architecture qu'il dit ne pas connaître, quel que soit le modèle ;
//! - `aveugle` : la vision ne se convertit pas ;
//! - `refuse` : ce que le convertisseur répond au lieu d'écrire ;
//! - `lenteur` : les millisecondes que prend chaque tenseur à écrire ou à essayer ; `rate` : il s'arrête au milieu ;
//! - `manque` : la fabrique s'arrête au milieu faute de mémoire (`memory`) ou de disque (`disk`), ou sans savoir pourquoi (`rien`) ;
//!   `manque_a` : seulement quand elle étudie (`etude`), quand elle lit des versions entières (`versions`), ou quand elle écrit (`ecriture`) ;
//!   `manque_fois` : tant de fois, puis plus ;
//! - `apprend` : la version qu'elle vient de finir n'arrête d'apprendre que quand on le lui demande ;
//! - `tombe` : elle tombe pendant que cette version répond ;
//! - `moteur_inconnu` : ce que ses structures ont de changé.
//!
//! Chaque appel est noté dans `appels.jsonl`.

use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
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
/// Ce que la fausse fabrique écrit à la place de ce qu'entendent les matrices.
pub const ENTENDU: &str = "ce qu'entend chaque matrice";
/// Les programmes joués.
pub const OUTILS: [&str; 4] = ["llama-quantize", "llama-fit-params", "llama-imatrix", "python"];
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

/// Une marque telle que l'outil la reçoit (« cle=int:8 »), écrite comme lui ; « ints:1,3 » : une liste, qu'il ne connaît pas.
fn marque(dite: &str) -> Option<Vec<u8>> {
    let (cle, valeur) = dite.split_once('=')?;
    let (genre, valeur) = valeur.split_once(':')?;
    let ecrite = match genre {
        "int" => [&4u32.to_le_bytes()[..], &valeur.parse::<u32>().ok()?.to_le_bytes()].concat(),
        "bool" => [&7u32.to_le_bytes()[..], &[u8::from(valeur == "true")]].concat(),
        "ints" => {
            let siens: Vec<u32> = valeur.split(',').map(str::parse).collect::<Result<_, _>>().ok()?;
            let mut ecrite = [&9u32.to_le_bytes()[..], &4u32.to_le_bytes()].concat();
            ecrite.extend((siens.len() as u64).to_le_bytes());
            ecrite.extend(siens.iter().flat_map(|un| un.to_le_bytes()));
            ecrite
        }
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
    marque_ainsi(&[])
}

/// Le même, dont personne ne publie que les 8 bits.
pub fn petit_modele_en_huit() -> Vec<u8> {
    let siens = tenseurs().into_iter().map(|un| Tenseur {
        genre: if un.s_arrondit() { "q8_0" } else { un.genre },
        ..un
    });
    decrit_ainsi(&siens.collect::<Vec<_>>(), &[])
}

/// Le même, avec ces marques.
fn marque_ainsi(marques: &[&str]) -> Vec<u8> {
    decrit_ainsi(&tenseurs(), marques)
}

fn decrit_ainsi(tenseurs: &[Tenseur], marques: &[&str]) -> Vec<u8> {
    let lui = ["llama.embedding_length=int:256", "llama.block_count=int:4"];
    fichier("llama", tenseurs, &[&lui, marques].concat())
}

/// Un petit modèle fait pour deviner les mots de celui-là : un fichier DFLASH.
pub fn petit_devineur() -> Vec<u8> {
    let sien = Tenseur {
        nom: "blk.0.attn_q.weight".into(),
        forme: vec![256, 512],
        genre: "q8_0",
    };
    let dites = [
        "dflash.block_count=int:1",
        "dflash.embedding_length=int:256",
        "dflash.attention.head_count=int:4",
        "dflash.attention.key_length=int:1",
        "dflash.target_layers=ints:1,3",
    ];
    fichier("dflash", &[sien], &dites)
}

/// Le même, avec une matrice si large que ce qu'elle entend ne tient sur aucun disque.
pub fn modele_tres_large() -> Vec<u8> {
    let mut siens = tenseurs();
    siens.push(Tenseur {
        nom: "blk.0.ffn_gate.weight".into(),
        forme: vec![1 << 23, 2],
        genre: "bf16",
    });
    fichier("llama", &siens, &[])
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
    ici().is_some_and(|(nom, _)| OUTILS.contains(&nom.as_str()))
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
        // (D'un seul coup : plusieurs outils tournent parfois ensemble, et leurs lignes se mêleraient.)
        let _ = journal.write_all(format!("{appel}\n").as_bytes());
    }
    match nom.as_str() {
        "llama-fit-params" => compter(&arguments, &regle, cartes != "-1"),
        "llama-imatrix" => sonder(&arguments, &regle),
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

/// Ce que la fabrique lit : `-s -m runner.factory MODELE [SORTIE] --plan|--study|--learn …`, ou `-s -m runner.to_gguf DOSSIER SORTIE -
/// MORCEAU… --plan|--study …`.
fn a_fabriquer(arguments: &[String]) -> Option<Vec<Tenseur>> {
    match arguments.get(2)?.as_str() {
        "runner.factory" => lire(Path::new(arguments.get(3)?)),
        "runner.to_gguf" => Some(tenseurs()),
        _ => None,
    }
}

/// La fabrique s'arrête là, quand la règle le veut ; elle dit ce qui a manqué quand elle le sait (`runner/factory/room.py`, `telling`).
fn manque(regle: &Value, a: &str) -> bool {
    let voulu = regle["manque_a"].as_str().is_none_or(|voulu| voulu == a);
    let Some(quoi) = regle["manque"].as_str().filter(|_| voulu && encore(regle)) else {
        return false;
    };
    if quoi != "rien" {
        println!("{}", json!({ "short": [quoi] }));
    }
    eprintln!("Traceback (most recent call last): {quoi}");
    true
}

/// Il manque encore quelque chose : `manque_fois` n'est pas atteint (compté dans un fichier, à côté du programme).
fn encore(regle: &Value) -> bool {
    let Some(fois) = regle["manque_fois"].as_u64() else {
        return true;
    };
    let compte = std::env::current_exe().unwrap_or_default().with_extension("manques");
    let deja = std::fs::read(&compte).map_or(0, |ecrits| ecrits.len() as u64);
    deja < fois && std::fs::write(&compte, vec![b'x'; deja as usize + 1]).is_ok()
}

/// Ce qu'entend chaque matrice est là, en entier (`runner/factory/heard.py`).
fn entendu_entier(entendu: &str) -> bool {
    let lignes = std::fs::read_to_string(format!("{entendu}.lines")).unwrap_or_default();
    Path::new(entendu).is_file() && lignes.contains(r#""whole""#)
}

/// Ce que la version gagne à apprendre, si longtemps que ce soit ; et le pas où elle s'arrête d'elle-même.
const GAGNE: f64 = 0.07;
const PAS: u64 = 2;

/// Elle apprend, un pas après l'autre, et le dit, comme `runner/factory/tuning` : jusqu'au pas que l'application veut (`runner/factory/orders.py`).
fn apprendre(sans_fin: bool) -> f64 {
    let bout = if sans_fin { u64::MAX } else { PAS };
    let voulu = Arc::new(AtomicU64::new(bout));
    let entendu = voulu.clone();
    std::thread::spawn(move || {
        for ligne in std::io::stdin().lines().map_while(Result::ok) {
            if let Ok(demande) = serde_json::from_str::<Value>(&ligne) {
                entendu.store(demande["learn_until"].as_u64().unwrap_or(bout), Ordering::SeqCst);
            }
        }
    });
    let mut pas = 0;
    while pas < voulu.load(Ordering::SeqCst) {
        pas += 1;
        let ou = json!({ "step": pas, "most": 1000, "pace": 0.02, "gains": [[0, 0.0], [pas, GAGNE]], "coming": [[1000, 0.09]], "ends": 1000 });
        println!("{}", json!({ "learnt": [ou] }));
        std::thread::sleep(Duration::from_millis(if sans_fin { 20 } else { 0 }));
    }
    GAGNE
}

/// Écrit la version que dit ce plan, chaque tenseur à son tour, et le dit.
fn fabriquer(arguments: &[String], plan: &str, regle: &Value) -> Option<()> {
    let plan: Value = serde_json::from_slice(&std::fs::read(plan).ok()?).ok()?;
    if plan["heard"].as_str().is_some_and(|entendu| !entendu_entier(entendu)) {
        eprintln!("ValueError: ce qu’entendent les matrices de ce modèle n’y est pas");
        return None;
    }
    let mut ecrits = a_fabriquer(arguments)?;
    for un in &mut ecrits {
        if let Some(voulu) = plan["types"][&un.nom].as_str() {
            un.genre = genre(voulu)?.0;
        }
    }
    let marque = |une: &Value| {
        let valeur = une[2].as_str().map_or_else(|| une[2].to_string(), str::to_string);
        Some(format!("{}={}:{valeur}", une[0].as_str()?, une[1].as_str()?))
    };
    let marques: Vec<String> = plan["marks"].as_array()?.iter().filter_map(marque).collect();
    let tout = fichier(
        "llama",
        &ecrits,
        &marques.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    // Coupée, elle reprend après ce que son journal dit fait, pour le même plan (`runner/factory/output.py`).
    let sortie = arguments.get(4)?;
    let (journal, signe) = (format!("{sortie}.journal"), plan.to_string());
    // (D'un dossier, le convertisseur écrit d'abord l'en-tête à côté.)
    let entete = (arguments.get(2)? == "runner.to_gguf").then(|| format!("{sortie}.head"));
    if let Some(entete) = &entete {
        std::fs::write(entete, "en-tête").ok()?;
    }
    let note = std::fs::read_to_string(&journal).unwrap_or_default();
    let faits = note
        .strip_prefix(&signe)
        .map_or(0, |suite| suite.matches("fait").count());
    if faits == 0 {
        std::fs::write(&journal, &signe).ok()?;
    }
    let mut noter = std::fs::OpenOptions::new().append(true).open(&journal).ok()?;
    let mut ouvrir = std::fs::OpenOptions::new();
    let mut sortie = ouvrir.create(true).write(true).truncate(faits == 0).open(sortie).ok()?;
    let morceau = tout.len().div_ceil(ecrits.len());
    sortie.seek(SeekFrom::Start((faits * morceau) as u64)).ok()?;
    let dire = |un: &Tenseur| println!("{}", json!({ "written": [[un.nom, un.genre.to_lowercase()]] }));
    ecrits.iter().take(faits).for_each(dire);
    for (rang, un) in ecrits.iter().enumerate().skip(faits) {
        if rang == ecrits.len() / 2 && manque(regle, "ecriture") {
            return None;
        }
        attendre(regle);
        sortie
            .write_all(&tout[(rang * morceau).min(tout.len())..((rang + 1) * morceau).min(tout.len())])
            .ok()?;
        writeln!(noter, " fait").ok()?;
        dire(un);
    }
    drop((noter, sortie));
    println!("{}", json!({ "made": [arguments.get(4)?], "took": {} }));
    if let Some(entete) = entete {
        std::fs::remove_file(entete).ok()?;
    }
    std::fs::remove_file(journal).ok()
}

/// Une version, écrite, apprend de ce que l'étude a gardé, puis répond (`runner/factory/tuning`).
fn faire_la_lecon(version: &Path, demande: &str, regle: &Value) -> Option<()> {
    let demande: Value = serde_json::from_slice(&std::fs::read(demande).ok()?).ok()?;
    lire(version)?;
    let lecons = demande["lessons"].as_str();
    if lecons.is_some_and(|lecons| std::fs::metadata(lecons).is_err()) || manque(regle, "lecon") {
        return None;
    }
    let mut bilan = serde_json::Map::new();
    match regle["sans_lecon"].as_str() {
        _ if lecons.is_none() => {}
        Some(pourquoi) => println!("{}", json!({ "unlearnt": [[pourquoi, "elle ne peut pas"]] })),
        None => {
            bilan.insert("learnt".into(), apprendre(regle["apprend"] == true).into());
        }
    }
    if demande["judged"].is_object() {
        if regle["tombe"] == true {
            // (Comme un moteur qui s'arrête net : rien ne se dit, rien ne se range.)
            std::process::exit(3);
        }
        match comparer(version, &demande["judged"]).filter(|_| regle["muette"] != true) {
            Some(comptes) => {
                bilan.insert("compared".into(), json!(comptes));
            }
            None => println!("{}", json!({ "uncounted": ["elle ne répond pas"] })),
        }
    }
    println!("{}", json!({ "took": bilan }));
    Some(())
}

/// L'énergie qu'un type ajoute : quatre fois plus à chaque bit de moins.
fn energie(genre: &str) -> f64 {
    let bits = |(_, _, bloc, octets): &(&str, u32, u64, u64)| *octets as f64 * 8.0 / *bloc as f64;
    let sien = TYPES.iter().find(|un| un.0.eq_ignore_ascii_case(genre));
    sien.map_or(0.0, |un| 4f64.powf(2.625 - bits(un)))
}

/// Ce que perdent des versions entières : la somme de ce que perdent leurs matrices, sur deux morceaux de chaque sorte de texte.
fn lire_entieres(etude: &Value, libres: &[Tenseur], regle: &Value) -> Option<()> {
    println!("{}", json!({ "whole": [[1, 2]] }));
    if manque(regle, "versions") {
        return None;
    }
    let mut lignes = std::fs::read_to_string(etude["found"].as_str()?).ok()?;
    let sortes: Vec<&str> = etude["texts"]
        .as_array()?
        .iter()
        .filter_map(|une| une["kind"].as_str())
        .collect();
    for (nom, types) in etude["versions"].as_object()? {
        attendre(regle);
        let perdu = |(rang, un): (usize, &Tenseur)| {
            let (genre, reste) = (types[&un.nom][0].as_str()?, types[&un.nom][1].as_f64()?);
            Some(perte(rang) * (rang + 1) as f64 * energie(genre) * reste)
        };
        let perdu: f64 = libres.iter().enumerate().filter_map(perdu).sum();
        let morceaux = |sorte: &&str| ((*sorte).to_string(), json!([0.9 * perdu, 1.1 * perdu]));
        let gaps: serde_json::Map<String, Value> = sortes.iter().map(morceaux).collect();
        let memes = (1000.0 * (1.0 - (perdu / 2.0).sqrt().min(1.0))) as u64;
        // (`perdus` : tant de tokens sûrs, sur cinq cents.)
        let perdus = regle["perdus"].as_u64().unwrap_or((5.0 * perdu.min(1.0)) as u64);
        let lue = json!({ "gaps": gaps, "tokens": 1000, "same": memes, "sure": 500, "lost": perdus });
        lignes.push_str(&format!(
            "{}\n",
            json!({ "sort": "whole", "tensor": nom, "found": lue })
        ));
    }
    println!("{}", json!({ "whole": [[2, 2]] }));
    std::fs::write(etude["found"].as_str()?, lignes).ok()
}

/// Étudie un modèle : ce que chaque type change à chaque tenseur, quatre fois plus à chaque bit de moins ; ce que la réponse en sent, de
/// plus en plus dans l'ordre du fichier.
fn etudier(arguments: &[String], etude: &str, regle: &Value) -> Option<()> {
    let etude: Value = serde_json::from_slice(&std::fs::read(etude).ok()?).ok()?;
    lire(Path::new(etude["model"].as_str()?))?;
    // Un moteur dont les structures ont changé se voit avant que rien ne s'ouvre.
    if let Some(change) = regle["moteur_inconnu"].as_str() {
        println!("{}", json!({ "unknown": [change] }));
        eprintln!("runner.factory.engine.Unknown: {change}");
        return None;
    }
    let textes = etude["texts"].as_array()?;
    let lus =
        |un: &Value| std::fs::read_to_string(un["path"].as_str().unwrap_or_default()).is_ok_and(|lu| !lu.is_empty());
    if !textes.iter().all(lus) {
        return None;
    }
    let choisis = etude["tensors"].as_array()?;
    let libres: Vec<Tenseur> = a_fabriquer(arguments)?
        .into_iter()
        .filter(|un| choisis.contains(&json!(un.nom)))
        .collect();
    // Une fois tout trouvé, elle lit des versions entières.
    if etude["versions"]
        .as_object()
        .is_some_and(|versions| !versions.is_empty())
    {
        return lire_entieres(&etude, &libres, regle);
    }
    println!("{}", json!({ "read": [[1, 2], [2, 2]] }));
    let mut trouve = vec![json!({ "mark": "essai" })];
    for un in &libres {
        let siennes = TYPES[3..]
            .iter()
            .map(|(nom, ..)| (nom.to_lowercase(), json!(energie(nom))));
        let energies: serde_json::Map<String, Value> = siennes.collect();
        trouve.push(json!({ "sort": "errors", "tensor": un.nom, "found": energies }));
        println!("{}", json!({ "judged": [[un.nom, 0.5, [0.0, 61.0, 0.0]]] }));
    }
    for (rang, un) in libres.iter().enumerate() {
        if rang == libres.len() / 2 && manque(regle, "etude") {
            return None;
        }
        attendre(regle);
        // (Les voisines la lissent : elle monte plus vite que celle de l'outil.)
        let note = perte(rang) * (rang + 1) as f64;
        let sortes = textes
            .iter()
            .map(|une| (une["kind"].as_str().unwrap_or_default().to_string(), json!(note)));
        let notes: serde_json::Map<String, Value> = sortes.collect();
        trouve.push(json!({ "sort": "moves", "tensor": un.nom, "found": notes }));
        println!("{}", json!({ "probed": [[un.nom, "q2_k", note]] }));
    }
    // L'original répond aux textes qui jugeront ses versions, quand c'est lui qui est ouvert.
    if let Some(reponses) = etude["judged"]["answers"].as_str() {
        std::fs::write(reponses, "les réponses de l'original").ok()?;
    }
    // (Les versions entières qu'elle avait déjà lues restent.)
    let avant = std::fs::read_to_string(etude["found"].as_str()?).unwrap_or_default();
    let lues = avant.lines().filter(|ligne| ligne.contains(r#""sort":"whole""#));
    let lignes: Vec<String> = trouve
        .iter()
        .map(Value::to_string)
        .chain(lues.map(str::to_string))
        .collect();
    std::fs::write(etude["found"].as_str()?, lignes.join("\n") + "\n").ok()?;
    let entendu = etude["heard"].as_str()?;
    let lignes = json!({ "about": { "whole": true } }).to_string();
    for (chemin, dit) in [(entendu.to_string(), ENTENDU), (format!("{entendu}.lines"), &lignes)] {
        std::fs::write(chemin, dit).ok()?;
    }
    std::fs::write(etude["lessons"].as_str()?, "ce que l'original a répondu").ok()?;
    std::fs::write(etude["notes"].as_str()?, "importance").ok()
}

/// La version, lue, répond aux textes qui la jugent : mille tokens par sorte, dont cinq cents sûrs et quatre perdus.
fn comparer(version: &Path, comparaison: &Value) -> Option<Value> {
    lire(version)?;
    std::fs::metadata(comparaison["answers"].as_str()?).ok()?;
    println!("{}", json!({ "compared": [[1, 2], [2, 2]] }));
    let compte = json!({ "tokens": 1000, "same": 950, "sure": 500, "lost": 4, "gap": 0.01 });
    let sortes = comparaison["texts"].as_array()?.iter();
    let comptes = sortes.filter_map(|une| Some((une["kind"].as_str()?.to_string(), compte.clone())));
    Some(Value::Object(comptes.collect()))
}

/// `-s -m runner.to_gguf DOSSIER MODELE VISION MORCEAU… [--outline]`, ou la fabrique.
fn passer(arguments: &[String], regle: &Value) -> u8 {
    if let Some(plan) = valeur(arguments, "--plan") {
        return u8::from(fabriquer(arguments, plan, regle).is_none());
    }
    if let Some(etude) = valeur(arguments, "--study") {
        return u8::from(etudier(arguments, etude, regle).is_none());
    }
    if let Some(demande) = valeur(arguments, "--learn") {
        let version = arguments.get(3).map(Path::new);
        return u8::from(
            version
                .and_then(|version| faire_la_lecon(version, demande, regle))
                .is_none(),
        );
    }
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
    let entier = marque_ainsi(&marques);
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

fn compter(arguments: &[String], regle: &Value, sur_carte: bool) -> u8 {
    let contexte = valeur(arguments, "-c").unwrap_or_default();
    let Some([place, calcul]) = regle["comptes"][contexte].as_array().map(Vec::as_slice) else {
        eprintln!("error: failed to fit params");
        return 1;
    };
    eprintln!(
        "0.00.109.000 I llama_fit_params: printing estimated memory in MiB to stdout (device, model, context, compute) ..."
    );
    println!("{} 2 {place} {calcul} ", if sur_carte { "CUDA0" } else { "Host" });
    0
}

fn attendre(regle: &Value) {
    std::thread::sleep(Duration::from_millis(regle["lenteur"].as_u64().unwrap_or(0)));
}

/// Ce que perd la réponse quand le tenseur de ce rang passe à 2 bits : de plus en plus, dans l'ordre du fichier.
fn perte(rang: usize) -> f64 {
    1e-4 * (rang + 1) as f64
}

/// Lit les textes et note leur importance ; avec `--dkl-probe`, essaie ensuite chaque tenseur seul. Le vrai refuse un modèle arrondi.
fn sonder(arguments: &[String], regle: &Value) -> u8 {
    if arguments.iter().any(|un| un == "--help") {
        println!(
            "--dkl-probe                             measure the degrade-one delta-KL of each tensor (default: false)"
        );
        return 0;
    }
    let tenseurs = valeur(arguments, "-m").and_then(|chemin| lire(Path::new(chemin)));
    let textes = valeur(arguments, "-f").and_then(|chemin| std::fs::read_to_string(chemin).ok());
    let (Some(tenseurs), Some(sortie)) = (tenseurs, valeur(arguments, "-o")) else {
        return 1;
    };
    if textes.is_none_or(|textes| textes.is_empty()) {
        eprintln!("error: the data file is empty");
        return 1;
    }
    if arguments.iter().all(|un| un != "--dkl-probe") {
        eprintln!("0.05.903.565 I compute_imatrix: computing over 97 chunks, n_ctx=512, batch_size=2048, n_seq=4");
        eprintln!("0.08.044.442 I compute_imatrix: 0.01 seconds per pass - ETA 0.00 minutes");
        attendre(regle);
        return u8::from(std::fs::write(sortie, "importance").is_err());
    }
    if regle["rate"] == true {
        eprintln!("ggml_backend_cuda_buffer_type_alloc_buffer: CUDA_Host out of memory");
        return 1;
    }
    let libres = tenseurs
        .iter()
        .filter(|un| un.s_arrondit() && un.genre.ends_with("f16"));
    for (rang, un) in libres.enumerate() {
        attendre(regle);
        let (nom, perte, numero) = (&un.nom, perte(rang), rang + 1);
        eprintln!("3.36.688.252 I probe_tensors: [{numero:>4}] {nom:<40} q2_K   {perte:.6e} ±1.491822e-04");
    }
    u8::from(std::fs::write(sortie, "importance et essais").is_err())
}

/// L'état que `llama-quantize --state-file` garde : l'erreur de chaque type, quatre fois plus grande à chaque bit de moins.
fn noter(tenseurs: &[Tenseur], etat: &Path, regle: &Value) -> bool {
    let libres: Vec<&Tenseur> = tenseurs.iter().filter(|un| un.s_arrondit()).collect();
    let mut octets = 0x444B_4C2D_5631_u64.to_le_bytes().to_vec();
    octets.extend([0; 8]);
    octets.extend((libres.len() as u64).to_le_bytes());
    for un in libres {
        attendre(regle);
        eprintln!(
            "\ttarget_bpw_type: - processing tensor {:>45} \t(     65536 elements)",
            un.nom
        );
        octets.extend((un.nom.len() as u32).to_le_bytes());
        octets.extend(un.nom.as_bytes());
        octets.extend((TYPES.len() as u64 - 2).to_le_bytes());
        octets.extend([0; 20]);
        for (_, numero, bloc, taille) in &TYPES[2..] {
            let bits = *taille as f64 * 8.0 / *bloc as f64;
            octets.extend(numero.to_le_bytes());
            octets.extend([0; 12]);
            octets.extend((if bits < 16.0 { 4f64.powf(-bits) } else { 0.0 }).to_le_bytes());
        }
    }
    std::fs::write(etat, octets).is_ok()
}

/// Son choix pour un fichier de cette taille : tout au plus léger, puis un cran de plus à chacun, le dernier d'abord, tant qu'il y a la
/// place.
fn viser(tenseurs: &[Tenseur], taille: u64) -> Vec<Tenseur> {
    let echelle: Vec<&'static str> = TYPES[2..].iter().rev().map(|un| un.0).collect();
    let mut choisis: Vec<Tenseur> = tenseurs.to_vec();
    let libre = |un: &&mut Tenseur| un.s_arrondit();
    choisis.iter_mut().filter(libre).for_each(|un| un.genre = echelle[0]);
    let mut pese: u64 = choisis.iter().map(Tenseur::octets).sum();
    for genre in &echelle[1..] {
        for un in choisis.iter_mut().rev().filter(libre) {
            let plus = Tenseur { genre, ..un.clone() };
            if pese - un.octets() + plus.octets() <= taille {
                pese = pese - un.octets() + plus.octets();
                *un = plus;
            }
        }
    }
    choisis
}

fn arrondir(arguments: &[String], regle: &Value) -> u8 {
    let libres: Vec<&str> = {
        let mut restent = arguments.iter().map(String::as_str).peekable();
        let mut libres = Vec::new();
        while let Some(un) = restent.next() {
            match un {
                "--dry-run" | "--allow-requantize" => {}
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
    if let Some(etat) = valeur(arguments, "--state-file").map(Path::new)
        && !etat.exists()
        && !noter(&tenseurs, etat, regle)
    {
        return 1;
    }
    if arguments.iter().any(|un| un == "--dry-run") {
        let visee = valeur(arguments, "--target-size").and_then(|taille| taille.parse().ok());
        // Un mélange connu : la même précision partout, celle de son nom.
        let partout = |nom: &str| {
            let sien = TYPES
                .iter()
                .find(|(genre, ..)| nom.to_lowercase().starts_with(&genre.to_lowercase()));
            let genre = sien.map_or("q8_0", |(genre, ..)| genre);
            tenseurs.iter().map(|un| Tenseur { genre, ..un.clone() }).collect()
        };
        let choisis = match (visee, libres.get(1)) {
            (Some(taille), _) => viser(&tenseurs, taille),
            (None, melange) => partout(melange.unwrap_or(&"Q8_0")),
        };
        for (rang, (un, vers)) in tenseurs.iter().zip(&choisis).enumerate() {
            let taille = mio(un.octets());
            let suite = if un.s_arrondit() && vers.genre != un.genre {
                format!(
                    "size = {taille:.2} MiB -> {:.2} MiB ({})",
                    mio(vers.octets()),
                    vers.genre
                )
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
    let encore = |(un, vers): (&Tenseur, &Tenseur)| un.genre == "q8_0" && vers.genre != un.genre;
    if tenseurs.iter().zip(&ecrits).any(encore) && !arguments.iter().any(|un| un == "--allow-requantize") {
        eprintln!("llama_model_quantize: failed to quantize: requantizing from type q8_0 is disabled");
        return 1;
    }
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
