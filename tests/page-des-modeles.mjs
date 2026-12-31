/**
 * Paramètres › Création (public/parametres/creation) : la liste des familles, une famille, « Qui fait quoi », télécharger après la
 * licence et le compte, effacer, et les réglages de départ derrière « … ». La vraie page de réglages (native-workflow-ui.mjs) porte la
 * page des modèles ; un petit serveur d'essai répond.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { readFile, readdir } from 'node:fs/promises';
import { setupNativeWorkflows } from '../public/native-workflow-ui.mjs';
import { aConditions, duGenre, famillesDe, gestesDe } from '../public/parametres/creation/familles.mjs';
import { fileDeTelechargements } from '../public/parametres/creation/file.mjs';
import { pageDeCreation } from '../public/parametres/creation/page.mjs';
import { quiFaitQuoi } from '../public/parametres/creation/usages.mjs';
import { attendre, leBouton, poserPage } from './fixtures/page.mjs';

const RACINE = new URL('../', import.meta.url),
  GO = 1024 ** 3,
  html = await readFile(new URL('public/index.html', RACINE), 'utf8');

/** Une fiche d'essai. */
const fiche = (family, name, { media = 'image', kind = 'open', sheet, parameters = {}, ...modele } = {}) => ({
  family,
  label: name,
  mediaType: media,
  components: { model: { label: 'Modèle (INT8)', folder: 'diffusion_models', required: true } },
  parameters: { steps: { type: 'integer', minimum: 1, maximum: 50 }, ...parameters },
  roles: {},
  model: { name, does: '', group: media, order: 1, license: { kind, name: 'Licence ' + name, url: 'https://exemple.fr/' + family }, ...(sheet && { sheet }), ...modele },
});
const workflow = (id, family, plus = {}) => ({
  schemaVersion: 1,
  id,
  name: id,
  description: `${id} : ce qu’Axolithe lit.`,
  enabled: true,
  builtin: true,
  ready: true,
  pipeline: family,
  mediaType: 'image',
  components: { model: { policy: 'fixed', asset: 'a-' + id, file: id + '.safetensors' } },
  parameters: { steps: { policy: 'fixed', value: 8 } },
  loras: [],
  references: [],
  ...plus,
});
const absent = { ready: false, unavailableReason: 'Fichier introuvable.', unavailableKind: 'files' };
const entree = (id, family, gestures, plus = {}) => ({ id, name: id, where: 'local', family, media: 'image', ready: true, reason: '', offered: true, builtin: true, usages: gestures, gestures, uses: {}, ...plus });
const usage = (id, first, also = [], plus = {}) => ({ id, label: id, verb: id === 'image' ? 'create_image' : 'create_video', default: { id: first, explicit: false }, also, ...plus });
const offre = (go, plus = {}) => ({ files: [{ role: 'model', file: 'x.safetensors', size: go * GO, license: null }], bytes: go * GO, left: go * GO, complete: true, needsToken: false, gated: false, ...plus });

