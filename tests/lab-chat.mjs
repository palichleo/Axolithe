/**
 * Paramètres › Lab, pour un modèle de chat (public/parametres/lab.mjs) : une taille et un contexte, une version pour chacun. Le serveur
 * de l'essai répond dans les formes de routes/lab_chat.rs ; rien n'est converti ici.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { GO, REPOS, lu, monter } from './fixtures/lab.mjs';
import { attendre } from './fixtures/page.mjs';

const ORIGINAL = 'D:\\LLMs\\Qwen3.5-4B-BF16.gguf',
  K = 1024,
  /** Le temps qu'un choix posé demande son détail. */
  POSE = 260,
  CONTEXTES = [32, 64, 128, 256, 512, 1024].map(k => k * K),
  place = contexte => (contexte / (128 * K)) * 2.3 * GO,
  version = (go, contexte) => ORIGINAL.replace('-BF16.gguf', `-${go}Go-${contexte / K}K-estimation.gguf`);
/** Ce que donnent une taille et un contexte : le plus lourd de trois partages qui tient. */
function donne(go, contexte, { faites = [], mesuree = false } = {}) {
  const libre = go * GO - place(contexte) - GO,
    partages = [[8.5, 4.4, 0.97], [6.6, 3.4, 0.93], [4.5, 2.3, 0.8]],
    [bits, poids, height] = partages.find(([, poids]) => poids * GO <= libre) ?? partages.at(-1),
    fits = poids * GO <= libre;
  return { fits, already: 8.7 * GO <= libre, ram: fits ? 0 : poids * GO - libre, bytes: poids * GO, basis: mesuree ? 'measured' : 'estimate', same: mesuree ? 98 : null, height, bits: [bits, bits, bits - 1], made: faites.includes(version(go, contexte)) ? version(go, contexte) : null };
}
/** `POST /api/lab/preview` : la grille entière, et le détail du seul choix demandé. */
const serveur = ({ carte = 8, file = {}, max = 256 * K, disque = {}, ...quoi } = {}) => ({ go = carte, context = Math.min(128 * K, max) }) => {
  const choisi = go && donne(go, context, quoi),
    permis = CONTEXTES.filter(contexte => contexte <= max);
  return {
    file: { path: ORIGINAL, file: 'Qwen3.5-4B-BF16.gguf', name: 'Qwen3.5-4B', version: null, kind: 'llm', bytes: 8.7 * GO, size: 8.7 * GO, precision: '16\u00a0bits', method: 'gguf', runs: true, why: null, used: false, vision: null, analysis: null, contextMax: max, ...file },
    layers: { count: 3, parts: [{ name: 'attn_q' }, { name: 'ffn_up' }], cells: [[10, 20], [10, 20], [0, 20]], rest: { bytes: GO } },
    contexts: CONTEXTES.map(tokens => ({ tokens, bytes: tokens > max ? null : place(tokens), available: tokens <= max, ...(tokens > max ? { why: 'Ce modèle s’arrête à 256\u00a0K.' } : {}) })),
    grid: permis.map(contexte => ({ context: contexte, sizes: Array.from({ length: 43 }, (_, i) => ({ go: i + 6, ...donne(i + 6, contexte, quoi) })) })),
    forecast: choisi && {
      ...choisi, method: 'gguf', card: go * GO, go, context, contextBytes: place(context), keep: GO, quality: null, seconds: null,
      cells: [[8, 6], [8, 8], [0, 6]],
      written: [1.5, 2.5, 3.5].map(un => un * GO),
      advised: choisi.fits ? null : { context: 64 * K },
      disk: { needed: choisi.bytes + 2 * GO, free: 100 * GO, enough: true, ...disque },
    },
  };
};
const chat = (t, quoi = {}, plus = {}) => monter(t, { reponse: serveur(quoi), original: ORIGINAL, ...plus });
const marque = (f, mot) => f.page.querySelectorAll('.lab-marque').find(un => lu(un) === mot),
  nombres = f => f.page.querySelectorAll('.lab-nombre').map(lu);

