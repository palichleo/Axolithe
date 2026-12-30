//! Une version que le Lab dit « tient » s'ouvre entière, sa vision et ce qui devine ses mots avec elle, sur la carte telle que les autres
//! programmes la laissent : le vrai lancement (`profils::placer`) juge ce que la prévision choisit. Ce que llama.cpp alloue alors est compté à
//! part, d'après ses sources et ses arguments : aucune carte ne déborde. De faux modèles, de fausses cartes : rien n'y vient d'un ordinateur.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use super::*;
use crate::besoin::Mesure;
use crate::gguf::Disposition;
use crate::gguf::mtp::{self, Garde};
use crate::lab::chat::{Etude, Original, Sort};
use crate::placement::{Memoire, Placement, Savoir, marge_de_carte};
use crate::profils::{self, Dense, Lancement};

/// Le fichier de la vision, 861 Mio : celui de Qwen 4.
const VISION: u64 = 861 << 20;
const COUCHES: usize = 40;
/// Ce qu'un moteur prend sur une carte à côté d'un modèle, quand il prend ce qui en est compté. (Mesuré avec CUDA : 150 Mio de plus au pire, que la
/// marge paie.)
const A_COTE: f64 = 256.0 * MIO;
/// Ce que ses tampons de calcul grossissent quand il enchaîne ses calculs sur plusieurs cartes (mesuré : de 1,3 à 1,6).
const ENCHAINES: f64 = 1.6;

/// Un modèle de chat inventé : quarante couches, une tête qui devine ses mots, une vision ; un mélange d'experts ou un modèle dense, avec ou
/// sans sortie à lui.
struct Faux {
    original: Original,
    entete: Map<String, Value>,
    notes: Notes,
    experts: bool,
}

impl Faux {
    fn new(experts: bool, sortie: bool) -> Faux {
        let mut formes: Vec<(String, u64, u64)> = vec![("token_embd".into(), 2048, 120_000)];
        if sortie {
            formes.push(("output".into(), 2048, 120_000));
        }
        for couche in 0..=COUCHES {
            let parties: &[(&str, u64, u64)] = if experts {
                &[
                    ("ffn_down_exps", 512, 1 << 19),
                    ("ffn_up_exps", 2048, 1 << 17),
                    ("attn_k", 2048, 512),
                    ("attn_output", 4096, 2048),
                    ("ffn_gate_inp", 2048, 256),
                ]
            } else {
                &[
                    ("ffn_down", 8192, 32_768),
                    ("ffn_up", 2048, 32_768),
                    ("attn_k", 2048, 512),
                    ("attn_output", 4096, 2048),
                    ("attn_q_a_norm", 256, 8),
                ]
            };
            formes.extend(
                parties
                    .iter()
                    .map(|(nom, a, b)| (format!("blk.{couche}.{nom}"), *a, *b)),
            );
        }
        formes.push((format!("blk.{COUCHES}.nextn.eh_proj"), 4096, 2048));
        let lignes = formes.iter().enumerate().map(|(rang, (nom, ligne, lignes))| {
            let (rang, tous) = (rang + 1, formes.len());
            format!(
                "[{rang}/{tous}] {nom}.weight - [ {ligne}, {lignes}, 1, 1], type = bf16, size = 1.00 MiB -> 0.53 MiB (q8_0)"
            )
        });
        let entete = json!({
            "faux.block_count": COUCHES + 1, "faux.nextn_predict_layers": 1, "faux.embedding_length": 2048,
            "faux.attention.head_count": 16, "faux.attention.head_count_kv": 2,
            "faux.attention.key_length": 256, "faux.attention.value_length": 256,
        });
        let mut faux = Faux {
            original: Original::lire(&lignes.collect::<Vec<_>>().join("\n")).unwrap(),
            entete: entete.as_object().cloned().unwrap(),
            notes: Notes::default(),
            experts,
        };
        let lue = faux.lue(|un| un.octets);
        faux.original = faux.original.clone().avec_sa_tete(|nom| mtp::sienne(&lue, nom));
        // Chaque tenseur a son prix : le partage remplit la place jusqu'au dernier petit.
        let prix = |(rang, un): (usize, &super::super::Tenseur)| {
            let fois = (un.valeurs as f64).sqrt() * (1.0 + (rang * 7 % 11) as f64);
            let types = [
                ("q2_K", 8.0),
                ("q3_K", 4.0),
                ("q4_K", 2.0),
                ("q5_K", 1.0),
                ("q6_K", 0.5),
                ("q8_0", 0.1),
            ];
            let siens = types.map(|(genre, perd)| (genre.to_string(), perd * fois * 1e-9));
            (un.nom.clone(), siens.to_vec())
        };
        faux.notes = Notes {
            mesuree: true,
            mesures: faux
                .original
                .tenseurs
                .iter()
                .enumerate()
                .map(prix)
                .collect::<HashMap<_, _>>(),
            ..Notes::default()
        };
        faux
    }