/** La page, posée sur ce que dit `monde`, que les gestes changent. */
async function poser(t, monde) {
  const { corps, $ } = poserPage(t),
    { setTimeout: vrai } = globalThis;
  // (Un téléchargement laissé en route se regarde toutes les secondes : il ne retient pas la fin des essais.)
  globalThis.setTimeout = (faire, ms, ...reste) => {
    const minuterie = vrai(faire, ms, ...reste);
    if (ms === 1000) minuterie.unref();
    return minuterie;
  };
  t.after(() => void (globalThis.setTimeout = vrai));
  for (const [, balise, traits, id] of html.matchAll(/<([a-z][a-z0-9]*)\b([^>]*?\bid="([^"]+)"[^>]*)>/g)) {
    const element = document.createElement(balise);
    element.id = id;
    if (/\bhidden(?:[\s>]|$)/.test(traits)) element.hidden = true;
    corps.append(element);
  }
  document.documentElement = document.createElement('html');
  $('settings').open = true;
  $('family-page-back').append(document.createElement('span'));
  const m = { licences: {}, poids: { versions: {}, total: 0 }, voix: null, comptes: [], catalogues: {}, downloads: { offers: {}, versions: {}, job: { state: 'idle' }, hasToken: false }, lignes: [], caches: 0, ...monde },
    appels = [],
    pages = [],
    dits = { jeton: [], comptes: [], lab: [], finis: 0 };
  const table = () => ({ usages: m.usages, models: m.modeles, cloud: { on: m.comptes.length > 0 } }),
    generation = () => ({ config: { enabled: true }, folders: {}, defaultFolders: {}, families: m.fiches, workflows: m.workflows, models: m.lignes, downloads: m.downloads, hiddenWorkflows: m.caches, assets: [], runner: { state: 'ready' } });
  const reponses = {
    generation,
    capabilities: table,
    'model-licenses': () => m.licences,
    'generation/storage': () => m.poids,
    voice: () => m.voix ?? {},
    cloud: () => ({ accounts: m.comptes }),
    downloads: () => ({ job: m.downloads.job, hasToken: m.downloads.hasToken }),
    'capabilities/default': ({ usage: id, model }) => {
      m.usages.find(une => une.id === id).default = model ? { id: model, explicit: true } : { id: m.usages.find(une => une.id === id).axolithe, explicit: false };
      return table();
    },
    'downloads/start': ({ id }) => (m.downloads.job = { state: 'running', workflowId: id, name: id, received: 0, total: 10 * GO }),
    'downloads/cancel': () => (m.downloads.job = { ...m.downloads.job, state: 'cancelled' }),
    'generation/storage/delete': () => ({ freed: GO, removed: [], left: [] }),
    'generation/unhide': () => ((m.caches = 0), generation()),
    'generation/reset': generation,
    'generation/models/version': generation,
    'generation/workflows': corps => {
      m.workflows = m.workflows.map(un => (un.id === corps.id ? { ...un, ...corps } : un));
      return { workflow: corps };
    },
    'cloud/models': ({ model, added, offered }) => {
      if (added === false) m.modeles = m.modeles.filter(un => un.id !== model);
      if (added) m.modeles.push(m.enPlus);
      if (offered !== undefined) m.modeles.find(un => un.id === model).offered = offered;
      return table();
    },
    ...m.reponses?.(m),
  };
  const api = async (route, corps) => {
    if (corps !== undefined) appels.push([route, structuredClone(corps)]);
    const nom = route.startsWith('cloud/catalog') ? null : route;
    const dit = nom ? reponses[nom] : () => ({ models: m.catalogues[new URLSearchParams(route.split('?')[1]).get('account')] });
    if (!dit) throw new Error('Route inattendue : ' + route);
    return Response.json(await dit(corps));
  };
  const ui = setupNativeWorkflows({
    api,
    state: {},
    creation: pageDeCreation,
    notice() {},
    node: (balise, classe = '', texte = '') => {
      const element = document.createElement(balise);
      if (classe) element.className = classe;
      if (texte) element.textContent = texte;
      return element;
    },
    onShowPage: page => (pages.push(page), ui.pageShown(page)),
    onGoToken: pourquoi => dits.jeton.push(pourquoi),
    onGoAccounts: pourquoi => dits.comptes.push(pourquoi),
    onGoLab: fichier => dits.lab.push(fichier),
    onDownloaded: () => dits.finis++,
  });
  await ui.refresh();
  const texte = element => element.textContent.replace(/\s+/g, ' ').trim();
  return {
    m, ui, $, corps, appels, pages, dits, texte,
    cartes: () => $('workflow-list').querySelectorAll('.modeles-carte'),
    versions: () => $('family-page-body').querySelectorAll('.modeles-carte'),
    ouvrir: nom => $('workflow-list').querySelectorAll('.modeles-carte').find(carte => carte.dataset.famille === nom).click(),
    /** Les lignes du menu « … » d'une version. */
    menu(rang = 0) {
      const points = $('family-page-body').querySelectorAll('.modeles-carte')[rang].querySelector('.bouton-icone');
      points.click();
      return points.menuOuvert.querySelectorAll('button');
    },
    question: () => corps.querySelector('.modeles-question'),
    demandes: route => appels.filter(([une]) => une === route).map(([, corps]) => corps),
  };
}
/** Deux familles d'images : l'une là, l'autre à télécharger. */
const deux = (plus = {}) => ({
  fiches: [fiche('un', 'Premier'), fiche('deux', 'Second')],
  workflows: [workflow('w1', 'un'), workflow('w2', 'deux', absent)],
  lignes: [{ name: 'Second', workflows: [{ id: 'w2' }] }, { name: 'Premier', workflows: [{ id: 'w1' }] }],
  modeles: [entree('w1', 'un', ['image']), entree('w2', 'deux', ['image'], { ready: false })],
  usages: [usage('image', 'w1', ['w2'], { axolithe: 'w1' })],
  downloads: { offers: { w2: offre(28.5) }, versions: {}, job: { state: 'idle' }, hasToken: false },
  poids: { versions: { w1: { bytes: 5 * GO, here: 5 * GO, free: 3 * GO, keep: '' }, w2: { bytes: 35 * GO, here: 6.5 * GO, free: 0, keep: '' } }, total: 90.1 * GO },
  ...plus,
});

/* ---------- les familles, lues dans les fiches */

test('chaque fiche livrée a sa carte : sa famille, ses mots, ses gestes ; les versions d’un même modèle sont ensemble', async () => {
  const lire = async dossier => Promise.all((await readdir(new URL(dossier, RACINE))).filter(nom => nom.endsWith('.json')).map(async nom => JSON.parse(await readFile(new URL(dossier + nom, RACINE), 'utf8')))),
    fiches = await lire('runner/families/'),
    livres = await lire('runner/workflows/');
  const modeles = livres.map(un => {
    const sienne = fiches.find(une => une.family === un.pipeline);
    return entree(un.id, un.pipeline, Object.keys(sienne.usages), { media: sienne.mediaType, license: sienne.model.license });
  });
  const lignes = livres.map(un => {
    const { model } = fiches.find(une => une.family === un.pipeline),
      noms = (model.names ?? []).filter(nom => nom.usages);
    return { name: model.name, workflows: [{ id: un.id, ...(noms.length && { absent: noms.map((nom, i) => ({ file: nom.name, name: nom.name, download: i ? `${un.id}_v` : un.id })) }) }] };
  });
  const familles = famillesDe({ models: modeles }, { lignes, workflows: livres.map(un => ({ ...un, ready: true })), downloads: { offers: {} }, fiches, poids: null });
  for (const { nom, versions, sur, licence } of familles) {
    assert.ok(sur && licence?.mot, nom);
    for (const version of versions) assert.ok(version.titre && version.dit && version.par && version.gestes.length, `${nom} : ${version.id}`);
    assert.equal(new Set(versions.map(version => version.titre)).size, versions.length, `${nom} : deux cartes se disent pareil`);
  }
  // Une fiche qui se range sous une autre famille ne fait pas une carte de plus.
  const siennes = new Set(fiches.map(une => une.model.sheet?.family ?? une.model.section ?? une.model.name));
  assert.deepEqual(new Set(familles.map(une => une.nom)), siennes);
  assert.ok(familles.some(une => une.versions.length === 4) && familles.length < fiches.length);
  // Ce que la page dit d'un modèle à conditions ne pousse pas à le prendre.
  assert.doesNotMatch(JSON.stringify(fiches.map(une => [une.model.sheet, une.model.names])), /conseill|recommand|meilleur/i);
});

