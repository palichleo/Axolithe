//! Les petits modèles que des auteurs livrent à part du leur, et qui en devinent les mots suivants : un fichier DFLASH, ou
//! une tête MTP. Ils sont posés à côté du modèle, ou dans le dossier des devineurs (`arbre::DEVINEURS`). Leur en-tête dit
//! pour qui ils sont faits : la même largeur de mots, autant de mots au vocabulaire, et des couches lues (`dflash.target_layers`)
//! que ce modèle a, ou la même architecture pour une tête. Leur nom ne sert qu'à départager.

use std::cmp::Reverse;
use std::path::{Path, PathBuf};

use axolithe_core::{Code, Probleme};
use serde_json::Value;

use super::mtp::{Garde, LOT, nombre, par_jeton};
use super::nature::{Fiche, Nature, fiche};
use super::{LIMITE_ENTETE, defaut, entete};
use crate::moe;
use crate::reglages::Dflash;

/// L'architecture qu'il dit.
pub const ARCHITECTURE: &str = "dflash";

/// Ce que llama.cpp en lit en un calcul (`--ubatch-size`), tant que personne ne le change.
const CALCUL: f64 = 512.0;

/// Ce fichier devine-t-il les mots de `lui` ?
fn va_a(lui: &Fiche, fichier: &Fiche) -> bool {
    let memes_mots = lui
        .vocabulaire
        .zip(fichier.vocabulaire)
        .is_none_or(|(un, autre)| un == autre);
    lui.largeur.is_some()
        && fichier.largeur == lui.largeur
        && memes_mots
        && if fichier.tete {
            fichier.architecture == lui.architecture
                || fichier.architecture.strip_suffix("-assistant") == Some(&lui.architecture)
        } else {
            !fichier.visees.is_empty()
                && fichier
                    .visees
                    .iter()
                    .all(|visee| lui.couches.is_some_and(|couches| *visee < couches))
        }
}

/// Le devineur de `modele` : le DFLASH que l'utilisateur a choisi s'il peut servir, sinon rien ; sans choix, celui qui est
/// trouvé à côté de lui ou dans les dossiers `devineurs`.
pub fn sien(modele: &Path, choisi: &Dflash, devineurs: &[PathBuf]) -> Option<PathBuf> {
    match choisi {
        Dflash::Auto => trouver(modele, devineurs),
        Dflash::Choisi(chemin) => {
            let chemin = PathBuf::from(chemin);
            convient(modele, &chemin).is_ok().then_some(chemin)
        }
    }
}

/// `fichier` peut-il deviner les mots de `modele` ? Sinon, pourquoi.
pub fn convient(modele: &Path, fichier: &Path) -> Result<(), Probleme> {
    let sienne = fiche(fichier);
    if sienne.nature == Nature::Inconnue {
        return Err(Probleme::new(Code::GgufInvalide).avec("chemin", fichier.to_string_lossy()));
    }
    let code = if sienne.visees.is_empty() {
        Code::DflashAttendu
    } else if !va_a(&fiche(modele), &sienne) {
        Code::DflashAutreModele
    } else if defaut(fichier).is_some() {
        Code::DflashAbime
    } else {
        return Ok(());
    };
    let nom = fichier.file_name().unwrap_or_default().to_string_lossy();
    Err(Probleme::new(code).avec("nom", nom))
}

/// Le devineur fait pour `modele`, posé à côté de lui ou dans les dossiers `devineurs` ; de plusieurs, un DFLASH avant une
/// tête MTP, puis celui de son nom, puis le plus léger.
pub fn trouver(modele: &Path, devineurs: &[PathBuf]) -> Option<PathBuf> {
    pour(&fiche(modele), modele, devineurs)
}

