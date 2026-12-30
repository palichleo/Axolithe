// Publier une version d'Axolithe, en trois commandes (rust/outils/CLES.md) :
//
//   node rust/outils/publier.mjs cle              une seule fois : la clé qui signe les mises à jour
//   node rust/outils/publier.mjs version          la version à publier, et la balise à envoyer
//   node rust/outils/publier.mjs notes 0.7.165    le texte de sa page chez GitHub (la fabrication le fait seule)
//   node rust/outils/publier.mjs signer 0.7.165   une fois la version publiée chez GitHub : les copies installées la prennent
//
// Linux et Mac sortent avec Windows quand GitHub a su les fabriquer ; sinon la version sort sans eux, et « signer » le dit.
//
// La clé privée reste sur cet ordinateur (`~/.axolithe/axolithe-signature.cle`, sinon le même fichier sous l'ancien nom du
// programme, ou `--cle <fichier>`) : jamais dans git, chez
// GitHub ni dans un message. « signer » relit les fichiers publiés tels que tout le monde les télécharge, signe leur
// description, la fait prendre à de vieilles copies sur cet ordinateur (porte.mjs, quelques minutes ; une qui casse : rien n'est
// envoyé), et l'envoie seule sur la branche `canal`, que les copies installées lisent. Puis `main`, la page d'accueil
// chez GitHub, avance jusqu'à la balise de la version, par une avance simple, jamais forcée. Les fichiers de travail et les
// branches de cet ordinateur ne bougent pas. `--sans-envoi` prépare tout et n'envoie rien.
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { createWriteStream, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { Readable } from 'node:stream';
import { pipeline } from 'node:stream/promises';
import { fileURLToPath } from 'node:url';
import { avant } from '../../public/ancien-nom.mjs';
import { porte } from './porte.mjs';

const rust = resolve(dirname(fileURLToPath(import.meta.url)), '..'),
  depot = resolve(rust, '..'),
  BRANCHE = 'canal',
  VITRINE = 'main',
  // Ce qu'une version publie, système par système (rust/outils/fabriquer.mjs). Windows est obligatoire ; un autre que GitHub
  // n'a pas su fabriquer n'empêche rien : la version sort sans lui.
  SYSTEMES = [
    { nom: 'Windows', sorte: 'windows-x86_64', installeur: '.exe' },
    { nom: 'Linux', sorte: 'linux-x86_64', installeur: '.tar.gz' },
    { nom: 'Mac', sorte: 'macos-aarch64', installeur: '.dmg' },
  ];
const [quoi, ...suite] = process.argv.slice(2);
const option = (nom, sinon) => (suite.includes(nom) ? suite.splice(suite.indexOf(nom), 2)[1] : sinon),
  drapeau = nom => suite.includes(nom) && Boolean(suite.splice(suite.indexOf(nom), 1));
const CLE = join('.axolithe', 'axolithe-signature.cle'),
  // Celle d'une version d'avant sert toujours : elle ne se refait pas.
  places = [CLE, avant(CLE)].map(place => join(homedir(), place));
const cle = resolve(option('--cle', places.find(place => existsSync(place)) ?? places[0])),
  // Les essais publient ailleurs : une autre adresse des fichiers, un autre dépôt.
  adresse = option('--adresse', 'https://github.com/palichleo/Axolithe/releases/download'),
  distant = option('--distant', 'origin'),
  PUBLIQUE = option('--publique', join(rust, 'crates', 'axolithe-setup', 'cle-publique.txt')),
  dossierDesNotes = option('--dossier', join(process.env.CARGO_TARGET_DIR || join(rust, 'target'), 'paquet')),
  sansEnvoi = drapeau('--sans-envoi');
const travail = option('--depot', depot);
const git = (args, options = {}) => execFileSync('git', args, { cwd: travail, encoding: 'utf8', ...options }).trim();

/** L'outil de signature, compilé d'abord. Le profil livré : il ne connaît que les clés du dépôt. (`AXOLITHE_PUBLIER` : un
    outil déjà compilé, pour les essais.) */
function outil(...args) {
  const essai = process.env.AXOLITHE_PUBLIER;
  const fait = essai ? spawnSync(essai, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] }) : spawnSync('cargo', ['run', '--quiet', '--locked', '--release', '-p', 'axolithe-setup', '--no-default-features', '--bin', 'axolithe-publier', '--', ...args], { cwd: rust, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] });
  if (fait.status !== 0) throw new Error('L’outil de signature a refusé (sa raison est au-dessus).');
  return fait.stdout.trim();
}

