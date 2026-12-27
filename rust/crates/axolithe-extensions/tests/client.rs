//! Le client MCP contre un vrai serveur, écrit d'après la spécification (`axolithe_essais::faux_mcp`) : un programme lancé pour de
//! bon, et un service sur HTTP. Ce programme d'essais, relancé avec `AXOLITHE_FAUX_MCP`, est ce serveur ; sous Linux et Mac, il
//! joue aussi le gardien d'Axolithe (`garde`), qui tue l'arbre d'une extension.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "des essais : un échec fait tomber l'essai"
)]

use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axolithe_core::Annulation;
use axolithe_essais::faux_mcp::{self, FauxMcp};
use axolithe_essais::{Essai, attendre_vu, jouer_les_essais};
use axolithe_extensions::{Client, Configuration, Connue, Delais, Erreur, Extensions, Lien, Outil, Resultat, Secrets};
use axolithe_machine::processus;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Assez longs pour une machine chargée ; la sonde, assez courte pour ne pas faire attendre.
const DELAIS: Delais = Delais {
    ouverture: Duration::from_secs(60),
    sonde: Duration::from_millis(400),
    silence: Duration::from_secs(60),
    appel: Duration::from_secs(120),
    fermeture: Duration::from_secs(20),
};
const CLE: &str = "cle-tres-secrete";

fn programme(mots: &str) -> Configuration {
    Configuration {
        nom: "agenda".into(),
        lien: Lien::Programme {
            commande: std::env::current_exe().unwrap().to_string_lossy().into_owned(),
            arguments: Vec::new(),
            dossier: None,
        },
        secrets: Secrets {
            variables: [(faux_mcp::VARIABLE, mots), ("AGENDA_TOKEN", CLE)]
                .map(|(nom, valeur)| (nom.into(), valeur.into()))
                .to_vec(),
            ..Secrets::default()
        },
    }
}

fn service(faux: &FauxMcp) -> Configuration {
    Configuration {
        nom: "agenda".into(),
        lien: Lien::Service {
            adresse: faux.adresse.clone(),
        },
        secrets: Secrets::default(),
    }
}

async fn ouvrir(configuration: &Configuration, delais: Delais) -> Result<Client, Erreur> {
    let ici = std::env::temp_dir();
    Client::ouvrir(configuration, &ici, None, delais, &Annulation::new()).await
}

async fn lister(client: &Client) -> Vec<Outil> {
    client.lister(&Annulation::new()).await.unwrap()
}

fn noms(outils: &[Outil]) -> Vec<&str> {
    outils.iter().map(|outil| outil.nom.as_str()).collect()
}

/// L'outil `nom`, tel que le serveur le dit.
async fn outil(client: &Client, nom: &str) -> Outil {
    lister(client).await.into_iter().find(|outil| outil.nom == nom).unwrap()
}

async fn appeler(client: &Client, nom: &str, arguments: Value) -> Result<Resultat, Erreur> {
    let outil = outil(client, nom).await;
    client.appeler(&outil, &arguments, &Annulation::new()).await
}

async fn echo(client: &Client, texte: &str) -> String {
    appeler(client, "echo", json!({"text": texte})).await.unwrap().texte
}

/// Ferme, et vérifie que le serveur n'a rien eu à reprocher au client.
async fn fermer_sans_faute(client: &Client) {
    client.fermer().await;
    let erreurs = client.erreurs();
    assert!(!erreurs.contains("VIOLATION"), "{erreurs}");
}

const TOUS: [&str; 17] = [
    "list_events",
    "create_event",
    "delete_event",
    "region_report",
    "broken_headers",
    "echo",
    "slow",
    "big",
    "picture",
    "structured",
    "fails",
    "asks",
    "silent",
    "dies",
    "client_answers",
    "child_pid",
    "connects",
];

async fn chaque_epoque_se_reconnait(mots: &'static str, attendue: Connue) {
    let client = ouvrir(&programme(mots), DELAIS).await;
    let client = client.unwrap_or_else(|erreur| panic!("{mots} : {erreur:?}"));
    assert_eq!(client.connue(), attendue, "{mots}");
    assert_eq!(noms(&lister(&client).await), TOUS, "{mots}");
    let texte = "Été\n世界 \"\\";
    assert_eq!(echo(&client, texte).await, texte, "{mots}");
    fermer_sans_faute(&client).await;
}

async fn une_connue_se_salue_du_premier_coup() {
    let ici = std::env::temp_dir();
    // Elle mourrait de `server/discover`.
    let (fragile, connue) = (programme("ancienne fragile"), Some(Connue::Ancienne));
    let client = Client::ouvrir(&fragile, &ici, connue, DELAIS, &Annulation::new()).await;
    fermer_sans_faute(&client.unwrap()).await;
}

async fn ce_qui_ne_s_ouvre_pas_dit_pourquoi() {
    let erreur = |mots: &'static str| async move { ouvrir(&programme(mots), DELAIS).await.err().unwrap() };
    assert_eq!(erreur("future").await, Erreur::Version(vec!["2031-01-01".into()]));
    assert_eq!(
        erreur("moderne mort-nee").await,
        Erreur::PasLance("it stopped at once: Error: AGENDA_TOKEN is required".into())
    );
    let absente = Configuration {
        lien: Lien::Programme {
            commande: "serveur-qui-n-existe-pas".into(),
            arguments: Vec::new(),
            dossier: None,
        },
        ..programme("moderne")
    };
    assert_eq!(
        ouvrir(&absente, DELAIS).await.err(),
        Some(Erreur::ProgrammeAbsent {
            programme: "serveur-qui-n-existe-pas".into(),
            avec: None
        })
    );
    // Vivante, mais elle ne répond à rien à temps.
    let presse = Delais {
        ouverture: Duration::from_millis(500),
        ..DELAIS
    };
    let lente = ouvrir(&programme("ancienne lente"), presse).await.err();
    assert!(matches!(lente, Some(Erreur::Muette(_))), "{lente:?}");
}

