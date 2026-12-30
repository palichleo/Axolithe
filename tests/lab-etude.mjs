/**
 * Paramètres › Lab : l'étude d'un modèle de chat (public/lab/serveur.mjs, eclairage.mjs) et la visite (visite.mjs). L'étude commence au choix
 * du modèle, se suit sur le fil, s'arrête, reprend, et laisse la place au résultat. Les formes sont celles de routes/lab_etude/vue.rs.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { Etat } from '../public/lab/etat.mjs';
import { eclairer, rangs } from '../public/lab/eclairage.mjs';
import { lire } from '../public/lab/modele/modele.mjs';
import { avecUnChat, lu, monter } from './fixtures/lab.mjs';
import { CHAT, GO, K, chat, etude, parties, video } from './fixtures/lab-serveur.mjs';
import { attendre } from './fixtures/page.mjs';

const AUTRE = 'D:\\LLMs\\Autre-9B.gguf',
  aEtudier = () => chat({ analysis: 'none', mesure: false }),
  /** Ce qui se lit pendant l'étude : la phrase, la part faite, ce que dit la colonne. */
  dites = f => [f.dit(), lu(f.un('.lab-temps')), lu(f.avance)];

test('choisir un modèle jamais étudié commence son étude ; elle se dit, étape par étape', async t => {
  const f = await avecUnChat(t, aEtudier());
  assert.deepEqual(f.demandes('lab/analysis').filter(Boolean), [{ path: CHAT }]);
  assert.equal(f.page.dataset.phase, 'analyse');
  await attendre(5);
  assert.deepEqual([dites(f), f.gestes(), f.passage().allume, f.panneau()], [['Je regarde ses poids', '0 %', '0 %'], ['Arrêter'], false, null]);
  // Il s'écrit d'abord ce qui sera lu : l'original en un seul fichier, ou sa version légère.
  for (const step of ['whole', 'light']) {
    await f.lab.suivreLEtude(etude({ step, done: 0.02 }));
    assert.equal(f.dit(), 'Je prépare la lecture');
    await f.lab.suivreLEtude(etude({ step: null, done: 0 }));
    assert.equal(f.dit(), 'Je regarde ses poids');
  }
  await f.lab.suivreLEtude(etude({ step: 'texts', n: 40, of: 98, done: 0.057 }));
  assert.deepEqual(dites(f), ['Il lit nos textes', '5 %', '5 %']);
  await f.lab.suivreLEtude(etude({ done: 0.57, parts: parties(3) }));
  assert.deepEqual(dites(f), ['J’essaie chaque partie', '57 %', '57 %']);
  await f.lab.suivreLEtude(etude({ step: 'sizes', done: 0.9 }));
  assert.deepEqual(dites(f), ['Je compare des versions entières', '90 %', '90 %']);
  await f.lab.suivreLEtude(etude({ state: 'waiting', step: null, why: 'La carte est prise : l’analyse commencera ensuite.' }));
  assert.equal(f.dit(), 'La carte est prise : l’analyse commencera ensuite');
});

test('en mouvement, la ville se dresse d’abord : ses layers, sans pourcentage', async t => {
  const f = await avecUnChat(t, aEtudier(), { mouvement: true });
  assert.deepEqual([dites(f), f.gestes()], [['32 layers', '', ''], ['Arrêter']]);
});

test('finie, le modèle se relit et le résultat prend la place ; le reprendre ne recommence rien', async t => {
  const f = await avecUnChat(t, aEtudier());
  f.reponses['lab/preview'] = chat();
  await f.lab.suivreLEtude(etude({ state: 'done', step: null, done: 1 }));
  assert.deepEqual([f.page.dataset.phase, lu(f.avance)], ['pret', '']);
  assert.match(f.dit(), /tokens sûrs/);
  assert.ok(f.panneau(), 'le classement s’ouvre');
  await f.lab.prendre(CHAT);
  assert.equal(f.demandes('lab/analysis').filter(Boolean).length, 1);
});

test('arrêtée, le modèle s’en va ; le choisir de nouveau la reprend, une fois que le serveur a fini d’arrêter', async t => {
  const f = await avecUnChat(t, aEtudier(), {}, { 'lab/analysis/cancel': etude() });
  f.bouton('Arrêter').click();
  await attendre();
  assert.deepEqual([f.page.dataset.phase, f.depot()[0], lu(f.avance)], ['vide', 'Déposez un modèle', '']);
  // (Le serveur, lui, n'a pas encore fini de l'arrêter.)
  f.reponses['lab/preview'] = chat({ analysis: 'running', mesure: false });
  const repris = f.lab.prendre(CHAT);
  await attendre(5);
  assert.equal(f.page.dataset.phase, 'analyse', 'la ville revient sans attendre');
  assert.equal(f.demandes('lab/analysis').filter(Boolean).length, 1);
  await f.lab.suivreLEtude(etude({ state: 'cancelled' }));
  await repris;
  assert.equal(f.demandes('lab/analysis').filter(Boolean).length, 2);
  assert.equal(f.page.dataset.phase, 'analyse');
});