test('un modèle de chat : la taille plus le contexte, 128 K d’office, et « estimation » sans mot de qualité', async t => {
  const f = chat(t);
  await f.lab.prendre(ORIGINAL);
  assert.equal(lu(f.un('.lab-dit')), 'Chat · 8,7 Go · 16 bits');
  assert.deepEqual(nombres(f), ['8 GoTaille', '128 KContexte']);
  assert.equal(lu(f.un('.lab-prend')), 'prend 2,3 Go');
  assert.ok(!f.un('.lab-plus').hidden);
  assert.deepEqual(f.resultat(), { titre: 'Il tiendra sur votre carte', dit: '4,4 Go au lieu de 8,7estimation', gestes: ['Convertir'] });
  // En pointillé tant que rien n'est mesuré ; rien en mémoire vive : il tient en entier, ou pas du tout.
  assert.ok(f.page.querySelectorAll('.lab-courbe').every(un => !un.classList.contains('mesuree')));
  assert.ok(f.un('.lab-vive').hidden);
  assert.deepEqual(f.page.querySelectorAll('.lab-couche').map(un => un.dataset.tip.replaceAll('\u00a0', ' ')), [
    'Couche 1 : 1 partie en 8 bits, 1 en 6 bits.',
    'Couche 2 : 2 parties en 8 bits.',
    'Couche 3 : 1 partie en 6 bits.',
  ]);
  assert.match(f.un('.lab-couche').children[0].style.cssText, /height:68px/);
});

test('une image n’a pas de contexte : son réglage et le plus s’en vont', async t => {
  const f = chat(t);
  await f.lab.prendre(ORIGINAL);
  f.reponse = { file: { path: 'F:\\a.safetensors', name: 'A', kind: 'image', bytes: GO, method: 'int8', runs: true }, layers: null, forecast: { bytes: GO, card: 8 * GO, fits: true, ram: 0, already: false, quality: 3, made: null, layers: null, disk: null, seconds: null, sizes: [6, 7, 8].map(go => ({ go, fits: true, ram: 0, already: false, quality: 3, made: null })) } };
  await f.lab.prendre('F:\\a.safetensors');
  assert.ok(f.un('.lab-plus').hidden && f.page.querySelectorAll('.lab-reglage')[1].hidden);
  assert.match(f.resultat().dit, /Comme l’original/);
});

test('les deux glissières bougent sans attendre ; le détail se demande une fois, quand le choix est posé', async t => {
  const f = chat(t);
  await f.lab.prendre(ORIGINAL);
  const saisies = f.page.querySelectorAll('input');
  for (const go of ['14', '20', '24']) {
    saisies[0].value = go;
    saisies[0].oninput();
    assert.equal(f.resultat().titre, `Il tient déjà sur une carte de ${go} Go`);
  }
  saisies[1].value = '3';
  saisies[1].oninput();
  assert.deepEqual([nombres(f), lu(f.un('.lab-prend'))], [['24 GoTaille', '256 KContexte'], 'prend 4,6 Go']);
  // Pas encore dit pour ce choix : la moyenne de la couche, pas ses parties.
  assert.match(f.un('.lab-couche').dataset.tip, /8,5\u00a0bits en moyenne/);
  assert.equal(f.demandes('lab/preview').length, 1);
  await attendre(POSE);
  assert.deepEqual(f.demandes('lab/preview').slice(1), [{ path: ORIGINAL, context: 256 * K, go: 24 }]);
  assert.match(f.un('.lab-couche').dataset.tip, /1 partie en 8\u00a0bits/);
  // « Automatique » ne nomme aucune taille : le serveur prend celle de la carte.
  f.un('.lab-auto').click();
  await attendre(POSE);
  assert.deepEqual(f.demandes('lab/preview').at(-1), { path: ORIGINAL, context: 256 * K });
});

test('un contexte trop long se voit, grisé avec sa raison, et la glissière s’arrête avant', async t => {
  const f = chat(t, { carte: 24 });
  await f.lab.prendre(ORIGINAL);
  assert.equal(marque(f, '512').dataset.tip, 'Ce modèle s’arrête à 256\u00a0K.');
  marque(f, '512').click();
  assert.equal(nombres(f)[1], '128 KContexte');
  const saisie = f.page.querySelectorAll('input')[1];
  saisie.value = '5';
  saisie.oninput();
  assert.deepEqual([nombres(f)[1], Number(saisie.value)], ['256 KContexte', 3]);
  f.page.querySelectorAll('.lab-nombre')[1].click();
  const lignes = document.body.querySelectorAll('[role="menuitemradio"]');
  assert.deepEqual(lignes.map(lu), ['32 K0,6 Go', '64 K1,2 Go', '128 K2,3 Go', '256 K4,6 Go', '512 K', '1 M']);
  assert.equal(lignes[5].getAttribute('aria-disabled'), 'true');
  lignes[0].click();
  assert.equal(nombres(f)[1], '32 KContexte');
});

