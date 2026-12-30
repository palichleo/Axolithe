/**
 * Paramètres › Lab, dans chacun de ses états (maquette du 29/12, notes/deuxieme-front/maquettes/lab-espace/vues). Le serveur d'essai n'a pas
 * de modèle : ses réponses sont celles du faux serveur des essais (tests/fixtures/lab-serveur.mjs), qui suit routes/lab.rs et lab_chat.rs.
 *   node scripts/cote-a-cote.mjs lab --taille 1280x720 --sans-maquette [--sans-carte]
 */
import { CHAT, GO, K, REPOS, chat, etude, parties, video } from '../../tests/fixtures/lab-serveur.mjs';

const RIEN = { state: 'idle', path: null, parts: [] };

/** Les Paramètres sur le Lab, le serveur répondant ainsi ; la visite n'y est que si on la demande. */
async function ouvrir(a, modele, { travail = REPOS, analyse = RIEN, fichiers = [modele.file, video().file], visite = false } = {}) {
  // (Le premier motif qui convient répond : le plus long d'abord.)
  await a.remplacer('/api/lab/preview', modele);
  await a.remplacer('/api/lab/analysis', analyse);
  await a.remplacer('/api/generation/conversion', travail);
  await a.remplacer('/api/preferences', { preferences: {} });
  await a.remplacer('/api/lab', { card: 24 * GO, files: fichiers });
  await a.clic('#settings-open');
  await presser(a, '#settings-tab-lab');
  await a.pause(400);
  if (!visite) await passerLaVisite(a);
}
/** Presse ce que le geste d'avant fait venir, une fois à l'écran : une machine chargée le montre plus tard. */
async function presser(a, selecteur) {
  await a.attendre(`[...document.querySelectorAll('${selecteur}')].some(un => un.checkVisibility())`, 3000);
  await a.clic(selecteur);
}
const passerLaVisite = a => a.js(`[...document.querySelectorAll('.lab-conte.vue .bouton')].find(un => un.checkVisibility())?.click()`);
/** Le premier de la liste, choisi à la souris. */
async function prendre(a, modele, options = {}) {
  await ouvrir(a, modele, options);
  await a.clic('.lab-depot .bouton');
  await presser(a, '.lab .menu-lignes button');
  await a.attendre(`document.querySelector('.lab').dataset.phase !== 'vide'`, 3000);
  await a.pause(300);
  if (!options.visite) await passerLaVisite(a);
}
/** Une glissière, menée à cette valeur : 0, la taille ; 1, le contexte. */
const regler = (a, rang, valeur) =>
  a.js(`(() => { const saisie = document.querySelectorAll('.lab-rail input')[${rang}]; saisie.value = ${valeur}; saisie.dispatchEvent(new Event('input', { bubbles: true })); })()`);
const aTaille = (go, quoi, options) => async a => {
  await prendre(a, chat(quoi), options);
  await regler(a, 0, go);
};
const FAITE = chat({ faites: ['12/128'] }),
  VERSION = FAITE.grid.find(bloc => bloc.context === 128 * K).sizes.find(une => une.made).made,
  refuse = { file: { ...chat().file, why: { title: 'Essai 16B est déjà en 4\u00a0bits', said: 'Il n’y a rien à convertir. Il faut l’original, en 16 bits.' }, method: null }, forecast: null, layers: null };

/** Écrite, la version apprend : une courbe qui monte vite, puis de moins en moins. */
const gagne = pas => 0.019 * Math.log(1 + pas),
  apprend = (pas, plus = {}) => a =>
    ouvrir(a, chat(), {
      travail: {
        ...REPOS,
        ...{ state: 'running', path: CHAT, go: 12, context: 128 * K, written: 9 * GO, total: 9 * GO, parts: parties(224) },
        learning: {
          ...{ step: pas, most: 528, pace: pas ? 2.1 : 0, ends: 176 },
          gains: Array.from({ length: Math.floor(pas / 10) + 1 }, (_, i) => [10 * i, gagne(10 * i)]),
          coming: pas < 40 ? [] : Array.from({ length: 12 }, (_, i) => pas + ((528 - pas) * (i + 1)) / 12).map(un => [Math.round(un), gagne(un)]),
          ...plus,
        },
      },
    });