    /// Ce que le moteur lit d'un fichier dont chaque tenseur pèse tant.
    fn lue(&self, octets: impl Fn(&super::super::Tenseur) -> u64) -> Disposition {
        Disposition {
            architecture: "faux".into(),
            metadonnees: self.entete.clone(),
            tenseurs: self
                .original
                .tenseurs
                .iter()
                .map(|un| (un.nom.clone(), octets(un)))
                .collect(),
            taille: 0,
            fichiers: Vec::new(),
        }
    }

    /// Ce que le moteur compte d'un contexte : la conversation, et les tampons où une carte calcule.
    fn compte(&self, contexte: u32) -> Compte {
        Compte {
            contexte,
            octets: u64::from(contexte) * 13_600,
            calcul: (500 << 20) + u64::from(contexte) * 1500,
            tete: mtp::travail(&self.lue(|un| un.octets), contexte, Garde::Huit) as u64,
            ..Compte::default()
        }
    }

    /// Ce que le Lab prévoit pour une carte de cette taille (rien : la première de celles-là), à ce contexte.
    fn prevoir(&self, cartes: &[Memoire], go: Option<u64>, contexte: u32) -> Grille {
        let comptes = vec![self.compte(contexte)];
        let etude = Etude {
            original: self.original.clone(),
            comptes: comptes.clone(),
            ..Etude::default()
        };
        let devineur = Devineur::de(&etude, None).unwrap();
        let demande = Demande {
            sert: true,
            cartes,
            go,
            contexte,
            max: contexte,
            contextes: vec![contexte],
            comptes,
            projecteur: VISION,
            devineur: Some(&devineur),
            devine: true,
            versions: &[],
            commencees: &[],
            notes: Some(&self.notes),
            arrondi: Arrondi::Simple,
            connus: &BTreeMap::new(),
            suivie: None,
            outil: None,
            sans: &|_| String::new(),
        };
        prevoir(&Partage::new(self.original.clone(), Some(&self.notes)), &demande)
    }

    /// La version qu'il ferait pour cette carte, si elle tient ; et si la place y a choisi ses types.
    fn version(&self, carte: Memoire, contexte: u32) -> Option<(Disposition, bool)> {
        self.lue_de(&self.prevoir(&[carte], None, contexte))
    }

    /// Celle que cette prévision a choisie.
    fn lue_de(&self, grille: &Grille) -> Option<(Disposition, bool)> {
        let tient = grille.forecast.as_ref().unwrap().prevu.fits;
        let plan = grille.plan.clone().filter(|_| tient)?;
        let choisis = self.original.tenseurs.iter().zip(&plan.types);
        let serree = choisis
            .filter(|(un, _)| un.sort == Sort::Libre)
            .any(|(_, genre)| genre.bits < 8);
        let types: HashMap<&str, &Type> = self
            .original
            .tenseurs
            .iter()
            .map(|un| &*un.nom)
            .zip(plan.types)
            .collect();
        Some((self.lue(|un| un.a(types[&*un.nom])), serree))
    }

