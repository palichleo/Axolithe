/**
 * Les blocs dans la page (public/blocs/) : le « + » et sa carte, la demande au fil, les lignes des Paramètres, ce qui n'est pas là sans eux ; et
 * le Lab, qui prépare Python à sa première demande.
 */
import assert from 'node:assert/strict';
import { readFile, readdir } from 'node:fs/promises';
import test from 'node:test';
import { leBoutonDesBlocs } from '../public/blocs/plus.mjs';
import { demandeDUnBloc } from '../public/blocs/demande.mjs';
import { lignesDesBlocs } from '../public/blocs/reglages.mjs';
import { exemplesPour } from '../public/prompt-examples.mjs';
import { ABSENT, blocsDEssai, vueDesBlocs } from './fixtures/blocs.mjs';
import { monter } from './fixtures/lab.mjs';
import { CHAT, chat } from './fixtures/lab-serveur.mjs';
import { attendre, poserPage } from './fixtures/page.mjs';

const enCours = part => ({ ...ABSENT, bloc: { ...ABSENT.bloc, etat: 'en-cours', part } }),
  lu = element => element.textContent.replaceAll('\u00a0', ' '),
  boutons = element => element.querySelectorAll('button').filter(un => !un.hidden).map(lu);

function lePlus(quoi, appels = []) {
  const ancre = document.createElement('button');
  ancre.style.setProperty = () => {};
  document.body.append(ancre);
  const blocs = blocsDEssai(quoi, { appels });
  leBoutonDesBlocs(ancre, blocs);
  return { ancre, blocs, appels, panneau: () => document.querySelector('.blocs-panneau') };
}

test('qui a déjà le bloc ne voit ni « + », ni carte, ni rien de caché', t => {
  poserPage(t);
  const { ancre, blocs, appels } = lePlus({});
  assert.equal(ancre.hidden, true);
  assert.equal(document.querySelector('.bloc-carte'), null);
  const creation = document.createElement('div');
  creation.dataset.avec = 'creation';
  assert.equal(blocs.cache(creation), false);
  assert.deepEqual([blocs.apporte('creation'), blocs.absents(), appels], [true, [], []]);
});

test('le « + » montre ce qui manque et son poids, suit l’avancée sans rien déplacer, puis s’en va avec le dernier bloc', t => {
  poserPage(t);
  const { ancre, blocs, appels, panneau } = lePlus(ABSENT);
  assert.equal(ancre.hidden, false);
  ancre.click();
  const carte = panneau().querySelector('.bloc-carte'),
    dit = () => [lu(carte.querySelector('.bloc-titre')), lu(carte.querySelector('.bloc-taille')), lu(carte.querySelector('.bloc-phrase')), boutons(carte)];
  assert.deepEqual(dit(), ['Studio', '2,1 Go', 'Des images, des vidéos, du son et de la 3D.', ['Ajouter']]);
  carte.querySelectorAll('button')[0].click();
  assert.deepEqual(appels, [['blocs/ajouter', { id: 'studio' }]]);
  blocs.recevoir(vueDesBlocs(enCours(42)));
  assert.equal(panneau().querySelector('.bloc-carte'), carte, 'la même carte');
  assert.deepEqual([lu(carte.querySelector('.bloc-part')), boutons(carte), lu({ textContent: ancre.dataset.tip })], ['42 %', ['Arrêter'], 'Studio s’ajoute · 42 %']);
  // Raté : la raison à la place de la phrase, et de quoi recommencer.
  blocs.recevoir(vueDesBlocs({ ...ABSENT, bloc: { ...ABSENT.bloc, etat: 'rate', erreur: 'Le disque est plein.' } }));
  assert.deepEqual([lu(carte.querySelector('.bloc-phrase')), boutons(carte)], ['Le disque est plein.', ['Réessayer']]);
  // Tout est déjà là pour lui : aucun poids à annoncer.
  blocs.recevoir(vueDesBlocs({ bloc: { etat: 'absent', octets: 0, note: 'Sur cet ordinateur, il crée en ligne.' } }));
  assert.deepEqual([lu(carte.querySelector('.bloc-taille')), lu(carte.querySelector('.bloc-phrase'))], ['', 'Des images, des vidéos, du son et de la 3D. Sur cet ordinateur, il crée en ligne.']);
  blocs.recevoir(vueDesBlocs());
  assert.deepEqual([ancre.hidden, panneau().montre, document.querySelector('.bloc-carte')], [true, false, null]);
});

test('au fil, la carte propose le bloc, suit son arrivée, et « Pas maintenant » part au serveur', t => {
  poserPage(t);
  const appels = [],
    montrees = [],
    blocs = blocsDEssai(ABSENT, { appels });
  let refusee = 0;
  const { bloc, finir } = demandeDUnBloc('studio', blocs, { plusTard: () => refusee++, change: neuf => montrees.push(neuf) }),
    titre = un => lu(un.element.querySelector('.demande-titre'));
  assert.deepEqual([titre(bloc), boutons(bloc.element)], ['Ajouter le Studio · 2,1 Go', ['Ajouter', 'Pas maintenant']]);
  bloc.element.querySelectorAll('button')[1].click();
  assert.equal(refusee, 1);
  bloc.element.querySelectorAll('button')[0].click();
  assert.deepEqual(appels, [['blocs/ajouter', { id: 'studio' }]]);
  blocs.recevoir(vueDesBlocs(enCours(3)));
  blocs.recevoir(vueDesBlocs(enCours(7)));
  assert.equal(montrees.length, 1, 'une seule carte pour toute son arrivée');
  assert.deepEqual([titre(montrees[0]), boutons(montrees[0].element)], ['Ajouter le Studio · 7 %', ['Arrêter']]);
  // Il est là : le serveur retire la carte, elle ne change plus.
  blocs.recevoir(vueDesBlocs());
  finir();
  assert.equal(montrees.length, 1);
});

