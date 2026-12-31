use std::sync::Mutex;

use axolithe_core::Annulation;
use serde_json::json;

use super::*;
use crate::accord::Refus;
use crate::appel::{Boite, Sortie};
use crate::workspace::Workspace;

const POUTRE: &str = "title: Poutre\nq [kN/m] = 12 | Charge\nL [m] = 6 | Longueur\nI [cm4] = 8356 | Profil\nM [kN.m] = q*L^2/8 | Moment\ncheck M = max(q*x*(L - x)/2, x = 0..L)\nanswer: Le moment vaut {M}.";

/// Les versions gardées (titre, source, vue), et ce que l'utilisateur a changé sans le dire.
#[derive(Default)]
struct FauxCarnet {
    gardees: Mutex<Vec<(String, String, Value)>>,
    changee: Mutex<Option<String>>,
}

impl Carnet for FauxCarnet {
    fn derniere<'a>(&'a self, titre: Option<&'a str>) -> BoxFuture<'a, Result<Option<Tenue>, Probleme>> {
        let gardees = self.gardees.lock().unwrap();
        let la = gardees
            .iter()
            .rev()
            .find(|(sien, ..)| titre.is_none_or(|titre| titre == sien));
        let tenue = la.map(|(titre, source, vue)| {
            let changee = self.changee.lock().unwrap().clone();
            Tenue {
                titre: titre.clone(),
                source: changee.clone().unwrap_or_else(|| source.clone()),
                connue: changee.map(|_| source.clone()),
                douteuses: vue::douteuses(vue),
            }
        });
        Box::pin(async move { Ok(tenue) })
    }
    fn garder(&self, titre: String, source: String, vue: Value) -> BoxFuture<'_, Result<Gardee, Probleme>> {
        let mut gardees = self.gardees.lock().unwrap();
        gardees.push((titre.clone(), source, vue));
        *self.changee.lock().unwrap() = None;
        let numero = u32::try_from(gardees.len()).unwrap();
        let version = u32::try_from(gardees.iter().filter(|(sien, ..)| *sien == titre).count()).unwrap();
        Box::pin(async move { Ok(Gardee { numero, version }) })
    }
}

struct Monde {
    carnet: Arc<FauxCarnet>,
    boite: Boite,
}

impl Monde {
    fn new() -> Monde {
        Monde::avec(Arc::default())
    }

    /// Une réponse de plus dans la même conversation : un outil neuf, les mêmes feuilles.
    fn avec(carnet: Arc<FauxCarnet>) -> Monde {
        let workspace = Arc::new(Workspace::aucun(&std::env::temp_dir()).unwrap());
        let outil = Tableur::new(carnet.clone());
        outil.entendre(&[
            json!({"role": "user", "content": "Ma poutre fait six mètres, avec 12 kN par mètre."}),
            json!({"role": "assistant", "content": "I = 8356", "tool_calls": [{"id": "a", "function": {"name": NOM}}]}),
            json!({"role": "tool", "tool_call_id": "a", "content": "I = 8356"}),
        ]);
        Monde {
            carnet,
            boite: Boite::new(workspace, vec![Box::new(outil)]),
        }
    }

    async fn ecrire(&self, lignes: Option<&str>) -> Sortie {
        let contexte = Contexte {
            accord: &Refus,
            annulation: &Annulation::new(),
            lanceur: None,
            messager: None,
            ecoute: None,
            temoin: None,
        };
        let arguments = lignes.map_or(json!({}), |lignes| json!({ "lines": lignes }));
        self.boite
            .appeler(NOM, &arguments.to_string(), &contexte)
            .await
            .unwrap()
    }
}

#[test]
fn le_modele_lit_une_description_courte() {
    let dite = Tableur::new(Arc::<FauxCarnet>::default()).pour_le_modele();
    assert_eq!(dite["function"]["name"], NOM);
    assert_eq!(dite["function"]["description"], modele::DESCRIPTION);
    assert_eq!(dite["function"]["parameters"]["required"], json!([]));
}