test('un modèle inconnu, dont la fiche ne dit que ses usages, a sa scène et ses mots ; sans usage connu, la scène neutre', () => {
  const contexte = { lignes: [], workflows: [workflow('w', 'neuf')], downloads: {}, fiches: [fiche('neuf', 'Tout neuf')] },
    [famille] = famillesDe({ models: [entree('w', 'neuf', ['image_edit'])] }, contexte),
    [autre] = famillesDe({ models: [entree('w', 'neuf', ['jamais_vu'])] }, contexte);
  assert.deepEqual([famille.nom, famille.versions[0].titre, famille.licence.mot], ['Tout neuf', 'Modifier une image', 'Libre']);
  assert.notEqual(famille.versions[0].gestes[0].scene, autre.versions[0].gestes[0].scene);
  assert.ok(autre.versions[0].gestes[0].scene.duree > 0);
});

test('l’ordre d’un genre : ce qui est là, puis le libre, puis ce qui a des conditions ; en dernier ce que la carte ne peut pas', () => {
  const fiches = [fiche('a', 'Conditions', { kind: 'conditions' }), fiche('b', 'Libre'), fiche('c', 'Ici', { kind: 'conditions' }), fiche('d', 'Impossible'), fiche('e', 'Film', { media: 'video' })],
    workflows = [workflow('a', 'a', absent), workflow('b', 'b', absent), workflow('c', 'c'), workflow('d', 'd', { ready: false, unavailableKind: 'hardware', unavailableReason: 'Demande une carte NVIDIA.' }), workflow('e', 'e')],
    familles = famillesDe(
      { models: ['a', 'b', 'c', 'd', 'e'].map(id => entree(id, id, ['image'], { license: fiches.find(une => une.family === id).model.license, media: id === 'e' ? 'video' : 'image' })) },
      { lignes: [], workflows, downloads: { offers: { a: offre(1), b: offre(1), d: offre(1) } }, fiches },
    );
  assert.deepEqual(duGenre(familles, 'image').map(une => une.nom), ['Ici', 'Libre', 'Conditions', 'Impossible']);
  assert.deepEqual([aConditions(familles[0]), familles[3].versions[0].etat], [true, 'impossible']);
});

test('une famille montre d’abord le geste que sa fiche met devant, puis tous les siens, chacun une fois', () => {
  const fiches = [fiche('un', 'Grand 1', { sheet: { family: 'Grand' } }), fiche('deux', 'Grand 2', { sheet: { family: 'Grand', front: 'replace' } })],
    [famille] = famillesDe({ models: [entree('w1', 'un', ['animate', 'video']), entree('w2', 'deux', ['replace', 'video'])] }, { lignes: [], workflows: [workflow('w1', 'un'), workflow('w2', 'deux')], downloads: {}, fiches });
  assert.deepEqual(gestesDe(famille, 'image').map(geste => geste.usage), ['replace', 'video', 'animate']);
});

/* ---------- la liste */

test('la liste : une carte par famille, où elle en est, la place prise ; un clic ouvre sa page', async t => {
  const p = await poser(t, deux());
  assert.deepEqual(p.cartes().map(p.texte), ['PremierCréerLibreSur cet ordinateur', 'SecondCréerLibre28,5 Go']);
  assert.match(p.texte(p.$('workflow-list')), /90,1 Go sur cet ordinateur.*Qui fait quoiAxolithe choisit/);
  // Le watermark ne concerne que les films : sa porte n'est que sous « Vidéo ».
  assert.equal(p.$('workflow-list').querySelector('#modeles-watermark'), null);
  p.$('workflow-list').querySelector('#modeles-genre-video').click();
  assert.ok(p.$('workflow-list').querySelector('#modeles-watermark'));
  assert.deepEqual(p.cartes(), []);
  p.$('workflow-list').querySelector('#modeles-genre-image').click();
  p.ouvrir('Second');
  assert.deepEqual([p.pages, p.$('family-page-title').textContent, document.activeElement.id], [['famille'], 'Second', 'family-page-back']);
});

test('un modèle que cet ordinateur ne peut pas faire tourner : sa carte est grisée, sa raison en bulle, et ne s’ouvre pas', async t => {
  const p = await poser(t, deux({ workflows: [workflow('w1', 'un'), workflow('w2', 'deux', { ready: false, unavailableKind: 'hardware', unavailableReason: 'Second demande une carte graphique NVIDIA.' })] }));
  const carte = p.cartes().at(-1);
  assert.deepEqual([carte.getAttribute('aria-disabled'), carte.dataset.tip], ['true', 'Second demande une carte graphique NVIDIA.']);
  assert.match(p.texte(carte), /Demande une carte NVIDIA$/);
  carte.click();
  assert.deepEqual(p.pages, []);
});

test('« Réafficher les modèles retirés » : seulement quand il y en a', async t => {
  const p = await poser(t, deux({ caches: 2 }));
  leBouton(p.$('workflow-list'), 'Réafficher les modèles retirés (2)').click();
  await attendre();
  assert.equal(p.demandes('generation/unhide').length, 1);
  assert.equal(p.$('workflow-list').querySelector('.native-unhide'), null);
});

/* ---------- une famille : télécharger, effacer */

