use serde_json::{Value, json};

use super::*;

fn dit(qui: &str, texte: &str) -> Value {
    json!({"role": qui, "content": texte})
}

/// La demande de ces messages, avec la note du dernier : `prises` dure, `fait` n'est que de ce message.
fn demande(dites: &mut Dites, page: &[Value], montre: Option<Value>, prises: &str, fait: &str) -> Vec<Value> {
    let ecrits: Vec<usize> = (0..page.len()).filter(|rang| page[*rang]["role"] == "user").collect();
    let lignes = vec![
        Ligne::qui_dure(prises.into(), "Aucune prise."),
        Ligne::de_ce_message(fait.into()),
    ];
    let mut messages = page.to_vec();
    dites.garder(&messages, &ecrits, true);
    dites.dire(page, &ecrits, montre, lignes, Some(&|lignes| format!("<{lignes}>")));
    dites.poser(&mut messages, &ecrits);
    messages
}

#[test]
fn ce_qui_a_ete_dit_reste_et_seul_ce_qui_change_se_dit() {
    let mut dites = Dites::default();
    let mut page = vec![dit("system", "S"), dit("user", "A")];
    let une = demande(&mut dites, &page, None, "images 1", "");
    assert_eq!(une[1..], [dit("user", "<images 1>"), dit("user", "A")]);
    // Le même tour continue : rien ne bouge, même si une prise vient de se faire.
    page.push(dit("assistant", "B"));
    let deux = demande(&mut dites, &page, None, "images 1, 2", "");
    assert_eq!((&deux[..3], deux.len()), (&une[..], 4));
    // Rien de neuf au message suivant : pas de note du tout. Puis ce qui change, et ce qui n'est que de ce message.
    page.push(dit("user", "C"));
    let mut trois = dites.clone();
    let trois = demande(&mut trois, &page, None, "images 1", "");
    assert_eq!((&trois[..4], &trois[4..]), (&deux[..], &[dit("user", "C")][..]));
    let trois = demande(&mut dites, &page, None, "images 1, 2", "trois images");
    assert_eq!(
        trois[4..],
        [dit("user", "<images 1, 2\ntrois images>"), dit("user", "C")]
    );
    // Plus aucune : cela se dit aussi, une fois.
    page.extend([dit("assistant", "D"), dit("user", "E")]);
    let quatre = demande(&mut dites, &page, None, "", "");
    assert_eq!(
        (&quatre[..6], &quatre[7]),
        (&trois[..], &dit("user", "<Aucune prise.>"))
    );
    page.extend([dit("assistant", "F"), dit("user", "G")]);
    assert_eq!(demande(&mut dites, &page, None, "", "").len(), quatre.len() + 2);
}

#[test]
fn un_message_modifie_ou_regenere_a_une_note_neuve_et_un_oubli_redit_tout() {
    let mut dites = Dites::default();
    let copie = json!({"role": "user", "content": [{"type": "text", "text": "Vu"}, {"type": "image_url"}]});
    let mut page = vec![dit("user", "A")];
    demande(&mut dites, &page, None, "images 1", "");
    page.extend([dit("assistant", "B"), dit("user", "C")]);
    let deux = demande(&mut dites, &page, Some(copie.clone()), "images 1, 2", "");
    assert_eq!(deux[3..], [copie, dit("user", "<images 1, 2>"), dit("user", "C")]);
    assert!(dites.poids() > estimation::JETONS_PAR_IMAGE);
    // Régénéré : sa note dit ce qui est vrai maintenant. Modifié : de même, et celle d'avant reste.
    let de_nouveau = demande(&mut dites, &page, None, "images 1, 3", "");
    assert_eq!(de_nouveau[3..], [dit("user", "<images 1, 3>"), dit("user", "C")]);
    page[2] = dit("user", "C2");
    let modifie = demande(&mut dites, &page, None, "images 1", "");
    assert_eq!((&modifie[..3], &modifie[3..]), (&deux[..3], &[dit("user", "C2")][..]));
    // Un modèle qui ne voit plus les images n'en relit aucune ; oublié, le dernier message redit tout.
    let mut vues = Dites::default();
    demande(
        &mut vues,
        &page,
        Some(json!({"role": "user", "content": [{"type": "image_url"}]})),
        "",
        "",
    );
    page.push(dit("assistant", "D"));
    vues.garder(&page, &[0, 2], false);
    assert_eq!(vues.poids(), 0);
    assert!(dites.oublier() && !dites.oublier());
    page.push(dit("user", "E"));
    let tout = demande(&mut dites, &page, None, "images 1", "");
    assert_eq!((&tout[..4], &tout[4]), (&page[..4], &dit("user", "<images 1>")));
}

#[test]
fn en_ligne_les_lignes_vont_a_la_fin_du_message() {
    let page = [
        dit("user", "A"),
        json!({"role": "user", "content": [{"type": "text", "text": "B"}]}),
    ];
    for (rang, attendu) in [
        (0, json!("A\n\n[P]")),
        (
            1,
            json!([{"type": "text", "text": "B"}, {"type": "text", "text": "[P]"}]),
        ),
    ] {
        let (mut dites, mut messages) = (Dites::default(), page.to_vec());
        dites.dire(&page, &[rang], None, vec![Ligne::qui_dure("\n\n[P]".into(), "")], None);
        dites.poser(&mut messages, &[rang]);
        assert_eq!((messages.len(), &messages[rang]["content"]), (2, &attendu));
    }
}

#[test]
fn une_liste_dit_qu_elle_remplace_celle_d_avant_et_se_redit_quand_le_message_en_parle() {
    let (mut dites, mut page) = (Dites::default(), Vec::new());
    for (prises, nommee, attendu) in [
        ("1, 2", false, "1, 2"),
        ("2, 3", false, "2, 3 Remplace."),
        ("2, 3", false, ""),
        // Le message en parle : redite près de lui, telle quelle.
        ("2, 3", true, "2, 3"),
        ("3", true, "3 Remplace."),
        ("", true, "Aucune."),
        ("", true, ""),
        // Plus aucune liste au-dessus ne vaut : rien à remplacer.
        ("4", false, "4"),
    ] {
        page.push(dit("user", prises));
        let ecrits: Vec<usize> = (0..page.len()).filter(|rang| page[*rang]["role"] == "user").collect();
        let ligne = Ligne::liste(prises.into(), "Aucune.", " Remplace.", nommee);
        dites.garder(&page, &ecrits, true);
        dites.dire(&page, &ecrits, None, vec![ligne], Some(&|lignes| lignes.into()));
        let note = dites
            .notes
            .last()
            .and_then(|note| note.avant.first())
            .map(|m| m["content"].clone());
        assert_eq!(note.unwrap_or(json!("")), attendu, "{prises}, nommée : {nommee}");
        page.push(dit("assistant", "Oui."));
    }
}
