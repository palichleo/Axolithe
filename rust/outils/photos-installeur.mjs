// Photographie l'installeur dans sa vraie fenêtre, sous Linux (écran virtuel : xvfb-run, ImageMagick) ou Mac :
//
//   node rust/outils/photos-installeur.mjs <installer-axolithe de mise au point> <dossier des images> [nom…]
//
// Sous Windows, essai-installeur.mjs conduit la page ; ici rien ne la conduit : un lancement par image, avec le script de
// son état (AXOLITHE_INSTALLEUR_SCRIPT). Rien ne s'installe.
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { ETATS } from '../crates/axolithe-setup/interface/etats-essai.mjs';

const SIX = ['01-ouverture-premiere-ouverture', '01b-ouverture-une-ancienne-version-est-la', '02-dossiers-les-dossiers', '03-installation-en-cours', '06-fin-installe', '07b-mise-a-jour-en-cours'];
const [programme, dossier, ...voulus] = process.argv.slice(2);
const attendre = ms => new Promise(suite => setTimeout(suite, ms));
mkdirSync(dossier, { recursive: true });
for (const nom of voulus.length ? voulus : SIX) {
  const racine = mkdtempSync(join(tmpdir(), 'installeur-photo-')),
    script = join(racine, 'etat.js'),
    image = join(dossier, `${nom}.png`);
  // La fenêtre dit d'abord ce qu'elle sait de la machine ; l'état voulu passe après.
  writeFileSync(script, `addEventListener('load', () => setTimeout(async () => { await (${ETATS[nom]})({ r: installeur.recevoir, etat: installeur.etat, aller: installeur.aller }); }, 3000));`);
  const lance = spawn(programme, ['--racine-essai', racine], { stdio: 'inherit', env: { ...process.env, AXOLITHE_COFFRE: 'memoire', AXOLITHE_INSTALLEUR_SCRIPT: script } });
  await attendre(8000);
  if (lance.exitCode !== null) throw new Error(`L'installeur s'est arrêté (${lance.exitCode}) avant sa photo.`);
  const photo =
    process.platform === 'darwin'
      ? spawnSync('screencapture', ['-x', image], { stdio: 'inherit' })
      : spawnSync('sh', ['-c', 'import -window "$(xdotool search --name "Installer Axolithe" | tail -1)" "$0"', image], { stdio: 'inherit' });
  lance.kill();
  await attendre(1000);
  rmSync(racine, { recursive: true, force: true });
  if (photo.status !== 0) throw new Error(`Pas d'image pour ${nom}.`);
  console.log('✓', nom);
}
