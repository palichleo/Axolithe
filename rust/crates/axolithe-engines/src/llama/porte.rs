//! Parler au moteur ouvert, sur cette machine.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::reserve::Vue;

/// Ce qu'une question sur l'état du moteur peut prendre.
const QUESTION: Duration = Duration::from_secs(3);
/// Entre deux regards sur une place qui finit.
const REGARD: Duration = Duration::from_millis(20);
/// Et vider une place : le plus long contexte se copie en quelques secondes.
const VIDER: Duration = Duration::from_secs(20);
/// Un jeton que tout modèle a, et par lequel aucune conversation ne commence.
const JETON: u32 = 100;

/// L'adresse du moteur et ce qui l'ouvre.
#[derive(Clone)]
pub(super) struct Porte {
    pub client: reqwest::Client,
    pub port: u16,
    pub cle: String,
}

impl Porte {
    fn adresse(&self, chemin: &str) -> String {
        format!("http://127.0.0.1:{}{chemin}", self.port)
    }

    pub(super) fn poster(&self, chemin: &str, corps: &Value) -> reqwest::RequestBuilder {
        self.client
            .post(self.adresse(chemin))
            .bearer_auth(&self.cle)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(corps.to_string())
    }

    /// Ce qu'il répond ; rien : il refuse, ou ne sait pas le faire.
    pub(super) async fn demander(&self, chemin: &str, corps: &Value) -> Option<Value> {
        let reponse = self.poster(chemin, corps).send().await.ok()?;
        if !reponse.status().is_success() {
            return None;
        }
        crate::lire_json(reponse).await.ok()
    }

    /// Garde (`save`) ou reprend (`restore`) ce que cette place a lu, dans ce fichier de son dossier.
    pub(super) fn action(&self, action: &str, place: u16, fichier: &str) -> reqwest::RequestBuilder {
        self.poster(
            &format!("/slots/{place}?action={action}"),
            &json!({ "filename": fichier }),
        )
    }

    async fn places(&self) -> Option<Vec<Value>> {
        let demande = self.client.get(self.adresse("/slots")).bearer_auth(&self.cle);
        let reponse = demande.timeout(QUESTION).send().await.ok()?;
        serde_json::from_value(crate::lire_json(reponse).await.ok()?).ok()
    }

    /// Ce que tient chaque place, qu'il y réponde ou non.
    pub(super) async fn vues(&self) -> Option<Vec<Vue>> {
        let places = self.places().await?;
        let vue = |place: &Value| Vue {
            jetons: place.get("n_prompt_tokens").and_then(Value::as_u64).unwrap_or_default(),
            travaille: travaille(place),
        };
        Some(places.iter().map(vue).collect())
    }

    /// Une demande d'un jeton à cette place : le moteur garde d'abord en mémoire vive ce qu'elle tenait. Vrai : c'est fait.
    pub(super) async fn ranger(&self, place: u16) -> bool {
        let demande = json!({ "prompt": [JETON], "n_predict": 0, "cache_prompt": true, "id_slot": place });
        let faite = tokio::time::timeout(VIDER, self.demander("/completion", &demande)).await;
        faite.is_ok_and(|reponse| reponse.is_some())
    }

    /// Fait relire cette demande à cette place, sans rien écrire : le moteur reprend d'abord ce qu'il en a gardé en mémoire vive.
    /// `assez` juge ce qu'il en a repris, dit avant qu'il ne lise la suite (jetons repris, jetons en tout) ; non, il est arrêté.
    pub(super) async fn revenir(&self, place: u16, demande: &Value, assez: impl Fn(f64, f64) -> bool) -> bool {
        let mut demande = demande.clone();
        demande["id_slot"] = json!(place);
        demande["max_tokens"] = json!(0);
        demande["stream"] = json!(true);
        demande["return_progress"] = json!(true);
        // Coupée avant ses mots : la demande suivante commence par elle, quoi qu'ils soient devenus.
        demande["add_generation_prompt"] = json!(false);
        let lire = async {
            let mut reponse = self.poster("/v1/chat/completions", &demande).send().await.ok()?;
            let mut recu = Vec::new();
            let mut jugee = false;
            while let Some(morceau) = reponse.chunk().await.ok()? {
                recu.extend_from_slice(&morceau);
                if !jugee && let Some((repris, total)) = avancee(&recu) {
                    jugee = true;
                    if !assez(repris, total) {
                        return None;
                    }
                }
            }
            (jugee && reponse.status().is_success()).then_some(())
        };
        tokio::time::timeout(VIDER, lire).await.ok().flatten().is_some()
    }

    /// Vide cette place, sans rien garder.
    pub(super) async fn effacer(&self, place: u16) -> bool {
        let faite = self.action("erase", place, "").timeout(VIDER).send().await;
        faite.is_ok_and(|reponse| reponse.status().is_success())
    }

    /// Les jetons que le moteur tient à cette place, quand il n'y répond à personne ; sinon pourquoi on ne les sait pas.
    pub(super) async fn jetons(&self, place: u16) -> Result<f64, &'static str> {
        // Une réponse à peine finie, ou lâchée à l'instant, la tient encore un moment.
        let depart = Instant::now();
        loop {
            let places = self
                .places()
                .await
                .ok_or("le moteur ne dit pas ce que tiennent ses places")?;
            let vue = places.get(usize::from(place)).ok_or("le moteur n'a pas cette place")?;
            if !travaille(vue) {
                let jetons = vue.get("n_prompt_tokens").and_then(Value::as_f64);
                return jetons.ok_or("le moteur ne dit pas combien de jetons elle tient");
            }
            if depart.elapsed() > QUESTION {
                return Err("le moteur y répond encore");
            }
            tokio::time::sleep(REGARD).await;
        }
    }

    /// Répond-il à quelqu'un, à l'une de ces places ?
    pub(super) async fn repond(&self, siennes: impl Fn(u16) -> bool) -> bool {
        let places = self.places().await.unwrap_or_default();
        (0..).zip(&places).any(|(place, vue)| siennes(place) && travaille(vue))
    }

    /// Les jetons de cette demande, tels qu'il les lirait.
    pub(super) async fn decouper(&self, demande: &Value) -> Option<Vec<i64>> {
        let ecrite = self.demander("/apply-template", demande).await?;
        let texte = ecrite.get("prompt")?.as_str()?;
        let decoupe = json!({ "content": texte, "add_special": true, "parse_special": true });
        let lue = self.demander("/tokenize", &decoupe).await?;
        lue.get("tokens")?.as_array()?.iter().map(Value::as_i64).collect()
    }
}

/// Où en est la lecture d'une demande, à la première ligne de son flux qui le dit : ce qui est repris, et tout ce qu'il y a à lire.
fn avancee(flux: &[u8]) -> Option<(f64, f64)> {
    flux.split(|octet| *octet == b'\n').find_map(|ligne| {
        let dit: Value = serde_json::from_slice(ligne.strip_prefix(b"data: ")?).ok()?;
        let dit = dit.get("prompt_progress")?;
        Some((dit.get("cache")?.as_f64()?, dit.get("total")?.as_f64()?))
    })
}

/// Cette place répond à quelqu'un, ou ne le dit pas.
fn travaille(place: &Value) -> bool {
    place.get("is_processing").and_then(Value::as_bool) != Some(false)
}