test('trop grand pour la carte : ce qui le ferait tenir se propose, et « Convertir » reste permis', async t => {
  const f = chat(t, { carte: 6 });
  await f.lab.prendre(ORIGINAL);
  marque(f, '256').click();
  await attendre(POSE);
  assert.deepEqual(f.resultat(), { titre: 'Trop de contexte pour votre carte', dit: 'Même au plus petit, il ferait 2,3 Go', gestes: ['Contexte à 64 K', 'Convertir'] });
  assert.equal(f.bouton('Convertir').getAttribute('aria-disabled'), null);
  f.bouton('Contexte à 64 K').click();
  assert.equal(f.resultat().titre, 'Il tiendra sur votre carte');
  // Seul un disque plein l'empêche.
  const plein = chat(t, { disque: { free: 5 * GO, enough: false } });
  await plein.lab.prendre(ORIGINAL);
  assert.equal(plein.resultat().titre, 'Il manque 1,4 Go sur le disque D:');
  assert.equal(plein.bouton('Convertir').dataset.tip, 'Pas assez de place sur le disque.');
});

test('mesurée, la qualité est un nombre, et la courbe un trait plein', async t => {
  const f = chat(t, { mesuree: true });
  await f.lab.prendre(ORIGINAL);
  assert.equal(f.resultat().dit, '4,4 Go au lieu de 8,7au moins 98 tokens sur 100 identiques');
  assert.ok(f.page.querySelectorAll('.lab-courbe').every(un => un.classList.contains('mesuree')));
});

test('convertir, suivre, puis « L’utiliser » : la version de cette taille et de ce contexte', async t => {
  const f = chat(t);
  await f.lab.prendre(ORIGINAL);
  f.bouton('Convertir').click();
  await attendre();
  assert.deepEqual(f.demandes('lab/convert'), [{ path: ORIGINAL, go: 8, context: 128 * K }]);
  // Rien d'écrit d'une couche : la page ne nomme pas la première. Puis chacune descend quand elle est écrite.
  assert.equal(f.resultat().dit, 'Vous pouvez quitter la page.');
  await f.lab.suivre({ ...REPOS, state: 'running', path: ORIGINAL, written: 2.6 * GO, total: 4.4 * GO });
  assert.equal(f.resultat().dit, 'Couche 3 sur 3. Vous pouvez quitter la page.');
  assert.deepEqual(f.page.querySelectorAll('.lab-couche').map(un => un.children[0].style.cssText.match(/height:(\d+)/)[1]), ['68', '68', '128']);
  const faite = version(8, 128 * K);
  f.reponse = serveur({ faites: [faite] });
  f.fichiers = [f.reponse({}).file, { path: faite, name: 'Qwen3.5-4B', method: null, bytes: 4.3 * GO, used: false }];
  await f.lab.suivre({ ...REPOS, state: 'done', path: ORIGINAL, written: 4.4 * GO, total: 4.4 * GO });
  assert.deepEqual(f.resultat(), { titre: 'Qwen3.5-4B pour 8 Go est prêt', dit: '4,3 Go au lieu de 8,7estimation', gestes: ['Ouvrir le dossier', 'L’utiliser'] });
  f.bouton('L’utiliser').click();
  await attendre();
  assert.deepEqual([f.demandes('lab/use'), f.genre], [[{ path: ORIGINAL, target: faite }], 'llm']);
  // Une autre taille est une autre version, pas encore faite.
  marque(f, '12').click();
  assert.deepEqual(f.resultat().gestes, ['Convertir']);
});

test('la page ouverte pendant une conversion reprend la taille et le contexte qui s’écrivent', async t => {
  const f = chat(t);
  f.travail = { ...REPOS, state: 'running', path: ORIGINAL, target: version(12, 64 * K), written: GO, total: 4.4 * GO };
  await f.lab.montrer();
  assert.deepEqual([nombres(f), f.un('.lab-auto').getAttribute('aria-pressed')], [['12 GoTaille', '64 KContexte'], 'false']);
  assert.ok(f.page.querySelectorAll('input').every(un => un.disabled));
});

test('la première étude prend du temps : la page dit laquelle, puis la montre ; une panne du moteur dit où aller', async t => {
  const f = chat(t);
  await f.lab.montrer();
  let finir;
  f.lent = new Promise(suite => (finir = suite));
  const pris = f.lab.prendre(ORIGINAL);
  assert.equal(lu(f.un('.lab-depot-titre')), 'Déposez un modèle');
  await attendre(430);
  assert.deepEqual([lu(f.un('.lab-depot-titre')), lu(f.un('.lab-depot-dit'))], ['Axolithe étudie Qwen3.5-4B', 'La première fois prend quelques secondes.']);
  finir();
  await pris;
  assert.equal(f.resultat().titre, 'Il tiendra sur votre carte');
  f.refus['lab/preview'] = { code: 'lab-chat-sans-moteur', dit: 'Installez ou mettez à jour llama.cpp pour convertir un modèle de chat.' };
  await f.lab.prendre(ORIGINAL);
  assert.deepEqual([lu(f.un('.lab-depot-titre')), lu(f.un('.lab-depot-dit'))], ['Installez ou mettez à jour llama.cpp pour convertir un modèle de chat', 'Paramètres › Application, à la ligne llama.cpp.']);
});