test('« Télécharger » dit ce qui manque, et tout ce qu’elle pèse dans sa bulle ; il part, avance, s’arrête', async t => {
  const p = await poser(t, deux());
  p.ouvrir('Second');
  const [carte] = p.versions(),
    bouton = carte.querySelector('.model-download');
  assert.deepEqual([p.texte(bouton), bouton.dataset.tip], ['Télécharger28,5 Go', '35,0 Go en tout, dont 6,5 Go déjà là']);
  bouton.click();
  await attendre();
  assert.deepEqual(p.demandes('downloads/start'), [{ id: 'w2' }]);
  assert.match(p.texte(p.versions()[0]), /0 sur 10,0 GoArrêter$/);
  assert.match(p.texte(p.cartes()[1]), /Téléchargement$/);
  leBouton(p.versions()[0], 'Arrêter').click();
  await attendre();
  assert.equal(p.demandes('downloads/cancel').length, 1);
  // Il le voit à la seconde d'après : « Télécharger » revient, et le Studio relit ses modèles.
  await attendre(1100);
  assert.ok(p.versions()[0].querySelector('.model-download'));
  assert.equal(p.dits.finis, 1);
});

test('un second téléchargement attend son tour, se retire, et part quand le premier finit', async t => {
  const monde = deux({
    fiches: [fiche('un', 'Premier'), fiche('deux', 'Second'), fiche('trois', 'Second bis', { sheet: { family: 'Second' } })],
    workflows: [workflow('w1', 'un'), workflow('w2', 'deux', absent), workflow('w3', 'trois', absent)],
    modeles: [entree('w1', 'un', ['image']), entree('w2', 'deux', ['image']), entree('w3', 'trois', ['image_edit'])],
  });
  monde.downloads.offers.w3 = offre(2);
  const p = await poser(t, monde);
  p.ouvrir('Second');
  const prendre = rang => p.versions()[rang].querySelector('.model-download').click();
  prendre(0);
  await attendre();
  prendre(1);
  await attendre();
  assert.match(p.texte(p.versions()[1]), /À la suiteRetirer$/);
  leBouton(p.versions()[1], 'Retirer').click();
  assert.ok(p.versions()[1].querySelector('.model-download'));
  prendre(1);
  await attendre();
  p.m.downloads.job = { state: 'done', workflowId: 'w2', name: 'w2', received: 1, total: 1 };
  delete p.m.downloads.offers.w2;
  p.m.workflows[1].ready = true;
  await attendre(1100);
  assert.deepEqual(p.demandes('downloads/start'), [{ id: 'w2' }, { id: 'w3' }]);
  assert.match(p.texte(p.versions()[0]), /Sur cet ordinateur$/);
});

test('une licence à conditions se lit avant, avec ses phrases ; refusée, rien ne part ; acceptée, c’est dit au serveur', async t => {
  const licence = { name: 'Licence à lire', url: 'https://exemple.fr/licence', limits: 'Usage personnel gratuit.', restricted: true },
    monde = deux();
  monde.downloads.offers.w2.files[0].license = licence;
  const p = await poser(t, monde);
  p.ouvrir('Second');
  const prendre = () => p.versions()[0].querySelector('.model-download').click();
  prendre();
  assert.equal(p.texte(p.question()), 'Licence à lireUsage personnel gratuit.Lire la licence entièreVous avez lu cette licence et vous en acceptez les conditions ?RefuserAccepter');
  assert.equal(p.question().querySelector('a').getAttribute('href'), licence.url);
  leBouton(p.question(), 'Refuser').click();
  await attendre();
  assert.deepEqual([p.question(), p.demandes('downloads/start')], [null, []]);
  prendre();
  leBouton(p.question(), 'Accepter').click();
  await attendre();
  assert.deepEqual(p.demandes('downloads/start'), [{ id: 'w2', accepted: true }]);
});

test('un texte déjà accepté ne se redemande pas ; un texte changé, si', async () => {
  const lues = [],
    parties = [],
    file = fileDeTelechargements({ enCours: () => false, partir: (...quoi) => parties.push(quoi), compte: () => {}, lire: async fichiers => (lues.push(fichiers.map(un => un.license.limits)), true) }),
    demande = (id, licence) => file.demander({ id, nom: id, offer: { files: [{ file: id, license: { name: 'L', restricted: true, ...licence } }] } });
  // (Le serveur la dit acceptée : il se souvient du texte.)
  await demande('a', { limits: 'Dix.', accepted: true });
  await demande('b', { limits: 'Cinq.' });
  // Une autre version sous la même licence.
  await demande('c', { limits: 'Cinq.' });
  await demande('d', { limits: 'Deux.' });
  assert.deepEqual(lues, [['Cinq.'], ['Deux.']]);
  assert.deepEqual(parties, [['a', false], ['b', true], ['c', true], ['d', true]]);
});

test('un éditeur qui veut un compte : la question le nomme, « Relier le compte » mène à Cloud, rien ne se télécharge', async t => {
  const monde = deux();
  Object.assign(monde.downloads.offers.w2, { gated: true, needsToken: true, page: 'https://huggingface.co/Editeur/Modele', maker: 'Editeur', byHand: true });
  const p = await poser(t, monde);
  p.ouvrir('Second');
  p.versions()[0].querySelector('.model-download').click();
  await attendre();
  assert.match(p.texte(p.question()), /^Editeur demande un compte Hugging FaceIl est gratuit\. .*Editeur répond à la main : cela peut prendre du temps\./);
  leBouton(p.question(), 'Relier le compte').click();
  await attendre();
  assert.deepEqual([p.dits.jeton.length, p.demandes('downloads/start')], [1, []]);
  // Relié, mais ses conditions pas acceptées : la source refuse, et la carte mène à sa page.
  p.m.downloads.offers.w2.needsToken = false;
  p.m.downloads.hasToken = true;
  await p.ui.refresh();
  p.versions()[0].querySelector('.model-download').click();
  await attendre();
  p.m.downloads.job = { ...p.m.downloads.job, state: 'error', error: 'Accès refusé par la source.' };
  await attendre(1100);
  assert.equal(p.$('family-page-status').textContent, 'Accès refusé par la source.');
  assert.equal(p.versions()[0].querySelector('a').getAttribute('href'), 'https://huggingface.co/Editeur/Modele');
});