    /// Le lancement de cette version sur ces cartes, comme le fait axolithe-engines : avec sa tête, et un mélange d'experts calcule alors en un seul
    /// exemplaire ; sans elle si rien d'autre ne le garde entier. `enchaine` : ce moteur enchaîne ses calculs sur plusieurs cartes.
    fn lancer(&self, version: &Disposition, cartes: &[Memoire], contexte: u32, enchaine: bool) -> Ouverte {
        let en_un = self.compte(contexte).calcul as f64;
        let enchaines = en_un * if enchaine && cartes.len() > 1 { ENCHAINES } else { 1.0 };
        let ouverte = |devine: bool, calcul: f64| Ouverte {
            placement: self.ouvrir(
                version,
                cartes,
                contexte,
                if devine { tete(version, contexte) } else { 0.0 },
                calcul,
            ),
            cartes: vues(cartes),
            devine,
            calcul,
        };
        let avec = ouverte(true, if self.experts { en_un } else { enchaines });
        if entier(&avec.placement) {
            return avec;
        }
        ouverte(false, enchaines)
    }

    /// Ce que llama.cpp alloue sur chaque carte de cette ouverture, et ce qu'il devait y laisser : les couches que `--tensor-split` lui donne,
    /// leur conversation et ses calculs ; sur la première, la vision ; sur la dernière, la sortie et la tête. Rien de nos comptes n'y sert.
    /// Rien : il place le modèle lui-même.
    fn alloue(&self, version: &Disposition, ouverte: &Ouverte, contexte: u32) -> Vec<(f64, f64)> {
        let args = &ouverte.placement.args;
        let dit = |nom: &str| args.iter().any(|arg| arg == nom);
        let valeur = |nom: &str| args.iter().position(|arg| arg == nom).map(|rang| &*args[rang + 1]);
        let gardees = ouverte.placement.cartes.unwrap_or(ouverte.cartes.len());
        let couches: Vec<usize> = match valeur("--tensor-split") {
            Some(parts) => parts.split(',').map(|part| part.parse().unwrap()).collect(),
            None if gardees == 1 => vec![usize::MAX],
            None => return Vec::new(),
        };
        let en_vive = if dit("--cpu-moe") {
            COUCHES
        } else {
            valeur("--n-cpu-moe").map_or(0, |n| n.parse().unwrap())
        };
        let a_lui = version.tenseurs.contains_key("output.weight");
        let derniere = couches.len() - 1;
        let carte_de = |couche: usize| {
            let mut fin = 0usize;
            let rang = couches.iter().position(|compte| {
                fin = fin.saturating_add(*compte);
                couche < fin
            });
            rang.unwrap_or(derniere)
        };
        let mut prises = vec![ouverte.calcul + A_COTE; couches.len()];
        for (nom, octets) in &version.tenseurs {
            let couche = nom
                .strip_prefix("blk.")
                .and_then(|reste| reste.split('.').next()?.parse::<usize>().ok());
            let ou = match couche {
                Some(couche) if couche >= COUCHES => ouverte.devine.then_some(derniere),
                Some(couche) if couche < en_vive && nom.contains("_exps") => None,
                Some(couche) => Some(carte_de(couche)),
                None if a_lui && nom.starts_with("token_embd") => None,
                None => Some(derniere),
            };
            if let Some(ou) = ou {
                prises[ou] += *octets as f64;
            }
        }
        if !dit("--no-kv-offload") {
            let par_couche = self.compte(contexte).octets as f64 / COUCHES as f64;
            (0..COUCHES).for_each(|couche| prises[carte_de(couche)] += par_couche);
        }
        if !dit("--no-mmproj-offload") {
            prises[0] += VISION as f64 + 248.0 * MIO;
        }
        if ouverte.devine {
            prises[derniere] += mtp::travail(version, contexte, Garde::Huit);
        }
        let laisses = ouverte
            .cartes
            .iter()
            .map(|carte| carte.libre - marge_de_carte(carte.totale));
        prises.into_iter().zip(laisses).collect()
    }

    /// Ce qui déborderait de cette ouverture, en Mio.
    fn deborde(&self, version: &Disposition, ouverte: &Ouverte, contexte: u32) -> Option<f64> {
        let alloue = self.alloue(version, ouverte, contexte);
        let de_trop = alloue.iter().map(|(prise, place)| (prise - place) / MIO);
        de_trop.filter(|trop| *trop > 0.0).max_by(f64::total_cmp)
    }