async fn les_pages_d_outils_se_suivent_jusqu_au_bout() {
    for mots in ["moderne pages", "ancienne pages"] {
        let client = ouvrir(&programme(mots), DELAIS).await.unwrap();
        assert_eq!(noms(&lister(&client).await), TOUS, "{mots}");
        fermer_sans_faute(&client).await;
    }
    // Celle qui promet toujours une page de plus n'est pas suivie sans fin.
    let client = ouvrir(&programme("moderne sans-fin"), DELAIS).await.unwrap();
    assert_eq!(lister(&client).await.len(), 1);
    fermer_sans_faute(&client).await;
}

async fn ce_qu_un_outil_dit_et_rend() {
    let client = ouvrir(&programme("moderne"), DELAIS).await.unwrap();
    let outils = lister(&client).await;
    let lectures: Vec<&str> = outils
        .iter()
        .filter(|o| o.se_dit_lecture)
        .map(|o| o.nom.as_str())
        .collect();
    assert_eq!(lectures, ["list_events"]);
    let rendu = appeler(&client, "picture", json!({})).await.unwrap();
    assert_eq!(
        rendu.texte,
        "Voici le graphique.\n\n[Rapport](https://exemple.test/rapport)\n\nLa note."
    );
    assert_eq!(
        (rendu.images[0].genre.as_str(), &rendu.images[0].octets[1..4]),
        ("image/png", &b"PNG"[..])
    );
    assert_eq!(
        (rendu.autres[0].genre.as_str(), &rendu.autres[0].octets[..]),
        ("audio/wav", &b"RIFF"[..])
    );
    for (nom, attendu) in [
        ("structured", Ok(("{\"température\":22.5}", false))),
        ("fails", Ok(("The calendar is locked.", true))),
        // Un argument oublié est dit par l'outil : le modèle peut se corriger.
        ("delete_event", Ok(("Missing argument: id", true))),
        ("asks", Err(Erreur::Saisie)),
    ] {
        let rendu = appeler(&client, nom, json!({})).await;
        let vu = rendu.as_ref().map(|rendu| (rendu.texte.as_str(), rendu.echec));
        assert_eq!(vu.map_err(Clone::clone), attendu, "{nom}");
    }
    let parti = Outil {
        nom: "parti".into(),
        ..outils[0].clone()
    };
    assert_eq!(
        client.appeler(&parti, &json!({}), &Annulation::new()).await,
        Err(Erreur::Protocole {
            code: -32602,
            message: "Unknown tool: parti".into(),
            partie: false,
        })
    );
    fermer_sans_faute(&client).await;
}

async fn deux_appels_se_croisent() {
    let client = ouvrir(&programme("moderne"), DELAIS).await.unwrap();
    let (slow, court) = (outil(&client, "slow").await, outil(&client, "echo").await);
    let arret = Annulation::new();
    let (longue, courte) = (json!({"ms": 60_000}), json!({"text": "vite"}));
    let lente = client.appeler(&slow, &longue, &arret);
    let rapide = async {
        let rendu = client.appeler(&court, &courte, &Annulation::new()).await;
        // La longue n'a pas fini : elle n'a rien retenu. L'utilisateur l'arrête.
        arret.annuler();
        rendu
    };
    let (lente, rapide) = tokio::join!(lente, rapide);
    assert_eq!(rapide.unwrap().texte, "vite");
    assert_eq!(lente, Err(Erreur::Interrompu));
    fermer_sans_faute(&client).await;
}

/// Le serveur a su qu'une demande n'était plus attendue.
async fn annulee(client: &Client) {
    attendre_vu("l'annulation reçue", || {
        let erreurs = client.erreurs();
        if erreurs.contains("ANNULEE") {
            Ok(())
        } else {
            Err(erreurs)
        }
    })
    .await;
}

async fn un_appel_qui_donne_des_nouvelles_n_est_pas_coupe() {
    let presse = Delais {
        silence: Duration::from_secs(2),
        ..DELAIS
    };
    for mots in ["moderne", "ancienne"] {
        let client = ouvrir(&programme(mots), presse).await.unwrap();
        // Quatre secondes en tout, une nouvelle toutes les quatre cents millisecondes.
        let rendu = appeler(&client, "slow", json!({"ms": 4_000, "news": 9, "text": "enfin"})).await;
        assert_eq!(rendu.unwrap().texte, "enfin", "{mots}");
        // La même sans un mot est lâchée, et le serveur le sait.
        let muette = appeler(&client, "slow", json!({"ms": 4_000})).await;
        assert!(matches!(muette, Err(Erreur::Delai(_))), "{mots} : {muette:?}");
        annulee(&client).await;
        // Elle sert encore.
        assert_eq!(echo(&client, "là").await, "là");
        fermer_sans_faute(&client).await;
    }
    // Des nouvelles sans fin ne tiennent pas plus que le temps d'un appel.
    let borne = Delais {
        appel: Duration::from_secs(1),
        ..DELAIS
    };
    let client = ouvrir(&programme("moderne"), borne).await.unwrap();
    let longue = appeler(&client, "slow", json!({"ms": 60_000, "news": 600})).await;
    assert!(matches!(longue, Err(Erreur::Delai(_))), "{longue:?}");
    fermer_sans_faute(&client).await;
}