test('choisir un autre modèle arrête l’étude du premier, puis commence la sienne', async t => {
  const autre = aEtudier();
  autre.file = { ...autre.file, path: AUTRE, name: 'Autre 9B' };
  const f = await avecUnChat(t, aEtudier(), {}, { 'lab/analysis/cancel': etude() });
  f.reponses['lab/preview'] = autre;
  const pris = f.lab.prendre(AUTRE);
  await attendre(5);
  assert.deepEqual([lu(f.un('.lab-nom')), f.demandes('lab/analysis/cancel').length, f.demandes('lab/analysis').filter(Boolean).length], ['Autre 9B', 1, 1]);
  await f.lab.suivreLEtude(etude({ state: 'cancelled' }));
  await pris;
  assert.deepEqual(f.demandes('lab/analysis').filter(Boolean).at(-1), { path: AUTRE });
  assert.equal(f.page.dataset.phase, 'analyse', 'la fin du premier ne dit rien du second');
});

test('un autre modèle choisi pendant que le premier, fini, se relit : son étude à lui continue', async t => {
  const autre = aEtudier();
  autre.file = { ...autre.file, path: AUTRE, name: 'Autre 9B' };
  const f = await avecUnChat(t, aEtudier());
  let finir;
  f.lent = { lab: new Promise(suite => (finir = suite)) };
  const fini = f.lab.suivreLEtude(etude({ state: 'done', step: null, done: 1 }));
  f.reponses['lab/preview'] = autre;
  f.reponses['lab/analysis/cancel'] = etude({ state: 'done' });
  await f.lab.prendre(AUTRE);
  finir();
  await fini;
  assert.deepEqual([lu(f.un('.lab-nom')), f.page.dataset.phase], ['Autre 9B', 'analyse']);
});

test('ratée, ou refusée d’emblée : le modèle se réduit quand même, à l’estimation, et dit pourquoi', async t => {
  const f = await avecUnChat(t, aEtudier());
  await f.lab.suivreLEtude(etude({ state: 'error', step: null, error: 'La mémoire a manqué pour étudier ce modèle.' }));
  assert.deepEqual([f.page.dataset.phase, f.dit(), f.gestes()], ['pret', 'La mémoire a manqué pour étudier ce modèle.', ['Réduire']]);
  f.regler(0, 13);
  assert.equal(f.dit(), 'Estimation');
  const refuse = await monter(t, { 'lab/preview': aEtudier() });
  refuse.refus['lab/analysis'] = { message: 'Mettez à jour llama.cpp pour étudier ce modèle.' };
  await refuse.lab.prendre(CHAT);
  assert.deepEqual([refuse.page.dataset.phase, refuse.dit()], ['pret', 'Mettez à jour llama.cpp pour étudier ce modèle.']);
});

test('le fil ne dit que les parties neuves : la page garde les autres', async t => {
  const f = await avecUnChat(t, aEtudier());
  await attendre(5);
  const claires = () => f.lumieres().filter(lumiere => lumiere > 0.05).length;
  await f.lab.suivreLEtude(etude({ parts: parties(14) }));
  const avant = claires();
  await f.lab.suivreLEtude(etude({ parts: parties(28).slice(14) }));
  assert.ok(avant >= 14 - 2 && claires() >= avant + 12, `${avant} tours claires, puis ${claires()}`);
});

test('des parties perdues avec le fil se relisent, même si l’étude avance pendant ce temps', async t => {
  const f = await avecUnChat(t, aEtudier());
  await attendre(5);
  await f.lab.suivreLEtude(etude({ parts: parties(7) }));
  // Sept autres se sont perdues ; le serveur, lui, en sait quatorze, et une quinzième arrive avant sa réponse.
  let finir;
  f.lent = { lab: new Promise(suite => (finir = suite)) };
  f.reponses['lab/analysis'] = etude({ parts: parties(14) });
  const relue = f.lab.relire();
  await attendre();
  await f.lab.suivreLEtude(etude({ done: 0.7, parts: parties(15).slice(14) }));
  finir();
  await relue;
  assert.equal(f.lumieres().filter(lumiere => lumiere > 0.05).length, 15);
  assert.equal(lu(f.avance), '70 %');
});

test('ouverte pendant une étude, la page la montre où elle en est, sans rien redemander', async t => {
  const f = await monter(t, { 'lab/preview': aEtudier(), 'lab/analysis': etude({ done: 0.6, parts: parties(100) }) });
  assert.deepEqual([f.page.dataset.phase, ...dites(f)], ['analyse', 'J’essaie chaque partie', '60 %', '60 %']);
  assert.equal(f.demandes('lab/analysis').filter(Boolean).length, 0);
});