    /// Le placement de cette version sur ces cartes, quand son moteur en compte tant pour ses calculs.
    fn ouvrir(&self, version: &Disposition, cartes: &[Memoire], contexte: u32, tete: f64, calcul: f64) -> Placement {
        let compte = self.compte(contexte);
        let a_lui = version.tenseurs.contains_key("output.weight");
        let en_vive = |nom: &str| (a_lui && nom == "token_embd.weight") || mtp::sienne(version, nom);
        let poids: u64 = version
            .tenseurs
            .iter()
            .filter(|(nom, _)| !en_vive(nom))
            .map(|(_, octets)| octets)
            .sum();
        let vues = vues(cartes);
        let lancement = Lancement {
            carte: Some(vues[0].totale),
            carte_libre: Some((vues[0].libre - tete).max(0.0)),
            ram: Memoire {
                totale: 32.0 * GO as f64,
                libre: 20.0 * GO as f64,
            },
            contexte,
            projecteur: VISION as f64,
            couches_gpu: 999,
            essai: 0,
            plusieurs: vues.len() > 1,
            tete,
            dense: (!self.experts).then_some(Dense {
                ajuste: true,
                blocs: Some(COUCHES as u32 + 1),
            }),
            savoir: Savoir::default(),
            mesure: Some(Mesure {
                poids: poids as f64,
                contexte: compte.octets as f64,
                calcul,
            }),
        };
        let vues = if vues.len() > 1 { vues } else { Vec::new() };
        profils::placer(self.experts.then_some(version), &vues, &lancement)
    }
}

/// Une version ouverte.
struct Ouverte {
    placement: Placement,
    /// Celles qu'elle a reçues, dans l'ordre où le moteur les voit.
    cartes: Vec<Memoire>,
    devine: bool,
    calcul: f64,
}

/// Les cartes d'un lancement, la plus libre d'abord.
fn vues(cartes: &[Memoire]) -> Vec<Memoire> {
    let mut vues = cartes.to_vec();
    vues.sort_by(|une, autre| autre.libre.total_cmp(&une.libre));
    vues
}

/// Ce que prend sa tête, comme au lancement.
fn tete(version: &Disposition, contexte: u32) -> f64 {
    mtp::octets(version, contexte, Garde::Huit)
}

/// Une carte de tant de Mio, dont les autres programmes tiennent tant.
fn carte(totale: f64, bureau: f64) -> Memoire {
    Memoire {
        totale: totale * MIO,
        libre: (totale - bureau) * MIO,
    }
}

/// Entier, vision comprise.
fn entier(placement: &Placement) -> bool {
    placement.entier && !placement.args.iter().any(|arg| arg == "--no-mmproj-offload")
}

const CARTES: [f64; 7] = [8188.0, 10_240.0, 12_282.0, 16_376.0, 24_576.0, 32_607.0, 49_140.0];
const BUREAUX: [f64; 5] = [0.0, 300.0, 700.0, 1400.0, 2100.0];
const CONTEXTES: [u32; 3] = [32_768, 131_072, 524_288];
/// Deux cartes, puis trois, de la même taille ou non.
const ENSEMBLE: [&[f64]; 8] = [
    &[24_576.0, 12_282.0],
    &[24_576.0, 8188.0],
    &[16_376.0, 6144.0],
    &[49_140.0, 24_576.0],
    &[16_376.0, 16_376.0],
    &[24_576.0, 12_282.0, 8188.0],
    &[16_376.0, 16_376.0, 12_282.0],
    &[49_140.0, 24_576.0, 16_376.0],
];
/// Ce que les autres programmes tiennent de chacune : l'écran est sur l'une ou sur l'autre.
const ECRANS: [[f64; 3]; 3] = [[1400.0, 0.0, 300.0], [300.0, 1400.0, 0.0], [0.0, 300.0, 2100.0]];