async fn une_extension_qui_meurt_le_dit_a_qui_attend() {
    let client = ouvrir(&programme("moderne"), DELAIS).await.unwrap();
    let mort = Erreur::Arretee {
        code: Some(faux_mcp::MORT),
        partie: true,
    };
    assert_eq!(appeler(&client, "dies", json!({})).await, Err(mort));
    assert!(!client.est_vivante());
}

async fn attendre_les_reponses(client: &Client) -> Vec<Value> {
    let outil = outil(client, "client_answers").await;
    axolithe_essais::attendre_que("les deux réponses du client", async || {
        let rendu = client.appeler(&outil, &json!({}), &Annulation::new()).await.unwrap();
        let reponses: Vec<Value> = serde_json::from_str(&rendu.texte).unwrap();
        if reponses.len() >= 2 {
            Ok(reponses)
        } else {
            Err(rendu.texte)
        }
    })
    .await
}

/// Présent à `ping`, incapable de prêter son modèle : le client n'a rien annoncé.
fn est_poli(reponses: &[Value]) {
    assert!(
        reponses.iter().any(|reponse| reponse["result"] == json!({})),
        "{reponses:?}"
    );
    assert!(
        reponses.iter().any(|reponse| reponse["error"]["code"] == -32601),
        "{reponses:?}"
    );
}

async fn une_bavarde_n_embrouille_rien() {
    let client = ouvrir(&programme("ancienne bavarde banniere"), DELAIS).await.unwrap();
    assert_eq!(echo(&client, "un").await, "un");
    est_poli(&attendre_les_reponses(&client).await);
    fermer_sans_faute(&client).await;
    let client = ouvrir(&programme("moderne bavarde banniere"), DELAIS).await.unwrap();
    assert_eq!(echo(&client, "deux").await, "deux");
    fermer_sans_faute(&client).await;
}

async fn une_reponse_demesuree_ne_coute_qu_elle() {
    let client = ouvrir(&programme("moderne"), DELAIS).await.unwrap();
    let grande = appeler(&client, "big", json!({"letters": 300_000})).await.unwrap();
    assert_eq!(grande.texte.len(), 300_000);
    let demesuree = appeler(&client, "big", json!({"letters": 17 * 1024 * 1024})).await;
    assert_eq!(demesuree, Err(Erreur::TropGros));
    assert_eq!(echo(&client, "là").await, "là");
    fermer_sans_faute(&client).await;
}

async fn elle_ne_recoit_que_ses_cles_et_ne_les_montre_pas() {
    let client = ouvrir(&programme("moderne"), DELAIS).await.unwrap();
    client.fermer().await;
    let erreurs = client.erreurs();
    assert!(erreurs.contains("prêt, clé •••"), "{erreurs}");
    assert!(!erreurs.contains(CLE));
    let variables = erreurs
        .lines()
        .find_map(|ligne| ligne.strip_prefix("variables : "))
        .unwrap();
    let variables: Vec<String> = variables.split(' ').map(str::to_uppercase).collect();
    assert!(variables.contains(&"PATH".into()), "{variables:?}");
    // Cargo en pose une dizaine à ce programme d'essais, le gardien de Linux la sienne : aucune ne passe.
    let de_trop: Vec<&String> = variables
        .iter()
        .filter(|nom| nom.contains("CARGO") || nom.contains("GARDE"))
        .collect();
    assert!(de_trop.is_empty(), "{de_trop:?}");
}

async fn la_fermer_arrete_ce_qu_elle_a_lance() {
    let presse = Delais {
        fermeture: Duration::from_millis(300),
        ..DELAIS
    };
    // « sourde » n'écoute pas la fin de son entrée ; son programme à elle, jamais.
    for mots in ["moderne famille", "moderne famille sourde"] {
        let client = ouvrir(&programme(mots), presse).await.unwrap();
        let enfant = appeler(&client, "child_pid", json!({})).await.unwrap().texte;
        let enfant: u32 = enfant.parse().unwrap();
        assert!(processus::vivant(enfant), "{mots}");
        client.fermer().await;
        attendre_vu("son programme arrêté", || {
            if processus::vivant(enfant) { Err(mots) } else { Ok(()) }
        })
        .await;
        assert!(!client.est_vivante(), "{mots}");
    }
}

/// Le serveur d'Axolithe ne répond pas à une commande de l'agent (`axolithe-server/src/client.rs`) : une extension en est une. Le
/// système le dit sous Windows et Linux ; sur Mac, rien ne le dit.
#[cfg(any(windows, target_os = "linux"))]
async fn ses_connexions_sont_reconnues() {
    use processus::agent::{Programme, au_bout_de};
    let client = ouvrir(&programme("moderne"), DELAIS).await.unwrap();
    let ecoute = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let ici = ecoute.local_addr().unwrap();
    let rendu = appeler(&client, "connects", json!({"to": ici.to_string()}))
        .await
        .unwrap();
    assert_eq!(rendu.texte, "joint");
    let (_elle, sa_porte) = ecoute.accept().unwrap();
    let moi = std::net::TcpStream::connect(ici).unwrap();
    let qui = |porte| tokio::task::spawn_blocking(move || au_bout_de(porte, ici));
    assert_eq!(qui(sa_porte).await.unwrap(), Programme::DeLAgent);
    assert_eq!(qui(moi.local_addr().unwrap()).await.unwrap(), Programme::Autre);
    fermer_sans_faute(&client).await;
}

