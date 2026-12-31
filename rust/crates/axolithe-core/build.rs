//! Les fiches des blocs (`blocs/*.json`), prises telles quelles dans le programme et dans l'installeur : en poser une suffit.

use std::path::Path;

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=blocs");
    println!("cargo:rerun-if-changed=build.rs");
    let ici = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let mut fiches: Vec<_> = std::fs::read_dir("blocs")?
        .filter_map(|entree| Some(entree.ok()?.file_name().to_string_lossy().into_owned()))
        .filter(|nom| nom.ends_with(".json"))
        .collect();
    fiches.sort();
    let lignes = fiches
        .iter()
        .map(|nom| format!("    include_str!({:?}),\n", Path::new(&ici).join("blocs").join(nom)));
    let sortie = Path::new(&std::env::var("OUT_DIR").unwrap_or_default()).join("blocs.rs");
    std::fs::write(sortie, format!("&[\n{}]", lignes.collect::<String>()))
}
