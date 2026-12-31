//! L'avancée réelle d'une création, par ses propres étapes (lib/generation-progress.mjs).
//!
//! Un travail passe des étapes nommées : le modèle de chat qui se décharge, chaque étape du moteur (l'encodeur,
//! chaque pas de l'échantillonnage, le décodage…), puis le modèle de chat qui revient. La dernière création réussie
//! du même workflow à la même taille a noté quand chaque étape est arrivée ; une nouvelle lit sa part sur ce fil,
//! avance dans l'étape en cours au pas qu'elle avait la dernière fois, et jamais au-delà de la suivante. Sans création
//! d'avant, les pas de l'échantillonnage (exacts) portent l'essentiel de la barre.
//!
//! La durée annoncée avant de créer vient des créations finies ici avec le même workflow à la même étape : leur temps,
//! en proportion du travail (largeur × hauteur × images × pas, ou la longueur d'un son). Une seule suffit ; sans elle,
//! rien. Les fils et ces temps (`Durees`) sont gardés par l'appelant (une ligne `generation-timing` de la base).

use axolithe_core::json::{fini, nombre, nombre_js};
use serde_json::{Map, Value, json};

/// Une étape ne prend jamais plus que cette part de ce qu'elle a pris la dernière fois.
const PLAFOND: f64 = 0.95;
/// Les fils gardés, au plus.
pub const PLUS: usize = 200;
/// Les créations finies gardées par workflow et étape, au plus.
const PAR_GROUPE: usize = 20;
/// Les créations pareilles dont on prend le temps du milieu : les dernières.
const PAREILLES: usize = 5;
/// Ce qu'une clé ajoute quand la création va sur une autre carte que la plus grande : elle n'y a pas les mêmes temps.
pub const AUTRE_CARTE: &str = "autre-carte";

/// Le nom d'une étape d'un événement du moteur (`milestone`) : un texte, ou `{ stage, step }` → « stage#step ».
pub fn etape(valeur: &Value) -> Option<String> {
    if let Some(texte) = valeur.as_str() {
        return Some(texte.to_string());
    }
    let nom = valeur.get("stage")?.as_str()?;
    let pas = valeur.get("step").filter(|pas| axolithe_core::json::vrai(Some(pas)));
    Some(match pas {
        Some(pas) => format!("{nom}#{}", ecrit(pas)),
        None => nom.to_string(),
    })
}

/// Une valeur comme `String(valeur)` l'écrit dans un gabarit.
fn ecrit(valeur: &Value) -> String {
    match valeur {
        Value::String(texte) => texte.clone(),
        Value::Number(n) => n.as_f64().map_or_else(|| n.to_string(), nombre_js),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => valeur.to_string(),
    }
}

/// La clé d'un fil (`timingKey`) : le workflow, son étape, sa taille et le nombre de ses entrées.
pub fn cle(workflow: &str, parametres: &Map<String, Value>, entrees: usize) -> String {
    let taille: Vec<String> = ["width", "height", "frames"]
        .iter()
        .filter_map(|cle| fini(parametres.get(*cle)).map(nombre_js))
        .collect();
    let etape = parametres
        .get("stage")
        .filter(|e| axolithe_core::json::vrai(Some(e)))
        .map(ecrit)
        .unwrap_or_default();
    format!("{workflow}|{etape}|{}|refs{entrees}", taille.join("x"))
}

/// Une étape atteinte, à tant de secondes du départ.
#[derive(Debug, Clone, PartialEq)]
pub struct Marque {
    pub nom: String,
    pub a: f64,
}

/// L'état du travail tel que le serveur le dit, pour l'estimation sans fil d'avant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    Verification,
    Dechargement,
    Creation,
    Liberation,
    Relance,
    Fini,
}

/// L'horloge d'une création (`ProgressClock`). `maintenant` : en millisecondes.
pub struct Horloge {
    maintenant: Box<dyn Fn() -> f64 + Send>,
    depart: f64,
    marques: Vec<Marque>,
    plus_haut: f64,
    pas: Option<(f64, f64)>,
    reference: Option<Vec<Marque>>,
}