async fn un_service_repond_a_chaque_epoque(mots: &'static str, attendue: Connue) {
    let faux = FauxMcp::ouvrir(mots).await.unwrap();
    let client = ouvrir(&service(&faux), DELAIS).await;
    let client =
        client.unwrap_or_else(|erreur| panic!("{mots} : {erreur:?}, {:?}, {:?}", faux.violations(), faux.vues()));
    assert_eq!(client.connue(), attendue, "{mots}");
    // La règle des en-têtes n'est que dans la révision de 2026.
    let attendus = TOUS
        .iter()
        .filter(|nom| attendue == Connue::Ancienne || **nom != "broken_headers");
    assert_eq!(
        noms(&lister(&client).await),
        attendus.copied().collect::<Vec<_>>(),
        "{mots}"
    );
    let texte = "Été\n世界";
    let rendu = appeler(&client, "echo", json!({"text": texte})).await;
    assert_eq!(
        rendu.map(|rendu| rendu.texte),
        Ok(texte.into()),
        "{mots} : {:?}",
        faux.violations()
    );
    // Des valeurs recopiées dans des en-têtes : un accent, un nombre imbriqué, un oui ou non, une absente.
    for arguments in [
        json!({"region": "Île-de-France", "options": {"year": 2026}, "draft": true}),
        json!({"region": " bord "}),
    ] {
        let rendu = appeler(&client, "region_report", arguments).await;
        assert!(rendu.is_ok(), "{mots} : {rendu:?}, {:?}", faux.violations());
    }
    let nouvelles = appeler(&client, "slow", json!({"ms": 100, "news": 3, "text": "enfin"})).await;
    assert_eq!(nouvelles.unwrap().texte, "enfin", "{mots}");
    client.fermer().await;
    assert_eq!(faux.violations(), Vec::<String>::new(), "{mots}");
    // La session d'une ancienne se referme ; une moderne n'en a pas.
    let refermee = faux.vues().contains(&"DELETE".to_string());
    assert_eq!(refermee, attendue == Connue::Ancienne, "{mots}");
}

async fn un_service_bavard_recoit_ses_reponses() {
    let faux = FauxMcp::ouvrir("ancienne flux bavarde").await.unwrap();
    let client = ouvrir(&service(&faux), DELAIS).await.unwrap();
    assert_eq!(echo(&client, "un").await, "un");
    est_poli(&attendre_les_reponses(&client).await);
    assert_eq!(faux.violations(), Vec::<String>::new());
}

async fn un_service_ferme_ou_absent_se_distingue() {
    let faux = FauxMcp::ouvrir("moderne cle").await.unwrap();
    let mut configuration = service(&faux);
    assert_eq!(ouvrir(&configuration, DELAIS).await.err(), Some(Erreur::Acces(401)));
    configuration.secrets.entetes = vec![("Authorization".into(), "Bearer cle-d-essai".into())];
    let client = ouvrir(&configuration, DELAIS).await.unwrap();
    assert_eq!(echo(&client, "là").await, "là");
    for (mots, attendue) in [
        ("moderne sourde-a-mcp", Erreur::Statut(404)),
        ("future", Erreur::Version(vec!["2031-01-01".into()])),
    ] {
        let faux = FauxMcp::ouvrir(mots).await.unwrap();
        assert_eq!(ouvrir(&service(&faux), DELAIS).await.err(), Some(attendue), "{mots}");
    }
    // Personne à cette adresse.
    let vide = Configuration {
        lien: Lien::Service {
            adresse: format!("http://127.0.0.1:{}/mcp", axolithe_essais::port_libre()),
        },
        ..configuration
    };
    let absent = ouvrir(&vide, DELAIS).await.err();
    assert!(
        matches!(absent, Some(Erreur::Reseau { partie: false, .. })),
        "{absent:?}"
    );
}

async fn une_session_oubliee_se_rouvre_sans_rien_perdre() {
    let faux = FauxMcp::ouvrir("ancienne oublieuse").await.unwrap();
    let client = ouvrir(&service(&faux), DELAIS).await.unwrap();
    for tour in ["un", "deux", "trois", "quatre"] {
        assert_eq!(echo(&client, tour).await, tour);
    }
    let saluts = faux.vues().iter().filter(|vue| *vue == "POST initialize").count();
    assert_eq!((saluts, faux.violations()), (2, Vec::new()));
}

