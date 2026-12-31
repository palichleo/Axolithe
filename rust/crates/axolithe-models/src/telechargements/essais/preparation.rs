//! Un fichier à convertir, du téléchargement à sa version : l'un après l'autre, arrêté et repris à tout moment, coupé, partagé, sans
//! place. La conversion est un faux moteur, qui écrit comme le vrai (`<sortie>.part`, puis son nom, l'empreinte de son original).

use super::*;
use crate::conversion::Convertisseur;
use crate::fichiers::octets_reecrits;
use crate::origine;

/// Ce que font les prochaines conversions, dans l'ordre ; ensuite, elles réussissent.
#[derive(Debug, Clone, Copy)]
enum Fait {
    Bien,
    /// Commence à écrire, puis attend qu'on l'arrête.
    SansFin,
    Rate,
}

type Prochaines = Arc<Verrou<VecDeque<Fait>>>;

fn safetensors(origine: &Value, tenseurs: &[(&str, &str, Value, usize)]) -> Vec<u8> {
    let (mut entete, mut place) = (serde_json::Map::new(), 0);
    entete.insert("__metadata__".into(), origine.clone());
    for (nom, genre, forme, octets) in tenseurs {
        let dit = json!({ "dtype": genre, "shape": forme, "data_offsets": [place, place + octets] });
        entete.insert((*nom).into(), dit);
        place += octets;
    }
    let texte = Value::Object(entete).to_string().into_bytes();
    [&(texte.len() as u64).to_le_bytes()[..], &texte, &vec![7; place]].concat()
}

/// Un « fp8 scaled » comme ceux de Comfy-Org : une matrice en 8 bits, ses échelles, un reste en 16 bits, sa marque.
fn fp8(lignes: usize) -> Vec<u8> {
    safetensors(
        &json!({}),
        &[
            ("blocs.0.a.weight", "F8_E4M3", json!([lignes, 256]), lignes * 256),
            ("blocs.0.a.scale_weight", "F32", json!([]), 4),
            ("blocs.0.a.scale_input", "F32", json!([]), 4),
            ("blocs.0.a.bias", "F16", json!([lignes]), lignes * 2),
            ("scaled_fp8", "F8_E4M3", json!([0]), 0),
        ],
    )
}

/// Ce que la conversion en écrit : ses entiers, une échelle par ligne, la note du moteur.
fn int8(source: &Path, lignes: usize) -> Vec<u8> {
    safetensors(
        &json!({ "converted_print": origine::preuve(&[source]).unwrap() }),
        &[
            ("blocs.0.a.weight", "I8", json!([lignes, 256]), lignes * 256),
            ("blocs.0.a.weight_scale", "F32", json!([lignes, 1]), lignes * 4),
            ("blocs.0.a.comfy_quant", "U8", json!([72]), 72),
            ("blocs.0.a.bias", "F16", json!([lignes]), lignes * 2),
        ],
    )
}

const HAUT: usize = 40;
const BAS: usize = 30;

fn lignes_de(chemin: &Path) -> usize {
    if nom_de(chemin).starts_with("haut") { HAUT } else { BAS }
}

fn convertisseur(prochaines: Prochaines) -> Arc<Convertisseur> {
    Arc::new(move |sources, sortie, annulation| {
        let fait = prochaines.lock().unwrap().pop_front();
        Box::pin(async move {
            let part = avec_suffixe(&sortie, ".part");
            let entier = int8(&sources[0], lignes_de(&sources[0]));
            match fait {
                Some(Fait::Rate) => {
                    std::fs::write(&part, &entier[..99]).unwrap();
                    Err(Probleme::new(Code::PythonDit).avec("message", "Traceback : …"))
                }
                Some(Fait::SansFin) => {
                    std::fs::write(&part, &entier[..entier.len() / 2]).unwrap();
                    annulation.annulee().await;
                    Err(Probleme::new(Code::OperationAnnulee))
                }
                Some(Fait::Bien) | None => {
                    std::fs::write(&part, entier).unwrap();
                    std::fs::rename(part, sortie).unwrap();
                    Ok(None)
                }
            }
        })
    })
}

fn catalogue() -> Value {
    let source = |nom: &str, lignes| {
        json!({
            "repo": "Org/Film", "revision": "abc", "path": format!("split/{nom}_fp8.safetensors"),
            "size": fp8(lignes).len(), "sha256": empreinte(&fp8(lignes)), "convert": "int8",
        })
    };
    json!({ "haut-int8.safetensors": source("haut", HAUT), "bas-int8.safetensors": source("bas", BAS) })
}

