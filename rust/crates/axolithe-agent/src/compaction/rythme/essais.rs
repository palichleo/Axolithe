use super::*;
use serde_json::json;

#[test]
fn par_lots_tant_que_le_moteur_reprend_son_cache() {
    let mut rythme = Rythme::default();
    assert!(!rythme.continu());
    // Le cache est repris : par lots.
    rythme.passage(true, Some(10_000), Some(9_500));
    rythme.passage(true, Some(12_000), Some(10_000));
    assert!(!rythme.continu());
    // Une fois tout relu : pas encore.
    rythme.passage(true, Some(14_000), Some(0));
    assert!(!rythme.continu());
    // Deux fois de suite : continu.
    rythme.passage(true, Some(16_000), Some(256));
    assert!(rythme.continu());
    // Le cache est repris de nouveau : par lots.
    rythme.passage(true, Some(18_000), Some(16_000));
    assert!(!rythme.continu());
}

#[test]
fn seuls_comptent_les_passages_ou_le_debut_n_a_pas_change_et_qui_sont_mesures() {
    let mut rythme = Rythme::default();
    // Le début a changé (un allègement, un nouveau message) : tout relire est normal, ça ne compte pas.
    rythme.passage(false, Some(14_000), Some(0));
    rythme.passage(false, Some(14_000), Some(0));
    assert!(!rythme.continu());
    // Un service qui ne dit rien de son cache : rien ne change.
    rythme.passage(true, Some(14_000), None);
    rythme.passage(true, None, Some(0));
    assert!(!rythme.continu());
    rythme.passage(true, Some(14_000), Some(0));
    rythme.passage(false, Some(14_000), Some(0));
    rythme.passage(true, Some(15_000), Some(0));
    assert!(rythme.continu(), "un passage au début changé n'interrompt pas la suite");
}

#[test]
fn une_demande_qui_ne_fait_qu_ajouter_a_la_fin_se_reconnait() {
    let avant = json!({"tools": [{"name": "read"}], "messages": [{"role": "system", "content": "S"}, {"role": "user", "content": "A"}]});
    let apres = json!({"tools": [{"name": "read"}], "messages": [
        {"role": "system", "content": "S"}, {"role": "user", "content": "A"}, {"role": "assistant", "content": "B"}
    ]});
    assert!(ajout_seul(&empreintes(&avant), &empreintes(&apres)));
    // Un message d'avant changé, ou d'autres outils : le début a changé.
    let change = json!({"tools": [{"name": "read"}], "messages": [{"role": "system", "content": "S"}, {"role": "user", "content": "A2"}]});
    assert!(!ajout_seul(&empreintes(&avant), &empreintes(&change)));
    let outils =
        json!({"tools": [], "messages": [{"role": "system", "content": "S"}, {"role": "user", "content": "A"}]});
    assert!(!ajout_seul(&empreintes(&avant), &empreintes(&outils)));
    // Rien d'avant : pas un ajout.
    assert!(!ajout_seul(&[], &empreintes(&avant)));
    let mut muet = apres.clone();
    muet["thinking"] = json!("off");
    assert!(ajout_seul(&empreintes(&avant), &empreintes(&muet)));
    assert_eq!(empreintes(&avant), empreintes(&avant.clone()));
}

/// Le journal nomme les outils qui ont changé, sans rien recopier de ce qu'ils disent.
#[test]
fn les_outils_qui_changent_se_nomment() {
    let demande = |siens: &[(&str, &str)]| {
        let tous = siens
            .iter()
            .map(|(nom, dit)| json!({"type": "function", "function": {"name": nom, "description": dit}}));
        outils(&json!({"tools": tous.collect::<Vec<_>>()}))
    };
    let avant = demande(&[("create_image", "Krea"), ("read", "Lit"), ("task", "Confie")]);
    assert_eq!(outils_changes(&avant, &avant), "");
    let apres = demande(&[("create_image", "Krea, secret"), ("read", "Lit"), ("recall", "Cherche")]);
    assert_eq!(
        outils_changes(&avant, &apres),
        "ajoutés : recall ; retirés : task ; dits autrement : create_image"
    );
    assert_eq!(
        outils_changes(&avant, &outils(&json!({}))),
        "retirés : create_image, read, task"
    );
}

/// Quand le moteur relit tout, le journal dit quelle partie a changé, sans rien en recopier.
#[test]
fn la_cause_d_une_relecture_se_dit_sans_un_mot_de_la_conversation() {
    let demande = |outils: &str, effort: &str, consignes: &str, messages: &[&str]| {
        let mut tous = vec![json!({"role": "system", "content": consignes})];
        tous.extend(messages.iter().map(|dit| json!({"role": "user", "content": dit})));
        empreintes(&json!({"tools": [{"name": outils}], "thinking": effort, "messages": tous}))
    };
    let avant = demande("read", "medium", "Secret", &["A", "B"]);
    let cause = |apres: &[u64]| cause_d_une_relecture(&avant, apres, Some(30_000), Some(0));
    let dite = |apres: &[u64]| cause(apres).expect("tout relu");
    assert_eq!(
        dite(&demande("read", "medium", "Secret 2", &["A", "B", "C"])),
        "les consignes"
    );
    assert_eq!(
        dite(&demande("write", "low", "Secret", &["A", "B", "C"])),
        "la réflexion demandée, les outils"
    );
    assert_eq!(
        dite(&demande("read", "medium", "Secret", &["A", "B2", "C"])),
        "la conversation dès le message 2 sur 3"
    );
    assert_eq!(
        dite(&demande("read", "medium", "Secret", &["A"])),
        "la conversation dès le message 2 sur 1"
    );
    assert_eq!(dite(&demande("read", "medium", "Secret", &["A", "B", "C"])), "rien");
    // Le cache repris, une conversation qui commence, un service muet : rien à dire.
    let apres = demande("read", "medium", "Secret 2", &["A"]);
    assert_eq!(cause_d_une_relecture(&avant, &apres, Some(30_000), Some(28_000)), None);
    let relue_en_partie = cause_d_une_relecture(&avant, &apres, Some(30_000), Some(12_000));
    assert!(relue_en_partie.is_some_and(|cause| cause.starts_with("les consignes")));
    assert_eq!(cause_d_une_relecture(&[], &apres, Some(30_000), Some(0)), None);
    assert_eq!(cause_d_une_relecture(&avant, &apres, Some(30_000), None), None);
}