function creerLaCle() {
  if (existsSync(cle)) throw new Error(`La clé existe déjà : ${cle}. Elle ne se refait pas.`);
  mkdirSync(dirname(cle), { recursive: true });
  const publique = outil('cle', '--vers', cle);
  if (!/^[0-9a-f]{64}$/.test(publique)) throw new Error('La clé publique est illisible.');
  const texte = readFileSync(PUBLIQUE, 'utf8'),
    fin = texte.includes('\r\n') ? '\r\n' : '\n';
  writeFileSync(PUBLIQUE, texte.trimEnd() + fin + publique + fin);
  console.log(`
La clé est créée : ${cle}
1. Copiez ce fichier sur une clé USB que vous rangez, ou dans votre gestionnaire de mots de passe. Perdu, plus aucune
   copie installée ne se mettrait à jour toute seule. Ne l'envoyez à personne.
2. Sa moitié publique est ajoutée à rust/crates/axolithe-setup/cle-publique.txt : elle est à enregistrer (git commit).
   Les installeurs fabriqués ensuite la connaissent.`);
}

function prochaine() {
  const base = readFileSync(join(rust, 'Cargo.toml'), 'utf8').match(/\nversion = "(\d+\.\d+)\.\d+-dev"/)?.[1],
    depuis = Number(readFileSync(join(rust, 'outils', 'fabriquer.mjs'), 'utf8').match(/const DEPUIS = (\d+)/)?.[1]);
  if (!base || !depuis) throw new Error('Version illisible (rust/Cargo.toml, fabriquer.mjs).');
  return `${base}.${Number(git(['rev-list', '--count', 'HEAD'])) - depuis}`;
}

/** GitHub refuse souvent un instant (429, 503), ou coupe : redemandé, de plus en plus tard, en secondes. (Les essais n'attendent pas.) */
const REPRISES = process.env.AXOLITHE_PUBLIER ? [0, 0] : [3, 10, 30, 60];
async function telecharger(de, vers) {
  for (let essai = 0; ; essai++) {
    let statut = 0,
      demandee = 0;
    try {
      const reponse = await fetch(de);
      statut = reponse.status;
      demandee = Number(reponse.headers.get('retry-after')) || 0;
      if (reponse.ok) {
        await pipeline(Readable.fromWeb(reponse.body), createWriteStream(vers));
        return empreinte(vers);
      }
    } catch {
      // Coupé, ou pas de réseau : un autre essai.
    }
    const passager = !statut || statut < 300 || statut === 429 || statut >= 500;
    if (!passager || essai === REPRISES.length) {
      const dit = passager ? `GitHub ne donne pas ${de}${statut >= 300 ? ` (${statut})` : ''}. Réessayez dans quelques minutes.` : `${de} répond ${statut}. La version est-elle publiée (pas seulement en brouillon) ?`;
      throw Object.assign(new Error(dit), { statut });
    }
    const secondes = Math.max(REPRISES[essai], demandee);
    console.log(`GitHub ne répond pas, nouvel essai dans ${secondes} s.`);
    await new Promise(suite => setTimeout(suite, secondes * 1000));
  }
}
const empreinte = fichier => createHash('sha256').update(readFileSync(fichier)).digest('hex');

/** Les fichiers de `version`, tels que tout le monde les télécharge, dans `ici` : [paquet, installeur] de chaque système publié. */
async function publies(version, dossier, ici) {
  const presents = [],
    absents = [];
  for (const { nom, sorte, installeur } of SYSTEMES) {
    const siens = [`axolithe-${version}-${sorte}.zip`, `Installer-Axolithe-${version}-${sorte}${installeur}`];
    try {
      for (const fichier of siens) console.log(`${fichier} : ${await telecharger(`${dossier}/${fichier}`, join(ici, fichier))}`);
      presents.push(siens);
    } catch (erreur) {
      // Pas là : sa fabrication a manqué. Une panne de GitHub, elle, se dit : la version ne sort pas à moitié sans qu'on le sache.
      if (nom === 'Windows' || erreur.statut !== 404) throw erreur;
      absents.push(nom);
    }
  }
  if (absents.length) console.log(`La ${version} sort sans ${absents.join(' ni ')} : ${absents.length > 1 ? 'leur' : 'sa'} fabrication a manqué chez GitHub.`);
  return presents;
}

/** Chaque fichier que le manifeste annonce est celui qui vient d'être reçu, à l'octet près. */
function relire(canal, ici) {
  const { paquets, installeurs } = JSON.parse(readFileSync(canal, 'utf8'));
  for (const { adresse, taille, sha256 } of [...paquets, ...installeurs]) {
    const fichier = join(ici, adresse.split('/').at(-1));
    if (statSync(fichier).size !== taille || empreinte(fichier) !== sha256) throw new Error(`Le manifeste ne décrit pas ${fichier} tel qu'il est publié.`);
  }
}

