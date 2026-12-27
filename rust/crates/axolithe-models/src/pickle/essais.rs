use std::io::Write;

use axolithe_essais::pth::{Pickle, d_avant};

use super::*;

/// L'archive qu'écrit PyTorch depuis la version 1.6.
fn archive(pickle: &[u8]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let tel_quel = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (nom, octets) in [
        ("modele/data.pkl", pickle),
        ("modele/data/0", b"0000"),
        ("modele/version", b"3\n"),
    ] {
        zip.start_file(nom, tel_quel).unwrap();
        zip.write_all(octets).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn lu(octets: &[u8]) -> Result<Contenu, Refus> {
    let mut fichier = tempfile::tempfile().unwrap();
    fichier.write_all(octets).unwrap();
    lire(&mut fichier)
}

fn poids(octets: &[u8], dedans: &[&str]) -> Value {
    let dedans: Vec<String> = dedans.iter().map(|nom| (*nom).to_string()).collect();
    Value::Object(lu(octets).unwrap().poids(&dedans))
}

const DEUX: [(&str, &[u32]); 2] = [("a.weight", &[64, 3, 3, 3]), ("a.bias", &[64])];

#[test]
fn un_pth_dit_le_nom_le_type_et_la_forme_de_ses_poids() {
    let attendu = json!({
        "a.weight": { "dtype": "F32", "shape": [64, 3, 3, 3] },
        "a.bias": { "dtype": "F32", "shape": [64] },
    });
    let table = Pickle::default().table(&DEUX).fini();
    assert_eq!(poids(&archive(&table), &[]), attendu);
    // Le rangement d'avant PyTorch 1.6 : trois pickles d'abord, les nombres après.
    assert_eq!(poids(&d_avant(&table), &[]), attendu);
}

#[test]
fn les_poids_ranges_dans_une_table_sont_ceux_de_la_table() {
    let range = Pickle::default()
        .mettre(b"}q\0(")
        .texte("params_ema")
        .table(&DEUX)
        .texte("iter")
        .mettre(b"K\x05u")
        .fini();
    let octets = archive(&range);
    let table = poids(&octets, &["params_ema", "params"]);
    assert_eq!(table["a.bias"]["shape"], json!([64]));
    assert_eq!(table.as_object().unwrap().len(), 2);
    // Sans la règle, ce qui n'est pas un poids se voit : la signature le refusera.
    assert_eq!(poids(&octets, &[]), json!({ "params_ema": {}, "iter": {} }));
}

#[test]
fn un_fichier_qui_demande_autre_chose_que_des_poids_est_refuse_sans_etre_execute() {
    let temoin = std::env::temp_dir().join(format!("axolithe-pickle-{}", std::process::id()));
    let commande = format!("echo oui > \"{}\"", temoin.display());
    for (module, nom, dit) in [
        ("os", "system", "os.system"),
        ("nt", "system", "nt.system"),
        ("__builtin__", "eval", "builtins.eval"),
        ("torch.hub", "load", "torch.hub.load"),
        ("torch", "load", "torch.load"),
        ("torch", "int_or_worse.system", "torch.int_or_worse.system"),
    ] {
        let mauvais = Pickle::default()
            .mettre(format!("c{module}\n{nom}\n(").as_bytes())
            .texte(&commande)
            .mettre(b"tR")
            .fini();
        assert_eq!(
            lu(&archive(&mauvais)).err(),
            Some(Refus::Programme(dit.into())),
            "{nom}"
        );
    }
    assert!(!temoin.exists());
}

#[test]
fn un_fichier_abime_est_refuse_sans_rien_faire_tomber() {
    let entier = archive(&Pickle::default().table(&DEUX).fini());
    assert_eq!(lu(b"").err(), Some(Refus::Illisible));
    assert_eq!(lu(b"PK pas une archive").err(), Some(Refus::Illisible));
    assert_eq!(lu(b"<html>une page</html>").err(), Some(Refus::Illisible));
    for fin in (0..entier.len()).step_by(7) {
        assert!(lu(&entier[..fin]).is_err(), "coupé à {fin}");
    }
    // Chaque instruction changée, une à une : un refus ou une lecture, jamais une chute.
    let pickle = Pickle::default().table(&DEUX).fini();
    for place in 0..pickle.len() {
        for octet in [
            0, b'(', b')', b'R', b'Q', b'u', b'e', b'b', b'h', b'.', b't', 0x87, 0xff,
        ] {
            let mut change = pickle.clone();
            change[place] = octet;
            if let Ok(contenu) = Machine::new(&change).lire() {
                contenu.poids(&["a.weight".into()]);
            }
        }
    }
    // Une table qui se tient elle-même.
    let boucle = Pickle::default()
        .mettre(b"}q\0(")
        .texte("params")
        .mettre(b"h\0u")
        .fini();
    assert_eq!(poids(&archive(&boucle), &["params", "params"]), json!({ "params": {} }));
}

#[test]
fn un_entier_long_garde_son_signe() {
    for (octets, attendu) in [
        (&[][..], Some(0)),
        (&[0xff, 0][..], Some(255)),
        (&[0xff][..], Some(-1)),
        (&[0, 0x80][..], Some(-32768)),
        (&[0; 9][..], None),
    ] {
        assert_eq!(entier_long(octets), attendu);
    }
}