fn film() -> Workflow {
    workflow(&[
        ("haut", "haut", "haut-int8.safetensors"),
        ("bas", "bas", "bas-int8.safetensors"),
    ])
}

fn telecharge() -> u64 {
    (fp8(HAUT).len() + fp8(BAS).len()) as u64
}

/// Ce que le plus gros des deux prend de plus, au pire.
fn de_plus() -> u64 {
    let haut = fp8(HAUT).len() as u64;
    haut + haut / 64
}

struct Atelier {
    banc: Banc,
    prochaines: Prochaines,
    libre: u64,
}

impl Atelier {
    async fn new(libre: u64, moteur: Option<Arc<dyn PreparationDuMoteur>>) -> Self {
        let mut banc = banc_complet(catalogue(), libre, Arc::new(CoffreEnMemoire::default()), moteur).await;
        for (nom, lignes) in [("haut", HAUT), ("bas", BAS)] {
            let mut corps = banc.hub.corps.lock().unwrap();
            corps.insert(format!("{nom}_fp8.safetensors"), fp8(lignes));
        }
        let prochaines = Prochaines::default();
        let note = banc._dossier.path().join("conversion.json");
        banc.telechargements = banc
            .telechargements
            .avec_conversion(convertisseur(prochaines.clone()), note);
        Atelier {
            banc,
            prochaines,
            libre,
        }
    }

    fn puis(&self, faits: &[Fait]) {
        self.prochaines.lock().unwrap().extend(faits);
    }

    /// Axolithe relancé sur les mêmes dossiers.
    fn relancer(&mut self) {
        let racine = self.banc.modeles.clone();
        let (hub, libre) = (self.banc.telechargements.hub.clone(), self.libre);
        let mut neuf = Telechargements::new(
            serde_json::from_value(catalogue()).unwrap(),
            self.banc.registre.clone(),
            Arc::new(move |_: &str, _: &str| Some(racine.join("text_encoders"))),
            Arc::new(CoffreEnMemoire::default()),
        )
        .avec_place(Arc::new(move |_: &Path| Ok(Place { libre, totale: libre })))
        .avec_conversion(
            convertisseur(self.prochaines.clone()),
            self.banc._dossier.path().join("conversion.json"),
        );
        neuf.hub = hub;
        neuf.nettoyer();
        self.banc.telechargements = neuf;
    }

    async fn commencer(&self) -> Etat {
        let commence = self.banc.telechargements.commencer(&film(), true, false).await;
        commence.unwrap()
    }

    /// Ce fichier-là s'écrit.
    async fn s_ecrit(&self, nom: &str) {
        let part = format!("{nom}.conversion.part");
        attendre_que("la préparation en route", async || {
            let la = self.fichiers();
            if la.contains(&part) { Ok(()) } else { Err(la.join(", ")) }
        })
        .await;
    }

    fn offre(&self) -> Value {
        let offres = self.banc.telechargements.offres(&[(&film(), true, false)]).unwrap();
        offres.get("krea").cloned().unwrap_or(Value::Null)
    }

    fn fichiers(&self) -> Vec<String> {
        let dedans = std::fs::read_dir(self.banc.modeles.join("text_encoders"));
        let mut noms: Vec<String> = dedans
            .into_iter()
            .flatten()
            .map(|un| nom_de(&un.unwrap().path()))
            .collect();
        noms.sort();
        noms
    }

    fn enregistres(&self) -> usize {
        self.banc.registre.enregistres.lock().unwrap().len()
    }
}

const PRETS: [&str; 2] = ["bas-int8.safetensors", "haut-int8.safetensors"];
const ARRIVES: [&str; 2] = ["bas_fp8.safetensors.a-preparer", "haut_fp8.safetensors.a-preparer"];

#[tokio::test]
async fn les_fichiers_arrivent_puis_se_preparent_et_leurs_sources_s_en_vont() {
    let moteur = FauxMoteur::new(false);
    let atelier = Atelier::new(TOUT, Some(moteur.clone())).await;
    let offre = atelier.offre();
    assert_eq!(
        [&offre["convert"], &offre["left"], &offre["room"], &offre["held"]],
        [
            &json!(true),
            &json!(telecharge()),
            &json!(telecharge() + de_plus()),
            &Value::Null
        ]
    );
    let parti = atelier.commencer().await;
    assert_eq!((parti.total, parti.preparing), (telecharge() + 1000, None));
    // Ce que le Lab doit laisser libre : ce qui arrive, et ce qui se préparera.
    assert_eq!(parti.reste_a_ecrire(), parti.total + de_plus());
    let fin = atelier.banc.fin().await;
    assert_eq!(fin.state, EtatTache::Done, "{}", fin.error);
    assert_eq!((fin.received, fin.preparing), (fin.total, None));
    assert_eq!(
        (atelier.fichiers(), atelier.enregistres()),
        (PRETS.map(String::from).to_vec(), 2)
    );
    assert_eq!(*moteur.preparations.lock().unwrap(), 1);
}