test('un modèle à préparer se télécharge comme un autre, puis dit « Préparation… » ; arrêté là, il ne reste qu’à le préparer', async t => {
  const monde = deux(),
    offre = monde.downloads.offers.w2;
  Object.assign(offre, { convert: true, room: 43 * GO });
  const p = await poser(t, monde);
  p.ouvrir('Second');
  const bouton = () => p.versions()[0].querySelector('.model-download');
  assert.deepEqual([p.texte(bouton()), bouton().getAttribute('aria-disabled')], ['Télécharger28,5 Go', null]);
  assert.match(bouton().dataset.tip, /Il faut 43,0 Go de place libre, le temps de le préparer\.$/);
  bouton().click();
  await attendre();
  const { job } = p.m.downloads;
  p.m.downloads.job = { ...job, received: job.total, current: 'Préparation', preparing: { written: 43, total: 100 } };
  await attendre(1100);
  const chiffres = p.versions()[0].querySelector('.modeles-avancee');
  assert.deepEqual(
    [chiffres.textContent, chiffres.dataset.tip],
    ['Préparation… 43\u00a0%', 'Tout est téléchargé. Si vous l’arrêtez, seule la préparation recommencera.'],
  );
  // Arrêté pendant qu'il se prépare : le serveur n'a plus rien à prendre pour lui.
  offre.left = 0;
  p.m.downloads.job = { ...job, state: 'cancelled', received: job.total };
  await attendre(1100);
  assert.deepEqual([p.texte(bouton()), bouton().getAttribute('aria-label')], ['Préparer', 'Préparer Créer une image']);
  bouton().click();
  await attendre();
  assert.equal(p.demandes('downloads/start').length, 2);
});

test('une première fois, le moteur se dit sous les cartes, jamais dans la taille d’un modèle', async t => {
  const monde = deux();
  monde.downloads.offers.w2.engine = { bytes: 2.1 * GO };
  const p = await poser(t, monde);
  assert.match(p.texte(p.cartes()[1]), /28,5 Go$/);
  p.ouvrir('Second');
  assert.match(p.texte(p.$('family-page-body')), /Télécharger28,5 Go.*La première fois, Axolithe télécharge aussi 2,1 Go pour préparer la création\. Une seule fois\.$/);
});

test('« Effacer » dit ce qu’il libère et ce qui reste, demande d’abord, puis relit tout', async t => {
  const p = await poser(t, deux());
  p.ouvrir('Premier');
  assert.deepEqual(p.menu().map(p.texte), ['Réglages de départ', 'Localiser ses fichiers5,0 Go', 'Effacerlibère 3,0 Go']);
  p.menu();
  p.menu().at(-1).click();
  assert.equal(p.texte(p.question()), 'Effacer « Créer une image » ?3,0 Go se libèrent. Ce que vous avez créé avec lui reste. Les fichiers dont une autre version se sert restent aussi.GarderEffacer');
  leBouton(p.question(), 'Garder').click();
  await attendre();
  assert.deepEqual(p.demandes('generation/storage/delete'), []);
  p.menu().at(-1).click();
  leBouton(p.question(), 'Effacer').click();
  await attendre();
  assert.deepEqual(p.demandes('generation/storage/delete'), [{ key: 'w1' }]);
});

test('ce qui ne s’efface pas est grisé avec sa raison : des fichiers d’ailleurs, une création en cours', async t => {
  const monde = deux();
  monde.poids.versions.w1.keep = 'un.bin est rangé ailleurs.';
  const p = await poser(t, monde);
  p.ouvrir('Premier');
  const effacer = p.menu().at(-1);
  assert.deepEqual([effacer.getAttribute('aria-disabled'), effacer.dataset.tip], ['true', 'un.bin est rangé ailleurs.']);
  p.menu();
  document.documentElement.dataset.creation = 'true';
  assert.equal(p.menu().at(-1).dataset.tip, 'Une création est en cours : attendez sa fin.');
});

/* ---------- qui fait quoi */

test('« Qui fait quoi » : le modèle d’aujourd’hui, une liste quand plusieurs sont là ; le choix se garde, et se rend', async t => {
  const p = await poser(t, deux({ workflows: [workflow('w1', 'un'), workflow('w2', 'deux')] }));
  p.ui.pageShown('qui');
  const ligne = () => p.$('who-page-body').querySelector('[data-usage="image"]'),
    liste = () => {
      const bouton = ligne().querySelector('button');
      bouton.click();
      return bouton.menuOuvert.querySelectorAll('button');
    };
  assert.equal(p.texte(ligne()), 'CréerPremier');
  const choix = liste();
  assert.deepEqual(choix.map(un => [p.texte(un), un.getAttribute('aria-checked')]), [['Axolithe choisit', 'true'], ['Premier', 'false'], ['Second', 'false']]);
  choix[2].click();
  await attendre();
  assert.equal(p.texte(ligne()), 'CréerSecond');
  assert.match(p.texte(p.$('workflow-list')), /Qui fait quoi1 choix à vous/);
  liste()[0].click();
  await attendre();
  assert.deepEqual(p.demandes('capabilities/default'), [{ usage: 'image', model: 'w2' }, { usage: 'image', model: null }]);
});