test('dans les Paramètres, retirer dit d’abord ce qui reste ; jamais pendant une création', t => {
  poserPage(t);
  const place = document.createElement('div'),
    appels = [],
    blocs = blocsDEssai({}, { appels, reponses: { 'blocs/retirer': vueDesBlocs({ bloc: { etat: 'absent' } }) } });
  let retenu = 'Attendez la fin de la création en cours.';
  document.body.append(place);
  const lignes = lignesDesBlocs(place, blocs, { retenu: () => retenu });
  place.querySelector('button').click();
  assert.deepEqual([place.querySelector('button').dataset.tip, appels, boutons(place)], [retenu, [], ['Retirer']]);
  retenu = '';
  lignes.dessiner();
  place.querySelector('button').click();
  assert.deepEqual([lu(place.querySelector('small')), boutons(place)], ['Vos créations, vos modèles et vos réglages restent.', ['Retirer', 'Garder']]);
  place.querySelectorAll('button')[1].click();
  assert.deepEqual([boutons(place), appels], [['Retirer'], []]);
  place.querySelector('button').click();
  place.querySelector('button').click();
  return attendre().then(() => {
    assert.deepEqual(appels, [['blocs/retirer', { id: 'studio' }]]);
    assert.deepEqual(boutons(place), ['Ajouter']);
  });
});

test('sans rien qui crée, l’accueil ne demande rien à créer, et ce qui en parle est marqué', async () => {
  const [sans, avec] = [ABSENT, {}].map(quoi => exemplesPour(blocsDEssai(quoi)));
  assert.equal(sans.length, avec.length);
  assert.ok(sans.every(un => !avec.includes(un) && !['image', 'video', 'sound', 'object', 'reel'].includes(un.kind)));
  const html = await readFile(new URL('../public/index.html', import.meta.url), 'utf8');
  for (const id of ['studio-open', 'settings-tab-workflows', 'settings-panel-workflows', 'settings-cloud-amount', 'agent-only-note'])
    assert.match(html, new RegExp(`<[^>]*id="${id}"[^>]*data-avec="creation"`), id);
  // Le « + » est à droite des lieux, à gauche de « Réduire ».
  const rang = id => html.indexOf(`id="${id}"`);
  assert.ok(rang('studio-open') < rang('blocs-open') && rang('blocs-open') < rang('window-minimize'));
});

test('aucun bloc n’est nommé là où ils se proposent : une fiche suffit pour le suivant', async () => {
  const fiches = new URL('../rust/crates/axolithe-core/blocs/', import.meta.url),
    noms = (await readdir(fiches)).map(fichier => fichier.replace('.json', '')),
    la = new URL('../public/blocs/', import.meta.url);
  for (const fichier of await readdir(la)) {
    if (!fichier.endsWith('.mjs') || fichier === 'page.mjs') continue;
    const code = (await readFile(new URL(fichier, la), 'utf8')).replace(/\/\*[\s\S]*?\*\/|\/\/.*/g, '');
    for (const nom of noms) assert.doesNotMatch(code, new RegExp(nom, 'i'), fichier);
  }
});

test('le Lab demande Python au premier travail, le prépare, puis reprend ; ou s’en passe', async t => {
  const f = await monter(t, { 'lab/preview': chat({ analysis: 'none', mesure: false }) }, { blocs: ABSENT });
  f.refus['lab/analysis'] = { code: 'lab-a-preparer', message: 'Le Lab télécharge d’abord Python.' };
  await f.lab.prendre(CHAT);
  assert.deepEqual(f.depot(), ['Préparer le Lab', '2,1 Go à télécharger, une seule fois, pour étudier et réduire vos modèles.']);
  f.bouton('Télécharger').click();
  await attendre();
  assert.deepEqual(f.appels.at(-1), ['blocs/pieces/preparer', { id: 'python' }]);
  f.blocs.recevoir(vueDesBlocs({ ...ABSENT, python: { ...ABSENT.python, part: 12 } }));
  assert.deepEqual([f.depot(), f.bouton('Arrêter') !== undefined], [['Le Lab se prépare', '12 %'], true]);
  delete f.refus['lab/analysis'];
  const avant = f.demandes('lab/analysis').length;
  f.blocs.recevoir(vueDesBlocs({ bloc: ABSENT.bloc }));
  await attendre();
  assert.deepEqual(f.demandes('lab/analysis').slice(avant), [{ path: CHAT }], 'le modèle choisi est repris');
});

test('sans Python, le Lab continue avec l’outil de llama.cpp', async t => {
  const f = await monter(t, { 'lab/preview': chat({ analysis: 'none', mesure: false }) }, { blocs: ABSENT });
  f.refus['lab/analysis'] = { code: 'lab-a-preparer', message: 'Le Lab télécharge d’abord Python.' };
  await f.lab.prendre(CHAT);
  delete f.refus['lab/analysis'];
  f.bouton('Continuer sans').click();
  await attendre();
  assert.deepEqual(f.demandes('lab/analysis').at(-1), { path: CHAT, without: true });
});
