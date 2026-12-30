// Fabrique le paquet d'Axolithe et l'installeur de CE système (Windows, Linux ou Mac), dans rust/target/paquet/ (ou
// paquet/ de CARGO_TARGET_DIR) :
//
//   node rust/outils/fabriquer.mjs [--version 0.7.1] [--travail] [--sans-fenetre]
//
// 1. compile le programme `axolithe` par rust/outils/livrer (le programme livré : aucun chemin de ce poste, la liste
//    de ses bibliothèques), puis `axolithe-lanceur`, `installer-axolithe` et `axolithe-publier` avec les mêmes chemins
//    renommés ; `--travail` : le profil de travail, plus rapide à compiler, pour les essais ; `--sans-fenetre` :
//    sans bibliothèque graphique (un Linux sans écran) ; `--version` fixe la version dite par les programmes
//    (AXOLITHE_VERSION), sinon celle du workspace ;
// 2. pose la version telle qu'elle sera installée : `axolithe` (et son relais sous l'ancien nom), la page `public/`, le moteur `runner/` (sans ses
//    essais), `outils/` (le lanceur, l'installeur, l'icône du Mac), la licence d'Axolithe et les mentions de ce qu'il embarque ;
// 3. en fait le paquet (`axolithe-<version>-<système>-<processeur>.zip`, manifeste : tailles et empreintes) et
//    l'installeur complet (l'installeur et le paquet collés) ;
// 4. ce qu'on télécharge sous Linux et Mac. Linux : une archive, qui garde le droit d'exécution, avec un script qui dit ce
//    qui manque au lieu de ne rien faire. Mac : `Installer Axolithe.app` (l'installeur et le paquet à part, pour que sa
//    signature locale reste bonne) dans une image .dmg ; jamais ouvert par nous.
//
// Rien de ce qui est fabriqué n'entre dans git (rust/target/ est ignoré). La signature du manifeste du canal est
// une étape à part, faite par qui garde la clé (rust/outils/CLES.md).
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, mkdirSync, rmSync, readFileSync, writeFileSync, existsSync, chmodSync, copyFileSync } from 'node:fs';
import { join, dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { avant } from '../../public/ancien-nom.mjs';

const ici = dirname(fileURLToPath(import.meta.url));
const rust = resolve(ici, '..');
const depot = resolve(rust, '..');
const argument = nom => {
  const i = process.argv.indexOf(nom);
  return i >= 0 ? process.argv[i + 1] : undefined;
};
const travail = process.argv.includes('--travail');
const sansFenetre = process.argv.includes('--sans-fenetre');
const cibleTravail = process.env.CARGO_TARGET_DIR ? resolve(process.env.CARGO_TARGET_DIR) : join(rust, 'target');
// Le programme livré se compile à part (rust/outils/livrer) ; les outils de l'installeur avec lui. Ce dossier est
// décidé ici seulement et dit à chaque compilation : on lit le programme là où elle l'écrit.
// Un CARGO_TARGET_DIR peut servir à plusieurs copies du dépôt, et cargo y prend pour à jour ce qu'une autre a compilé : l'Axolithe
// d'une vieille copie aurait été emballé sans un mot. Chaque copie y a donc son dossier à elle.
const copie = process.env.CARGO_TARGET_DIR ? '-' + createHash('sha256').update(depot).digest('hex').slice(0, 8) : '';
const cible = travail && !copie ? cibleTravail : join(cibleTravail, (travail ? 'travail' : 'livraison') + copie);
const profil = travail ? 'debug' : 'release';
const exe = process.platform === 'win32' ? '.exe' : '';
const systeme = { win32: 'windows', linux: 'linux', darwin: 'macos' }[process.platform];
const processeur = { x64: 'x86_64', arm64: 'aarch64' }[process.arch];
if (!systeme || !processeur) throw new Error(`Système non pris en charge : ${process.platform} ${process.arch}`);

const workspace = readFileSync(join(rust, 'Cargo.toml'), 'utf8').match(/\[workspace\.package\][^[]*?version = "([^"]+)"/)?.[1];
// La version avance d'elle-même : 0.7.1, 0.7.2… un cran par enregistrement depuis celui-ci. L'installeur sait ainsi qu'il
// est plus récent que ce qui est installé, et met à jour. `--version` la fixe.
const DEPUIS = 1467;
const compte = spawnSync('git', ['rev-list', '--count', 'HEAD'], { cwd: depot, encoding: 'utf8' }).stdout?.trim();
const suivante = workspace?.replace(/^(\d+\.\d+)\.\d+-dev$/, (tout, debut) => {
  const rang = Number(compte) - DEPUIS;
  return rang > 0 ? `${debut}.${rang}` : tout;
});
const version = argument('--version') ?? suivante;
if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version ?? '')) throw new Error(`Version illisible : ${version}`);

