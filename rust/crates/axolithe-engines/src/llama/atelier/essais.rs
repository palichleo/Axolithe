use super::*;

const MIO: u64 = 1 << 20;

#[test]
fn un_motif_ne_designe_qu_un_tenseur() {
    assert_eq!(motif("blk.1.ffn_up.weight"), r"^blk\.1\.ffn_up\.weight$");
    assert_eq!(motif("Etage+1/a-b"), r"^.tage\+1\/a-b$");
    let lu = |nom: &str| regex::Regex::new(&motif(nom).replace(r"\/", "/")).unwrap();
    assert!(lu("blk.1.a.weight").is_match("blk.1.a.weight"));
    assert!(!lu("blk.1.a.weight").is_match("blk.11.a.weight") && !lu("a.weight").is_match("blk.1.a.weight"));
}

#[test]
fn la_place_d_un_contexte_est_celle_de_la_carte_quand_le_moteur_la_voit() {
    let dit = "0.00.109.848 I llama_fit_params: printing estimated memory in MiB to stdout (device, model, context, compute) ...\n\
               Host 8023 2228 638 \n";
    let compte = |octets: u64, calcul: u64, sur_carte: bool| {
        Some(Compte {
            contexte: 131_072,
            octets: octets * MIO,
            calcul: calcul * MIO,
            sur_carte,
            ..Compte::default()
        })
    };
    assert_eq!(lire_compte(dit, 131_072), compte(2228, 638, false));
    assert_eq!(
        lire_compte("CUDA0 100 20 300\nHost 7 5 40\n", 131_072),
        compte(20, 300, true)
    );
    assert_eq!(lire_compte("-c 131072 -ngl 29\n", 131_072), None);
}

#[test]
fn un_moteur_sans_ses_outils_ne_convertit_pas() {
    let dossier = tempfile::tempdir().unwrap();
    let ici = |nom: &str| dossier.path().join(format!("{nom}{}", std::env::consts::EXE_SUFFIX));
    let moteur = ici("llama-server");
    std::fs::write(ici("llama-quantize"), b"").unwrap();
    assert!(Atelier::trouver(&moteur).is_none());
    std::fs::write(ici("llama-fit-params"), b"").unwrap();
    assert!(Atelier::trouver(&moteur).is_some());
    let montre = |carte: Option<&Carte>| {
        let siennes = variables(&moteur, carte).into_iter();
        let montrees = siennes.filter(|(nom, _)| nom == "CUDA_VISIBLE_DEVICES");
        montrees.map(|(_, valeur)| valeur).collect::<Vec<_>>()
    };
    let une = vec![("CUDA_VISIBLE_DEVICES".to_string(), "GPU-1".to_string())];
    assert_eq!(montre(None), ["-1"]);
    assert_eq!(montre(Some(&une)), ["GPU-1"]);
    assert!(montre(Some(&Vec::new())).is_empty(), "un ordinateur d'une carte");
}