impl Horloge {
    /// `reference` : le fil de la dernière création réussie, utilisable s'il finit par « done », croissant, et non nul.
    pub fn new(reference: Option<Vec<Marque>>, maintenant: Box<dyn Fn() -> f64 + Send>) -> Self {
        let utilisable = reference.filter(|fil| {
            fil.len() > 1
                && fil.last().is_some_and(|fin| fin.nom == "done" && fin.a > 0.0)
                && fil.windows(2).all(|paire| paire[1].a >= paire[0].a)
        });
        let depart = maintenant();
        Horloge {
            maintenant,
            depart,
            marques: Vec::new(),
            plus_haut: 0.0,
            pas: None,
            reference: utilisable,
        }
    }

    fn ecoule(&self) -> f64 {
        ((self.maintenant)() - self.depart) / 1000.0
    }

    /// Une étape atteinte (`mark`) ; `pas` et `total` : ceux de l'échantillonnage quand l'événement les dit.
    pub fn marquer(&mut self, nom: &str, pas: Option<f64>, total: Option<f64>) {
        if nom.is_empty() || self.marques.last().is_some_and(|derniere| derniere.nom == nom) {
            return;
        }
        if let Some(total) = total.filter(|t| t.fract() == 0.0 && *t > 0.0) {
            self.pas = Some((pas.unwrap_or(0.0), total));
        }
        let a = self.ecoule();
        self.marques.push(Marque {
            nom: nom.to_string(),
            a,
        });
    }

    /// Le fil de cette création, fermé par « done », pour la suivante (`timeline`).
    pub fn fil(&self) -> Vec<Marque> {
        let mut fil = self.marques.clone();
        fil.push(Marque {
            nom: "done".into(),
            a: self.ecoule(),
        });
        fil
    }

    /// La part faite (`fraction`) : jamais en arrière, jamais finie avant de l'être.
    pub fn part(&mut self, moment: Moment) -> f64 {
        if moment == Moment::Fini {
            return 1.0;
        }
        let valeur = match &self.reference {
            Some(_) => self.suivre().unwrap_or_else(|| self.estimer(moment)),
            None => self.estimer(moment),
        };
        self.plus_haut = valeur.max(self.plus_haut).min(0.99);
        self.plus_haut
    }

    fn suivre(&self) -> Option<f64> {
        let reference = self.reference.as_ref()?;
        let Some(courante) = self.marques.last() else {
            return Some(0.0);
        };
        // Les étapes se suivent dans l'ordre : les noms répétés (un par pas) s'alignent.
        let mut curseur: Option<usize> = None;
        for marque in &self.marques {
            let depuis = curseur.map_or(0, |c| c + 1);
            let trouve = reference.iter().skip(depuis).position(|r| r.nom == marque.nom)? + depuis;
            curseur = Some(trouve);
        }
        let curseur = curseur?;
        let total = reference.last()?.a;
        let debut = reference[curseur].a;
        let fin = reference.get(curseur + 1).map_or(total, |r| r.a);
        let ecoule = self.ecoule() - courante.a;
        Some((debut + ecoule.max(0.0).min((fin - debut) * PLAFOND)) / total)
    }

    fn estimer(&self, moment: Moment) -> f64 {
        if matches!(moment, Moment::Verification | Moment::Dechargement) || self.marques.is_empty() {
            return 0.03;
        }
        if moment == Moment::Liberation {
            return 0.95;
        }
        if moment == Moment::Relance {
            return 0.97;
        }
        let moteur: Vec<&Marque> = self
            .marques
            .iter()
            .filter(|m| m.nom != "unloading" && m.nom != "generating")
            .collect();
        let est_un_pas = |m: &&Marque| {
            m.nom
                .rsplit_once('#')
                .is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|o| o.is_ascii_digit()))
        };
        let Some(dernier) = moteur.iter().rposition(est_un_pas) else {
            return 0.05 + 0.2 * (1.0 - 0.5_f64.powi(moteur.len() as i32));
        };
        let (pas, total) = self.pas.unwrap_or((0.0, 1.0));
        if pas < total || dernier == moteur.len() - 1 {
            return 0.25 + 0.6 * (pas / total).min(1.0);
        }
        0.85 + 0.1 * (1.0 - 0.5_f64.powi((moteur.len() - 1 - dernier) as i32))
    }
}

/// Le temps d'un fil, du départ à sa fin (« done »), ou rien s'il n'a pas fini.
fn fini_a(fil: Option<&Value>) -> Option<f64> {
    let fin = fil?.as_array()?.last()?;
    let a = fin.get("at").and_then(Value::as_f64)?;
    (fin.get("mark").and_then(Value::as_str) == Some("done") && a > 0.0).then_some(a)
}

