//! La place et le temps, mesurés à la main sur une base inventée, faite puis effacée :
//! `COPIES_MO=1000 cargo test --release -p axolithe-store copies::essais::mesure -- --ignored --nocapture`

use std::time::Instant;

use super::*;

/// Des phrases tirées d'un vocabulaire inventé, fréquent comme une langue l'est (un mot sur `rang` revient en 1/`rang`).
fn phrase(graine: &mut u64, mots: usize) -> String {
    let mut tirer = || {
        *graine ^= *graine << 13;
        *graine ^= *graine >> 7;
        *graine ^= *graine << 17;
        *graine
    };
    let mut texte = String::new();
    for _ in 0..mots {
        let rang = (30_000f64.powf((tirer() % 1_000_000) as f64 / 1e6)) as u64;
        let mut lettres = rang.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        for _ in 0..2 + rang.ilog2() / 3 {
            texte.push(b"bcdfglmnprstv"[(lettres % 13) as usize] as char);
            texte.push(b"aeiou"[(lettres / 13 % 5) as usize] as char);
            lettres /= 65;
        }
        texte.push(' ');
    }
    texte
}

#[test]
#[ignore = "une mesure, à la main"]
fn la_place_et_le_temps() {
    let voulu: u64 = std::env::var("COPIES_MO")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(10)
        << 20;
    let lieu = Lieu::new();
    let mut graine = 42;
    let mut n = 0u32;
    lieu.base().tenir().execute_batch("PRAGMA synchronous = OFF;").unwrap();
    while fs::metadata(lieu.chemin()).unwrap().len() < voulu {
        let messages: Vec<_> = (0..20)
            .flat_map(|_| {
                [
                    json!({"role": "user", "content": phrase(&mut graine, 40)}),
                    json!({"role": "assistant", "content": phrase(&mut graine, 300), "reasoning": phrase(&mut graine, 200)}),
                ]
            })
            .collect();
        let entree = json!({"id": format!("aaaaaaaa-0000-4000-8000-{n:012}"), "messages": messages});
        let mut connexion = lieu.base().tenir();
        conversations::enregistrer(
            &mut connexion,
            &lieu.donnees().join("history"),
            entree.as_object().unwrap(),
            &Options::default(),
        )
        .unwrap();
        n += 1;
    }
    lieu.base()
        .tenir()
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
        .unwrap();
    let mo = |octets: u64| octets as f64 / f64::from(1 << 20);
    let base = fs::metadata(lieu.chemin()).unwrap().len();
    println!("base : {:.1} Mo, {n} conversations", mo(base));
    let debut = Instant::now();
    assert!(lieu.soigner().unwrap());
    println!(
        "la copie du jour : {:.1} s, {:.1} Mo ({:.0} %)",
        debut.elapsed().as_secs_f64(),
        mo(lieu.voir().octets),
        100.0 * lieu.voir().octets as f64 / base as f64
    );
    for niveau in [1, 6] {
        let (debut, vers) = (Instant::now(), fs::File::create(lieu.donnees().join("n.gz")).unwrap());
        let mut vers = flate2::write::GzEncoder::new(vers, flate2::Compression::new(niveau));
        std::io::copy(&mut fs::File::open(lieu.chemin()).unwrap(), &mut vers).unwrap();
        let pese = vers.finish().unwrap().metadata().unwrap().len();
        println!(
            "gzip {niveau} seul : {:.1} s, {:.1} Mo",
            debut.elapsed().as_secs_f64(),
            mo(pese)
        );
    }
    fs::remove_file(lieu.donnees().join("n.gz")).unwrap();
    let efface = Geste::Conversation {
        id: "aaaaaaaa-0000-4000-8000-000000000001".into(),
        par_l_utilisateur: true,
    };
    let debut = Instant::now();
    confier(lieu.donnees(), &[efface]).unwrap();
    assert!(!rattraper(lieu.donnees(), lieu.maintenant(), &|| true));
    println!(
        "une conversation effacée de la copie : {:.1} s",
        debut.elapsed().as_secs_f64()
    );
    let debut = Instant::now();
    confier(
        lieu.donnees(),
        &[Geste::Conversation {
            id: "bbbbbbbb-0000-4000-8000-000000000001".into(),
            par_l_utilisateur: true,
        }],
    )
    .unwrap();
    assert!(!rattraper(lieu.donnees(), lieu.maintenant(), &|| true));
    println!("une copie qui ne la tient pas : {:.1} s", debut.elapsed().as_secs_f64());
    let nom = lieu.voir().copies[0].nom.clone();
    let debut = Instant::now();
    preparer(lieu.donnees(), &nom, lieu.maintenant(), &|| true).unwrap();
    println!("préparer un retour : {:.1} s", debut.elapsed().as_secs_f64());
}
