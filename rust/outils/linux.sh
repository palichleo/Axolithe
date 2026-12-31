#!/bin/sh
# Le workspace compilé et essayé sous Linux, dans Docker (image `rust` officielle) : cargo fmt, clippy et les essais,
# comme avant un commit. Depuis Windows (Git Bash), Linux ou Mac : `sh rust/outils/linux.sh`.
# Tout le dépôt est monté en lecture seule, et rust/, public/, runner/, tests/fixtures/ et les textes à la racine (que des essais lisent) copiés :
# la fenêtre (tauri-build) écrit dans le dossier de sa crate. Ce que Linux compile va dans
# un volume Docker propre à ce dépôt (`axolithe-cible-<empreinte de son chemin>`) : deux copies de travail ne se
# partagent jamais leur compilation, et rien n'est écrit dans le dépôt. Il est effacé à la fin (jusqu'à 28 Gio, sur le
# disque de Docker, qui ne les rend pas à l'ordinateur : regarder sa place avant) ; AXOLITHE_LINUX_GARDER=1 le garde. Le cache des
# bibliothèques est commun. Les essais se jouent tous, même après un raté, par un compte ordinaire : un administrateur écrit partout.
# AXOLITHE_LINUX_IMAGE : une autre image (par défaut rust:1, la dernière version stable).
# AXOLITHE_LINUX_OPTIONS : ce qu'on ajoute à `docker run`, pour partager l'ordinateur (`--cpus=8 --memory=10g -e CARGO_BUILD_JOBS=6`).
# Le serveur seul (`axolithe serve`, sans le trait `fenetre`) est d'abord compilé sans aucune bibliothèque graphique ;
# puis les paquets de la fenêtre sont installés (WebKitGTK 4.1, GTK 3, libsoup 3 par lui ; libxdo pour les menus ;
# l'icône près de l'horloge charge libayatana-appindicator3 au lancement) et tout le workspace est vérifié.
set -eu
depot=$(cd "$(dirname "$0")/../.." && pwd)
# Sous Git Bash, Docker veut le chemin Windows du dossier, sans conversion par MSYS.
if (cd "$depot" && pwd -W) >/dev/null 2>&1; then
  dossier=$(cd "$depot" && pwd -W)
  export MSYS_NO_PATHCONV=1
else
  dossier=$depot
fi
empreinte=$(printf '%s' "$dossier" | sha256sum | cut -c1-12)
image=${AXOLITHE_LINUX_IMAGE:-rust:1}
[ "${AXOLITHE_LINUX_GARDER:-}" = 1 ] || trap 'docker volume rm -f "axolithe-cible-$empreinte" >/dev/null 2>&1' EXIT
# shellcheck disable=SC2086 # (des options, séparées par des espaces)
docker run --rm ${AXOLITHE_LINUX_OPTIONS:-} \
  -v "$dossier:/depot:ro" \
  -v "axolithe-cible-$empreinte:/cible" \
  -v "axolithe-registre:/usr/local/cargo/registry" \
  -e CARGO_TARGET_DIR=/cible \
  -e CARGO_TERM_COLOR=never \
  -e CARGO_INCREMENTAL=0 \
  -w / \
  "$image" \
  sh -c 'rustup component add clippy rustfmt >/dev/null 2>&1; rustc --version \
    && mkdir -p /travail && (cd /depot && tar --exclude=rust/target --exclude=rust/crates/axolithe-app/gen -cf - rust public runner tests/fixtures LICENSE *.md) | tar -C /travail -xf - \
    && cd /travail/rust \
    && cargo build -p axolithe --no-default-features --locked \
    && apt-get update -qq && apt-get install -y -qq --no-install-recommends libwebkit2gtk-4.1-dev libxdo-dev libayatana-appindicator3-dev >/dev/null \
    && cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings \
    && cargo test --workspace --locked --no-run \
    && useradd -m essai && chown -R essai /travail /cible /usr/local/cargo \
    && HOME=/home/essai su --preserve-environment essai -c "cargo test --workspace --locked --no-fail-fast"'