/// Le travail d'une création, tel que ses paramètres le disent.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ouvrage {
    /// Largeur × hauteur × images, pour ce qui en a ; sinon la longueur d'un son ; rien : toujours le même.
    ampleur: Option<f64>,
    pas: Option<f64>,
    entrees: usize,
}

impl Ouvrage {
    fn de(parametres: &Map<String, Value>, entrees: usize) -> Self {
        let lu = |cle: &str| fini(parametres.get(cle)).filter(|n| *n > 0.0);
        let taille: Vec<f64> = ["width", "height", "frames"].into_iter().filter_map(lu).collect();
        Ouvrage {
            ampleur: if taille.is_empty() {
                lu("seconds")
            } else {
                Some(taille.iter().product())
            },
            pas: lu("steps"),
            entrees,
        }
    }

    /// Celui d'une entrée gardée (`done`).
    fn garde(entree: &Value) -> Self {
        Ouvrage {
            ampleur: entree.get("amount").and_then(Value::as_f64),
            pas: entree.get("steps").and_then(Value::as_f64),
            entrees: entree.get("refs").and_then(Value::as_u64).unwrap_or(0) as usize,
        }
    }

    /// Combien de fois le travail de `autre` il est ; rien quand l'un dit son ampleur et pas l'autre. Les pas ne comptent
    /// que quand les deux les disent.
    fn fois(self, autre: Self) -> Option<f64> {
        let ampleur = match (self.ampleur, autre.ampleur) {
            (Some(ici), Some(la)) => ici / la,
            (None, None) => 1.0,
            _ => return None,
        };
        Some(ampleur * self.pas.zip(autre.pas).map_or(1.0, |(ici, la)| ici / la))
    }

    /// Une entrée de `done` : ce travail, et le temps qu'il a pris.
    fn avec(self, secondes: f64) -> Value {
        let mut entree = Map::new();
        if let Some(ampleur) = self.ampleur {
            entree.insert("amount".into(), nombre(ampleur));
        }
        if let Some(pas) = self.pas {
            entree.insert("steps".into(), nombre(pas));
        }
        entree.insert("refs".into(), json!(self.entrees));
        entree.insert("seconds".into(), nombre((secondes * 10.0).round() / 10.0));
        Value::Object(entree)
    }
}

/// Ce que dit une clé (`cle`, et ce qu'on y ajoute) : son groupe (workflow, étape, autre carte), et le travail que sa
/// taille et ses entrées permettent de relire.
fn lue(cle: &str) -> Option<(String, Ouvrage)> {
    let mut parts = cle.split('|');
    let (workflow, etape, taille, refs) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let mut groupe = format!("{workflow}|{etape}");
    if parts.any(|suite| suite == AUTRE_CARTE) {
        groupe = format!("{groupe}|{AUTRE_CARTE}");
    }
    let cotes: Vec<f64> = taille.split('x').filter_map(|n| n.parse().ok()).collect();
    let ouvrage = Ouvrage {
        ampleur: (!cotes.is_empty()).then(|| cotes.iter().product()),
        pas: None,
        entrees: refs.strip_prefix("refs")?.parse().ok()?,
    };
    Some((groupe, ouvrage))
}

/// Les derniers fils réussis, par workflow et par taille (`ProgressHistory`), et le temps des créations finies, par
/// workflow et par étape.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Durees {
    fils: Map<String, Value>,
    faites: Map<String, Value>,
}

impl Durees {
    /// La valeur gardée (`{ schemaVersion, timelines, done }`), rien si elle ne se lit pas. Sans `done` (gardée par une
    /// version d'avant), les temps viennent des fils.
    pub fn lire(garde: Option<&Value>) -> Self {
        let partie = |nom: &str| garde.and_then(|g| g.get(nom)).and_then(Value::as_object).cloned();
        let mut durees = Durees {
            fils: partie("timelines").unwrap_or_default(),
            faites: Map::new(),
        };
        if let Some(faites) = partie("done") {
            durees.faites = faites;
            return durees;
        }
        let dites: Vec<(String, Ouvrage, f64)> = durees
            .fils
            .iter()
            .filter_map(|(cle, fil)| {
                let (groupe, ouvrage) = lue(cle)?;
                Some((groupe, ouvrage, fini_a(Some(fil))?))
            })
            .collect();
        for (groupe, ouvrage, secondes) in dites {
            durees.noter(groupe, ouvrage.avec(secondes));
        }
        durees
    }

