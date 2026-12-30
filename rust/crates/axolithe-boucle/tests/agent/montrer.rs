//! La page écrite et jamais montrée : Axolithe la montre à la fin de la réponse, et le modèle n'en lit rien.

use axolithe_outils::apercu::actions::{Essai, Suite};
use axolithe_outils::apercu::releve::Releve;
use axolithe_outils::apercu::voisins::Voisin;
use axolithe_outils::apercu::{Aveugle, Ecran, Gardee, Regard, Vitrine};
use axolithe_store::apercus::{self, Origine};

use super::*;

/// Garde les versions comme le serveur, et les a toujours bien vues.
struct VitrineDEssai(std::path::PathBuf);

impl Vitrine for VitrineDEssai {
    fn garder<'a>(
        &'a self,
        chemin: &'a Path,
        contenu: Vec<u8>,
        voisins: Vec<Voisin>,
        ecran: Ecran,
    ) -> BoxFuture<'a, Result<Gardee, Probleme>> {
        let ecran = apercus::Ecran {
            largeur: ecran.largeur,
            hauteur: ecran.hauteur,
        };
        let gardee = apercus::garder(
            &self.0,
            CONVERSATION,
            chemin,
            &contenu,
            &voisins,
            ecran,
            Origine::Montree,
        );
        let gardee = gardee.map(|version| Gardee {
            numero: version.numero,
            version: version.version,
        });
        async move { gardee }.boxed()
    }

    fn regarder<'a>(
        &'a self,
        _: Gardee,
        _: Ecran,
        essai: &'a Essai,
        _: &'a Annulation,
    ) -> BoxFuture<'a, Result<Regard, Aveugle>> {
        // Des gestes : la maquette répond à chacun, sauf à un bouton « Mort » ; « Casse » y fait une erreur.
        let faits: Vec<Value> = essai
            .actions
            .iter()
            .map(|action| match action.cible.as_str() {
                "Mort" => json!([{"genre": "rien"}]),
                "Casse" => json!([{"genre": "erreur", "valeur": "x is not defined"}]),
                cible => json!([{"genre": "vient", "texte": cible}]),
            })
            .collect();
        let suite =
            (!faits.is_empty()).then(|| Suite::lire(&json!({"fin": "finie", "faits": faits}), Err("essai".into())));
        let regard = Regard {
            releve: Releve::lire(&json!({"hauteur": 900, "defauts": []})),
            image: Err("essai".into()),
            suite,
        };
        async move { Ok(regard) }.boxed()
    }
}

const PAGE: &str = "<!doctype html><html><body><h1>Boulangerie</h1></body></html>";

fn ecrit(nom: &str, contenu: &str) -> Vec<Value> {
    let appel = ("write", json!({"path": nom, "content": contenu}));
    vec![appels(&[appel]), fin("tool_calls")]
}

fn montre(nom: &str) -> Vec<Value> {
    vec![appels(&[("preview", json!({"path": nom}))]), fin("tool_calls")]
}

fn dit(mots: &str) -> Vec<Value> {
    vec![texte(mots), fin("stop")]
}

/// Les maquettes que les réponses gardées montrent : le chemin et la version, dans l'ordre.
async fn montrees(monde: &Monde) -> Vec<(String, u64)> {
    let etapes = |message: &Value| message["etapes"].as_array().cloned().unwrap_or_default();
    messages(monde)
        .await
        .iter()
        .flat_map(etapes)
        .filter(|etape| etape["genre"] == "montre")
        .map(|etape| {
            let chemin = etape["resume"].as_str().unwrap().to_string();
            (chemin, etape["apercu"]["version"].as_u64().unwrap())
        })
        .collect()
}

fn monde_qui_montre(reponses: Vec<Vec<Value>>) -> Monde {
    let monde = monde(reponses);
    let vitrine = VitrineDEssai(monde.services.historique_dossier.clone());
    *monde.modele.vitrine.lock().unwrap() = Some(Arc::new(vitrine));
    monde
}