test('« Qui fait quoi » ne propose que ce qui est là ; un usage de deux genres montre dans chacun son modèle, et se choisit d’un seul côté', () => {
  const version = (id, famille, etat, media) => ({ entree: { id }, famille, par: id, etat, media }),
    familles = [{ versions: [version('i', 'Images', 'la'), version('v', 'Films', 'la'), version('n', 'Loin', 'absente')] }],
    capacites = {
      usages: [
        { id: 'upscale', label: 'Agrandir', verb: 'upscale', default: { id: 'i', explicit: false }, also: ['v', 'n'] },
        { id: 'replace', label: 'Remplacer', verb: 'replace_character', default: { id: 'n', explicit: false }, also: [] },
      ],
      models: [entree('i', 'i', []), entree('v', 'v', [], { media: 'video' }), entree('n', 'n', [])],
    },
    lignes = Object.fromEntries(quiFaitQuoi(capacites, familles).map(({ genre, lignes: siennes }) => [genre, siennes.map(ligne => [ligne.mot, ligne.pris?.nom ?? null, ligne.ici])]));
  assert.deepEqual(lignes.image, [['Agrandir', 'Images', true]]);
  assert.deepEqual(lignes.video, [['Agrandir', 'Films', false], ['Remplacer quelqu’un', null, true]]);
});

test('un modèle choisi puis effacé : le choix reste dit dans la liste, un autre sert, et « Axolithe choisit » le rend', async t => {
  const monde = deux();
  monde.usages[0].default = { id: 'w2', explicit: true };
  monde.usages[0].also = ['w1'];
  const p = await poser(t, monde);
  p.ui.pageShown('qui');
  const ligne = p.$('who-page-body').querySelector('[data-usage="image"]'),
    bouton = ligne.querySelector('button');
  assert.equal(p.texte(ligne), 'CréerPremier');
  bouton.click();
  const [axolithe, , second] = bouton.menuOuvert.querySelectorAll('button');
  assert.deepEqual([second.getAttribute('aria-checked'), second.getAttribute('aria-disabled'), second.dataset.tip], ['true', 'true', 'Pas sur cet ordinateur : Axolithe en prend un autre.']);
  axolithe.click();
  await attendre();
  assert.deepEqual(p.demandes('capabilities/default'), [{ usage: 'image', model: null }]);
});

test('un modèle pas proposé à Axolithe est dans la liste, grisé, et elle dit où l’allumer', async t => {
  const monde = deux({ workflows: [workflow('w1', 'un'), workflow('w2', 'deux')] });
  monde.modeles[1].offered = false;
  const p = await poser(t, monde);
  p.ui.pageShown('qui');
  const bouton = p.$('who-page-body').querySelector('[data-usage="image"]').querySelector('button');
  bouton.click();
  assert.match(bouton.menuOuvert.querySelectorAll('button')[2].dataset.tip, /réglages de départ/);
});

/* ---------- les réglages de départ d'un modèle */

const reglages = p => {
  p.menu().find(une => p.texte(une) === 'Réglages de départ').click();
  return p.$('model-page-body');
};

test('« Réglages de départ » : proposé à Axolithe, ses réglages, sa version, ses fichiers, sa licence ; « ‹ » ramène à la famille', async t => {
  const licences = [
      { name: 'Libre', url: 'https://exemple.fr/libre', limits: '', restricted: false },
      { name: 'À lire', url: 'https://exemple.fr/lire', limits: 'Dix au plus.', restricted: true },
    ],
    p = await poser(t, deux({ licences: { w1: licences }, workflows: [workflow('w1', 'un', { customized: true }), workflow('w2', 'deux', absent)] }));
  p.ouvrir('Premier');
  const corps = reglages(p);
  assert.deepEqual([p.pages.at(-1), p.$('model-page-title').textContent, p.texte(p.$('model-page-back'))], ['modele', 'Créer une image', 'Premier']);
  assert.deepEqual(corps.querySelectorAll('h3').map(p.texte), ['Axolithe', 'Ses réglages de départ', 'Ses fichiers']);
  assert.ok(corps.contains(p.$('native-settings-section')) && corps.contains(p.$('native-lora-section')));
  const fichiers = corps.querySelectorAll('.settings-block').at(-1).querySelectorAll('.mx-line');
  assert.deepEqual(fichiers.map(p.texte), ['VersionPremierUtilisée', '1 fichier trouvémodèleLocaliser', 'LicenceÀ lire et 1 autreLire']);
  assert.equal(fichiers[2].querySelector('.mx-sub').dataset.tip, 'À lire : Dix au plus.');
  corps.querySelector('.model-reset').click();
  await attendre();
  assert.deepEqual(p.demandes('generation/reset'), [{ id: 'w1' }]);
  p.$('model-page-back').click();
  assert.deepEqual([p.pages.at(-1), document.activeElement.id], ['famille', 'family-page-back']);
});

