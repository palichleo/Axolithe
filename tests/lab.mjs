/**
 * Paramètres › Lab (public/parametres/lab.mjs) : ce que la page dit dans chaque état, d'après de vraies formes de réponses du serveur
 * (routes/lab.rs), et ce que chaque geste lui demande. Rien n'est converti ici.
 */
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import { GO, REPOS, lu, monter as laPage } from './fixtures/lab.mjs';
import { attendre } from './fixtures/page.mjs';

const ORIGINAL = 'F:\\Modeles\\ltx-2.5-bf16.safetensors',
  FAITE = 'F:\\Modeles\\ltx-2.5-bf16-int8.safetensors';

const place = (go, plus = {}) => ({ fits: go >= 8, ram: go < 28 && go >= 8 ? (28 - go) * GO : 0, already: go >= 46, layers: go < 8 ? null : go < 28 ? 2 : 4, quality: go < 8 ? 0 : 3, made: null, ...plus });
/** Ce que `POST /api/lab/preview` répond : une vidéo de 39,1 Go, qui en fera 20, sur une carte de 12. */
const prevue = ({ carte = 12, tout = {}, forecast = {}, file = {} } = {}) => ({
  file: { path: ORIGINAL, file: 'ltx-2.5-bf16.safetensors', name: 'LTX 2.5', version: 'BF16', kind: 'video', bytes: 39.1 * GO, size: 39.1 * GO, precision: '16\u00a0bits', method: 'int8', runs: true, why: null, used: false, ...file },
  layers: {
    count: 4,
    parts: [{ name: 'attn.q', bits: 8 }, { name: 'ff', bits: 8 }],
    cells: [[10, 20], [10, 20], [10, 20], [0, 20]],
    bits: [8, 8, 8, 8],
    written: [5 * GO, 10 * GO, 15 * GO, 19 * GO],
    order: [0, 2, 1, 3],
    rest: { bytes: GO, converted: GO },
  },
  forecast: {
    method: 'int8',
    bytes: 20 * GO,
    card: carte && carte * GO,
    advised: null,
    seconds: null,
    disk: { needed: 22 * GO, free: 100 * GO, enough: true },
    ...(carte ? place(carte, tout) : {}),
    sizes: Array.from({ length: 43 }, (_, i) => ({ go: i + 6, ...place(i + 6, tout) })),
    ...forecast,
  },
});
const monter = (t, { reponse = prevue(), ...plus } = {}) => laPage(t, { reponse, original: ORIGINAL, ...plus });

test('la page existe entre « Création » et « Cloud », avec sa fiole, et se trouve en cherchant', async () => {
  const html = await readFile(new URL('../public/index.html', import.meta.url), 'utf8'),
    onglets = [...html.matchAll(/data-settings-tab="(\w+)"/g)].map(([, nom]) => nom);
  assert.deepEqual(onglets, ['ai', 'workflows', 'lab', 'cloud', 'interface', 'application']);
  assert.match(html, /<symbol id="k-lab"/);
  assert.match(html, /data-settings-name="Convertir un modèle"[^>]*data-settings-keywords="[^"]*bf16/);
});

test('sans modèle : une zone de dépôt ; un fichier refusé dit pourquoi, et quoi faire', async t => {
  const f = monter(t);
  await f.lab.montrer();
  assert.equal(lu(f.un('.lab-depot-titre')), 'Déposez un modèle');
  assert.ok(f.page.querySelectorAll('.settings-block').every(un => un.hidden));
  f.reponse = { file: { path: 'F:\\a.gguf', why: { title: 'Axolithe ne convertit pas encore les modèles de chat', said: 'Déposez un modèle d’image ou de vidéo.' } }, forecast: null, layers: null };
  await f.lab.prendre('F:\\a.gguf');
  assert.deepEqual([lu(f.un('.lab-depot-titre')), lu(f.un('.lab-depot-dit')), f.un('.lab-depot').dataset.phase], ['Axolithe ne convertit pas encore les modèles de chat', 'Déposez un modèle d’image ou de vidéo.', 'refus']);
});

