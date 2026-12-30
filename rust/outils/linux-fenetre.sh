#!/bin/sh
# L'installeur à fenêtre essayé sous Linux, dans Docker : compilé sur Ubuntu 22.04 (un système assez ancien pour que le
# résultat s'ouvre ailleurs), puis ouvert sous un écran virtuel. Depuis Windows (Git Bash), Linux ou Mac :
#
#   sh rust/outils/linux-fenetre.sh <dossier des images>
#
# Dans l'ordre : deux versions fabriquées (mise au point), les six écrans photographiés, la croix et le clavier ; puis, sur
# un Ubuntu neuf, l'archive ouverte sans WebKitGTK (elle doit le dire), installer, ouvrir, mettre à jour, désinstaller.
# AXOLITHE_LINUX_LIVRE=1 : fabrique aussi la version livrée (longue), comme le ferait GitHub.
# AXOLITHE_LINUX_GARDE_COMPILATION=1 : rejoue les essais sans recompiler.
# AXOLITHE_LINUX_OPTIONS : ce qu'on ajoute à `docker run`, pour partager l'ordinateur (`--cpus=3 --memory=5g`).
set -eu
depot=$(cd "$(dirname "$0")/../.." && pwd)
images=${1:?"le dossier des images"}
mkdir -p "$images"
if (cd "$depot" && pwd -W) >/dev/null 2>&1; then
  dossier=$(cd "$depot" && pwd -W)
  images=$(cd "$images" && pwd -W)
  export MSYS_NO_PATHCONV=1
else
  dossier=$depot
  images=$(cd "$images" && pwd)
fi
empreinte=$(printf '%s' "$dossier" | sha256sum | cut -c1-12)
options=${AXOLITHE_LINUX_OPTIONS:-}

docker build -q -t axolithe-fenetre - <<'IMAGE'
FROM ubuntu:22.04
RUN apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends curl ca-certificates \
    build-essential pkg-config git libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev libayatana-appindicator3-dev \
    xvfb xauth xdotool imagemagick fonts-dejavu-core >/dev/null
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo-rustup PATH=/usr/local/cargo-rustup/bin:$PATH
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
COPY --from=node:22-bookworm-slim /usr/local/bin/node /usr/local/bin/node
IMAGE