function lancer(programme, args, env = {}) {
  console.error(`> ${programme} ${args.join(' ')}`);
  const fait = spawnSync(programme, args, { cwd: rust, stdio: 'inherit', env: { ...process.env, CARGO_TARGET_DIR: cibleTravail, ...env } });
  if (fait.status !== 0) throw new Error(`${programme} a échoué (${fait.status})`);
}

// 1. La compilation.
const env = { AXOLITHE_VERSION: version };
let programme, bibliotheques;
if (travail) {
  lancer('cargo', ['build', '--locked', '--target-dir', cible, '-p', 'axolithe', ...(sansFenetre ? ['--no-default-features'] : [])], env);
  programme = join(cible, profil, 'axolithe' + exe);
} else {
  if (sansFenetre) throw new Error('Le programme livré a toujours sa fenêtre : --sans-fenetre va avec --travail.');
  programme = join(cible, 'axolithe', 'axolithe' + exe);
  bibliotheques = join(cible, 'axolithe', 'BIBLIOTHEQUES.txt');
  // Rien d'une fabrication d'avant : ce qui est là ensuite vient de celle-ci.
  rmSync(programme, { force: true });
  rmSync(bibliotheques, { force: true });
  lancer('cargo', ['run', '--locked', '--release', '--target-dir', cible, '-p', 'axolithe-livrer', '--', '--compilation', cible], env);
}
// Le programme emballé est celui qui vient d'être compilé, sinon rien n'est emballé.
if (!existsSync(programme)) {
  throw new Error(`Le programme compilé n'est pas là où on l'attend : ${programme}. Rien n'a été emballé.`);
}
if (!readFileSync(programme).includes(version)) {
  throw new Error(`Le programme trouvé n'est pas le bon : ${programme} ne porte pas la version ${version}. Rien n'a été emballé.`);
}
// Les outils : les chemins de ce poste renommés comme dans le programme livré.
const maison = process.env.USERPROFILE ?? process.env.HOME ?? '';
const renommer = travail
  ? {}
  : {
      CARGO_ENCODED_RUSTFLAGS: [
        [process.env.CARGO_HOME ?? join(maison, '.cargo'), 'cargo'],
        [process.env.RUSTUP_HOME ?? join(maison, '.rustup'), 'rustup'],
        [cible, 'target'],
        [depot, 'axolithe'],
      ]
        .map(([de, vers]) => `--remap-path-prefix=${de}=${vers}`)
        // Visual C++ dedans, comme dans le programme livré (livrer).
        .concat(systeme === 'windows' ? '-Ctarget-feature=+crt-static' : [])
        .join('\u001f'),
    };
lancer(
  'cargo',
  [
    'build', '--locked', ...(travail ? [] : ['--release']), '--target-dir', cible,
    '-p', 'axolithe-setup', ...(sansFenetre ? ['--no-default-features'] : []),
  ],
  { ...env, ...renommer },
);
const binaire = nom => join(cible, profil, nom + exe);
// Un Windows neuf n'a pas les bibliothèques de Visual C++ : un programme qui les demande ne s'y ouvre pas.
if (systeme === 'windows' && !travail)
  for (const fait of [programme, binaire('installer-axolithe'), binaire('axolithe-lanceur'), binaire('axolithe-relais')])
    if (readFileSync(fait).includes('VCRUNTIME140')) throw new Error(`${fait} demande Visual C++, qu'un Windows neuf n'a pas.`);

// 2. La version telle qu'elle sera installée.
const sortie = join(cibleTravail, 'paquet');
const etage = join(sortie, `axolithe-${version}`);
rmSync(etage, { recursive: true, force: true });
mkdirSync(join(etage, 'outils'), { recursive: true });
copyFileSync(programme, join(etage, 'axolithe' + exe));
// Sous l'ancien nom, un relais vers lui : une copie installée d'avant prend cette version avec son lanceur à elle, qui ne
// connaît que ce nom.
const RELAIS = avant('axolithe');
if (RELAIS !== 'axolithe') copyFileSync(binaire('axolithe-relais'), join(etage, RELAIS + exe));
if (bibliotheques) copyFileSync(bibliotheques, join(etage, 'BIBLIOTHEQUES.txt'));
// Les licences demandent que les leurs partent avec chaque copie ; les conditions d'utilisation, qu'elles y renvoient.
for (const nom of ['LICENSE', 'THIRD_PARTY_NOTICES.md', 'TERMS.md', 'TERMS.fr.md']) copyFileSync(join(depot, nom), join(etage, nom));
copyFileSync(binaire('axolithe-lanceur'), join(etage, 'outils', 'axolithe-lanceur' + exe));
copyFileSync(binaire('installer-axolithe'), join(etage, 'outils', 'installer-axolithe' + exe));
cpSync(join(depot, 'public'), join(etage, 'public'), { recursive: true });
cpSync(join(depot, 'runner'), join(etage, 'runner'), {
  recursive: true,
  filter: source => !/[\\/](tests|benches|bench\.py|__pycache__)([\\/]|$)/.test(source.slice(join(depot, 'runner').length)),
});
// L'icône du Mac, tirée de celle d'Axolithe (l'installeur la pose dans l'application).
const icns = join(etage, 'outils', 'axolithe.icns');
if (systeme === 'macos') lancer('sips', ['-s', 'format', 'icns', join(rust, 'crates', 'axolithe-app', 'icons', 'icon.png'), '--out', icns]);
if (exe === '') for (const nom of ['axolithe', RELAIS, 'outils/axolithe-lanceur', 'outils/installer-axolithe']) chmodSync(join(etage, nom), 0o755);