#[tokio::test]
async fn une_feuille_se_montre_sans_accord_et_dit_ce_que_personne_n_a_donne() {
    let monde = Monde::new();
    let guide = monde.ecrire(None).await;
    assert_eq!(guide.rendu.texte(), modele::GUIDE);
    let sortie = monde.ecrire(Some(POUTRE)).await;
    assert!(!sortie.echoue);
    assert_eq!(sortie.detail, "Poutre");
    let Rendu::Feuille { texte, montree } = &sortie.rendu else {
        panic!("{sortie:?}")
    };
    assert_eq!(
        **montree,
        Montree {
            titre: "Poutre".into(),
            gardee: Gardee { numero: 1, version: 1 }
        }
    );
    assert!(
        texte.contains("M = 54 kN.m") && texte.contains("I is not in the conversation"),
        "{texte}"
    );
    let (_, source, vue) = monde.carnet.gardees.lock().unwrap()[0].clone();
    assert_eq!(source, POUTRE);
    assert_eq!(vue["doutes"], json!([{"nom": "I", "libelle": "Profil"}]));
    assert_eq!(vue["reponse"], "Le moment vaut 54\u{a0}kN·m.");
    let etape = &vue["blocs"][3];
    assert_eq!(
        (&etape["genre"], &etape["preuve"]["signe"]),
        (&json!("etape"), &json!("plein"))
    );
    assert_eq!(vue["blocs"][0]["valeur"], json!({"texte": "12", "unite": "kN/m"}));
    // Relue, elle rend sa source.
    assert!(monde.ecrire(None).await.rendu.texte().ends_with(POUTRE));
}

#[tokio::test]
async fn une_ligne_fausse_ne_montre_rien_et_les_autres_attendent() {
    let monde = Monde::new();
    let rate = monde.ecrire(Some(&POUTRE.replace("q*L^2/8", "q*L/8"))).await;
    assert!(rate.echoue);
    let dit = rate.rendu.texte();
    assert!(
        dit.contains("not [kN.m]") && dit.ends_with(modele::GUIDE),
        "le guide vient avec le premier refus : {dit}"
    );
    assert!(monde.carnet.gardees.lock().unwrap().is_empty());
    // La seule ligne corrigée suffit.
    let corrigee = monde.ecrire(Some("M [kN.m] = q*L^2/8 | Moment")).await;
    assert!(!corrigee.echoue, "{}", corrigee.rendu.texte());
    assert_eq!(monde.carnet.gardees.lock().unwrap()[0].1, POUTRE);
}

#[tokio::test]
async fn apres_cinq_refus_le_modele_repond_sans_feuille() {
    let monde = Monde::new();
    for _ in 0..4 {
        assert!(
            monde
                .ecrire(Some("a = b"))
                .await
                .rendu
                .texte()
                .contains("b is not defined")
        );
    }
    assert!(
        monde
            .ecrire(Some("a = c"))
            .await
            .rendu
            .texte()
            .contains("Answer without a worksheet")
    );
    // Une autre réponse peut encore essayer.
    let suite = Monde::avec(monde.carnet.clone());
    assert!(!suite.ecrire(Some("a = 3\nb = a*2")).await.echoue);
}

#[tokio::test]
async fn ce_que_l_utilisateur_vient_de_changer_gagne() {
    let monde = Monde::new();
    monde.ecrire(Some(POUTRE)).await;
    *monde.carnet.changee.lock().unwrap() = Some(POUTRE.replace("q [kN/m] = 12", "q [kN/m] = 15"));
    let ecrase = monde.ecrire(Some("q [kN/m] = 12 | Charge répartie")).await;
    assert!(ecrase.echoue);
    assert!(
        ecrase.rendu.texte().contains("the user has just changed it to 15 kN/m"),
        "{}",
        ecrase.rendu.texte()
    );
    let ajoute = monde.ecrire(Some("limit M <= 80 | Limite")).await;
    assert!(!ajoute.echoue, "{}", ajoute.rendu.texte());
    let texte = ajoute.rendu.texte();
    assert!(
        texte.contains("M = 67.5 kN.m")
            && texte.contains("The user had just changed q from 12 to 15 kN/m: it is kept."),
        "{texte}"
    );
    assert!(
        !texte.contains("q and") && !texte.contains("q is not"),
        "ce qu'il a tapé vient de lui : {texte}"
    );
}