#[test]
fn une_version_qui_tient_s_ouvre_entiere_avec_ce_qui_devine_ses_mots() {
    let (mut prevues, mut ratees) = (0, Vec::new());
    for (experts, sortie) in [(true, true), (true, false), (false, true), (false, false)] {
        let faux = Faux::new(experts, sortie);
        for totale in CARTES {
            for contexte in CONTEXTES {
                for bureau in BUREAUX {
                    let carte = carte(totale, bureau);
                    let Some((version, serree)) = faux.version(carte, contexte) else {
                        continue;
                    };
                    prevues += 1;
                    let ouverte = faux.lancer(&version, &[carte], contexte, true);
                    let alloue = faux.alloue(&version, &ouverte, contexte);
                    // Entière, et sans rien perdre : il ne reste pas de quoi monter d'un cran le plus gros de ses tenseurs.
                    let reste = (alloue[0].1 - alloue[0].0) / MIO;
                    let siens = entier(&ouverte.placement) && ouverte.devine;
                    if !siens || reste < 0.0 || (serree && reste > 110.0) {
                        let ou =
                            format!("{totale} Mio, {contexte}, bureau {bureau}, experts {experts}, reste {reste:.0}");
                        ratees.push(format!("{ou} : {}", ouverte.placement.dit));
                    }
                }
            }
        }
    }
    assert!(prevues > 200, "{prevues}");
    assert!(
        ratees.is_empty(),
        "{} sur {prevues} ne s'ouvrent pas entières :\n{}",
        ratees.len(),
        ratees.join("\n")
    );
}

/// Ce qu'ils tiennent se compte sur la carte de la taille voulue ; d'une taille qu'il n'a pas, comme sur sa première. Personne ne sait lire :
/// la valeur d'office.
#[test]
fn les_autres_programmes_comptent_a_toutes_les_tailles() {
    let faux = Faux::new(true, true);
    let garde = |cartes: &[Memoire], go: u64| {
        let choisi = faux.prevoir(cartes, Some(go), 32_768).forecast.unwrap();
        assert_eq!(choisi.go, go);
        // Sa marge et ce que le moteur prend à côté, ôtés.
        (choisi.keep as f64 - marge_de_carte(choisi.card as f64)).round() / MIO - 256.0
    };
    let deux = [carte(24_576.0, 700.0), carte(12_282.0, 100.0)];
    assert_eq!(
        [24, 12, 16, 48].map(|go| garde(&deux, go).round()),
        [700.0, 100.0, 700.0, 700.0]
    );
    assert_eq!(garde(&[], 16).round(), AUTRES / MIO);
}

/// La version faite pour l'une de ses cartes, sur un ordinateur qui en a deux ou trois et les lui donne toutes : avec sa tête, sans rien qui
/// déborde, que le moteur enchaîne ses calculs ou non. (Un modèle dense, llama.cpp le répartit lui-même, d'après ses propres comptes.)
#[test]
fn elle_s_ouvre_entiere_aussi_avec_d_autres_cartes_a_cote() {
    let (mut prevues, mut ratees) = (0, Vec::new());
    for sortie in [true, false] {
        let faux = Faux::new(true, sortie);
        for (tailles, ecran) in ENSEMBLE.iter().flat_map(|tailles| ECRANS.map(|ecran| (tailles, ecran))) {
            let cartes: Vec<Memoire> = tailles
                .iter()
                .zip(ecran)
                .map(|(totale, tenu)| carte(*totale, tenu))
                .collect();
            for (contexte, la_sienne) in CONTEXTES
                .iter()
                .flat_map(|contexte| cartes.iter().map(move |une| (*contexte, une)))
            {
                let Some((version, _)) = faux.version(*la_sienne, contexte) else {
                    continue;
                };
                for enchaine in [true, false] {
                    prevues += 1;
                    let ouverte = faux.lancer(&version, &cartes, contexte, enchaine);
                    let trop = faux.deborde(&version, &ouverte, contexte);
                    if !ouverte.devine || trop.is_some() {
                        let ou = format!("{tailles:?}, écran {ecran:?}, {contexte}, déborde de {trop:?}");
                        ratees.push(format!("{ou} : {}", ouverte.placement.dit));
                    }
                }
            }
        }
    }
    assert!(prevues > 400, "{prevues}");
    assert!(
        ratees.is_empty(),
        "{} sur {prevues} :\n{}",
        ratees.len(),
        ratees.join("\n")
    );
}