// 3. Le paquet et l'installeur complet.
const nomPaquet = `axolithe-${version}-${systeme}-${processeur}.zip`;
const paquet = join(sortie, nomPaquet);
rmSync(paquet, { force: true });
lancer(binaire('axolithe-publier'), ['paquet', '--dossier', etage, '--version', version, '--vers', paquet]);
const complet = join(sortie, `Installer-Axolithe-${version}-${systeme}-${processeur}${exe}`);
rmSync(complet, { force: true });
lancer(binaire('axolithe-publier'), ['complet', '--installeur', binaire('installer-axolithe'), '--paquet', paquet, '--vers', complet]);
if (exe === '') chmodSync(complet, 0o755);
let telechargement = complet;
if (systeme === 'linux') {
  const dossier = join(sortie, `Installer-Axolithe-${version}`);
  telechargement = `${dossier}-linux-${processeur}.tar.gz`;
  rmSync(dossier, { recursive: true, force: true });
  mkdirSync(dossier);
  copyFileSync(complet, join(dossier, 'installer-axolithe'));
  chmodSync(join(dossier, 'installer-axolithe'), 0o755);
  writeFileSync(join(dossier, 'Installer Axolithe.sh'), SCRIPT_LINUX());
  chmodSync(join(dossier, 'Installer Axolithe.sh'), 0o755);
  lancer('tar', ['-C', sortie, '-czf', telechargement, `Installer-Axolithe-${version}`]);
}
if (systeme === 'macos') {
  const app = join(sortie, 'Installer Axolithe.app'),
    macos = join(app, 'Contents', 'MacOS'),
    ressources = join(app, 'Contents', 'Resources');
  rmSync(app, { recursive: true, force: true });
  mkdirSync(macos, { recursive: true });
  mkdirSync(ressources);
  copyFileSync(binaire('installer-axolithe'), join(macos, 'installer-axolithe'));
  copyFileSync(paquet, join(ressources, nomPaquet));
  chmodSync(join(macos, 'installer-axolithe'), 0o755);
  copyFileSync(icns, join(ressources, 'axolithe.icns'));
  writeFileSync(
    join(app, 'Contents', 'Info.plist'),
    `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Installer Axolithe</string>
  <key>CFBundleIdentifier</key><string>app.axolithe.Installer</string>
  <key>CFBundleExecutable</key><string>installer-axolithe</string>
  <key>CFBundleIconFile</key><string>axolithe</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${version.split('-')[0]}</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
`,
  );
  // Sans certificat Apple : une signature locale, sans laquelle un Mac à puce Apple dit l'application « endommagée ».
  lancer('codesign', ['--force', '--deep', '--sign', '-', app]);
  telechargement = join(sortie, `Installer-Axolithe-${version}-macos-${processeur}.dmg`);
  lancer('hdiutil', ['create', '-volname', 'Axolithe', '-srcfolder', app, '-format', 'UDZO', '-ov', telechargement]);
}
console.log(JSON.stringify({ version, paquet, installeur: complet, telechargement }));

/** Ce qu'un double-clic ouvre sous Linux : sans WebKitGTK, le programme ne démarrerait pas et ne dirait rien. */
function SCRIPT_LINUX() {
  return `#!/bin/sh
# Installe Axolithe. Il faut WebKitGTK 4.1 : s'il manque, une phrase le dit.
ici=$(dirname "$(readlink -f "$0")")
if ! "$ici/installer-axolithe" --version >/dev/null 2>&1; then
  . /etc/os-release 2>/dev/null
  case "$ID $ID_LIKE" in
    *debian*|*ubuntu*) commande='sudo apt install libwebkit2gtk-4.1-0' ;;
    *fedora*|*rhel*) commande='sudo dnf install webkit2gtk4.1' ;;
    *arch*) commande='sudo pacman -S webkit2gtk-4.1' ;;
    *suse*) commande='sudo zypper install libwebkit2gtk-4_1-0' ;;
    *) commande='libwebkit2gtk-4.1' ;;
  esac
  phrase="Axolithe a besoin de WebKitGTK. Lancez dans un terminal : $commande"
  echo "$phrase" >&2
  zenity --error --no-wrap --text="$phrase" 2>/dev/null || kdialog --error "$phrase" 2>/dev/null || notify-send Axolithe "$phrase" 2>/dev/null || xmessage "$phrase" 2>/dev/null
  exit 1
fi
exec "$ici/installer-axolithe" "$@"
`;
}
