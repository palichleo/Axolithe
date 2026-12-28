//! Ce qui fait ramer un petit ordinateur, ou rétrécit la réserve d'un grand contexte.

use super::places::{carte, lieu, ouvrir};
use super::*;

pub fn essais() -> Vec<(&'static str, Futur)> {
    vec![
        ("un_petit_ordinateur_ne_garde_pas_8_gio_de_conversations", || {
            un_petit_ordinateur_ne_garde_pas_8_gio_de_conversations().boxed()
        }),
        ("un_plus_grand_contexte_ne_reduit_pas_la_reserve", || {
            un_plus_grand_contexte_ne_reduit_pas_la_reserve().boxed()
        }),
    ]
}

/// 8 Gio de mémoire vive, pas de carte, un modèle ordinaire à une place : il ne garde pas 8 Gio de conversations.
async fn un_petit_ordinateur_ne_garde_pas_8_gio_de_conversations() {
    let lieu = Lieu::new("petit", json!({}));
    let moteur = Moteur::new(Options {
        lire_memoire: Arc::new(|| Memoire {
            totale: 8.0 * GIO,
            libre: 5.0 * GIO,
        }),
        ..systeme()
    });
    moteur.demarrer(lieu.lancement()).await.unwrap();
    pret(&moteur).await;
    moteur.arreter().await;
    assert_eq!(lieu.lancements()[0]["env"]["LLAMA_ARG_CACHE_RAM"], "1024");
    plus_rien(&lieu);
}

/// À onze places, 128 K donne plus de réserve que 256 K n'en donnait : 256 K en reçoit autant quand la carte le tient, et garde
/// sinon la sienne, avec toutes ses places.
async fn un_plus_grand_contexte_ne_reduit_pas_la_reserve() {
    let lieu = lieu("places-grand", &json!({}));
    let grand = Lancement {
        contexte: 262_144,
        ..lieu.lancement_entier()
    };
    for (reste, reserve) in [(12_200.0, 294_912), (10_800.0, 262_144)] {
        let (places, args) = ouvrir(&lieu, carte(reste), grand.clone()).await;
        assert_eq!(places, 11, "{reste}");
        let attendu = format!("--ctx-size {reserve} --parallel 11 --kv-unified --kv-unified-per-slot 262144 ");
        assert!(args.contains(&attendu), "{reste} : {args}");
    }
    plus_rien(&lieu);
}
