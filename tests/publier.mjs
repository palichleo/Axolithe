/**
 * (26/12) « publier.mjs signer » : une fois le canal envoyé, `main` avance jusqu'à la balise de la version signée, par une
 * avance simple. Sur un dépôt fabriqué, avec de faux fichiers servis par cet ordinateur et un faux outil de signature :
 * rien ne sort, rien ne se compile, aucune clé.
 */
import assert from 'node:assert/strict';
import { execFile, execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';

const publier = fileURLToPath(new URL('../rust/outils/publier.mjs', import.meta.url));
// Ce que GitHub répond pour un fichier, quand ce n'est pas lui : toujours le même statut, ou une fois chacun de ceux d'une liste.
let accidents = {};
const site = createServer((demande, reponse) => {
  const prevu = Object.entries(accidents).find(([nom]) => demande.url.includes(nom))?.[1],
    statut = Array.isArray(prevu) ? prevu.shift() : prevu;
  if (statut) reponse.writeHead(statut);
  reponse.end('un faux fichier publié');
});
await new Promise(suite => site.listen(0, '127.0.0.1', suite));
const bac = mkdtempSync(join(tmpdir(), 'publier-'));
test.after(() => {
  site.close();
  rmSync(bac, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
});

// L'outil de signature, imité : node lui-même (AXOLITHE_PUBLIER), qui lit « canal » et « verifier » dans son dossier.
const outil = join(bac, 'outil');
mkdirSync(outil);
writeFileSync(
  join(outil, 'canal'),
  `const { mkdirSync, readFileSync, writeFileSync } = require('node:fs');
const option = nom => process.argv[process.argv.indexOf(nom) + 1];
const decrits = nom => process.argv.flatMap((mot, i) => (mot === nom ? [process.argv[i + 1]] : [])).map(fichier => ({
  adresse: option('--adresse') + '/' + fichier.split(/[\\\\/]/).at(-1), taille: readFileSync(fichier).length + Number(process.env.FAUX_OCTETS ?? 0),
  sha256: require('node:crypto').createHash('sha256').update(readFileSync(fichier)).digest('hex') }));
mkdirSync(option('--vers'));
writeFileSync(option('--vers') + '/canal.json', JSON.stringify({ version: option('--version'), numero: Number(option('--numero')), paquets: decrits('--paquet'), installeurs: decrits('--installeur') }));
writeFileSync(option('--vers') + '/canal.json.sig', 'signature');`,
);
writeFileSync(join(outil, 'verifier'), "console.log('vérifié')");
writeFileSync(join(bac, 'cle'), 'pas une clé');

/** Un dépôt « GitHub » et un dépôt de travail : trois enregistrements à la suite (a, b, c), la balise v1.0.0 sur b. */
function fabriquer(nom, { main = 'a', balise = true } = {}) {
  const origine = join(bac, `${nom}.git`),
    travail = join(bac, nom);
  const git = (...args) => execFileSync('git', args, { cwd: travail, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();
  execFileSync('git', ['init', '--bare', '--quiet', origine]);
  execFileSync('git', ['init', '--quiet', travail]);
  git('config', 'user.name', 'essai');
  git('config', 'user.email', 'essai@exemple.invalid');
  const commits = {};
  const noter = lettre => {
    git('commit', '--quiet', '--allow-empty', '-m', lettre);
    commits[lettre] = git('rev-parse', 'HEAD');
  };
  for (const lettre of ['a', 'b', 'c']) noter(lettre);
  // Un enregistrement à part, parti de a : `main` qui le porte ne peut rejoindre b qu'en le perdant.
  git('checkout', '--quiet', '--detach', commits.a);
  noter('ailleurs');
  git('push', '--quiet', origine, `${commits[main]}:refs/heads/main`);
  if (balise) {
    // Annotée : c'est son enregistrement que `main` rejoint, pas l'objet de la balise.
    git('tag', '-a', '-m', 'v1.0.0', 'v1.0.0', commits.b);
    git('push', '--quiet', origine, 'v1.0.0');
  }
  const distant = (...args) => execFileSync('git', ['--git-dir', origine, ...args], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  const signer = (...plus) =>
    promisify(execFile)(
      process.execPath,
      [publier, 'signer', '1.0.0', '--cle', join(bac, 'cle'), '--adresse', `http://127.0.0.1:${site.address().port}`, '--distant', origine, '--depot', travail, ...plus],
      { cwd: outil, env: { ...process.env, AXOLITHE_PUBLIER: process.execPath }, windowsHide: true },
    );
  const canal = () => JSON.parse(distant('show', 'canal:stable/canal.json')),
    signee = () => canal().version;
  return { commits, distant, signer, signee, canal };
}

test('main en retard : il avance jusqu’à la balise de la version signée', async () => {
  const depot = fabriquer('retard');
  const { stdout } = await depot.signer();
  assert.equal(depot.signee(), '1.0.0');
  assert.equal(depot.distant('rev-parse', 'main'), depot.commits.b);
  assert.match(stdout, /La branche main est à la 1\.0\.0\./);
});

test('main déjà à la version, ou plus loin : il ne bouge pas', async () => {
  for (const main of ['b', 'c']) {
    const depot = fabriquer(`deja-${main}`, { main });
    const { stdout } = await depot.signer();
    assert.equal(depot.signee(), '1.0.0');
    assert.equal(depot.distant('rev-parse', 'main'), depot.commits[main]);
    assert.match(stdout, /La branche main contient déjà la 1\.0\.0\./);
  }
});

test('avance impossible sans réécrire : c’est dit, main reste, la signature est faite', async () => {
  const depot = fabriquer('ecart', { main: 'ailleurs' });
  const { stdout } = await depot.signer(); // ne rate pas : le code de sortie est 0
  assert.equal(depot.signee(), '1.0.0');
  assert.equal(depot.distant('rev-parse', 'main'), depot.commits.ailleurs);
  assert.match(stdout, /main n'a pas bougé\. Elle a des enregistrements que v1\.0\.0 n'a pas/);
});

test('balise absente du dépôt : c’est dit, main reste, la signature est faite', async () => {
  const depot = fabriquer('sans-balise', { balise: false });
  const { stdout } = await depot.signer();
  assert.equal(depot.signee(), '1.0.0');
  assert.equal(depot.distant('rev-parse', 'main'), depot.commits.a);
  assert.match(stdout, /La balise v1\.0\.0 n'est pas sur le dépôt\./);
});

test('Windows, Linux et Mac publiés : le manifeste les annonce tous, avec leurs installeurs', async () => {
  const depot = fabriquer('trois');
  const { stdout } = await depot.signer();
  const noms = liste => liste.map(({ adresse }) => adresse.split('/').at(-1));
  assert.deepEqual(noms(depot.canal().paquets), ['axolithe-1.0.0-windows-x86_64.zip', 'axolithe-1.0.0-linux-x86_64.zip', 'axolithe-1.0.0-macos-aarch64.zip']);
  assert.deepEqual(noms(depot.canal().installeurs), ['Installer-Axolithe-1.0.0-windows-x86_64.exe', 'Installer-Axolithe-1.0.0-linux-x86_64.tar.gz', 'Installer-Axolithe-1.0.0-macos-aarch64.dmg']);
  assert.doesNotMatch(stdout, /sort sans/);
});

test('un Linux ou un Mac que GitHub n’a pas fabriqué : la version sort sans lui, et c’est dit ; sans Windows, ou en panne, rien ne sort', async t => {
  t.after(() => (accidents = {}));
  const depot = fabriquer('absents');
  // Le paquet du Mac est là, pas son installeur : le Mac entier manque.
  accidents = { 'linux-x86_64': 404, 'aarch64.dmg': 404 };
  const { stdout } = await depot.signer();
  assert.match(stdout, /La 1\.0\.0 sort sans Linux ni Mac : leur fabrication a manqué chez GitHub\./);
  assert.equal(depot.canal().paquets.length, 1);

  for (const [nom, panne] of [['sans-windows', { 'windows-x86_64': 404 }], ['en-panne', { 'linux-x86_64': 503 }]]) {
    accidents = panne;
    const rate = fabriquer(nom);
    await assert.rejects(rate.signer(), erreur => /répond 404|GitHub ne donne pas .+ \(503\)\. Réessayez/.test(erreur.stderr));
    assert.equal(rate.distant('branch', '--format=%(refname:short)'), 'main', 'rien n’est envoyé');
  }

  // Un refus d'un instant : redemandé, et la version sort entière.
  accidents = { 'windows-x86_64.zip': [503], 'linux-x86_64.zip': [429, 503] };
  const insistant = fabriquer('un-instant');
  await insistant.signer();
  assert.equal(insistant.canal().paquets.length, 3);
});

test('un manifeste qui ne décrit pas les fichiers publiés n’est pas envoyé', async t => {
  t.after(() => delete process.env.FAUX_OCTETS);
  process.env.FAUX_OCTETS = '1';
  const depot = fabriquer('autre-taille');
  await assert.rejects(depot.signer(), erreur => /ne décrit pas .+ tel qu'il est publié/.test(erreur.stderr));
  assert.equal(depot.distant('branch', '--format=%(refname:short)'), 'main');
});

test('--sans-envoi n’envoie rien, et le dit', async () => {
  const depot = fabriquer('sans-envoi');
  const { stdout } = await depot.signer('--sans-envoi');
  assert.equal(depot.distant('branch', '--format=%(refname:short)'), 'main');
  assert.equal(depot.distant('rev-parse', 'main'), depot.commits.a);
  assert.match(stdout, /Rien n'est envoyé, et la branche main ne bouge pas\./);
});