/** Le manifeste en place sur la branche `canal`, ou rien. */
function enPlace() {
  const lu = spawnSync('git', ['fetch', '--quiet', distant, BRANCHE], { cwd: travail, encoding: 'utf8' });
  if (lu.status !== 0) {
    if (/couldn't find remote ref/i.test(lu.stderr)) return { commit: '', manifeste: null };
    throw new Error(`Le dépôt ne répond pas : ${lu.stderr.trim()}`);
  }
  const commit = git(['rev-parse', 'FETCH_HEAD']);
  return { commit, manifeste: JSON.parse(git(['show', `${commit}:stable/canal.json`])) };
}

/** La dernière version publiée sous chaque nom du programme, de la plus vieille à la plus récente : celles que des gens ont encore.
    Leurs installeurs, décrits par les manifestes signés d'alors, se gardent d'une fois à l'autre. */
async function anciennes(commit) {
  const vues = new Map();
  for (const ancien of commit ? git(['log', '--format=%H', commit]).split('\n') : []) {
    const { version, installeurs = [] } = JSON.parse(git(['show', `${ancien}:stable/canal.json`])),
      decrit = installeurs.find(un => un.systeme === 'windows' && un.processeur === 'x86_64'),
      nom = decrit?.adresse.match(/\/Installer-(\w+)-[^/]*$/)?.[1];
    if (nom && !vues.has(nom)) vues.set(nom, { version, ...decrit });
  }
  if (!vues.size) return [];
  const ou = join(process.env.CARGO_TARGET_DIR || join(rust, 'target'), 'anciennes');
  mkdirSync(ou, { recursive: true });
  for (const une of vues.values()) {
    une.installeur = join(ou, une.adresse.split('/').at(-1));
    const garde = existsSync(une.installeur) && empreinte(une.installeur);
    if (garde !== une.sha256 && (await telecharger(une.adresse, une.installeur)) !== une.sha256) throw new Error(`L’installeur de la ${une.version} n’est plus celui qui a été publié.`);
  }
  return [...vues.values()].reverse();
}

/** La page de la version chez GitHub : notes-de-version.md, avec les noms, la taille et l'empreinte des fichiers de `dossier`. */
function notes(version, dossier) {
  const installeur = `Installer-Axolithe-${version}-windows-x86_64.exe`,
    octets = readFileSync(join(dossier, installeur)),
    signee = readFileSync(PUBLIQUE, 'utf8').split('\n').some(ligne => /^[0-9a-f]{64}$/.test(ligne.trim()));
  const mots = {
    installeur,
    paquet: `axolithe-${version}-windows-x86_64.zip`,
    taille: `${Math.round(octets.length / 2 ** 20)} Mo`,
    empreinte: createHash('sha256').update(octets).digest('hex'),
    readme: `https://github.com/palichleo/Axolithe/blob/v${version}/README.fr.md`,
    // Sans la clé de signature, cette version n'acceptera aucune mise à jour : c'est dit.
    'mises-a-jour': signee
      ? 'Ensuite, Axolithe se met à jour tout seul, quand vous le lui dites.'
      : 'Cette version ne se met pas encore à jour toute seule : pour passer à la suivante, vous lancerez son installeur. Tout ce que vous aurez fait restera.',
  };
  return readFileSync(join(rust, 'outils', 'notes-de-version.md'), 'utf8').replace(/\{([a-z-]+)\}/g, (tout, nom) => mots[nom] ?? tout);
}

/** `main` rejoint l'enregistrement de la balise de la version, s'il le peut sans rien réécrire. La signature est déjà
    partie : ce qui l'en empêche est dit, et la commande réussit quand même. */
function avancerMain(version) {
  const balise = `v${version}`;
  const dit = pourquoi => console.log(`Attention : la branche ${VITRINE} n'a pas bougé. ${pourquoi}`);
  try {
    const lire = ref => {
      if (!git(['ls-remote', distant, ref], { stdio: ['ignore', 'pipe', 'pipe'] })) return '';
      git(['fetch', '--quiet', '--no-tags', distant, ref], { stdio: ['ignore', 'pipe', 'pipe'] });
      return git(['rev-parse', 'FETCH_HEAD^{commit}']);
    };
    const vise = lire(`refs/tags/${balise}`);
    if (!vise) return dit(`La balise ${balise} n'est pas sur le dépôt.`);
    const la = lire(`refs/heads/${VITRINE}`);
    const contient = (ancien, recent) => {
      const { status, stderr } = spawnSync('git', ['merge-base', '--is-ancestor', ancien, recent], { cwd: travail, encoding: 'utf8' });
      if (status !== 0 && status !== 1) throw new Error(stderr.trim());
      return status === 0;
    };
    if (la && contient(vise, la)) return console.log(`La branche ${VITRINE} contient déjà la ${version}.`);
    if (la && !contient(la, vise)) return dit(`Elle a des enregistrements que ${balise} n'a pas : l'avancer les effacerait.`);
    git(['push', distant, `${vise}:refs/heads/${VITRINE}`], { stdio: ['ignore', 'pipe', 'pipe'] });
    console.log(`La branche ${VITRINE} est à la ${version}.`);
  } catch (erreur) {
    dit(String(erreur.stderr || erreur.message).trim());
  }
}

const nombres = version => version.split('.').map(Number);
const plusRecente = (a, b) => nombres(a).reduce((s, n, i) => s || n - nombres(b)[i], 0) > 0;

async function signer(version) {
  if (!/^\d+\.\d+\.\d+$/.test(version ?? '')) throw new Error('La version à signer, par exemple : node rust/outils/publier.mjs signer 0.7.165');
  if (!existsSync(cle)) throw new Error(`Pas de clé dans ${cle} : « node rust/outils/publier.mjs cle » la crée, une seule fois.`);
  const { commit, manifeste } = enPlace();
  if (manifeste && !plusRecente(version, manifeste.version)) throw new Error(`Les copies installées ont déjà la ${manifeste.version} : une mise à jour ne recule jamais.`);
  const ici = mkdtempSync(join(tmpdir(), 'axolithe-publier-'));
  try {
    const dossier = `${adresse}/v${version}`,
      fichiers = await publies(version, dossier, ici),
      sortie = join(ici, 'canal');
    outil('canal', '--version', version, '--numero', String((manifeste?.numero ?? 0) + 1), ...fichiers.flatMap(([paquet, installeur]) => ['--paquet', join(ici, paquet), '--installeur', join(ici, installeur)]), '--adresse', dossier, '--cle', cle, '--vers', sortie);
    // Relu avec les clés du dépôt, comme une copie installée : une clé oubliée se voit ici, pas chez les gens.
    console.log(outil('verifier', join(sortie, 'canal.json')));
    relire(join(sortie, 'canal.json'), ici);
    console.log('De vieilles copies la prennent, sur cet ordinateur. Quelques minutes, rien ne s’ouvre.');
    // (Celles de Windows : cet ordinateur.)
    const [[paquet]] = fichiers;
    await porte({ version, paquet: join(ici, paquet), canal: sortie, anciennes: await anciennes(commit) }).catch(erreur => {
      const traces = join(tmpdir(), `axolithe-porte-${version}.log`);
      writeFileSync(traces, `${erreur.stack}\n${erreur.traces ?? ''}`);
      throw new Error(`La ${version} n’est pas envoyée : ${erreur.message}. Rien n’a changé chez les gens. (Détails : ${traces})`);
    });
    if (sansEnvoi) return console.log(`Rien n'est envoyé, et la branche ${VITRINE} ne bouge pas.\n${readFileSync(join(sortie, 'canal.json'), 'utf8')}`);
    // Un enregistrement fait à part, sans toucher aux fichiers de travail ni à ce qui est préparé.
    const env = { ...process.env, GIT_INDEX_FILE: join(ici, 'index') };
    for (const nom of ['canal.json', 'canal.json.sig']) {
      const objet = git(['hash-object', '-w', '--no-filters', join(sortie, nom)]);
      git(['update-index', '--add', '--cacheinfo', `100644,${objet},stable/${nom}`], { env });
    }
    const arbre = git(['write-tree'], { env }),
      neuf = git(['commit-tree', arbre, ...(commit ? ['-p', commit] : []), '-m', `Axolithe ${version}`]);
    git(['push', distant, `${neuf}:refs/heads/${BRANCHE}`], { stdio: ['ignore', 'pipe', 'inherit'] });
    console.log(`Fait : les copies installées verront Axolithe ${version} dans les cinq minutes.`);
    avancerMain(version);
  } finally {
    rmSync(ici, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  }
}

try {
  if (quoi === 'cle') creerLaCle();
  else if (quoi === 'version') {
    const version = prochaine();
    console.log(`Axolithe ${version}\n\n  git tag v${version}\n  git push origin v${version}`);
  } else if (quoi === 'notes') process.stdout.write(notes(suite[0], resolve(dossierDesNotes)));
  else if (quoi === 'signer') await signer(suite[0]);
  else throw new Error('cle, version, notes ou signer (rust/outils/CLES.md)');
} catch (erreur) {
  console.error(`✗ ${erreur.message}`);
  process.exitCode = 1;
}