    /// Ce qui se garde.
    pub fn en_valeur(&self) -> Value {
        json!({ "schemaVersion": 1, "timelines": self.fils, "done": self.faites })
    }

    /// Le fil de la dernière création de cette clé (`reference`).
    pub fn reference(&self, cle: &str) -> Option<Vec<Marque>> {
        let fil = self.fils.get(cle)?.as_array()?;
        Some(
            fil.iter()
                .map(|marque| Marque {
                    nom: marque
                        .get("mark")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    a: marque.get("at").and_then(Value::as_f64).unwrap_or(f64::NAN),
                })
                .collect(),
        )
    }

    /// Combien de secondes prendra la création de cette clé (`expected`) : au même travail, le temps du milieu des
    /// dernières ; sinon celui de la plus proche en travail, en proportion ; rien quand ce workflow n'a rien fait de
    /// comparable ici.
    pub fn attendue(&self, cle: &str, parametres: &Map<String, Value>) -> Option<f64> {
        let (groupe, sienne) = lue(cle)?;
        let ici = Ouvrage::de(parametres, sienne.entrees);
        let faites: Vec<(Ouvrage, f64)> = self
            .faites
            .get(&groupe)?
            .as_array()?
            .iter()
            .filter_map(|entree| Some((Ouvrage::garde(entree), entree.get("seconds")?.as_f64()?)))
            .collect();
        let mut pareilles: Vec<f64> = faites
            .iter()
            .rev()
            .filter(|(la, _)| *la == ici)
            .take(PAREILLES)
            .map(|(_, secondes)| *secondes)
            .collect();
        pareilles.sort_by(f64::total_cmp);
        let secondes = if pareilles.is_empty() {
            // (À distance égale, la plus récente : `min_by` garde la première rencontrée.)
            faites
                .iter()
                .rev()
                .filter_map(|(la, secondes)| Some((ici.fois(*la)?, secondes)))
                .min_by(|a, b| a.0.ln().abs().total_cmp(&b.0.ln().abs()))
                .map(|(fois, secondes)| secondes * fois)?
        } else {
            (pareilles[(pareilles.len() - 1) / 2] + pareilles[pareilles.len() / 2]) / 2.0
        };
        Some((secondes * 10.0).round() / 10.0)
    }

    /// Garde une création réussie : son fil (`save`), les plus anciens partant au-delà de `PLUS`, et le temps qu'elle a
    /// fait attendre.
    pub fn garder(&mut self, cle: &str, fil: &[Marque], parametres: &Map<String, Value>, secondes: f64) {
        self.fils.shift_remove(cle);
        let fil: Vec<Value> = fil
            .iter()
            .map(|marque| json!({ "mark": marque.nom, "at": nombre((marque.a * 100.0).round() / 100.0) }))
            .collect();
        self.fils.insert(cle.to_string(), Value::Array(fil));
        while self.fils.len() > PLUS {
            let Some(vieille) = self.fils.keys().next().cloned() else {
                break;
            };
            self.fils.shift_remove(&vieille);
        }
        if let Some((groupe, sienne)) = lue(cle) {
            self.noter(groupe, Ouvrage::de(parametres, sienne.entrees).avec(secondes));
        }
    }

    fn noter(&mut self, groupe: String, entree: Value) {
        let liste = self.faites.entry(groupe).or_insert_with(|| json!([]));
        if let Some(liste) = liste.as_array_mut() {
            liste.push(entree);
            if liste.len() > PAR_GROUPE {
                liste.remove(0);
            }
        }
    }
}

#[cfg(test)]
mod essais {
    use std::sync::{Arc, Mutex};

    use super::*;

    fn horloge(reference: Option<Vec<Marque>>) -> (Horloge, Arc<Mutex<f64>>) {
        let temps = Arc::new(Mutex::new(0.0));
        let lu = temps.clone();
        (Horloge::new(reference, Box::new(move || *lu.lock().unwrap())), temps)
    }

    fn objet(valeur: Value) -> Map<String, Value> {
        valeur.as_object().cloned().unwrap()
    }