/// La version faite pour toutes ses cartes ensemble s'ouvre entière sur elles, avec sa tête, et rien ne déborde. Elle vaut mieux que celle de sa
/// plus grande carte, et ne laisse vide que ce que des couches entières ne remplissent pas.
#[test]
fn celle_de_toutes_ses_cartes_s_ouvre_entiere_sur_elles() {
    let (mut prevues, mut ratees) = (0, Vec::new());
    for sortie in [true, false] {
        let faux = Faux::new(true, sortie);
        for (tailles, ecran) in ENSEMBLE.iter().flat_map(|tailles| ECRANS.map(|ecran| (tailles, ecran))) {
            let siennes = tailles.iter().zip(ecran);
            let cartes: Vec<Memoire> = siennes.map(|(totale, tenu)| carte(*totale, tenu)).collect();
            let total = ensemble::total(&cartes).unwrap();
            for contexte in CONTEXTES {
                let grille = faux.prevoir(&cartes, Some(total), contexte);
                let dites = grille.cards.iter().map(|une| (une.go, une.count));
                let premiere = en_go(cartes[0].totale as u64);
                assert!(dites.eq([(premiere, 1), (total, cartes.len())]));
                let Some((version, serree)) = faux.lue_de(&grille) else {
                    continue;
                };
                prevues += 1;
                let ouverte = faux.lancer(&version, &cartes, contexte, false);
                let alloue = faux.alloue(&version, &ouverte, contexte);
                let trop = faux.deborde(&version, &ouverte, contexte);
                let vide: f64 = alloue.iter().map(|(prise, place)| (place - prise) / GO as f64).sum();
                let seule = faux.prevoir(&cartes, None, contexte).forecast.unwrap().prevu;
                let mieux = grille.forecast.unwrap().prevu.height >= seule.height;
                // (Une couche de ce modèle pèse un Go tout au plus : une par carte, et sa part de conversation.)
                let perdue = vide > 1.5 * cartes.len() as f64;
                if !entier(&ouverte.placement) || !ouverte.devine || trop.is_some() || !mieux || (serree && perdue) {
                    let ou = format!("{tailles:?}, écran {ecran:?}, {contexte}, déborde de {trop:?}, vide {vide:.1}");
                    ratees.push(format!("{ou}, mieux {mieux} : {}", ouverte.placement.dit));
                }
            }
        }
    }
    assert!(prevues > 100, "{prevues}");
    assert!(
        ratees.is_empty(),
        "{} sur {prevues} :\n{}",
        ratees.len(),
        ratees.join("\n")
    );
}

/// Les autres programmes prennent plus de place entre la prévision et l'ouverture, qui relit ses cartes : rien ne déborde. La tête cède la
/// première, puis des experts ; tant que ce qu'ils ont pris tenait dans la place de la tête, le modèle reste entier.
#[test]
fn rien_ne_deborde_quand_les_autres_programmes_grossissent() {
    let faux = Faux::new(true, true);
    let (mut ouvertes, mut ratees) = (0, Vec::new());
    let ensembles = CARTES.iter().map(std::slice::from_ref).chain(ENSEMBLE);
    for (tailles, contexte) in ensembles.flat_map(|tailles| CONTEXTES.map(|contexte| (tailles, contexte))) {
        let avec = |plus: f64| -> Vec<Memoire> { tailles.iter().map(|totale| carte(*totale, 300.0 + plus)).collect() };
        let Some((version, _)) = faux.version(avec(0.0)[0], contexte) else {
            continue;
        };
        for plus in [1.0, 100.0, 300.0, 800.0, 1500.0, 4000.0] {
            for enchaine in [true, false] {
                ouvertes += 1;
                let ouverte = faux.lancer(&version, &avec(plus), contexte, enchaine);
                let trop = faux.deborde(&version, &ouverte, contexte);
                let reste_entier = entier(&ouverte.placement) || plus * MIO > tete(&version, contexte);
                if trop.is_some() || !reste_entier {
                    let ou = format!("{tailles:?}, {contexte}, {plus} Mio de plus, déborde de {trop:?}");
                    ratees.push(format!("{ou} : {}", ouverte.placement.dit));
                }
            }
        }
    }
    assert!(ouvertes > 300, "{ouvertes}");
    assert!(
        ratees.is_empty(),
        "{} sur {ouvertes} :\n{}",
        ratees.len(),
        ratees.join("\n")
    );
}