#[tokio::test]
async fn un_autre_titre_fait_une_autre_feuille() {
    let monde = Monde::new();
    monde.ecrire(Some(POUTRE)).await;
    let autre = monde.ecrire(Some("title: Prêt\nC [€] = 1000\nx [€] = C*2")).await;
    let Rendu::Feuille { montree, .. } = &autre.rendu else {
        panic!()
    };
    assert_eq!((montree.titre.as_str(), montree.gardee.version), ("Prêt", 1));
    assert!(!monde.carnet.gardees.lock().unwrap()[1].1.contains("Charge"));
    // Sans titre : celle qui a bougé en dernier. Avec le sien : l'ancienne, là où elle en était.
    monde.ecrire(Some("y [€] = x*2")).await;
    monde.ecrire(Some("title: Poutre\nN = 3")).await;
    let gardees = monde.carnet.gardees.lock().unwrap();
    assert!(gardees[2].0 == "Prêt" && gardees[2].1.contains("y [€]"));
    assert!(gardees[3].0 == "Poutre" && gardees[3].1.contains("M [kN.m]") && gardees[3].1.contains("N = 3"));
}

#[test]
fn un_nombre_change_refait_tout_sans_le_modele() {
    let place = |nom: &str| Place::Nom(nom.into());
    let douteuses = || BTreeSet::from([Cle::Nom("q".into()), Cle::Nom("I".into())]);
    let (source, vue) = changer(POUTRE, "Poutre", &place("q"), &Geste::Taper("15".into()), douteuses()).unwrap();
    assert!(source.contains("q [kN/m] = 15 | Charge"));
    assert_eq!(vue["reponse"], "Le moment vaut 67,5\u{a0}kN·m.");
    assert_eq!(vue["blocs"][0]["douteuse"], false, "vous venez de le donner");
    assert_eq!(vue["blocs"][2]["douteuse"], true);
    let (source, _) = changer(POUTRE, "Poutre", &place("q"), &Geste::Pousser(2), douteuses()).unwrap();
    assert!(source.contains("= 14 |"));
    let rate = changer(POUTRE, "Poutre", &place("L"), &Geste::Taper("-6".into()), douteuses()).unwrap_err();
    assert_eq!(
        vue::raison(&rate, &|_| String::new()),
        json!({"genre": "hors-bornes", "min": "0", "max": null})
    );
    // Un nombre permis peut rendre une étape impossible : elle le dit, et la réponse se tait.
    let (_, vue) = changer(
        "a = 2 | Diviseur\nb = 1/a | Part\nanswer: {b}",
        "X",
        &place("a"),
        &Geste::Taper("0".into()),
        douteuses(),
    )
    .unwrap();
    assert_eq!(
        vue["empeche"],
        json!({"libelle": "Part", "raison": {"genre": "division"}})
    );
    assert_eq!(vue["reponse"], Value::Null);
}

#[test]
fn la_carte_se_fait_sans_les_blocs() {
    let source = "title: Pente\nL [m] = 6\ncurve x^2 , x = 0..L | Courbe\nM = L/1 [m] | Part\nlimit M <= 10 | Limite\nanswer: {M}";
    let (_, vue) = changer(
        source,
        "Pente",
        &Place::Nom("L".into()),
        &Geste::Taper("6".into()),
        BTreeSet::new(),
    )
    .unwrap();
    let carte = vue::carte(&vue);
    assert_eq!(carte["grand"]["valeur"], json!({"texte": "6", "unite": ""}));
    assert_eq!(carte["grand"]["limite"]["tient"], true);
    let trait_ = carte["trait"].as_array().unwrap();
    assert!(trait_.len() <= POINTS && trait_[0] == json!([0.0, 1.0]) && trait_[trait_.len() - 1] == json!([1.0, 0.0]));
    assert!(carte.get("blocs").is_none());
}

const POINTS: usize = 43;

#[tokio::test]
async fn une_feuille_se_lit_aussi_en_liste_et_renvoyee_entiere_elle_remplace_l_essai() {
    let monde = Monde::new();
    assert!(
        monde
            .ecrire(Some("title: Devis\nmo [€] = heures*48\nfo [€] = 100"))
            .await
            .echoue
    );
    let liste = json!(["title: Devis", "pose [€] = 12*48", {"name": "bois", "unit": "€", "value": 350, "label": "Bois"}, "total [€] = pose + bois", "answer: {total}"]);
    let sortie = monde.ecrire(Some(&liste.to_string())).await;
    assert!(!sortie.echoue, "{}", sortie.rendu.texte());
    let gardees = monde.carnet.gardees.lock().unwrap();
    assert!(
        gardees[0].1.contains("bois [€] = 350 | Bois") && !gardees[0].1.contains("mo ["),
        "{}",
        gardees[0].1
    );
    assert_eq!(gardees[0].2["reponse"], "926\u{a0}€");
}