    fn m(nom: &str, a: f64) -> Marque {
        Marque { nom: nom.into(), a }
    }

    #[test]
    fn les_evenements_du_moteur_deviennent_des_etapes() {
        assert_eq!(etape(&json!("loading")).as_deref(), Some("loading"));
        assert_eq!(
            etape(&json!({ "stage": "sampling", "step": 3 })).as_deref(),
            Some("sampling#3")
        );
        assert_eq!(etape(&json!({ "stage": "decoding" })).as_deref(), Some("decoding"));
        assert_eq!(etape(&json!({ "step": 3 })), None);
        let parametres = json!({ "width": 1344, "height": 768, "frames": 121, "stage": "draft" });
        assert_eq!(
            cle("ltx", parametres.as_object().unwrap(), 1),
            "ltx|draft|1344x768x121|refs1"
        );
        assert_eq!(
            cle("krea", json!({ "width": 512 }).as_object().unwrap(), 0),
            "krea||512|refs0"
        );
    }

    #[test]
    fn une_creation_d_avant_donne_le_pas_par_ses_vraies_etapes() {
        let reference = vec![
            m("loading", 0.0),
            m("sampling#1", 10.0),
            m("sampling#2", 20.0),
            m("done", 40.0),
        ];
        let (mut horloge, temps) = horloge(Some(reference));
        horloge.marquer("loading", None, None);
        *temps.lock().unwrap() = 5_000.0;
        assert!((horloge.part(Moment::Creation) - 0.125).abs() < 1e-9);
        horloge.marquer("sampling#1", Some(1.0), Some(2.0));
        *temps.lock().unwrap() = 30_000.0;
        // Jamais au-delà de 95 % de l'étape en cours.
        assert!((horloge.part(Moment::Creation) - (10.0 + 9.5) / 40.0).abs() < 1e-9);
        // Jamais en arrière, jamais fini avant de l'être.
        *temps.lock().unwrap() = 0.0;
        assert!((horloge.part(Moment::Creation) - (10.0 + 9.5) / 40.0).abs() < 1e-9);
        assert_eq!(horloge.part(Moment::Fini), 1.0);
    }

    #[test]
    fn sans_creation_d_avant_les_pas_portent_la_barre() {
        let (mut horloge, _) = horloge(None);
        assert_eq!(horloge.part(Moment::Dechargement), 0.03);
        horloge.marquer("loading", None, None);
        assert!((horloge.part(Moment::Creation) - 0.15).abs() < 1e-9);
        horloge.marquer("sampling#1", Some(1.0), Some(4.0));
        assert!((horloge.part(Moment::Creation) - 0.4).abs() < 1e-9);
        assert_eq!(horloge.part(Moment::Liberation), 0.95);
        assert_eq!(horloge.part(Moment::Relance), 0.97);
        let fil = horloge.fil();
        assert_eq!(fil.last().map(|f| f.nom.as_str()), Some("done"));
    }

    #[test]
    fn les_durees_gardent_le_dernier_fil_de_chaque_taille() {
        let mut durees = Durees::default();
        let parametres = objet(json!({ "width": 1344, "height": 768, "frames": 121 }));
        let cle_ltx = cle("ltx", &parametres, 0);
        durees.garder(&cle_ltx, &[m("loading", 0.123), m("done", 40.004)], &parametres, 40.0);
        assert_eq!(durees.en_valeur()["timelines"][&cle_ltx][0]["at"], 0.12);
        for rang in 0..PLUS {
            durees.garder(&format!("w{rang}"), &[m("done", 1.0)], &parametres, 1.0);
        }
        assert_eq!(durees.en_valeur()["timelines"].as_object().unwrap().len(), PLUS);
        assert!(Durees::lire(Some(&durees.en_valeur())).reference(&cle_ltx).is_none());
    }

    /// Ce que dit `durees` pour ce workflow avec ces paramètres, sans entrée.
    fn prevue(durees: &Durees, workflow: &str, parametres: Value) -> Option<f64> {
        let parametres = objet(parametres);
        durees.attendue(&cle(workflow, &parametres, 0), &parametres)
    }

    fn faite(durees: &mut Durees, workflow: &str, parametres: Value, secondes: f64) {
        let parametres = objet(parametres);
        durees.garder(
            &cle(workflow, &parametres, 0),
            &[m("done", secondes)],
            &parametres,
            secondes,
        );
    }