test('pour sa carte : la phrase, l’original en face, la mémoire vive, et rien d’inventé', async t => {
  const f = monter(t);
  await f.lab.montrer();
  await f.lab.prendre(ORIGINAL);
  assert.ok(f.un('.lab-depot').hidden);
  assert.deepEqual([lu(f.un('.lab-titre')), lu(f.un('.lab-dit'))], ['LTX 2.5', 'Vidéo · 39,1 Go · 16 bits']);
  assert.deepEqual(f.resultat(), { titre: 'Il tournera sur votre carte, avec l’aide de la mémoire vive', dit: '20 Go au lieu de 39,1Comme l’originalestimation', gestes: ['Convertir'] });
  // Aucune durée avant une première conversion réussie.
  assert.equal(lu(f.un('.lab-temps')), '');
  assert.match(lu(f.un('.lab-vive')), /en mémoire vive 16 Go/);
  assert.equal(lu(f.un('.lab-nombre')), '12 GoTaille');
  // Les deux couches gardées sont réparties, les autres attendent.
  const barres = f.page.querySelectorAll('.lab-couche');
  assert.deepEqual(barres.map(un => un.dataset.tip.replaceAll('\u00a0', ' ')), [
    'Couche 1 : 2 parties en 8 bits.',
    'Couche 2 : 2 parties en 8 bits, en mémoire vive.',
    'Couche 3 : 2 parties en 8 bits.',
    'Couche 4 : 1 partie en 8 bits, en mémoire vive.',
  ]);
  assert.match(barres[0].children[0].style.cssText, /height:64px;opacity:0\.69/);
});

test('une autre taille ne redemande rien au serveur ; « Automatique » revient à la carte', async t => {
  const f = monter(t);
  await f.lab.prendre(ORIGINAL);
  const avant = f.appels.length,
    marque = go => f.page.querySelectorAll('.lab-marque').find(un => lu(un) === String(go));
  marque(32).click();
  assert.equal(f.resultat().titre, 'Il tiendra sur une carte de 32 Go');
  assert.ok(f.un('.lab-vive').hidden);
  marque(48).click();
  assert.deepEqual(f.resultat(), { titre: 'Il tient déjà sur une carte de 48 Go', dit: '20 Go au lieu de 39,1Comme l’originalestimation', gestes: ['Convertir'] });
  // Il tient déjà, ou c'est trop petit : « Convertir » reste permis, sans raison à dire.
  assert.ok(!f.bouton('Convertir').dataset.tip);
  const saisie = f.un('input');
  saisie.value = '6';
  saisie.oninput();
  assert.deepEqual(f.resultat(), { titre: '6 Go, c’est trop petit pour ce modèle', dit: 'Même au plus petit, il ferait 20 Go', gestes: ['Prendre 8 Go', 'Convertir'] });
  assert.ok(!f.bouton('Convertir').dataset.tip);
  f.bouton('Prendre 8 Go').click();
  assert.equal(f.resultat().titre, 'Il tournera sur une carte de 8 Go, avec l’aide de la mémoire vive');
  const automatique = f.un('.lab-auto');
  assert.equal(automatique.getAttribute('aria-pressed'), 'false');
  automatique.click();
  assert.deepEqual([automatique.getAttribute('aria-pressed'), lu(f.un('.lab-nombre'))], ['true', '12 GoTaille']);
  assert.equal(f.appels.length, avant, 'tout était déjà dit');
});

test('la liste des tailles dit leur qualité en deux mots', async t => {
  const f = monter(t);
  await f.lab.prendre(ORIGINAL);
  f.un('.lab-nombre').click();
  const lignes = document.body.querySelectorAll('[role="menuitemradio"]');
  assert.deepEqual(lignes.map(lu), ['8 Gocomme l’original', '12 Gocomme l’original', '16 Gocomme l’original', '24 Gocomme l’original', '32 Gocomme l’original', '48 Gocomme l’original']);
  lignes[3].click();
  assert.equal(lu(f.un('.lab-nombre')), '24 GoTaille');
});

test('ce qu’Axolithe ne sait pas n’est pas dit : une famille muette, une carte inconnue', async t => {
  const f = monter(t, { reponse: prevue({ tout: { fits: null, ram: 0, layers: null, already: false, quality: 3 } }) });
  await f.lab.prendre(ORIGINAL);
  assert.deepEqual([f.resultat().titre, f.resultat().gestes], ['Il pèsera 20 Go', ['Convertir']]);
  assert.equal(f.bouton('Convertir').getAttribute('aria-disabled'), null);
  assert.ok(f.un('.lab-vive').hidden);
  // Pas de carte connue : « Automatique » est grisé avec sa raison, la taille se choisit.
  f.reponse = prevue({ carte: 0 });
  await f.lab.prendre(ORIGINAL);
  assert.equal(f.un('.lab-auto').getAttribute('aria-disabled'), 'true');
  assert.match(f.un('.lab-auto').dataset.tip, /pas trouvé la mémoire/);
  assert.equal(f.resultat().titre, 'Il tournera sur une carte de 12 Go, avec l’aide de la mémoire vive');
});