// ------------------------------------------------------------------------------------------------ ce que montre chaque tour
/** Un état prêt à éclairer : ce modèle, et ce que l'on change. */
const pour = (lu_, plus) => {
  const etat = new Etat(),
    modele = lire(lu_, 24 * GO);
  return Object.assign(etat, { modele, ...modele.depart }, plus);
};

test('le rang de chaque valeur parmi toutes, le même à égalité', () => {
  assert.deepEqual(rangs([3, 1, 1, 9]), [2 / 3, 0, 0, 1]);
  assert.deepEqual(rangs([5]), [1]);
});

test('pendant l’étude : seize étages partout, les parties essayées s’allument, la dernière sous son rayon', () => {
  const vues = parties(20),
    etat = pour(aEtudier(), { etude: etude({ parts: vues }) }),
    { tours, essayee } = eclairer(etat);
  assert.ok(tours.every(tour => tour.bits === 16));
  assert.equal(essayee, 19);
  assert.equal(tours[19].lumiere, 1);
  const forte = vues.slice(0, 19).findIndex(une => une.changed === 4.5),
    faible = vues.slice(0, 19).findIndex(une => une.changed === 0.5);
  assert.ok(tours[forte].lumiere > 0.9 && tours[faible].lumiere < 0.1);
  assert.equal(tours[50].lumiere, 0.03, 'pas encore essayée');
  etat.etude = etude({ parts: [{ ...parties(51)[50], changed: null }, ...vues] });
  assert.equal(eclairer(etat).tours[50].lumiere, 0.03, 'lue seulement');
  // Relue ensuite pour ses types, une partie garde ce qu'on y a mesuré.
  etat.etude = etude({ step: 'weights', parts: [...vues, { ...vues[forte], changed: null }, parties(30)[29]] });
  assert.ok(eclairer(etat).tours[forte].lumiere > 0.9);
});

test('un texte lu traverse les layers ; la ville qui se dresse reste sombre', () => {
  const etat = pour(aEtudier(), { etude: etude({ step: 'texts' }) }),
    clair = couche => eclairer(etat, { texte: 10 }).tours[(couche - 1) * 7].lumiere;
  assert.ok(clair(10) > 0.7 && clair(20) === 0.05);
  assert.ok(eclairer(etat).tours.every(tour => tour.lumiere === 0.05));
  etat.arrive = true;
  assert.ok(eclairer(etat, { texte: 10 }).tours.every(tour => tour.lumiere === 0.05));
});

test('le résultat : ses bits, et la lumière de ce qui compte ; réduit, seulement ce qui est écrit', () => {
  const etat = pour(chat(), { taille: 12 }),
    { tours } = eclairer(etat),
    { parties: siennes } = etat.modele,
    plus = siennes.reduce((a, b) => (b.change > a.change ? b : a));
  assert.ok(tours.every(({ bits }) => bits >= 3 && bits <= 8));
  assert.equal(tours[siennes.indexOf(plus)].lumiere, 1);
  Object.assign(etat, { travail: { state: 'running', path: CHAT, parts: parties(10) } });
  const cours = eclairer(etat).tours;
  assert.ok(cours.slice(0, 10).every(({ bits }) => bits < 16) && cours.slice(10).every(({ bits, lumiere }) => bits === 16 && lumiere === 0.05));
});

test('pendant la leçon : le texte va, éclaire ; la correction revient, irise les tours et les fait sursauter, de moins en moins', () => {
  const etat = { phase: 'fini', modele: lire(chat({ couches: 12 })), place: null };
  etat.place = etat.modele.tailles(128 * K).find(une => une.go === 12);
  const { tours: calme } = eclairer(etat),
    { tours: va } = eclairer(etat, { lecon: { va: 6, vient: null, reste: 1 } }),
    { tours: vient } = eclairer(etat, { lecon: { va: null, vient: 6, reste: 1 } }),
    { tours: tard } = eclairer(etat, { lecon: { va: null, vient: 6, reste: 0.2 } }),
    ici = etat.modele.parties.findIndex(un => un.couche === 6),
    loin = etat.modele.parties.findIndex(un => un.couche === 12);
  assert.deepEqual([va[ici].lumiere, va[ici].teinte, va[ici].bits], [0.95, 0, calme[ici].bits]);
  assert.deepEqual([vient[ici].teinte, vient[loin].teinte, vient[loin].bits], [0.9, 0, calme[loin].bits]);
  assert.ok(vient[ici].bits > tard[ici].bits && tard[ici].bits > calme[ici].bits);
});