# shellcheck disable=SC2086
docker run --rm $options \
  -v "$dossier:/depot:ro" -v "$images:/images" \
  -v "axolithe-cible-$empreinte:/cible" -v "axolithe-registre:/usr/local/cargo-rustup/registry" \
  -e CARGO_TARGET_DIR=/cible -e CARGO_TERM_COLOR=never -e CARGO_PROFILE_DEV_DEBUG=0 \
  -e LIVRE="${AXOLITHE_LINUX_LIVRE:-0}" -e GARDE="${AXOLITHE_LINUX_GARDE_COMPILATION:-0}" axolithe-fenetre bash -c '
    set -e
    # (tauri-build écrit dans le dossier de sa crate : une copie, le dépôt reste en lecture seule.)
    mkdir /travail && tar -C /depot --exclude=rust/target --exclude=rust/crates/axolithe-app/gen -cf - rust public runner LICENSE THIRD_PARTY_NOTICES.md TERMS.md TERMS.fr.md | tar -C /travail -xf - && cd /travail
    if [ "$GARDE" != 1 ]; then
    node rust/outils/fabriquer.mjs --travail --version 0.7.901 >/dev/null
    mkdir -p /cible/essai && cp /cible/paquet/Installer-Axolithe-0.7.901-linux-x86_64.tar.gz /cible/essai/
    cp /cible/travail-*/debug/installer-axolithe /cible/essai/mise-au-point
    node rust/outils/fabriquer.mjs --travail --version 0.7.902 >/dev/null
    cp /cible/paquet/Installer-Axolithe-0.7.902-linux-x86_64.tar.gz /cible/essai/
    fi
    echo "== les six écrans"
    xvfb-run -a -s "-screen 0 1920x1200x24" node rust/outils/photos-installeur.mjs /cible/essai/mise-au-point /images
    echo "== le clavier et la croix"
    xvfb-run -a -s "-screen 0 1920x1200x24" bash -c "
      /cible/essai/mise-au-point --racine-essai /tmp/c & p=\$!; sleep 8
      f=\$(xdotool search --name \"Installer Axolithe\" | tail -1); xdotool windowfocus \$f 2>/dev/null || true
      xdotool getwindowgeometry \$f
      xdotool key Tab; sleep 1; import -window \$f /images/clavier.png
      xdotool mousemove --window \$f 838 20 click 1; sleep 3
      kill -0 \$p 2>/dev/null && { echo \"la croix ne ferme pas\"; kill \$p; } || echo \"la croix ferme\""
    if [ "$LIVRE" = 1 ]; then
      echo "== la version livrée"
      node rust/outils/fabriquer.mjs --version 0.7.901
      cp /cible/paquet/Installer-Axolithe-0.7.901-linux-x86_64.tar.gz /cible/essai/livree.tar.gz
    fi'

docker run --rm $options -v "axolithe-cible-$empreinte:/cible:ro" -v "$images:/images" ubuntu:22.04 bash -c '
    set -e
    mkdir /tmp/a && cd /tmp/a && tar xzf /cible/essai/Installer-Axolithe-0.7.901-linux-x86_64.tar.gz
    echo "== sans WebKitGTK"
    "./Installer-Axolithe-0.7.901/Installer Axolithe.sh" && exit 1 || true
    apt-get update -qq >/dev/null && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
      libwebkit2gtk-4.1-0 ca-certificates curl xvfb xauth xdotool imagemagick fonts-dejavu-core openbox >/dev/null
    echo "== installer par la fenêtre"
    cat > /tmp/jouer.sh <<"FIN"
      photo() { import -window "$(xdotool search --name "Installer Axolithe" | tail -1)" "/images/$1.png"; }
      presser() { xdotool mousemove --window "$(xdotool search --name "Installer Axolithe" | tail -1)" "$1" "$2" click 1; }
      # Avec un gestionnaire de fenêtres, comme sur un vrai bureau : où la fenêtre se pose.
      openbox & sleep 2
      "/tmp/a/Installer-Axolithe-0.7.901/Installer Axolithe.sh" --racine-essai /tmp/essai --sans-moteurs & p=$!
      sleep 8; xdotool search --name "Installer Axolithe" getwindowgeometry %@; photo vrai-1-accueil; presser 430 341; sleep 45; photo vrai-2-installe; kill $p; sleep 2
FIN
    xvfb-run -a -s "-screen 0 1920x1200x24" bash /tmp/jouer.sh
    racine=/tmp/essai/Programmes/Axolithe
    cat "$racine/actuelle.json"; echo; cat /tmp/essai/Menu/axolithe.desktop
    echo "== ouvrir"
    "$racine/axolithe" serve --port 8915 > /tmp/serveur.log 2>&1 & s=$!
    sleep 8; curl -s "http://127.0.0.1:8915/api/bootstrap?brief=1" | head -c 160; echo
    kill $s; sleep 3
    echo "== mettre à jour"
    tar xzf /cible/essai/Installer-Axolithe-0.7.902-linux-x86_64.tar.gz
    cat > /tmp/jouer.sh <<"FIN"
      photo() { import -window "$(xdotool search --name "Installer Axolithe" | tail -1)" "/images/$1.png"; }
      "/tmp/a/Installer-Axolithe-0.7.902/Installer Axolithe.sh" --racine-essai /tmp/essai & p=$!
      sleep 8; photo vrai-3-mise-a-jour; kill $p; sleep 2
FIN
    xvfb-run -a -s "-screen 0 1920x1200x24" bash /tmp/jouer.sh
    "./Installer-Axolithe-0.7.902/installer-axolithe" --sans-fenetre --racine-essai /tmp/essai --sans-moteurs
    cat "$racine/actuelle.json"; echo
    echo "== désinstaller"
    "$racine/installer-axolithe" --sans-fenetre --desinstaller; sleep 2
    ls /tmp/essai /tmp/essai/Programmes /tmp/essai/Menu
    if [ -f /cible/essai/livree.tar.gz ]; then
      echo "== la version livrée s’installe"
      mkdir /tmp/l && tar xzf /cible/essai/livree.tar.gz -C /tmp/l
      "/tmp/l/Installer-Axolithe-0.7.901/Installer Axolithe.sh" --sans-fenetre --racine-essai /tmp/livre --sans-moteurs
      cat /tmp/livre/Programmes/Axolithe/actuelle.json; echo
    fi'