/// Le même, d'un modèle qui n'a pas encore d'en-tête : `lui`, ce que le sien dirait ; `modele`, où il est.
pub fn pour(lui: &Fiche, modele: &Path, devineurs: &[PathBuf]) -> Option<PathBuf> {
    lui.largeur?;
    let siens = modele
        .parent()
        .into_iter()
        .chain(devineurs.iter().map(PathBuf::as_path))
        .filter_map(|dossier| std::fs::read_dir(dossier).ok())
        .flatten()
        .filter_map(Result::ok)
        .map(|entree| entree.path())
        .filter(|chemin| chemin.extension().is_some_and(|fin| fin.eq_ignore_ascii_case("gguf")))
        .filter(|chemin| va_a(lui, &fiche(chemin)));
    let nom = nom_en_bas(modele);
    siens.max_by_key(|chemin| {
        let octets = std::fs::metadata(chemin).map_or(u64::MAX, |infos| infos.len());
        (
            !fiche(chemin).tete,
            en_commun(&nom, &nom_en_bas(chemin)),
            Reverse((octets, chemin.clone())),
        )
    })
}

fn nom_en_bas(chemin: &Path) -> String {
    chemin.file_stem().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// Les lettres par lesquelles commencent le nom du modèle et celui que porte son devineur (« dflash-Muse-9B-Q4 »,
/// « Muse-9B.dflash », « mtp-Muse-9B », « Muse-9B-assistant »).
fn en_commun(modele: &str, devineur: &str) -> usize {
    let marques = devineur
        .replace(ARCHITECTURE, "|")
        .replace("mtp", "|")
        .replace("assistant", "|");
    let porte = marques
        .split('|')
        .map(|part| part.trim_matches(['-', '_', '.', ' ']))
        .find(|part| !part.is_empty())
        .unwrap_or_default();
    modele
        .chars()
        .zip(porte.chars())
        .take_while(|(un, autre)| un == autre)
        .count()
}

/// Ce qu'il prend sur la carte en plus de son modèle, en octets : ses poids, sa mémoire de `contexte` jetons, gardée en
/// 16 bits (une couche à fenêtre glissante d'un DFLASH n'en garde que sa fenêtre, à chacune des `places` qui se la
/// partagent), et ce qu'il lit des couches du modèle, ou les tampons d'une tête MTP. Rien : il n'est pas entier.
pub fn octets(fichier: &Path, contexte: u32, places: u16) -> Option<f64> {
    if defaut(fichier).is_some() {
        return None;
    }
    let lu = entete(fichier, LIMITE_ENTETE)?;
    let (jetons, pese) = (f64::from(contexte), Garde::Seize.pese());
    if fiche(fichier).tete {
        let dit = |cle: &str| nombre(&lu.architecture, &lu.metadonnees, cle);
        let memoire = dit("nextn_predict_layers")? * par_jeton(&lu.architecture, &lu.metadonnees) * pese * jetons;
        return Some(lu.taille as f64 + memoire + moe::tampons(dit("embedding_length")?, jetons));
    }
    let dit = |cle: &str| nombre(ARCHITECTURE, &lu.metadonnees, cle);
    let liste = |cle: &str| {
        lu.metadonnees
            .get(&format!("{ARCHITECTURE}.{cle}"))
            .and_then(Value::as_array)
    };
    let couches = dit("block_count")?;
    let glissantes = liste("attention.sliding_window_pattern").map_or(0.0, |couches| {
        couches.iter().filter(|glisse| **glisse == Value::Bool(true)).count() as f64
    });
    let fenetre =
        dit("attention.sliding_window").map_or(jetons, |fenetre| (fenetre * f64::from(places) + CALCUL).min(jetons));
    let gardes = glissantes * fenetre + (couches - glissantes).max(0.0) * jetons;
    let visees = liste("target_layers").map_or(0.0, |visees| visees.len() as f64);
    let lues = visees * dit("embedding_length")? * 4.0 * LOT;
    Some(lu.taille as f64 + gardes * par_jeton(ARCHITECTURE, &lu.metadonnees) * pese + lues)
}

#[cfg(test)]
mod essais {
    use super::super::JETONS;
    use super::super::lecteur::fabrique::*;
    use super::super::nature::essais::{assistant, avec, dflash, modele, projecteur, tete_a_part};
    use super::*;

    #[test]
    fn le_sien_se_reconnait_a_son_en_tete_et_son_nom_departage() {
        let dossier = tempfile::tempdir().unwrap();
        let poser = |nom: &str, octets: &[u8]| {
            let chemin = dossier.path().join(nom);
            std::fs::write(&chemin, octets).unwrap();
            chemin
        };
        let lourd = |mut octets: Vec<u8>, plus: usize| {
            octets.resize(octets.len() + plus, 0);
            octets
        };
        let q4 = poser("Muse-9B-INT4-Q4.gguf", &modele("muse", 4096));
        let q8 = poser("Muse-9B-Q8_0.gguf", &modele("muse", 4096));
        poser("mmproj-F16.gguf", &projecteur(4096, 27));
        assert_eq!(trouver(&q4, &[]), None);
        // D'une autre largeur, ou qui lit une couche que ce modèle n'a pas (il en a 32) : pas pour lui.
        poser("dflash-Muse-9B-INT4-Q4.gguf", &dflash(2048, &[2, 14]));
        poser("dflash-Muse-9B.gguf", &dflash(4096, &[2, 32]));
        assert_eq!(trouver(&q4, &[]), None);
        // Le seul qui va, quel que soit son nom.
        let seul = poser("autre-chose.gguf", &lourd(dflash(4096, &[2, 31]), 64));
        assert_eq!(trouver(&q4, &[]), Some(seul.clone()));
        // Plusieurs : le plus léger, sauf quand un nom en désigne un.
        let leger = poser("devineur.gguf", &dflash(4096, &[2, 31]));
        assert_eq!(trouver(&q4, &[]), Some(leger));
        let sien = poser("Muse-9B-Q8_0.DFlash.gguf", &lourd(dflash(4096, &[2, 31]), 512));
        assert_eq!(trouver(&q8, &[]), Some(sien.clone()));
        let du_q4 = poser("dflash-Muse-9B-INT4-Q8.gguf", &lourd(dflash(4096, &[2, 31]), 512));
        assert_eq!((trouver(&q4, &[]), trouver(&q8, &[])), (Some(du_q4), Some(sien)));
        assert_eq!(trouver(&dossier.path().join("absent.gguf"), &[]), None);
    }

    #[test]
    fn celui_que_l_utilisateur_choisit_est_verifie_et_seul_pris() {
        let dossier = tempfile::tempdir().unwrap();
        let ailleurs = dossier.path().join("ailleurs");
        std::fs::create_dir(&ailleurs).unwrap();
        let poser = |chemin: PathBuf, octets: &[u8]| {
            std::fs::write(&chemin, octets).unwrap();
            chemin
        };
        let lui = poser(dossier.path().join("m.gguf"), &modele("muse", 4096));
        let a_cote = poser(dossier.path().join("dflash-m.gguf"), &dflash(4096, &[2, 14]));
        let choisi = poser(ailleurs.join("autre.gguf"), &dflash(4096, &[2, 31]));
        let choix = |chemin: &Path| Dflash::Choisi(chemin.to_string_lossy().into_owned());
        assert_eq!(sien(&lui, &Dflash::Auto, &[]), Some(a_cote));
        assert_eq!(sien(&lui, &choix(&choisi), &[]), Some(choisi.clone()));
        let coupe = dflash(4096, &[2, 31]);
        for (nom, octets, code) in [
            ("vision.gguf", projecteur(4096, 27), Code::DflashAttendu),
            ("large.gguf", dflash(2048, &[2, 14]), Code::DflashAutreModele),
            ("profond.gguf", dflash(4096, &[2, 32]), Code::DflashAutreModele),
            ("coupe.gguf", coupe[..coupe.len() - 64].to_vec(), Code::DflashAbime),
            ("rien.gguf", b"rien".to_vec(), Code::GgufInvalide),
        ] {
            let refuse = poser(ailleurs.join(nom), &octets);
            assert_eq!(convient(&lui, &refuse).unwrap_err().code, code, "{nom}");
            // Jamais remplacé en silence par celui d'à côté.
            assert_eq!(sien(&lui, &choix(&refuse), &[]), None, "{nom}");
        }
        assert_eq!(sien(&lui, &choix(&ailleurs.join("absent.gguf")), &[]), None);
    }

    /// Le dossier des devineurs sert à chaque LLM que ses fichiers devinent, reconnu à leur en-tête.
    #[test]
    fn un_devineur_du_dossier_va_a_ceux_qu_il_devine_et_a_eux_seuls() {
        let dossier = tempfile::tempdir().unwrap();
        let poser = |nom: &str, octets: &[u8]| {
            let chemin = dossier.path().join(nom);
            std::fs::create_dir_all(chemin.parent().unwrap()).unwrap();
            std::fs::write(&chemin, octets).unwrap();
            chemin
        };
        let devineurs = [dossier.path().join("mtp_dflash")];
        let qwen = poser("LLMs/Qwen.gguf", &modele("qwen35", 4096));
        let frere = poser("LLMs/Qwen-Q8.gguf", &modele("qwen35", 4096));
        let gemma = poser("LLMs/Gemma.gguf", &modele("gemma4", 2048));
        let trouve = |lui: &Path| trouver(lui, &devineurs);
        assert_eq!(trouve(&qwen), None, "pas encore de dossier");
        // Une tête MTP d'une autre architecture, puis d'une autre largeur : à personne ici.
        poser("mtp_dflash/mtp-llama.gguf", &tete_a_part("llama", 4096));
        poser("mtp_dflash/mtp-etroite.gguf", &tete_a_part("qwen35", 1024));
        assert_eq!((trouve(&qwen), trouve(&gemma)), (None, None));
        let tete = poser("mtp_dflash/mtp-Qwen.gguf", &tete_a_part("qwen35", 4096));
        let sienne = poser("mtp_dflash/gemma-assistant.gguf", &assistant("gemma4", 2048));
        assert_eq!(trouve(&qwen), Some(tete.clone()));
        assert_eq!(trouve(&frere), Some(tete.clone()));
        assert_eq!(trouve(&gemma), Some(sienne));
        // Un DFLASH passe avant une tête MTP ; choisi à la main, le sien gagne toujours.
        let dflash_du_dossier = poser("mtp_dflash/devine.gguf", &dflash(4096, &[2, 14]));
        assert_eq!(trouve(&qwen), Some(dflash_du_dossier.clone()));
        assert_eq!(trouve(&gemma).unwrap().file_name().unwrap(), "gemma-assistant.gguf");
        let choisi = poser("ailleurs/choisi.gguf", &dflash(4096, &[3]));
        let choix = Dflash::Choisi(choisi.to_string_lossy().into_owned());
        assert_eq!(sien(&qwen, &choix, &devineurs), Some(choisi));
        assert_eq!(sien(&qwen, &Dflash::Auto, &devineurs), Some(dflash_du_dossier));
        // Posé à côté du modèle, son nom le désigne avant ceux du dossier.
        let a_cote = poser("LLMs/dflash-Qwen.gguf", &dflash(4096, &[2, 14]));
        assert_eq!(trouve(&qwen), Some(a_cote));
    }

    /// Deux modèles de même largeur, au vocabulaire différent : le devineur de l'un ne va pas à l'autre. Le nom du découpage, lui,
    /// change d'un auteur à l'autre pour les mêmes mots : Glimmer et son DFLASH (27/12, cinq fois moins vite sans lui).
    #[test]
    fn un_devineur_d_un_autre_vocabulaire_n_est_pas_pour_lui() {
        let dossier = tempfile::tempdir().unwrap();
        let devineurs = [dossier.path().to_path_buf()];
        let lui = dossier.path().join("llama.gguf");
        let mots = |combien: u64| {
            let mut liste = u32(8);
            liste.extend(u64(combien));
            liste.extend((0..combien).flat_map(|numero| texte(&numero.to_string())));
            (JETONS.to_string(), 9, liste)
        };
        let fait_pour = |decoupage: &str, combien: u64| {
            let entete = avec(
                &[
                    paire_texte("general.architecture", "llama"),
                    paire_u32("llama.embedding_length", 4096),
                    paire_u32("llama.block_count", 32),
                    paire_texte("tokenizer.ggml.model", "gpt2"),
                    paire_texte("tokenizer.ggml.pre", decoupage),
                    mots(combien),
                ],
                "token_embd.weight",
            );
            std::fs::write(&lui, entete).unwrap();
            trouver(&lui, &devineurs).is_some()
        };
        let devine = avec(
            &[
                paire_texte("general.architecture", "dflash"),
                paire_u32("dflash.embedding_length", 4096),
                liste_de_couches(&[2, 14]),
                paire_texte("tokenizer.ggml.model", "gpt2"),
                paire_texte("tokenizer.ggml.pre", "llama4"),
                mots(5000),
            ],
            "fc.weight",
        );
        std::fs::write(dossier.path().join("dflash.gguf"), devine).unwrap();
        assert!(fait_pour("llama4", 5000));
        assert!(fait_pour("inkling2", 5000));
        assert!(!fait_pour("llama4", 4000));
    }

    fn liste_de_couches(couches: &[u32]) -> Paire {
        let mut octets = u32(4);
        octets.extend(u64(couches.len() as u64));
        octets.extend(couches.iter().flat_map(|couche| u32(*couche)));
        ("dflash.target_layers".into(), 9, octets)
    }

    /// Ses poids et la mémoire de sa couche.
    #[test]
    fn la_place_d_une_tete_livree_a_part_compte_ses_poids_et_sa_memoire() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("mtp.gguf");
        let tete = tete_a_part("qwen35", 4096);
        std::fs::write(&chemin, &tete).unwrap();
        let prise = |contexte| super::octets(&chemin, contexte, 1).unwrap();
        assert!(prise(8192) > tete.len() as f64);
        assert!(prise(32_768) > prise(8192));
    }

    /// Les nombres de celui de Muse Glimmer 1.5 (30B), sans ses 1,75 Gio de poids : 312 Mio de plus.
    #[test]
    fn sa_place_compte_sa_memoire_et_ce_qu_il_lit() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("dflash.gguf");
        let liste = |cle: &str, genre: u32, valeurs: &[Vec<u8>]| -> Paire {
            let mut octets = u32(genre);
            octets.extend(u64(valeurs.len() as u64));
            octets.extend(valeurs.concat());
            (format!("dflash.{cle}"), 9, octets)
        };
        let visees: Vec<Vec<u8>> = [2, 14, 26, 38, 50].map(u32).to_vec();
        let mut paires = vec![
            paire_texte("general.architecture", "dflash"),
            paire_u32("dflash.block_count", 5),
            paire_u32("dflash.embedding_length", 6656),
            paire_u32("dflash.attention.head_count", 32),
            paire_u32("dflash.attention.head_count_kv", 8),
            paire_u32("dflash.attention.key_length", 128),
            paire_u32("dflash.attention.value_length", 128),
            liste("target_layers", 4, &visees),
        ];
        let en_plus = |paires: &[Paire], contexte| {
            let octets = avec(paires, "fc.weight");
            std::fs::write(&chemin, &octets).unwrap();
            octets_en_mio(super::octets(&chemin, contexte, 1).unwrap() - octets.len() as f64)
        };
        assert_eq!(en_plus(&paires, 32_768), 260 + 640);
        paires.push(paire_u32("dflash.attention.sliding_window", 2048));
        paires.push(liste("attention.sliding_window_pattern", 7, &vec![vec![1]; 5]));
        assert_eq!(en_plus(&paires, 32_768), 260 + 50);
        assert_eq!(en_plus(&paires, 1024), 260 + 20);
        // Trois places : trois fenêtres.
        let a = |places| super::octets(&chemin, 32_768, places).unwrap();
        assert_eq!(octets_en_mio(a(3) - a(1)), 80);
        // Un téléchargement interrompu.
        std::fs::write(&chemin, &avec(&paires, "fc.weight")[..64]).unwrap();
        assert_eq!(super::octets(&chemin, 8192, 1), None);
    }

    fn octets_en_mio(octets: f64) -> u64 {
        (octets / 1024.0 / 1024.0).round() as u64
    }
}