test('« Proposé à Axolithe » se garde ; refusé, l’interrupteur revient et la raison se dit ; ce qu’Axolithe ne fait pas est grisé', async t => {
  const p = await poser(t, deux({ reponses: m => ({ 'generation/workflows': corps => { if (m.refuse) throw new Error('Composant incompatible.'); m.workflows[0] = { ...m.workflows[0], ...corps }; return { workflow: corps }; } }) }));
  p.ouvrir('Premier');
  reglages(p);
  const basculer = async oui => {
    const bouton = p.$('model-page-body').querySelector('#model-offered');
    bouton.checked = oui;
    await bouton.onchange();
    return p.$('model-page-body').querySelector('#model-offered').checked;
  };
  assert.equal(await basculer(false), false);
  assert.equal(await basculer(true), true);
  assert.deepEqual(p.demandes('generation/workflows').map(corps => corps.enabled), [false, true]);
  p.m.refuse = true;
  assert.equal(await basculer(false), true);
  p.m.refuse = false;
  p.m.usages[0].hand = true;
  await p.ui.refresh();
  const bouton = p.$('model-page-body').querySelector('#model-offered');
  p.ui.setBusy(false);
  assert.deepEqual([bouton.disabled, p.texte(p.$('model-page-body').querySelector('.mx-offer'))], [true, 'AxolitheProposé à AxolitheAxolithe ne le fait pas : il se fait dans le Studio.']);
});

/** Un modèle dont la fiche connaît deux noms de fichiers. */
const version = (name, file, plus = {}) => ({ path: 'D:/m/' + file, file, name, format: 'INT8', how: 'direct', used: false, offered: true, ...plus });

test('« Changer » : ses versions à leur place ; « Utiliser », « Convertir » au Lab, ce qu’il ne lit pas', async t => {
  const versions = [version('Une', 'une.safetensors', { used: true }), version('Deux', 'deux.safetensors', { parameters: { steps: 8 } }), version('Trois', 'trois.gguf', { format: 'GGUF Q8', how: 'convert' }), version('Quatre', 'quatre.bin', { how: 'refused', reason: 'W4A8' })],
    p = await poser(t, deux({ lignes: [{ name: 'Premier', workflows: [{ id: 'w1', provided: 'une.safetensors', versions }] }] }));
  p.ouvrir('Premier');
  reglages(p).querySelector('#model-versions-open').click();
  const lignes = () => p.$('model-page-body').querySelectorAll('.mx-line');
  assert.deepEqual([p.$('model-page-title').textContent, p.texte(p.$('model-page-back'))], ['Versions de « Créer une image »', 'Créer une image']);
  assert.deepEqual(lignes().map(ligne => [ligne.dataset.kind, p.texte(ligne)]), [
    ['used', 'UneINT8Utilisée'],
    ['other', 'DeuxINT8 · 8 étapesUtiliser'],
    ['convert', 'TroisGGUF Q8Convertir'],
    ['refused', 'QuatreINT8Non lu'],
  ]);
  leBouton(p.$('model-page-body'), 'Convertir').click();
  assert.deepEqual(p.dits.lab, ['D:/m/trois.gguf']);
  leBouton(p.$('model-page-body'), 'Utiliser').click();
  await attendre();
  assert.deepEqual(p.demandes('generation/models/version'), [{ workflowId: 'w1', path: 'D:/m/deux.safetensors' }]);
  p.$('model-page-back').click();
  assert.equal(p.$('model-page-title').textContent, 'Créer une image');
});

test('un GGUF léger d’un modèle livré en INT8 : l’officiel d’abord, la conversion en second', async t => {
  const q4 = version('Q4', 'q4.gguf', { format: 'GGUF Q4', how: 'convert', official: 'officiel.safetensors' }),
    monde = deux({ lignes: [{ name: 'Premier', workflows: [{ id: 'w1', provided: 'officiel.safetensors', versions: [version('Mienne', 'mienne.safetensors', { used: true }), q4], absent: [{ file: 'officiel.safetensors', name: 'Officielle', download: 'w1_v' }] }] }] });
  monde.downloads.versions = { w1_v: offre(4) };
  const p = await poser(t, monde);
  p.ouvrir('Premier');
  reglages(p).querySelector('#model-versions-open').click();
  const corps = p.$('model-page-body');
  assert.match(p.texte(corps), /Télécharger l’INT8 officiel · 4,0 GoConvertir quand mêmeL’INT8 officiel donne la même taille à l’arrivée et une meilleure image\./);
  corps.querySelector('.model-download-official').click();
  await attendre();
  assert.deepEqual(p.demandes('downloads/start'), [{ id: 'w1_v' }]);
});

test('deux choses à faire dans un seul modèle : une carte chacune ; là sans servir, « Utiliser celle-ci »', async t => {
  const noms = [
      { match: 'a', name: 'A', usages: ['image'], sheet: { title: 'Faire A', says: 'A.', by: 'a' } },
      { match: 'b', name: 'B', usages: ['image_edit'], sheet: { title: 'Faire B', says: 'B.', by: 'b' } },
    ],
    p = await poser(
      t,
      deux({
        fiches: [fiche('un', 'Premier', { names: noms }), fiche('deux', 'Second')],
        lignes: [{ name: 'Premier', workflows: [{ id: 'w1', provided: 'a', versions: [version('A', 'a', { used: true }), version('B', 'b')] }] }],
        poids: { versions: { w1: { bytes: GO, here: GO, free: GO, keep: '' }, 'w1/b': { bytes: 2 * GO, here: 2 * GO, free: 2 * GO, keep: '' } }, total: 3 * GO },
      }),
    );
  assert.match(p.texte(p.cartes()[0]), /2 versions sur 2$/);
  p.ouvrir('Premier');
  assert.deepEqual(p.versions().map(carte => p.texte(carte)), ['Faire AaA.Sur cet ordinateur', 'Faire BbB.Sur cet ordinateur']);
  const menu = p.menu(1);
  assert.deepEqual([p.texte(menu[0]), p.texte(menu.at(-1))], ['Utiliser celle-ci', 'Effacerlibère 2,0 Go']);
  menu[0].click();
  await attendre();
  assert.deepEqual(p.demandes('generation/models/version'), [{ workflowId: 'w1', path: 'D:/m/b' }]);
});