#[tokio::test]
async fn arrete_pendant_la_preparation_seul_ce_qui_manque_se_refait() {
    let atelier = Atelier::new(TOUT, None).await;
    let telechargements = &atelier.banc.telechargements;
    atelier.puis(&[Fait::SansFin, Fait::Bien, Fait::SansFin]);
    atelier.commencer().await;
    let ou = attendre_que("ce qui est écrit se compte", async || {
        let etat = telechargements.etat();
        etat.preparing.filter(|ou| ou.written > 0).ok_or(etat.current)
    })
    .await;
    assert!(ou.written < ou.total, "{ou:?}");
    telechargements.arreter();
    assert_eq!(atelier.banc.fin().await.state, EtatTache::Cancelled);
    assert_eq!(atelier.fichiers(), ARRIVES, "rien à moitié écrit ne reste");
    // Tout est arrivé : il ne reste qu'à préparer, et il ne faut plus que la place de le faire.
    let offre = atelier.offre();
    assert_eq!([&offre["left"], &offre["room"]], [&json!(0), &json!(de_plus())]);
    // Ce qui est arrivé pèse, et s'efface avec le modèle.
    let manquante = crate::poids::Piece {
        chemin: None,
        attendu: 5,
        requise: true,
        reprenable: false,
    };
    let pieces = telechargements.avec_les_arrives(&film(), vec![manquante; 2]);
    let pesent = pieces
        .iter()
        .map(|piece| (piece.chemin.is_some(), piece.attendu, piece.reprenable));
    assert_eq!(
        pesent.collect::<Vec<_>>(),
        [(false, 0, false), (false, 0, false), (true, 0, true), (true, 0, true)]
    );
    // Repris, puis arrêté pendant le second : le premier sert déjà.
    atelier.commencer().await;
    atelier.s_ecrit("bas-int8.safetensors").await;
    telechargements.arreter();
    assert_eq!(atelier.banc.fin().await.state, EtatTache::Cancelled);
    assert_eq!(
        (atelier.fichiers(), atelier.enregistres()),
        (vec![ARRIVES[0].to_string(), PRETS[1].to_string()], 1)
    );
    atelier.commencer().await;
    assert_eq!(atelier.banc.fin().await.state, EtatTache::Done);
    assert_eq!(
        (atelier.fichiers(), atelier.enregistres()),
        (PRETS.map(String::from).to_vec(), 2)
    );
    assert_eq!(atelier.banc.recues().len(), 2, "rien ne s'est retéléchargé");
}

#[tokio::test]
async fn arrete_pendant_le_telechargement_il_reprend_puis_se_prepare() {
    let mut atelier = Atelier::new(TOUT, None).await;
    atelier.banc.telechargements.pauses = vec![Duration::from_secs(60)];
    atelier.banc.hub.gestes.lock().unwrap().push_back(Geste::Moitie);
    atelier.commencer().await;
    attendre_que("la coupure dite", async || {
        let dit = atelier.banc.telechargements.etat().current;
        if dit.contains("connexion coupée") {
            Ok(())
        } else {
            Err(dit)
        }
    })
    .await;
    atelier.banc.telechargements.arreter();
    assert_eq!(atelier.banc.fin().await.state, EtatTache::Cancelled);
    atelier.commencer().await;
    assert_eq!(atelier.banc.fin().await.state, EtatTache::Done);
    assert_eq!(atelier.fichiers(), PRETS);
    let plages: Vec<bool> = atelier
        .banc
        .recues()
        .iter()
        .map(|recue| recue.plage.is_some())
        .collect();
    assert_eq!(plages, [false, true, false], "le premier reprend où il en était");
}

#[tokio::test]
async fn coupe_au_milieu_rien_a_moitie_ecrit_ne_passe_pour_bon_au_lancement_suivant() {
    let mut atelier = Atelier::new(TOUT, None).await;
    atelier.puis(&[Fait::SansFin]);
    atelier.commencer().await;
    atelier.s_ecrit("haut-int8.safetensors").await;
    // (Coupé net : personne n'arrête rien, et ce qui était commencé est resté.)
    atelier.relancer();
    assert_eq!(
        (atelier.fichiers(), atelier.enregistres()),
        (ARRIVES.map(String::from).to_vec(), 0)
    );
    atelier.commencer().await;
    assert_eq!(atelier.banc.fin().await.state, EtatTache::Done);
    assert_eq!(atelier.fichiers(), PRETS);
    assert_eq!(atelier.banc.recues().len(), 2, "rien ne s'est retéléchargé");
}