#[tokio::test(flavor = "multi_thread")]
async fn une_page_ecrite_et_jamais_montree_se_montre_a_la_fin_sans_que_le_modele_le_lise() {
    let monde = monde_qui_montre(vec![ecrit("site.html", PAGE), dit("Voici."), dit("De rien.")]);
    un_tour(&monde, "Une maquette pour ma boulangerie.").await;
    assert_eq!(montrees(&monde).await, [("site.html".to_string(), 1)]);
    // Ses messages sont ceux qu'il a écrits : aucun appel de plus, rien d'interne.
    let gardes = messages(&monde).await;
    let roles: Vec<&str> = gardes.iter().filter_map(|message| message["role"].as_str()).collect();
    assert_eq!(roles, ["user", "assistant", "tool", "assistant"]);
    assert_eq!(gardes[3]["content"], "Voici.");
    // La réponse suivante ne la montre pas encore, et le modèle n'en a rien lu.
    un_tour(&monde, "Merci.").await;
    assert_eq!(montrees(&monde).await.len(), 1);
    let recus = monde.modele.recus.lock().unwrap().clone();
    let siens = &recus[2]["messages"].as_array().unwrap()[1..];
    assert_eq!(siens.len(), 5);
    assert!(!json!(siens).to_string().contains("preview"));
}

#[tokio::test(flavor = "multi_thread")]
async fn montree_par_le_modele_elle_ne_l_est_pas_deux_fois_mais_changee_apres_elle_l_est() {
    let monde = monde_qui_montre(vec![
        ecrit("a.html", PAGE),
        montre("a.html"),
        dit("Voici."),
        ecrit("a.html", &PAGE.replace("Boulangerie", "Pain")),
        dit("Changé."),
        ecrit("a.html", &PAGE.replace("Boulangerie", "Farine")),
        montre("a.html"),
        dit("Encore."),
    ]);
    let vues =
        |numeros: &[u64]| -> Vec<(String, u64)> { numeros.iter().map(|la| ("a.html".to_string(), *la)).collect() };
    un_tour(&monde, "Une maquette.").await;
    assert_eq!(montrees(&monde).await, vues(&[1]));
    un_tour(&monde, "Change le titre.").await;
    assert_eq!(montrees(&monde).await, vues(&[1, 2]));
    // Suivie dès qu'elle est écrite, puis montrée par lui : une fois.
    un_tour(&monde, "Encore un autre.").await;
    assert_eq!(montrees(&monde).await, vues(&[1, 2, 3]));
}

#[tokio::test(flavor = "multi_thread")]
async fn un_morceau_de_programme_ou_une_reponse_sans_page_ne_montre_rien() {
    let monde = monde_qui_montre(vec![
        ecrit("serveur.js", "listen(80)"),
        ecrit("index.html", PAGE),
        dit("Le site est prêt."),
        ecrit("notes.txt", "x"),
        dit("Noté."),
    ]);
    un_tour(&monde, "Un petit serveur.").await;
    un_tour(&monde, "Note.").await;
    assert_eq!(montrees(&monde).await, []);
}

/// L'étape garde ce que ses gestes permettent de dire et ce qui a été joué : la marque sous la réponse en vient.
#[tokio::test(flavor = "multi_thread")]
async fn les_gestes_joues_se_gardent_avec_l_etape_de_la_maquette() {
    let essaie = |gestes: &[&str]| {
        let appel = ("preview", json!({"path": "a.html", "try": gestes}));
        vec![appels(&[appel]), fin("tool_calls")]
    };
    let monde = monde_qui_montre(vec![
        ecrit("a.html", PAGE),
        essaie(&["click Envoyer", "click Menu"]),
        essaie(&["click Mort"]),
        essaie(&["click Casse"]),
        montre("a.html"),
        dit("Voici."),
    ]);
    un_tour(&monde, "Une maquette.").await;
    let gardes = messages(&monde).await;
    let vus: Vec<(Value, Value)> = gardes
        .iter()
        .filter_map(|message| message["etapes"].as_array())
        .flatten()
        .filter(|etape| etape["genre"] == "montre")
        .map(|etape| (etape["essai"].clone(), etape["apercu"]["gestes"].clone()))
        .collect();
    assert_eq!(
        vus,
        [
            (json!(true), json!("click Envoyer, click Menu")),
            (json!("doute"), json!("click Mort")),
            (json!("rate"), json!("click Casse")),
            (Value::Null, Value::Null),
        ]
    );
}