test('un modèle qu’Axolithe ne sait pas faire tourner : son poids et ses couches, jamais « il tiendra » ni « L’utiliser »', async t => {
  const muet = { fits: null, ram: 0, layers: null, already: false, quality: 3 },
    neuf = { name: 'tout-neuf-14b', kind: null, runs: false };
  const f = monter(t, { reponse: prevue({ tout: muet, file: neuf }) });
  await f.lab.prendre(ORIGINAL);
  assert.equal(lu(f.un('.lab-dit')), 'Nouveau pour Axolithe · 39,1 Go · 16 bits');
  assert.deepEqual(f.resultat(), { titre: 'Il pèsera 20 Go', dit: 'au lieu de 39,1 GoComme l’originalestimation', gestes: ['Convertir'] });
  assert.equal(f.page.querySelectorAll('.lab-couche').length, 4);
  // Quand le serveur sait pourquoi (la moitié d'une paire), c'est lui qui le dit.
  const bulle = () => f.page.querySelectorAll('.lab-dit span').find(un => lu(un) === 'estimation').dataset.tip;
  assert.match(bulle(), /ne sait pas encore faire tourner/);
  f.reponse = prevue({ tout: muet, file: { runs: false, missing: 'Il lui manque son second fichier.' } });
  await f.lab.prendre(ORIGINAL);
  assert.equal(bulle(), 'D’après ses poids. Il lui manque son second fichier.');
  f.reponse = prevue({ tout: { ...muet, made: FAITE }, file: neuf });
  await f.lab.prendre(ORIGINAL);
  assert.deepEqual([f.resultat().titre, f.resultat().gestes], ['tout-neuf-14b est prêt', ['Ouvrir le dossier']]);
});

test('pas assez de place : combien il manque, avant de lancer', async t => {
  const f = monter(t, { reponse: prevue({ forecast: { disk: { needed: 22 * GO, free: 16.4 * GO, enough: false } } }) });
  await f.lab.prendre(ORIGINAL);
  assert.equal(f.resultat().titre, 'Il manque 5,6 Go sur le disque F:');
  assert.equal(f.bouton('Convertir').dataset.tip, 'Pas assez de place sur le disque.');
});

test('la conversion : lancée au clic, suivie par le fil, arrêtée ; la page se fige sans bouger', async t => {
  const f = monter(t, { reponse: prevue({ forecast: { seconds: 350 } }) });
  await f.lab.prendre(ORIGINAL);
  assert.equal(lu(f.un('.lab-temps')), '6 min');
  f.bouton('Convertir').click();
  await attendre();
  assert.deepEqual(f.demandes('lab/convert'), [{ path: ORIGINAL }]);
  assert.deepEqual(f.resultat(), { titre: 'Conversion en cours', dit: 'Couche 1 sur 4. Vous pouvez quitter la page.', gestes: ['Arrêter'] });
  await f.lab.suivre({ state: 'running', path: ORIGINAL, written: 10 * GO, total: 20 * GO, remaining: 190, error: '' });
  assert.deepEqual([f.resultat().titre, f.resultat().dit, lu(f.un('.lab-temps')), lu(f.avance)], ['Conversion en cours, encore 4 min', 'Couche 3 sur 4. Vous pouvez quitter la page.', '50 %', '50 %']);
  // Les couches écrites sont descendues, les autres sont encore entières.
  assert.deepEqual(f.page.querySelectorAll('.lab-couche').map(un => un.children[0].style.cssText.match(/height:(\d+)/)[1]), ['64', '64', '128', '128']);
  assert.equal(f.bouton('Changer').dataset.tip, 'La conversion est en cours.');
  assert.ok(f.un('input').disabled);
  f.bouton('Arrêter').click();
  await attendre();
  assert.equal(f.demandes('generation/conversion/cancel').length, 1);
});