/* ---------- la voix, les modèles en ligne */

test('la voix d’un personnage a sa carte sous « Son » : son téléchargement, son dossier, « Effacer »', async t => {
  const voix = { model: { id: 'v', name: 'Voix 1', author: 'Qui', bytes: 2 * GO, left: 2 * GO, license: { name: 'Apache-2.0', url: 'https://exemple.fr/a', kind: 'open' } }, folder: 'D:/voix', installed: false, reason: '', job: { state: 'idle' }, storage: { bytes: 2 * GO, here: 0, free: 0, keep: '' } };
  const dire = plus => m => (m.voix = { ...m.voix, ...plus });
  const p = await poser(t, deux({ voix, reponses: m => ({
    'voice/download': () => dire({ job: { state: 'running', received: GO, total: 2 * GO } })(m),
    'voice/cancel': () => dire({ job: { state: 'idle' } })(m),
    'voice/delete': () => dire({ installed: false, model: { ...m.voix.model, left: 2 * GO } })(m),
  }) }));
  p.$('workflow-list').querySelector('#modeles-genre-sound').click();
  assert.deepEqual(p.cartes().map(p.texte), ['Voix 1VoixLibre2,0 Go']);
  p.ouvrir('Voix 1');
  p.versions()[0].querySelector('.model-download').click();
  await attendre();
  assert.match(p.texte(p.versions()[0]), /1,0 Go sur 2,0 GoArrêter$/);
  // Finie, vue à la seconde d'après.
  Object.assign(p.m.voix, { installed: true, job: { state: 'done' }, model: { ...voix.model, left: 0 }, storage: { bytes: 2 * GO, here: 2 * GO, free: 2 * GO, keep: '' } });
  await attendre(1100);
  assert.match(p.texte(p.versions()[0]), /Sur cet ordinateur$/);
  const menu = p.menu();
  assert.deepEqual(menu.map(p.texte), ['Localiser ses fichiers2,0 Go', 'Effacerlibère 2,0 Go']);
  assert.equal(menu[0].dataset.tip, 'D:/voix');
  menu[1].click();
  leBouton(p.question(), 'Effacer').click();
  await attendre();
  assert.equal(p.demandes('voice/delete').length, 1);
  assert.ok(p.versions()[0].querySelector('.model-download'));
});

test('sans compte qui crée, « Modèles en ligne » est grisé, mène à Cloud, et rien n’est demandé à un service', async t => {
  const p = await poser(t, deux());
  const bouton = p.$('models-cloud-open');
  assert.deepEqual([bouton.dataset.off, bouton.dataset.settingsOpen], ['true', undefined]);
  bouton.click();
  assert.equal(p.dits.comptes.length, 1);
});

test('un modèle en ligne : ajouté d’un clic, choisi dans « Qui fait quoi » avec son prix, réglé et retiré dans sa page', async t => {
  const enLigne = { id: 'loin', name: 'Loin 1', where: 'cloud', media: 'image', ready: true, offered: true, usages: ['image'], priceFrom: 0.04, priceLabel: 'dès 0,04 $', routes: [{ account: 'openrouter', label: '0,04 $' }, { account: 'runware', label: '0,05 $' }], limits: ['Un.', 'Deux.', 'Trois.', 'Quatre.'], maker: 'Quelqu’un' };
  const p = await poser(t, deux({ comptes: [{ id: 'openrouter', name: 'OpenRouter', creations: true, connected: true }], catalogues: { openrouter: [{ id: 'loin', name: 'Loin 1', usages: ['image'], priceFrom: 0.04, priceLabel: 'dès 0,04 $' }] }, enPlus: enLigne, reponses: () => ({ 'cloud/via': () => ({}) }) }));
  assert.equal(p.$('models-cloud-open').dataset.settingsOpen, 'ajouter');
  p.ui.pageShown('ajouter');
  const pastille = () => p.$('model-add-list').querySelector('.mx-chip');
  assert.equal(p.texte(pastille()), 'Loin 1dès 0,04 $');
  p.m.usages[0].also.push('loin');
  pastille().click();
  await attendre();
  assert.deepEqual(p.demandes('cloud/models'), [{ model: 'loin', added: true }]);
  p.ui.pageShown('qui');
  const bouton = p.$('who-page-body').querySelector('[data-usage="image"]').querySelector('button');
  bouton.click();
  assert.equal(p.texte(bouton.menuOuvert.querySelectorAll('button')[2]), 'Loin 1dès 0,04 $');
  pastille().click();
  const corps = p.$('model-page-body');
  assert.deepEqual([p.pages.at(-1), p.$('model-page-title').textContent, p.texte(p.$('model-page-back')), p.$('model-page-badge').hidden], ['modele', 'Loin 1', 'Modèles en ligne', false]);
  assert.deepEqual(corps.querySelectorAll('h3').map(p.texte), ['Axolithe', 'Son compte et son prix', 'À savoir']);
  assert.deepEqual(corps.querySelectorAll('li').map(p.texte), ['Un.', 'Deux.', 'Trois.', 'Et 1 de plus']);
  const seconde = corps.querySelectorAll('.mx-radio')[1];
  seconde.checked = true;
  seconde.onchange();
  await attendre();
  assert.deepEqual(p.demandes('cloud/via'), [{ model: 'loin', account: 'runware' }]);
  leBouton(p.$('model-page-body'), 'Retirer de vos modèles').click();
  await attendre();
  assert.deepEqual([p.demandes('cloud/models').at(-1), p.pages.at(-1)], [{ model: 'loin', added: false }, 'ajouter']);
});