const scenes = {
  'lab-1-vide': a => ouvrir(a, chat()),
  'lab-1-refuse': async a => {
    await ouvrir(a, refuse, { fichiers: [chat().file] });
    await a.clic('.lab-depot .bouton');
    await a.clic('.lab .menu-lignes button');
  },
  'lab-1-plusieurs': async a => {
    await ouvrir(a, { choices: [chat().file, { ...chat().file, path: 'D:\\LLMs\\Autre.gguf', name: 'Autre 9B', bytes: 18 * GO }] }, { fichiers: [chat().file] });
    await a.clic('.lab-depot .bouton');
    await a.clic('.lab .menu-lignes button');
  },
  'lab-2-pret': aTaille(12),
  'lab-2-liste': async a => {
    await aTaille(12)(a);
    await a.clic('.lab-nom');
  },
  'lab-2-courbe': async a => {
    await aTaille(12)(a);
    await a.survol('.lab-rail input');
  },
  'lab-2-partie': async a => {
    await aTaille(12)(a);
    await a.js(`document.querySelector('.lab-scene canvas')?.focus()`);
    await a.touche('Tab');
    await a.js(`document.querySelector('.lab-scene canvas')?.focus()`);
    await a.touche('Enter');
  },
  'lab-2-deux-cartes': aTaille(36, { ensemble: 36, devineur: 'mtp' }),
  'lab-2-deux-cartes-proches': aTaille(8, { carte: 8, ensemble: 14, garde: 23 * GO }),
  'lab-2-place-gardee': async a => {
    await aTaille(12, { garde: 23 * GO })(a);
    await a.clic('.lab-nom');
  },
  'lab-2-devineur': aTaille(12, { devineur: 'dflash' }),
  'lab-2-sans-devineur': aTaille(12, { devineur: 'mtp', devine: false }),
  'lab-2-referme': async a => {
    await aTaille(12)(a);
    await a.clic('.lab-panneau.vue .lab-fermer');
  },
  'lab-3-trop-petit': aTaille(7),
  'lab-3-tient-en-entier': aTaille(48),
  'lab-3-disque-plein': aTaille(12, { taille: { short: 5.6 * GO } }),
  'lab-3-jamais-mesure': aTaille(12, { mesure: false, analysis: null }),
  'lab-4-textes': a => ouvrir(a, chat({ analysis: 'running', mesure: false }), { analyse: etude({ step: 'texts', n: 41, of: 98, done: 0.2 }) }),
  'lab-4-parties': a => ouvrir(a, chat({ analysis: 'running', mesure: false }), { analyse: etude({ parts: parties(128), done: 0.62 }) }),
  'lab-4-attend': a => ouvrir(a, chat({ analysis: 'running', mesure: false }), { analyse: etude({ state: 'waiting', step: null, done: 0, why: 'La carte est prise : l’analyse commencera ensuite.' }) }),
  'lab-4-visite': a => ouvrir(a, chat({ analysis: 'running', mesure: false }), { analyse: etude({ parts: parties(40), done: 0.4 }), visite: true }),
  'lab-5-reduction': a => ouvrir(a, chat(), { travail: { ...REPOS, state: 'running', path: CHAT, go: 12, context: 128 * K, written: 4 * GO, total: 9 * GO, parts: parties(98) } }),
  'lab-5-lecon-commence': apprend(0),
  'lab-5-lecon': apprend(130),
  'lab-5-lecon-plus-loin': apprend(130, { until: 400 }),
  'lab-6-pret-a-l-emploi': aTaille(12, { faites: ['12/128'] }),
  'lab-6-sans-lecon': aTaille(12, { faites: ['12/128'], taille: { teachable: true, unlearnt: 'Elle n’a pas appris de l’original : la mémoire a manqué.' } }),
  'lab-6-apprendre-encore': aTaille(12, { faites: ['12/128'], taille: { teachable: true, learnt: 0.07 } }),
  'lab-6-utilise': async a => {
    await prendre(a, FAITE, { fichiers: [FAITE.file, { ...FAITE.file, path: VERSION, method: null, used: true }] });
    await regler(a, 0, 12);
  },
  'lab-7-video': async a => {
    await prendre(a, video());
    await regler(a, 0, 12);
  },
};
for (const scene of Object.values(scenes)) scene.seule = true;
export default scenes;