    #[test]
    fn la_duree_annoncee_est_en_proportion_du_travail() {
        let mut durees = Durees::default();
        let image = |cote: u32, pas: u32| json!({ "width": cote, "height": cote, "steps": pas });
        assert_eq!(prevue(&durees, "krea", image(1024, 8)), None);
        faite(&mut durees, "krea", image(1024, 8), 20.0);
        // Une seule suffit : la même, une autre taille, d'autres pas.
        assert_eq!(prevue(&durees, "krea", image(1024, 8)), Some(20.0));
        assert_eq!(prevue(&durees, "krea", image(2048, 8)), Some(80.0));
        assert_eq!(prevue(&durees, "krea", image(1024, 12)), Some(30.0));
        // Jamais fait ici avec ce workflow, ou à cette étape : rien.
        assert_eq!(prevue(&durees, "ltx", image(1024, 8)), None);
        let finale = json!({ "width": 1024, "height": 1024, "stage": "final" });
        assert_eq!(prevue(&durees, "krea", finale), None);
        // Au même travail, le temps du milieu des cinq dernières.
        for secondes in [500.0, 22.0, 24.0, 90.0, 23.0, 21.0] {
            faite(&mut durees, "krea", image(1024, 8), secondes);
        }
        assert_eq!(prevue(&durees, "krea", image(1024, 8)), Some(23.0));
        // La plus proche en travail, pas la dernière.
        faite(&mut durees, "krea", image(4096, 8), 640.0);
        assert_eq!(prevue(&durees, "krea", image(3584, 8)), Some(490.0));
        // Un son : sa longueur est son travail.
        faite(&mut durees, "musique", json!({ "seconds": 30 }), 12.0);
        assert_eq!(prevue(&durees, "musique", json!({ "seconds": 90 })), Some(36.0));
        // Sans taille ni longueur, c'est toujours le même travail.
        faite(&mut durees, "objet", json!({}), 70.0);
        assert_eq!(prevue(&durees, "objet", json!({})), Some(70.0));
        // Sur une autre carte, d'autres temps.
        let parametres = objet(image(1024, 8));
        let ailleurs = format!("{}|{AUTRE_CARTE}", cle("krea", &parametres, 0));
        assert_eq!(durees.attendue(&ailleurs, &parametres), None);
        // Les plus anciennes partent.
        for _ in 0..PAR_GROUPE {
            faite(&mut durees, "krea", image(512, 8), 6.0);
        }
        assert_eq!(
            durees.en_valeur()["done"]["krea|"].as_array().unwrap().len(),
            PAR_GROUPE
        );
        assert_eq!(prevue(&durees, "krea", image(1024, 8)), Some(24.0));
    }

    #[test]
    fn une_installation_d_avant_garde_ce_qu_elle_sait() {
        let avant = json!({ "schemaVersion": 1, "timelines": {
            "ltx||1344x768x121|refs1": [{ "mark": "done", "at": 100 }],
            "musique|||refs0": [{ "mark": "done", "at": 12 }],
            "coupee||512x512|refs0": [{ "mark": "loading", "at": 3 }],
        } });
        let mut durees = Durees::lire(Some(&avant));
        let video = |images: u32| json!({ "width": 1344, "height": 768, "frames": images, "steps": 8 });
        // Ses pas n'étaient pas notés : ils ne comptent pas.
        assert_eq!(prevue(&durees, "ltx", video(121)), Some(100.0));
        assert_eq!(prevue(&durees, "ltx", video(242)), Some(200.0));
        // La longueur d'un son non plus : rien à comparer.
        assert_eq!(prevue(&durees, "musique", json!({ "seconds": 30 })), None);
        assert_eq!(prevue(&durees, "coupee", json!({ "width": 512, "height": 512 })), None);
        // Gardées, puis relues : la reprise ne se refait pas, la nouvelle s'ajoute.
        faite(&mut durees, "ltx", video(121), 90.0);
        let relues = Durees::lire(Some(&durees.en_valeur()));
        assert_eq!(relues.en_valeur()["done"]["ltx|"].as_array().unwrap().len(), 2);
        assert_eq!(prevue(&relues, "ltx", video(121)), Some(90.0));
    }
}