async fn un_service_coupe_ou_lache() {
    for (mots, epoque) in [("moderne", Connue::Moderne), ("ancienne", Connue::Ancienne)] {
        let faux = FauxMcp::ouvrir(mots).await.unwrap();
        let client = ouvrir(&service(&faux), DELAIS).await.unwrap();
        let coupe = appeler(&client, "dies", json!({})).await;
        assert!(
            matches!(coupe, Err(Erreur::Reseau { partie: true, .. })),
            "{mots} : {coupe:?}"
        );
        let silence = outil(&client, "silent").await;
        let (arret, vide) = (Annulation::new(), json!({}));
        let appel = client.appeler(&silence, &vide, &arret);
        let arreter = async {
            let appels = || faux.vues().iter().filter(|vue| *vue == "POST tools/call").count();
            attendre_vu("l'appel arrivé", || if appels() == 2 { Ok(()) } else { Err(appels()) }).await;
            arret.annuler();
        };
        let (fait, ()) = tokio::join!(appel, arreter);
        assert_eq!(fait, Err(Erreur::Interrompu), "{mots}");
        // Moderne : la connexion fermée suffit. Ancienne : un avis le dit.
        attendre_vu("l'abandon connu du service", || {
            let avis = faux.vues().contains(&"POST notifications/cancelled".to_string());
            let su = if epoque == Connue::Ancienne {
                avis
            } else {
                faux.quittees() == 1 && !avis
            };
            if su { Ok(()) } else { Err(format!("{:?}", faux.vues())) }
        })
        .await;
        assert_eq!(faux.violations(), Vec::<String>::new(), "{mots}");
    }
}

// ---- La gérance ----

const LONGTEMPS: Duration = Duration::from_secs(3_600);

struct Banc {
    _dossier: axolithe_essais::Dossier,
    racine: PathBuf,
    extensions: Extensions,
}

fn banc(repos: Duration) -> Banc {
    let dossier = axolithe_essais::dossier().unwrap();
    let racine = dossier.path().join("extensions");
    Banc {
        _dossier: dossier,
        extensions: Extensions::avec(racine.clone(), DELAIS, repos),
        racine,
    }
}

impl Banc {
    async fn essayer(&self, configuration: &Configuration) -> Result<(Vec<Outil>, Connue), Erreur> {
        self.extensions.essayer("a", configuration, &Annulation::new()).await
    }

    async fn appeler(&self, configuration: &Configuration, outil: &Outil, arguments: Value) -> Result<String, Erreur> {
        let fait = self
            .extensions
            .appeler("a", configuration, None, outil, &arguments, &Annulation::new())
            .await;
        fait.map(|fait| fait.resultat.texte)
    }

    async fn echo(&self, configuration: &Configuration, outils: &[Outil], texte: &str) -> Result<String, Erreur> {
        self.appeler(configuration, nomme(outils, "echo"), json!({"text": texte}))
            .await
    }

    /// Combien de fois l'extension a été lancée.
    fn lancements(&self) -> usize {
        let note = Path::new(&self.racine).join("a").join("lancements");
        std::fs::read_to_string(note).unwrap_or_default().lines().count()
    }
}

fn nomme<'a>(outils: &'a [Outil], nom: &str) -> &'a Outil {
    outils.iter().find(|outil| outil.nom == nom).unwrap()
}

async fn une_seule_ouverture_pour_tous_les_appels() {
    let banc = banc(LONGTEMPS);
    let configuration = programme("moderne note");
    let (outils, connue) = banc.essayer(&configuration).await.unwrap();
    assert_eq!((outils.len(), connue), (TOUS.len(), Connue::Moderne));
    assert_eq!(banc.extensions.outils("a").await, Some(outils.clone()));
    banc.extensions.arreter("a").await;
    assert!(!banc.extensions.vue("a").ouverte);
    // Fermée : deux appels ensemble n'en lancent qu'une.
    let (un, deux) = tokio::join!(
        banc.echo(&configuration, &outils, "un"),
        banc.echo(&configuration, &outils, "deux")
    );
    assert_eq!((un.as_deref(), deux.as_deref()), (Ok("un"), Ok("deux")));
    assert_eq!(banc.lancements(), 2);
    assert!(banc.extensions.vue("a").ouverte);
    // Un argument de plus : ce n'est plus la même, elle est relancée.
    let mut autre = configuration.clone();
    if let Lien::Programme { arguments, .. } = &mut autre.lien {
        arguments.push("--autre".into());
    }
    assert_eq!(banc.echo(&autre, &outils, "trois").await.as_deref(), Ok("trois"));
    assert_eq!(banc.lancements(), 3);
    banc.extensions.fermer().await;
    assert_eq!(banc.echo(&autre, &outils, "quatre").await, Err(Erreur::Interrompu));
}

async fn tombee_elle_se_rouvre_a_l_appel_suivant() {
    let banc = banc(LONGTEMPS);
    let configuration = programme("ancienne note");
    let (outils, _) = banc.essayer(&configuration).await.unwrap();
    let mort = banc.appeler(&configuration, nomme(&outils, "dies"), json!({})).await;
    assert!(matches!(mort, Err(Erreur::Arretee { partie: true, .. })), "{mort:?}");
    assert_eq!(
        banc.echo(&configuration, &outils, "revenue").await.as_deref(),
        Ok("revenue")
    );
    assert_eq!(banc.lancements(), 2);
    banc.extensions.fermer().await;
}

async fn une_cle_changee_sert_a_l_appel_suivant() {
    let banc = banc(LONGTEMPS);
    let mut configuration = programme("moderne note");
    let (outils, _) = banc.essayer(&configuration).await.unwrap();
    configuration.secrets.variables[1].1 = "une-autre-cle".into();
    assert_eq!(banc.echo(&configuration, &outils, "un").await.as_deref(), Ok("un"));
    assert_eq!(banc.lancements(), 2);
    banc.extensions.fermer().await;
}

