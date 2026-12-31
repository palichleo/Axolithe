//! Un LoRA de LLM tel que son auteur le publie : ses poids en safetensors, et `adapter_config.json` à côté. llama.cpp ne lit
//! que le GGUF qu'on en prépare une fois (`runner/lora_to_gguf.py`, `chantier`), rangé à côté de lui et marqué de son
//! empreinte : l'original remplacé, il se refait.
//!
//! Ce que llama.cpp ne sait pas appliquer se lit dans ses réglages et dans les noms de ses tenseurs, avant tout travail : une
//! autre méthode qu'un LoRA, une partie remplacée en entier, un modèle de départ retouché. Aucun nom de modèle n'est connu ici.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use axolithe_core::{Code, Probleme};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use super::{Base, entete, est_un_lora, mot};
use crate::{fichiers, origine};

pub const REGLAGES: &str = "adapter_config.json";
const POIDS: &str = "adapter_model.safetensors";
const ANCIENS_POIDS: &str = "adapter_model.bin";
/// D'où vient un GGUF préparé : le nom de ses poids quand ils sont à côté de lui, sinon leur chemin.
pub const SOURCE: &str = "axolithe.poids";

/// Les façons de choisir les premiers poids qui laissent le modèle tel qu'il est. Les autres (PiSSA, OLoRA, LoftQ…) corrigent un
/// modèle retouché au départ, que personne n'a ici.
const DEPARTS: [&str; 3] = ["gaussian", "eva", "orthogonal"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Livre {
    pub poids: PathBuf,
    /// Ce que l'utilisateur en lit : son dossier, ou son fichier quand l'auteur lui a donné un nom.
    pub nom: String,
}

/// Ce qu'il dit de lui, une fois qu'il se laisse préparer.
#[derive(Debug, Clone)]
pub struct Lu {
    pub reglages: Map<String, Value>,
    /// Ce que pèsera le GGUF : ses poids en 32 bits, comme le convertisseur les écrit.
    pub octets: u64,
    /// Les deux côtés de chaque matrice qu'il corrige.
    cotes: Vec<[u64; 2]>,
}

impl Livre {
    /// Celui que désigne ce fichier, ses poids ou ses réglages ; rien : ce n'en est pas un.
    pub fn de(chemin: &Path) -> Option<Livre> {
        let nom_du_fichier = chemin.file_name()?.to_string_lossy();
        let poids = if nom_du_fichier.eq_ignore_ascii_case(REGLAGES) {
            let [neufs, anciens] = [POIDS, ANCIENS_POIDS].map(|nom| chemin.with_file_name(nom));
            if !neufs.is_file() && anciens.is_file() {
                anciens
            } else {
                neufs
            }
        } else {
            let fin = chemin.extension()?.to_string_lossy().to_lowercase();
            ["safetensors", "bin"].contains(&&*fin).then(|| chemin.to_path_buf())?
        };
        let tige = |chemin: &Path| chemin.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let dossier = poids.parent().and_then(Path::file_name);
        let nom = match dossier {
            Some(dossier) if tige(&poids) == tige(Path::new(POIDS)) => dossier.to_string_lossy().into_owned(),
            Some(_) | None => tige(&poids),
        };
        Some(Livre { poids, nom })
    }

    /// Celui dont ce GGUF a été préparé, s'il est encore là.
    pub fn d_ou_vient(prepare: &Path) -> Option<Livre> {
        let source = mot(&entete(prepare)?.metadonnees, SOURCE);
        // (Un chemin entier remplace le dossier.)
        let poids = prepare
            .parent()?
            .join(Some(source).filter(|source| !source.is_empty())?);
        poids.is_file().then(|| Livre::de(&poids)).flatten()
    }

    pub fn reglages(&self) -> PathBuf {
        self.poids.with_file_name(REGLAGES)
    }

    pub(super) fn dossier(&self) -> &Path {
        self.poids.parent().unwrap_or(&self.poids)
    }

    pub(super) fn refus(&self, code: Code) -> Probleme {
        Probleme::new(code).avec("nom", &self.nom)
    }

    /// Lu, ou pourquoi le moteur ne saura pas s'en servir.
    pub fn lire(&self) -> Result<Lu, Probleme> {
        let manque = |fichier: &Path| {
            let nom = fichier.file_name().unwrap_or_default().to_string_lossy();
            self.refus(Code::LlmLoraSansFichier).avec("fichier", nom)
        };
        if !self.poids.is_file() {
            return Err(manque(&self.poids));
        }
        if !self.reglages().is_file() {
            return Err(manque(&self.reglages()));
        }
        if self
            .poids
            .extension()
            .is_some_and(|fin| fin.eq_ignore_ascii_case("bin"))
        {
            return Err(self.refus(Code::LlmLoraAncien));
        }
        let abime = || self.refus(Code::LlmLoraAbime);
        let texte = fs::read(self.reglages()).map_err(Probleme::interne)?;
        let reglages: Map<String, Value> = serde_json::from_slice(&texte).map_err(|_| abime())?;
        self.a_la_portee(&reglages)?;
        let lue = fichiers::entete(&self.poids).map_err(|refus| abime().cause(refus.0))?;
        if fs::metadata(&self.poids).map_or(0, |infos| infos.len()) < lue.fin {
            return Err(abime());
        }
        let mut paires: BTreeMap<&str, [Option<Vec<u64>>; 2]> = BTreeMap::new();
        for (nom, tenseur) in &lue.tenseurs {
            let en_cause = |code| Err(self.refus(code).avec("tenseur", nom));
            match Partie::de(nom) {
                Partie::Moitie(cible, cote) => {
                    let forme = tenseur.forme.as_array().into_iter().flatten();
                    paires.entry(cible).or_default()[cote] = Some(forme.filter_map(Value::as_u64).collect());
                }
                Partie::Dora => return Err(self.refus(Code::LlmLoraGenre).avec("genre", "DoRA")),
                Partie::DuModele => {}
                Partie::Entiere => return en_cause(Code::LlmLoraRemplace),
            }
        }
        let (mut octets, mut cotes) = (0, Vec::new());
        for (cible, paire) in &paires {
            let [Some(a), Some(b)] = paire else {
                return Err(self.refus(Code::LlmLoraIncomplet).avec("tenseur", *cible));
            };
            let (&[rang, entree], &[sortie, sien]) = (&a[..], &b[..]) else {
                return Err(self.refus(Code::LlmLoraRemplace).avec("tenseur", *cible));
            };
            if rang != sien || rang == 0 {
                return Err(self.refus(Code::LlmLoraIncomplet).avec("tenseur", *cible));
            }
            octets += (rang * entree + sortie * sien) * size_of::<f32>() as u64;
            cotes.push([entree, sortie]);
        }
        if cotes.is_empty() {
            return Err(self.refus(Code::LlmLoraVide));
        }
        Ok(Lu {
            reglages,
            octets,
            cotes,
        })
    }

    /// Ce que ses réglages demandent est-il ce que llama.cpp fait : ajouter B·A à une matrice ?
    fn a_la_portee(&self, reglages: &Map<String, Value>) -> Result<(), Probleme> {
        let genre = |genre: &str| Err(self.refus(Code::LlmLoraGenre).avec("genre", genre));
        let dit = |cle: &str| reglages.get(cle).filter(|valeur| dit_quelque_chose(valeur));
        let texte = |cle: &str| dit(cle).and_then(Value::as_str);
        if let Some(autre) = texte("peft_type").filter(|autre| !autre.eq_ignore_ascii_case("lora")) {
            return genre(autre);
        }
        for (cle, nom) in [("use_dora", "DoRA"), ("use_qalora", "QA-LoRA")] {
            if dit(cle).is_some() {
                return genre(nom);
            }
        }
        if let Some(depart) = texte("init_lora_weights").filter(|depart| !DEPARTS.contains(depart)) {
            return genre(&format!("LoRA {depart}"));
        }
        if dit("alora_invocation_tokens").or(dit("invocation_string")).is_some() {
            return Err(self.refus(Code::LlmLoraAlora));
        }
        let biais = texte("bias")
            .filter(|biais| *biais != "none")
            .map(|_| "bias".to_string());
        let en_entier = [
            "modules_to_save",
            "trainable_token_indices",
            "layer_replication",
            "lora_bias",
        ];
        let premier = |cle: &&str| {
            let parties = dit(cle)?.as_array().and_then(|parties| parties.first()?.as_str());
            Some(parties.unwrap_or(cle).to_string())
        };
        match biais.or_else(|| en_entier.iter().find_map(premier)) {
            Some(partie) => Err(self.refus(Code::LlmLoraRemplace).avec("tenseur", partie)),
            None => Ok(()),
        }
    }

    /// Peut-il aller à ce modèle ? Une matrice d'un LLM a toujours sa largeur d'un côté : aucune des siennes ne l'a, il est fait
    /// pour un autre. Le reste se vérifie sur le GGUF préparé, tenseur par tenseur.
    pub fn convient(&self, lu: &Lu, base: &Base) -> Result<(), Probleme> {
        match base.largeur() {
            Some(largeur) if !lu.cotes.iter().flatten().any(|cote| *cote == largeur) => Err(self.d_un_autre(lu, "")),
            Some(_) | None => Ok(()),
        }
    }

    /// Il est fait pour un autre modèle : celui qu'il nomme, ou `sinon`.
    pub fn d_un_autre(&self, lu: &Lu, sinon: &str) -> Probleme {
        let nomme = lu.modele().rsplit(['/', '\\']).find(|partie| !partie.is_empty());
        self.refus(Code::LlmLoraAutreModele)
            .avec("architecture", nomme.unwrap_or(sinon))
    }

    /// Ce qui le reconnaît, ses réglages compris : la même force vient des deux.
    pub(super) fn preuve(&self) -> std::io::Result<String> {
        origine::preuve(&[self.poids.clone(), self.reglages()])
    }

    /// Ce GGUF a-t-il été préparé de lui, tel qu'il est encore ? Copié ailleurs, sa date change : ses octets décident.
    pub fn est_a_jour(&self, prepare: &Path) -> bool {
        let Some(lu) = entete(prepare).filter(|lu| lu.entier && est_un_lora(lu)) else {
            return false;
        };
        let dite = mot(&lu.metadonnees, origine::ORIGINAL);
        let siens = [self.poids.clone(), self.reglages()];
        let Some((empreinte, etat)) = dite.split_once('-') else {
            return false;
        };
        origine::etat(&siens).is_ok_and(|sien| sien == etat)
            || origine::empreinte(&siens).is_ok_and(|sienne| sienne == empreinte)
    }

    /// Le dossier de secours où se range ce qu'on prépare d'un dossier qui ne s'écrit pas.
    fn a_part(&self, secours: &Path) -> PathBuf {
        let somme = Sha256::digest(self.poids.to_string_lossy().as_bytes());
        secours.join(hex::encode(&somme[..8]))
    }

    /// Les deux endroits de son GGUF, à côté de lui d'abord : à son nom, ou au suivant quand ce nom est celui d'un autre fichier.
    pub(super) fn places(&self, secours: &Path) -> [PathBuf; 2] {
        [self.dossier().to_path_buf(), self.a_part(secours)].map(|dossier| {
            origine::place(dossier.join(format!("{}.gguf", self.nom)), |fichier| {
                Livre::d_ou_vient(fichier).is_some_and(|source| source.poids == self.poids)
            })
        })
    }

    /// Son GGUF, déjà préparé et encore bon.
    pub fn pret(&self, secours: &Path) -> Option<PathBuf> {
        self.places(secours).into_iter().find(|place| self.est_a_jour(place))
    }
}

impl Lu {
    /// Le modèle dont il part, tel qu'il le nomme : une page de Hugging Face, ou un dossier de qui l'a fait.
    pub fn modele(&self) -> &str {
        self.reglages
            .get("base_model_name_or_path")
            .and_then(Value::as_str)
            .unwrap_or_default()
    }
}

/// Un réglage absent, éteint ou vide ne demande rien.
fn dit_quelque_chose(valeur: &Value) -> bool {
    match valeur {
        Value::Null | Value::Bool(false) => false,
        Value::String(texte) => !texte.is_empty(),
        Value::Array(liste) => !liste.is_empty(),
        Value::Object(objet) => !objet.is_empty(),
        Value::Bool(true) | Value::Number(_) => true,
    }
}

/// Ce qu'est un tenseur du fichier, d'après son nom.
enum Partie<'a> {
    /// `A` (0) ou `B` (1) de cette matrice.
    Moitie(&'a str, usize),
    /// Ce qui fait d'un LoRA un DoRA.
    Dora,
    /// Une copie de ce que le modèle a déjà.
    DuModele,
    /// Autre chose : une matrice entière, un biais.
    Entiere,
}

impl Partie<'_> {
    fn de(nom: &str) -> Partie<'_> {
        if nom.contains(".base_layer.") {
            return Partie::DuModele;
        }
        let Some((cible, suite)) = nom.rsplit_once(".lora_") else {
            // Les normes qu'un fichier de mergekit recopie : llama.cpp les passe, comme dans un GGUF (`Base::accepte`).
            let norme = nom.ends_with("norm.weight");
            return if norme { Partie::DuModele } else { Partie::Entiere };
        };
        let suite = suite.strip_prefix("embedding_").unwrap_or(suite);
        let (cote, reste) = suite.split_once('.').unwrap_or((suite, ""));
        match cote {
            "magnitude_vector" => Partie::Dora,
            "A" | "B" if reste != "bias" && !reste.ends_with(".bias") => {
                Partie::Moitie(cible, usize::from(cote == "B"))
            }
            _ => Partie::Entiere,
        }
    }
}

#[cfg(test)]
mod essais;