test('finie : son vrai poids, « L’utiliser », le dossier, puis l’original que l’on supprime en deux clics', async t => {
  const f = monter(t);
  await f.lab.prendre(ORIGINAL);
  await f.lab.suivre({ ...REPOS, state: 'running', path: ORIGINAL, total: 20 * GO });
  f.reponse = prevue({ tout: { made: FAITE } });
  f.fichiers = [f.reponse.file, { path: FAITE, file: 'ltx-2.5-bf16-int8.safetensors', name: 'LTX 2.5', method: null, bytes: 19.8 * GO, used: false }];
  await f.lab.suivre({ ...REPOS, state: 'done', path: ORIGINAL, written: 20 * GO, total: 20 * GO });
  assert.deepEqual(f.resultat(), { titre: 'LTX 2.5 pour 12 Go est prêt', dit: '19,8 Go au lieu de 39,1Comme l’originalestimation', gestes: ['Ouvrir le dossier', 'L’utiliser'] });
  assert.equal(f.changes, 1);
  f.bouton('Supprimer l’original et libérer 39,1 Go').click();
  assert.equal(f.demandes('lab/original').length, 0, 'rien avant le oui');
  f.bouton('Supprimer 39,1 Go').click();
  await attendre();
  assert.deepEqual(f.demandes('lab/original'), [{ path: ORIGINAL }]);
  assert.match(lu(f.un('.lab-modele')), /Original supprimé, 39,1 Go libérés/);
  // L'original parti, la version faite se prend encore, par son propre chemin.
  f.bouton('L’utiliser').click();
  await attendre();
  assert.deepEqual(f.demandes('lab/use'), [{ path: FAITE }]);
});

test('l’original qui sert encore ne se supprime pas ; un échec se lit à la place du résultat', async t => {
  const f = monter(t, { reponse: prevue({ tout: { made: FAITE }, file: { used: true } }) });
  await f.lab.prendre(ORIGINAL);
  const supprimer = f.bouton('Supprimer l’original et libérer 39,1 Go');
  assert.match(supprimer.dataset.tip, /s’en sert encore/);
  supprimer.click();
  assert.equal(f.bouton('Annuler'), undefined);
  f.refus['lab/use'] = 'Une création est en cours.';
  f.bouton('L’utiliser').click();
  await attendre();
  assert.equal(f.resultat().dit, 'Une création est en cours.');
  // Une conversion ratée dit pourquoi, et peut recommencer.
  f.reponse = prevue();
  await f.lab.prendre(ORIGINAL);
  await f.lab.suivre({ ...REPOS, state: 'running', path: ORIGINAL });
  await f.lab.suivre({ ...REPOS, state: 'error', path: ORIGINAL, error: 'Le disque est plein.' });
  assert.deepEqual([f.resultat().dit, f.resultat().gestes], ['Le disque est plein.', ['Convertir']]);
});

test('déposer : un fichier de ses dossiers se reconnaît, un autre se choisit par le système, le reste est refusé', async t => {
  const f = monter(t);
  await f.lab.montrer();
  const deposer = fichier => f.un('.lab-depot').dire('drop', { dataTransfer: { files: [fichier] } });
  deposer({ name: 'photo.png', size: 3 });
  assert.equal(lu(f.un('.lab-depot-titre')), 'photo.png n’est pas un modèle');
  assert.equal(f.choix, 0);
  deposer({ name: 'ltx-2.5-bf16.safetensors', size: 12 });
  await attendre();
  assert.deepEqual([f.choix, f.demandes('lab/preview').length], [1, 1], 'même nom, autre poids : ce n’est pas lui');
  f.un('.lab-modele').dire('drop', { dataTransfer: { files: [{ name: 'ltx-2.5-bf16.safetensors', size: 39.1 * GO }] } });
  await attendre();
  assert.deepEqual([f.choix, f.demandes('lab/preview').at(-1)], [1, { path: ORIGINAL }]);
});

test('déposer un dossier entier : celui de ses dossiers se reconnaît, un autre se choisit par le système', async t => {
  const f = monter(t);
  f.fichiers.push({ ...f.fichiers[0], name: 'Grand-4B', file: 'model-00001-of-00033.safetensors', path: 'D:\\LLMs\\Grand-4B\\model-00001-of-00033.safetensors', pieces: 33 });
  await f.lab.montrer();
  const deposer = nom =>
    f.un('.lab-depot').dire('drop', { dataTransfer: { files: [{ name: nom, size: 0 }], items: [{ webkitGetAsEntry: () => ({ isDirectory: true }) }] } });
  deposer('Un-Autre');
  await attendre();
  assert.equal(f.choix, 1);
  deposer('Grand-4B');
  await attendre();
  assert.deepEqual([f.choix, f.demandes('lab/preview').at(-1).path], [1, f.fichiers.at(-1).path]);
});

test('la page ouverte pendant une conversion montre son modèle, où elle en est', async t => {
  const f = monter(t);
  f.travail = { state: 'running', path: ORIGINAL, written: 4 * GO, total: 20 * GO, error: '' };
  await f.lab.montrer();
  assert.deepEqual([f.resultat().titre, lu(f.avance)], ['Conversion en cours', '20 %']);
});