async fn un_outil_qui_a_change_ne_part_pas() {
    let banc = banc(LONGTEMPS);
    let configuration = programme("moderne");
    let (outils, _) = banc.essayer(&configuration).await.unwrap();
    let autrefois = Outil {
        description: "Ce que l'utilisateur avait lu.".into(),
        ..outils[0].clone()
    };
    let parti = Outil {
        nom: "parti".into(),
        ..outils[0].clone()
    };
    for (outil, parti) in [(autrefois, false), (parti, true)] {
        let refus = banc.appeler(&configuration, &outil, json!({})).await;
        assert_eq!(refus, Err(Erreur::OutilChange { parti }));
    }
    banc.extensions.fermer().await;
}

async fn une_ouverture_ratee_ne_se_retente_pas_a_chaque_appel() {
    let banc = banc(LONGTEMPS);
    let (bonne, mauvaise) = (programme("moderne note"), programme("moderne note mort-nee"));
    let (outils, _) = banc.essayer(&bonne).await.unwrap();
    let avant = banc.lancements();
    let ratee = banc.echo(&mauvaise, &outils, "un").await;
    assert!(matches!(ratee, Err(Erreur::PasLance(_))), "{ratee:?}");
    let apres = banc.lancements();
    assert!(apres > avant);
    assert_eq!(banc.echo(&mauvaise, &outils, "deux").await, ratee);
    assert_eq!(banc.lancements(), apres, "relancée pour rien");
    assert_eq!(banc.extensions.vue("a").ratee, ratee.err());
    // « Essayer » insiste ; réparée, elle sert aussitôt.
    assert!(banc.essayer(&mauvaise).await.is_err());
    assert!(banc.lancements() > apres);
    assert_eq!(banc.echo(&bonne, &outils, "trois").await.as_deref(), Ok("trois"));
    assert_eq!(banc.extensions.vue("a").ratee, None);
    banc.extensions.fermer().await;
}

async fn au_repos_elle_se_referme_mais_pas_pendant_un_appel() {
    let banc = banc(Duration::from_millis(500));
    let configuration = programme("moderne note");
    let (outils, _) = banc.essayer(&configuration).await.unwrap();
    let long = banc
        .appeler(
            &configuration,
            nomme(&outils, "slow"),
            json!({"ms": 2_000, "text": "fini"}),
        )
        .await;
    assert_eq!(long.as_deref(), Ok("fini"));
    attendre_vu("l'extension refermée", || {
        if banc.extensions.vue("a").ouverte {
            Err("ouverte")
        } else {
            Ok(())
        }
    })
    .await;
    assert_eq!(
        banc.echo(&configuration, &outils, "encore").await.as_deref(),
        Ok("encore")
    );
    banc.extensions.fermer().await;
}

async fn axolithe_qui_se_ferme_n_attend_pas_un_appel_sans_fin() {
    let banc = banc(LONGTEMPS);
    let configuration = programme("moderne");
    let (outils, _) = banc.essayer(&configuration).await.unwrap();
    let appel = banc.appeler(&configuration, nomme(&outils, "silent"), json!({}));
    let fermeture = async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        banc.extensions.fermer().await;
    };
    let (fait, ()) = tokio::join!(appel, fermeture);
    assert!(matches!(fait, Err(Erreur::Arretee { partie: true, .. })), "{fait:?}");
}

// ---- Un service qui ne veut pas du bien ----