test('sans carte connue la taille se choisit ; sans aucun contexte compté, le moteur dit pourquoi', async t => {
  const f = chat(t, { carte: 0 });
  await f.lab.prendre(ORIGINAL);
  assert.equal(f.un('.lab-auto').getAttribute('aria-disabled'), 'true');
  assert.deepEqual(nombres(f), ['12 GoTaille', '128 KContexte']);
  await attendre(POSE);
  assert.deepEqual(f.demandes('lab/preview').at(-1), { path: ORIGINAL, context: 128 * K, go: 12 });
  // 128 K pas compté sur une vraie carte : le plus long qui l'est, et « Automatique » reste.
  const seul = chat(t),
    vu = serveur()({});
  await seul.lab.montrer();
  seul.reponse = { ...vu, forecast: null, grid: vu.grid.slice(0, 1), contexts: vu.contexts.map((un, i) => (i ? { ...un, bytes: null, available: false, why: 'Pas compté.' } : un)) };
  await seul.lab.prendre(ORIGINAL);
  assert.deepEqual([nombres(seul), seul.un('.lab-auto').getAttribute('aria-pressed')], [['12 GoTaille', '32 KContexte'], 'true']);
  const tout = serveur()({});
  f.reponse = { ...tout, grid: [], forecast: null, contexts: tout.contexts.map(un => ({ ...un, bytes: null, available: false, why: 'llama.cpp n’a pas pu compter la place de ce contexte.' })) };
  await f.lab.prendre(ORIGINAL);
  assert.equal(lu(f.un('.lab-depot-titre')), 'llama.cpp n’a pas pu compter la place de ce contexte');
});

test('un dossier à plusieurs modèles : la liste s’ouvre, et celui qu’on y prend se montre', async t => {
  const f = chat(t),
    un = f.reponse({}).file,
    autre = { ...un, path: 'D:\\LLMs\\Autre\\Autre-9B-BF16.gguf', name: 'Autre-9B', bytes: 18 * GO };
  const tout = f.reponse;
  f.reponse = demande => (demande.path === 'D:\\LLMs' ? { choices: [un, autre] } : tout(demande));
  await f.lab.prendre('D:\\LLMs');
  assert.deepEqual([lu(f.un('.lab-depot-titre')), lu(f.un('.lab-depot-dit'))], ['Ce dossier contient 2 modèles', 'Choisissez celui à convertir.']);
  const lignes = document.body.querySelectorAll('.menu-lignes button');
  assert.deepEqual(lignes.map(lu), ['Qwen3.5-4B8,7 Go', 'Autre-9B18 Go', 'Un autre fichier']);
  lignes[0].click();
  await attendre();
  assert.deepEqual([f.demandes('lab/preview').at(-1), f.resultat().titre], [{ path: ORIGINAL }, 'Il tiendra sur votre carte']);
});

test('un refus du serveur, ou de sa fiche, se lit dans la zone de dépôt', async t => {
  const f = chat(t);
  f.refus['lab/preview'] = 'Il manque à ce modèle les petits fichiers de son dossier, dont config.json.';
  await f.lab.prendre(ORIGINAL);
  assert.deepEqual([lu(f.un('.lab-depot-titre')), lu(f.un('.lab-depot-dit'))], ['Il manque à ce modèle les petits fichiers de son dossier, dont config.json', 'Déposez-en un autre.']);
  delete f.refus['lab/preview'];
  f.reponse = { file: { path: ORIGINAL, kind: 'llm', method: null, why: { title: 'Qwen3.5-4B est déjà en 4\u00a0bits', said: 'Il n’y a rien à convertir.' } }, forecast: null, layers: null };
  await f.lab.prendre(ORIGINAL);
  assert.equal(lu(f.un('.lab-depot-titre')), 'Qwen3.5-4B est déjà en 4 bits');
  assert.ok(f.page.querySelectorAll('.settings-block').every(un => un.hidden));
});

test('un modèle livré en dossier qui ne verra pas les images le dit en deux mots', async t => {
  const f = chat(t, { file: { vision: false, pieces: 2 } });
  await f.lab.prendre(ORIGINAL);
  assert.equal(lu(f.un('.lab-dit')), 'Chat · 8,7 Go · 16 bits · texte seul');
});