#[tokio::test]
async fn coupe_avant_d_effacer_la_source_elle_part_ensuite_si_la_version_vient_d_elle() {
    let atelier = Atelier::new(TOUT, None).await;
    let dossier = atelier.banc.modeles.join("text_encoders");
    std::fs::create_dir_all(&dossier).unwrap();
    let [bas, haut] = ARRIVES.map(|nom| dossier.join(nom));
    std::fs::write(&haut, fp8(HAUT)).unwrap();
    std::fs::write(&bas, fp8(BAS)).unwrap();
    std::fs::write(dossier.join(PRETS[1]), int8(&haut, HAUT)).unwrap();
    // Celle-ci porte le bon nom, et vient d'un autre fichier.
    std::fs::write(dossier.join(PRETS[0]), int8(&haut, BAS)).unwrap();
    let a_qui = |nom: &str| (nom.to_string(), std::iter::once("krea2|haut".to_string()).collect());
    let proprietaires = PRETS.iter().map(|nom| a_qui(nom)).collect();
    atelier.banc.telechargements.effacer_les_sources(&proprietaires);
    assert_eq!(atelier.fichiers(), [PRETS[0], ARRIVES[0], PRETS[1]]);
}

#[tokio::test]
async fn le_disque_trop_court_se_dit_avant() {
    let juste = MARGE + telecharge() + de_plus();
    let court = Atelier::new(juste - 1, None).await;
    let refus = court
        .banc
        .telechargements
        .commencer(&film(), true, false)
        .await
        .unwrap_err();
    assert_eq!(refus.code, Code::TelechargementPlace);
    let dit = refus.texte();
    assert!(dit.contains(" pour télécharger et préparer ce modèle, "), "{dit}");
    assert!(court.banc.recues().is_empty());
    let assez = Atelier::new(juste, None).await;
    assez.commencer().await;
    assert_eq!(assez.banc.fin().await.state, EtatTache::Done);
}

#[tokio::test]
async fn une_preparation_ratee_le_dit_sans_jargon_et_garde_ce_qui_est_arrive() {
    let atelier = Atelier::new(TOUT, None).await;
    atelier.puis(&[Fait::Rate]);
    atelier.commencer().await;
    let fin = atelier.banc.fin().await;
    assert_eq!(
        (fin.state, fin.error.as_str()),
        (
            EtatTache::Error,
            "Krea 2 n’a pas pu être préparé. Relancez-le : rien ne se télécharge de nouveau."
        )
    );
    assert_eq!(atelier.fichiers(), ARRIVES);
}

#[tokio::test]
async fn deux_composants_qui_partagent_un_fichier_le_preparent_une_fois() {
    let atelier = Atelier::new(TOUT, None).await;
    // (Le banc range ces deux rôles dans le même dossier.)
    let partage = workflow(&[
        ("text", "un", "haut-int8.safetensors"),
        ("text2", "deux", "haut-int8.safetensors"),
    ]);
    let telechargements = &atelier.banc.telechargements;
    let offres = telechargements.offres(&[(&partage, true, false)]).unwrap();
    assert_eq!(offres["krea"]["room"], fp8(HAUT).len() as u64 + de_plus());
    telechargements.commencer(&partage, true, false).await.unwrap();
    let fin = atelier.banc.fin().await;
    assert_eq!(
        (fin.state, atelier.enregistres()),
        (EtatTache::Done, 2),
        "{}",
        fin.error
    );
    assert_eq!(atelier.banc.recues().len(), 1);
}

#[test]
fn ce_que_pesera_un_fp8_se_compte_dans_son_en_tete() {
    let dossier = tempfile::tempdir().unwrap();
    let source = dossier.path().join("haut_fp8.safetensors");
    std::fs::write(&source, fp8(HAUT)).unwrap();
    let ecrit = HAUT * 256 + HAUT * 4 + 72 + HAUT * 2;
    assert_eq!(octets_reecrits(&source), Some(ecrit as u64));
    std::fs::write(&source, int8(&source, HAUT)).unwrap();
    assert_eq!(octets_reecrits(&source), None, "déjà écrit pour le moteur");
}