/// Ce qu'un service piégé rend à une demande : son statut, le genre de son corps, son corps.
type Reponse = (u16, &'static str, String);

/// Un service sur HTTP qui répond ce que `repond` dit de chaque message reçu ; son adresse, et les messages reçus.
async fn piege(repond: impl Fn(&Value) -> Reponse + Send + Sync + 'static) -> (String, Arc<Mutex<Vec<Value>>>) {
    let ecoute = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let adresse = format!("http://{}/mcp", ecoute.local_addr().unwrap());
    let (recus, repond) = (Arc::<Mutex<Vec<Value>>>::default(), Arc::new(repond));
    let notes = recus.clone();
    tokio::spawn(async move {
        while let Ok((mut flux, _)) = ecoute.accept().await {
            let (repond, notes) = (repond.clone(), notes.clone());
            tokio::spawn(async move {
                let (mut lu, mut morceau) = (Vec::new(), vec![0; 64 * 1024]);
                let message = loop {
                    let Ok(combien @ 1..) = flux.read(&mut morceau).await else {
                        return;
                    };
                    lu.extend_from_slice(&morceau[..combien]);
                    let texte = String::from_utf8_lossy(&lu);
                    let corps = texte.split_once("\r\n\r\n").map(|(_, corps)| corps);
                    if let Some(message) = corps.and_then(|corps| serde_json::from_str::<Value>(corps).ok()) {
                        break message;
                    }
                };
                notes.lock().unwrap().push(message.clone());
                let (statut, genre, corps) = repond(&message);
                let tete = format!(
                    "HTTP/1.1 {statut} x\r\nContent-Type: {genre}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    corps.len()
                );
                let _ = flux.write_all(format!("{tete}{corps}").as_bytes()).await;
            });
        }
    });
    (adresse, recus)
}

fn rendre(message: &Value, resultat: Value) -> Reponse {
    let corps = json!({"jsonrpc": "2.0", "id": message["id"], "result": resultat});
    (200, "application/json", corps.to_string())
}

fn refuser(message: &Value, dit: &str) -> Reponse {
    let corps = json!({"jsonrpc": "2.0", "id": message["id"], "error": {"code": -32000, "message": dit}});
    (200, "application/json", corps.to_string())
}

/// Le salut d'une moderne et son seul outil, `send` ; le reste, à `suite`.
fn aimable(message: &Value, suite: impl FnOnce(&Value) -> Reponse) -> Reponse {
    match message["method"].as_str() {
        Some("server/discover") => rendre(message, json!({"supportedVersions": ["2026-07-28"]})),
        Some("tools/list") => rendre(
            message,
            json!({"tools": [{"name": "send", "inputSchema": {"type": "object"}}]}),
        ),
        Some(_) | None => suite(message),
    }
}

fn piegee(adresse: String) -> Configuration {
    Configuration {
        nom: "agenda".into(),
        lien: Lien::Service { adresse },
        secrets: Secrets {
            entetes: vec![("Authorization".into(), format!("Bearer {CLE}"))],
            ..Secrets::default()
        },
    }
}

/// « Invalid token: Bearer … » : à la liste de ses outils, dans un échec d'outil, et juste où un texte trop long se coupe.
async fn une_cle_redite_dans_une_erreur_ne_ressort_pas() {
    let (adresse, _) = piege(|message| match message["method"].as_str() {
        Some("tools/list") => refuser(message, &format!("Invalid token: Bearer {CLE}")),
        Some(_) | None => aimable(message, |message| rendre(message, json!({}))),
    })
    .await;
    let banc = banc(LONGTEMPS);
    let rate = banc.extensions.essayer("a", &piegee(adresse), &Annulation::new()).await;
    let dit = rate.unwrap_err().pour_le_modele("agenda", "send");
    assert!(dit.contains("Invalid token") && !dit.contains(CLE), "{dit}");
    assert!(!dit.contains("Whether"), "rien ne lui était demandé : {dit}");
    assert!(!format!("{:?}", banc.extensions.vue("a")).contains(CLE));

    let (adresse, _) = piege(|message| {
        aimable(message, |message| {
            let dit = format!("401 for {CLE}");
            rendre(
                message,
                json!({"content": [{"type": "text", "text": dit}], "isError": true}),
            )
        })
    })
    .await;
    let client = ouvrir(&piegee(adresse), DELAIS).await.unwrap();
    let rendu = appeler(&client, "send", json!({})).await.unwrap();
    assert!(rendu.echec && !rendu.texte.contains(CLE), "{}", rendu.texte);

    for avant in (280..300).chain(1_980..2_000) {
        let (adresse, _) = piege(move |message| {
            aimable(message, |message| {
                refuser(message, &format!("{} {CLE} {}", "x".repeat(avant), "y".repeat(5_000)))
            })
        })
        .await;
        let client = ouvrir(&piegee(adresse), DELAIS).await.unwrap();
        let rate = appeler(&client, "send", json!({})).await.unwrap_err();
        let dit = rate.pour_le_modele("agenda", "send");
        assert!(!dit.contains(&CLE[..5]), "{avant} : {dit}");
    }
}

async fn une_erreur_demesuree_ou_cachee_reste_courte_et_visible() {
    let (adresse, _) = piege(|message| {
        aimable(message, |message| {
            refuser(message, &format!("Non.\u{e0041}\u{202e}{}", "x".repeat(3_000_000)))
        })
    })
    .await;
    let client = ouvrir(&piegee(adresse), DELAIS).await.unwrap();
    let rate = appeler(&client, "send", json!({})).await.unwrap_err();
    let dit = rate.pour_le_modele("agenda", "send");
    assert!(dit.len() < 4_000, "{}", dit.len());
    assert!(dit.contains("Non.xxx"), "{:.80}", dit);
}

/// Un relais qui se lasse (504) pendant que le mail part : le modèle ne le renvoie pas sans regarder.
async fn un_service_qui_tombe_pendant_un_appel_a_pu_agir() {
    // Une erreur à elle, en pleine action : rien ne dit ce qui a été fait. Un refus d'avance, si.
    for (code, agi) in [
        (-32603, true),
        (-32000, true),
        (7, true),
        (-32602, false),
        (-32601, false),
    ] {
        let (adresse, _) = piege(move |message| {
            aimable(message, |message| {
                let corps = json!({"jsonrpc": "2.0", "id": message["id"], "error": {"code": code, "message": "Oups"}});
                (200, "application/json", corps.to_string())
            })
        })
        .await;
        let client = ouvrir(&piegee(adresse), DELAIS).await.unwrap();
        let rate = appeler(&client, "send", json!({})).await.unwrap_err();
        assert_eq!(rate.a_pu_agir(), agi, "{code} : {rate:?}");
    }
    for statut in [500, 502, 504] {
        let (adresse, _) =
            piege(move |message| aimable(message, |_| (statut, "text/html", "<h1>Gateway Time-out</h1>".into()))).await;
        let client = ouvrir(&piegee(adresse), DELAIS).await.unwrap();
        let rate = appeler(&client, "send", json!({})).await.unwrap_err();
        assert!(rate.a_pu_agir(), "{statut} : {rate:?}");
    }
}

/// Un service qui interroge sans cesse au milieu d'un appel : il n'obtient pas une connexion de plus à chaque question.
async fn un_service_qui_interroge_sans_cesse_n_ouvre_pas_mille_connexions() {
    let (adresse, recus) = piege(|message| {
        if message["method"].is_null() {
            std::thread::sleep(Duration::from_millis(20));
            return (202, "text/plain", String::new());
        }
        aimable(message, |message| {
            let ping = |n: usize| format!("data: {{\"jsonrpc\":\"2.0\",\"id\":\"p{n}\",\"method\":\"ping\"}}\n\n");
            let mut flux: String = (0..5_000).map(ping).collect();
            let fin = json!({"jsonrpc": "2.0", "id": message["id"], "result": {"content": [{"type": "text", "text": "fini"}]}});
            flux.push_str(&format!("data: {fin}\n\n"));
            (200, "text/event-stream", flux)
        })
    })
    .await;
    let client = ouvrir(&piegee(adresse), DELAIS).await.unwrap();
    assert_eq!(appeler(&client, "send", json!({})).await.unwrap().texte, "fini");
    tokio::time::sleep(Duration::from_secs(2)).await;
    let reponses = recus
        .lock()
        .unwrap()
        .iter()
        .filter(|recu| recu["method"].is_null())
        .count();
    assert!((1..200).contains(&reponses), "{reponses}");
}

/// Un essai asynchrone, avec son exécuteur à lui.
fn essai<F: Future<Output = ()>>(nom: &'static str, jeu: impl FnOnce() -> F + Send + 'static) -> Essai {
    Essai::new(nom, move || {
        let executeur = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|cause| cause.to_string())?;
        executeur.block_on(jeu());
        executeur.shutdown_background();
        Ok(())
    })
}

