use axolithe_outils::workspace::Sien as _;

use super::*;
use crate::changements::siens::SesTravaux;

const SECRET: &str = "autre/secret.txt";

/// Le Workspace tient lieu de travaux ; `autre` y est le dossier d'une autre conversation.
fn monde() -> (Monde, SesTravaux) {
    let monde = Monde::new(&[(SECRET, "à l'autre")]);
    let siens = SesTravaux::new(&monde.historique(), ICI, monde.boite.workspace.depart());
    (monde, siens)
}

/// Lesquels de ces chemins se relisent sans rien demander ; une question se pose pour les autres.
fn sans_question<'a>(monde: &Monde, siens: &SesTravaux, noms: &[&'a str]) -> Vec<&'a str> {
    noms.iter().filter(|nom| siens.tient(&monde.a(nom))).copied().collect()
}

#[tokio::test]
async fn modifier_un_fichier_deja_la_ne_le_donne_pas() {
    let (monde, siens) = monde();
    monde.ecrire("un", SECRET, "retouché").await;
    assert_eq!(sans_question(&monde, &siens, &[SECRET]), [""; 0]);
}

#[tokio::test]
async fn les_travaux_refaits_pour_ecrire_ne_sont_pas_tous_a_elle() {
    let monde = Monde::new(&[]);
    let siens = SesTravaux::new(
        &monde.historique(),
        ICI,
        &monde.boite.workspace.depart().join("travaux"),
    );
    monde.ecrire("un", "travaux/mien/a.txt", "à moi").await;
    let noms = ["travaux/mien/a.txt", "travaux/autre/secret.txt"];
    assert_eq!(sans_question(&monde, &siens, &noms), ["travaux/mien/a.txt"]);
}

#[tokio::test]
async fn ce_qui_arrive_dans_un_dossier_a_elle_reste_a_qui_il_etait() {
    let (monde, siens) = monde();
    monde.ecrire("un", "mien/a.txt", "à moi").await;
    monde.deplacer("un", &[("autre", "mien/autre")]).await;
    let noms = ["mien/a.txt", "mien/autre/secret.txt"];
    assert_eq!(sans_question(&monde, &siens, &noms), ["mien/a.txt"]);
    // Même rangé ailleurs avec tout le dossier.
    monde.deplacer("un", &[("mien", "range")]).await;
    let noms = ["range/a.txt", "range/autre/secret.txt"];
    assert_eq!(sans_question(&monde, &siens, &noms), ["range/a.txt"]);
}

#[tokio::test]
async fn son_travail_renomme_se_relit_et_son_ancienne_place_n_est_plus_a_elle() {
    let (monde, siens) = monde();
    monde.ecrire("un", "site/index.html", "<p>").await;
    monde.ecrire("un", "notes.txt", "à faire").await;
    assert_eq!(
        sans_question(&monde, &siens, &["site/index.html", "notes.txt"]),
        ["site/index.html", "notes.txt"]
    );
    monde
        .deplacer("un", &[("site", "vieux"), ("notes.txt", "vieux/notes.txt")])
        .await;
    monde.ecrire("un", "vieux/pages/b.html", "<p>").await;
    // Une autre conversation reprend le nom.
    monde
        .faire_dans(
            LA,
            "la",
            "write",
            json!({"path": "site/secret.txt", "content": "à l'autre"}),
        )
        .await;
    let siennes = ["vieux", "vieux/index.html", "vieux/notes.txt", "vieux/pages/b.html"];
    assert_eq!(sans_question(&monde, &siens, &siennes), siennes);
    assert_eq!(
        sans_question(&monde, &siens, &["site/secret.txt", "notes.txt"]),
        [""; 0]
    );
}

#[tokio::test]
async fn remettre_reprend_ce_qui_etait_a_elle_et_retablir_le_rend() {
    let (monde, siens) = monde();
    monde.ecrire("un", "site/a.txt", "à moi").await;
    monde.deplacer("deux", &[("site", "vieux")]).await;
    let noms = ["site/a.txt", "vieux/a.txt"];
    assert_eq!(sans_question(&monde, &siens, &noms), ["vieux/a.txt"]);
    monde.appliquer("deux", Sens::Remettre);
    assert_eq!(sans_question(&monde, &siens, &noms), ["site/a.txt"]);
    monde.appliquer("deux", Sens::Retablir);
    assert_eq!(sans_question(&monde, &siens, &noms), ["vieux/a.txt"]);
    monde.appliquer("deux", Sens::Remettre);
    // Le fichier part, et le dossier créé pour lui avec : le nom est libre pour une autre conversation.
    monde.appliquer("un", Sens::Remettre);
    assert_eq!(sans_question(&monde, &siens, &["site", "site/a.txt"]), [""; 0]);
    monde.appliquer("un", Sens::Retablir);
    assert_eq!(
        sans_question(&monde, &siens, &["site", "site/a.txt"]),
        ["site", "site/a.txt"]
    );
    monde.appliquer("un", Sens::Remettre);
    monde
        .faire_dans(
            LA,
            "la",
            "write",
            json!({"path": "site/secret.txt", "content": "à l'autre"}),
        )
        .await;
    assert_eq!(sans_question(&monde, &siens, &["site/secret.txt"]), [""; 0]);
}

#[tokio::test]
async fn ce_qu_une_commande_efface_n_est_plus_a_elle_et_une_remise_ne_donne_pas_le_fichier_d_un_autre() {
    let (monde, siens) = monde();
    monde.ecrire("un", "a.txt", "à moi").await;
    monde.commande("un", |monde| fs::remove_file(monde.a("a.txt")).unwrap());
    monde
        .faire_dans(LA, "la", "write", json!({"path": "a.txt", "content": "à l'autre"}))
        .await;
    assert_eq!(sans_question(&monde, &siens, &["a.txt"]), [""; 0]);
    // Modifié, effacé par la commande, puis remis : il revient avec ce que l'autre y avait.
    monde.ecrire("deux", SECRET, "retouché").await;
    monde.commande("deux", |monde| fs::remove_file(monde.a(SECRET)).unwrap());
    monde.appliquer("deux", Sens::Remettre);
    assert_eq!(monde.lire(SECRET).as_deref(), Some("à l'autre"));
    assert_eq!(sans_question(&monde, &siens, &[SECRET]), [""; 0]);
}