test('trop petit, tout pâlit ; d’une vidéo, ce qui attend en mémoire vive ; jamais mesuré, une lumière égale', () => {
  const petit = pour(chat({ mesure: false }), { taille: 6 }),
    grand = pour(chat({ mesure: false }), { taille: 24 });
  assert.equal(new Set(eclairer(grand).tours.map(tour => tour.lumiere)).size, 1);
  assert.ok(eclairer(petit).tours[0].lumiere < eclairer(grand).tours[0].lumiere / 2);
  const film = pour(video(), { taille: 12 }),
    forces = eclairer(film).tours.map(tour => tour.lumiere);
  assert.equal(new Set(forces).size, 2);
  // Ses couches s'écrivent dans l'ordre : la moitié du fichier, la moitié des couches.
  Object.assign(film, { travail: { state: 'running', path: film.chemin, written: 9.5 * GO } });
  const ecrites = eclairer(film).tours.filter(tour => tour.bits === 8).length;
  assert.equal(ecrites, film.modele.parties.length / 2);
});

// ------------------------------------------------------------------------------------------------ la visite
const phrase = f => (f.un('.lab-conte').classList.contains('vue') ? lu(f.un('.lab-conte p')) : '');

test('la visite : une seule fois, trois phrases pendant l’étude, une devant le résultat, et la taille est rendue', async t => {
  const f = await avecUnChat(t, aEtudier(), { vues: [] });
  await attendre(5);
  assert.equal(phrase(f), '', 'rien tant que l’étude n’a pas commencé');
  await f.lab.suivreLEtude(etude({ step: 'texts', n: 1, of: 98, done: 0.01 }));
  assert.match(phrase(f), /^Voici votre modèle\..* ses 32 layers/);
  assert.deepEqual([...f.vus], ['lab-analyse']);
  f.bouton('Suivant').click();
  assert.match(phrase(f), /^Chaque tour est une partie/);
  f.bouton('Suivant').click();
  assert.match(phrase(f), /^Axolithe essaie chaque partie/);
  assert.ok(f.bouton('Passer').hidden);
  f.bouton('J’ai compris').click();
  assert.equal(phrase(f), '');
  f.reponses['lab/preview'] = chat();
  await f.lab.suivreLEtude(etude({ state: 'done', step: null, done: 1 }));
  assert.match(phrase(f), /perdent leurs étages en premier/);
  assert.deepEqual([f.panneau(), f.bouton('?').getAttribute('aria-disabled')], [null, 'true'], 'le classement attend');
  f.bouton('J’ai compris').click();
  assert.deepEqual([phrase(f), lu(f.un('.lab-reglage').children.at(-1)), Boolean(f.panneau())], ['', '24 Go', true]);
  await f.lab.prendre(CHAT);
  assert.equal(phrase(f), '');
});

test('passée, l’autre moitié ne vient pas non plus ; Échap passe aussi', async t => {
  for (const passer of [f => f.bouton('Passer').click(), f => f.touche('Escape')]) {
    const f = await avecUnChat(t, aEtudier(), { vues: [] });
    await attendre(5);
    await f.lab.suivreLEtude(etude({ parts: parties(2) }));
    assert.ok(phrase(f));
    passer(f);
    assert.deepEqual([phrase(f), [...f.vus]], ['', ['lab-analyse', 'lab-resultat']]);
  }
});

test('en mouvement, le résultat descend jusqu’à la taille choisie ; interrompu, elle est rendue', async t => {
  const f = await avecUnChat(t, chat(), { vues: [], mouvement: true }),
    taille = () => Number.parseInt(lu(f.un('.lab-reglage').children.at(-1)));
  await attendre(200);
  assert.ok(taille() > 24, `${taille()} Go`);
  f.bouton('J’ai compris').click();
  assert.equal(taille(), 24);
  await attendre(150);
  assert.equal(taille(), 24);
});

test('changer de modèle pendant la visite l’arrête, sans toucher à la taille du nouveau', async t => {
  const f = await avecUnChat(t, chat({ carte: 16 }), { vues: [] });
  assert.ok(phrase(f));
  const autre = chat({ carte: 20 });
  f.reponses['lab/preview'] = { ...autre, file: { ...autre.file, path: AUTRE } };
  await f.lab.prendre(AUTRE);
  assert.deepEqual([phrase(f), lu(f.un('.lab-reglage').children.at(-1))], ['', '20 Go']);
});

test('sans carte graphique, devant un modèle jamais mesuré, ou qui tient en entier, pas de visite', async t => {
  const plat = await avecUnChat(t, chat(), { vues: [], sansCarte: true });
  assert.equal(phrase(plat), '');
  const nu = await avecUnChat(t, chat({ mesure: false, analysis: null }), { vues: [] });
  assert.equal(phrase(nu), '');
  const entier = await avecUnChat(t, chat({ carte: 48 }), { vues: [] });
  assert.equal(phrase(entier), '');
});