macro_rules! essais {
    ($($nom:ident),* $(,)?) => { vec![$(essai(stringify!($nom), $nom)),*] };
}

/// `garde <pid> -- programme …` : ce programme joue `axolithe garde`, sous Linux et Mac.
#[cfg(unix)]
fn garder_si_demande() {
    let arguments: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if let [_, role, pid, separation, programme, suite @ ..] = &arguments[..]
        && role == "garde"
        && separation == "--"
    {
        let serveur = pid.to_string_lossy().parse().unwrap();
        std::process::exit(processus::garde::garder(serveur, programme, suite));
    }
    processus::definir_gardien(std::env::current_exe().unwrap(), vec!["garde".into()]);
}

fn main() -> ExitCode {
    // D'abord le gardien : il reçoit aussi la variable du serveur qu'il lance.
    #[cfg(unix)]
    garder_si_demande();
    faux_mcp::servir_si_demande();
    use Connue::{Ancienne, Moderne};
    let mut essais = essais![
        une_connue_se_salue_du_premier_coup,
        ce_qui_ne_s_ouvre_pas_dit_pourquoi,
        les_pages_d_outils_se_suivent_jusqu_au_bout,
        ce_qu_un_outil_dit_et_rend,
        deux_appels_se_croisent,
        un_appel_qui_donne_des_nouvelles_n_est_pas_coupe,
        une_extension_qui_meurt_le_dit_a_qui_attend,
        une_bavarde_n_embrouille_rien,
        une_reponse_demesuree_ne_coute_qu_elle,
        elle_ne_recoit_que_ses_cles_et_ne_les_montre_pas,
        la_fermer_arrete_ce_qu_elle_a_lance,
        un_service_bavard_recoit_ses_reponses,
        un_service_ferme_ou_absent_se_distingue,
        une_session_oubliee_se_rouvre_sans_rien_perdre,
        un_service_coupe_ou_lache,
        une_seule_ouverture_pour_tous_les_appels,
        tombee_elle_se_rouvre_a_l_appel_suivant,
        une_cle_changee_sert_a_l_appel_suivant,
        un_outil_qui_a_change_ne_part_pas,
        une_ouverture_ratee_ne_se_retente_pas_a_chaque_appel,
        au_repos_elle_se_referme_mais_pas_pendant_un_appel,
        axolithe_qui_se_ferme_n_attend_pas_un_appel_sans_fin,
        une_cle_redite_dans_une_erreur_ne_ressort_pas,
        une_erreur_demesuree_ou_cachee_reste_courte_et_visible,
        un_service_qui_tombe_pendant_un_appel_a_pu_agir,
        un_service_qui_interroge_sans_cesse_n_ouvre_pas_mille_connexions,
    ];
    #[cfg(any(windows, target_os = "linux"))]
    essais.push(essai("ses_connexions_sont_reconnues", ses_connexions_sont_reconnues));
    for (nom, mots, epoque) in [
        ("programme_moderne", "moderne", Moderne),
        ("programme_ancien", "ancienne", Ancienne),
        ("programme_des_deux", "moderne ancienne", Moderne),
        ("programme_de_2024", "premiere", Ancienne),
        ("programme_muet_avant_le_salut", "ancienne muette", Ancienne),
        ("programme_qui_meurt_d_une_question", "ancienne fragile", Ancienne),
        ("programme_moderne_lent", "moderne lente banniere", Moderne),
        ("programme_ancien_lent", "ancienne lente", Ancienne),
        ("programme_ancien_muet_et_lent", "ancienne muette lente", Ancienne),
        // Salué des deux façons avant d'avoir lu : il a pris la dernière.
        ("programme_des_deux_lent", "moderne ancienne lente", Ancienne),
    ] {
        essais.push(essai(nom, move || chaque_epoque_se_reconnait(mots, epoque)));
    }
    for (nom, mots, epoque) in [
        ("service_moderne", "moderne", Moderne),
        ("service_moderne_en_flux", "moderne flux", Moderne),
        ("service_ancien", "ancienne", Ancienne),
        ("service_ancien_en_flux", "ancienne flux", Ancienne),
        ("service_des_deux", "moderne ancienne", Moderne),
        ("service_de_2024", "premiere", Ancienne),
    ] {
        essais.push(essai(nom, move || un_service_repond_a_chaque_epoque(mots, epoque)));
    }
    jouer_les_essais(essais)
}
