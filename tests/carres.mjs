/**
 * L'attente d'une création : l'avancée adoucie, les aperçus fondus, la fin (vivant/carres.mjs), sa forme dans le moteur
 * des signes (vif.mjs) et la pièce que tout le monde emploie (avancee.mjs), sur une page dont l'essai avance l'heure.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { auRepos, avancer, creer, dire, tracer } from '../public/vivant/carres.mjs';
import { poserPage } from './fixtures/page.mjs';

/** Une toile qui note ce qu'on lui peint : `traits`, les noms des gestes dans l'ordre. */
function contexte(toile) {
  const traits = [];
  return new Proxy(
    { canvas: toile, traits },
    {
      get: (o, nom) => (nom in o ? o[nom] : (...args) => void traits.push([nom, ...args])),
      set: (o, nom, valeur) => (traits.push(['=' + String(nom), valeur]), true),
    },
  );
}
const petiteToile = () => {
  const toile = { width: 0, height: 0 };
  let c = null;
  toile.getContext = () => (c ??= contexte(toile));
  return toile;
};
const image = (nom, large = 168, haut = 95) => ({ nom, naturalWidth: large, naturalHeight: haut });
const images = c => c.traits.filter(([nom]) => nom === 'drawImage').map(([, dessinee]) => dessinee.nom ?? 'toile');
const effaces = c => c.traits.splice(0);

/** Des carrés et la toile où ils se peignent, 400 × 225 ; `vivre(s)` : des images pendant `s` secondes, à 30 par seconde. */
function carres(options = {}) {
  const un = creer({ toile: petiteToile, graine: 7, ...options }),
    c = contexte({ width: 400, height: 225 });
  return {
    un,
    c,
    vivre(secondes, calme = false) {
      for (let i = 0; i < Math.round(30 * secondes); i++) if (avancer(un, 1 / 30, calme)) (effaces(c), tracer(un, c, 400, 225, i / 30, calme));
    },
  };
}

test('l’avancée rejoint son but en 1 − e^(−t / 0,22 s), et recule de même quand un nouvel essai repart', () => {
  const { un, vivre } = carres();
  vivre(1);
  assert.equal(un.ici, null, 'sans avancée connue, elle se prépare');
  dire(un, 'avance', { fraction: 0.5 });
  avancer(un, 0.22, false);
  assert.ok(Math.abs(un.ici - 0.5 * (1 - Math.exp(-1))) < 1e-9, String(un.ici));
  vivre(3);
  assert.equal(un.ici, 0.5);
  dire(un, 'avance', { fraction: 0.1 });
  avancer(un, 0.22, false);
  assert.ok(un.ici < 0.5 && un.ici > 0.1);
  // Sans pourcentage (une création en ligne, un nouvel essai qui charge) : rien ne bouge.
  const avant = un.ici;
  vivre(3);
  dire(un, 'avance', { fraction: null });
  assert.ok(un.ici <= avant);
});

test('le premier aperçu vient d’un coup ; le suivant se fond dans lui en 0,35 s, à sa taille', () => {
  const { un, c, vivre } = carres();
  dire(un, 'avance', { fraction: 0.4 });
  dire(un, 'apercu', { image: image('un') });
  vivre(1);
  assert.deepEqual([images(c), un.apercu.t], [['un'], 1]);
  dire(un, 'apercu', { image: image('deux') });
  avancer(un, 0.175, false);
  assert.ok(Math.abs(un.apercu.t - 0.5) < 1e-9);
  effaces(c);
  tracer(un, c, 400, 225, 1, false);
  // Le mélange de l'ancien et du neuf, dans une petite toile de la taille du neuf.
  assert.deepEqual([images(c), un.mele.width, un.mele.height], [['toile'], 168, 95]);
  vivre(0.3);
  assert.deepEqual(images(c), ['deux']);
});

test('faite : l’avancée au bout en 0,2 s, la grille s’efface en 0,8 s sur l’image, `fini` dit une fois', () => {
  const { un, c, vivre } = carres();
  let finis = 0;
  dire(un, 'avance', { fraction: 0.5 });
  vivre(2);
  dire(un, 'finit', { image: image('finie', 800, 450), fini: () => finis++ });
  vivre(0.2);
  assert.ok(un.fin.amene > 0.99);
  vivre(0.7);
  assert.equal(finis, 0);
  vivre(0.2);
  assert.equal(finis, 1);
  // Il ne reste qu'elle : plus un carré.
  assert.deepEqual([images(c), c.traits.some(([nom]) => nom === 'fill')], [['finie'], false]);
  // Rien d'autre ne l'interrompt, et elle n'est plus redessinée.
  dire(un, 'avance', { fraction: 0.2 });
  assert.equal(un.but, 0.5);
  vivre(1);
  assert.deepEqual([finis, auRepos(un, false)], [1, true]);
});

test('sans image (un son, une création ratée) : tout s’efface sur place en 0,4 s ; avant d’avoir avancé, sans la grille', () => {
  for (const [quoi, avance, duree] of [
    ['finit', 0.6, 0.6],
    ['rate', 0.6, 0.4],
    ['rate', null, 0.4],
  ]) {
    const { un, c, vivre } = carres();
    let fini = false;
    if (avance) dire(un, 'avance', { fraction: avance });
    vivre(1);
    dire(un, quoi, { fini: () => (fini = true) });
    vivre(duree - 0.1);
    assert.equal(fini, false, `${quoi} ${avance}`);
    if (!avance) assert.ok(c.traits.some(([nom, valeur]) => nom === '=globalCompositeOperation' && valeur === 'destination-in'), 'la préparation pâlit');
    vivre(0.2);
    assert.equal(fini, true, `${quoi} ${avance}`);
    assert.deepEqual(images(c), []);
  }
});

test('« moins d’animations » : l’avancée saute, et rien n’est redessiné sans rien de neuf', () => {
  const { un, vivre } = carres();
  dire(un, 'avance', { fraction: 0.3 });
  assert.equal(avancer(un, 1 / 30, true), true);
  assert.deepEqual([un.ici, avancer(un, 1 / 30, true), auRepos(un, true)], [0.3, false, true]);
  dire(un, 'apercu', { image: image('un') });
  dire(un, 'apercu', { image: image('deux') });
  vivre(0.1, true);
  assert.equal(un.apercu.t, 1);
});

test('les petites places sont dites : moins de 150 de large, ou moins de 90 de haut', () => {
  const dites = [];
  const { un, c } = carres({ ajuster: petit => dites.push(petit) });
  for (const [large, haut] of [[400, 225], [400, 225], [106, 60], [420, 80], [560, 315]]) tracer(un, c, large, haut, 0, false);
  assert.deepEqual(dites, [false, true, false]);
});

/* ---------- la pièce, sur une page */

let calme = false;
const toiles = new Map(),
  demandes = [],
  minuteries = [];
let heure = 1000;
/** La page : celle des essais, plus ce qu'il faut pour dessiner. Le moteur des signes n'est fait qu'une fois par page. */
function page(t) {
  const avant = { setTimeout: globalThis.setTimeout, clearTimeout: globalThis.clearTimeout, Image: globalThis.Image };
  // (Rendues avant que la page d'essai ne finisse : elle attend une vraie minuterie.)
  t.after(() => Object.assign(globalThis, avant));
  const { $, corps } = poserPage(t);
  const element = Object.getPrototypeOf(corps);
  element.getContext = function () {
    return (this.contexte ??= contexte(this));
  };
  globalThis.matchMedia = () => ({ get matches() { return calme; }, addEventListener() {} });
  globalThis.IntersectionObserver = class {
    constructor(geste) { this.geste = geste; }
    observe(cible) { toiles.set(cible, this.geste); }
  };
  globalThis.requestAnimationFrame = geste => demandes.push(geste);
  globalThis.Image = class {
    naturalWidth = 168;
    naturalHeight = 95;
    set src(adresse) { this.nom = adresse; }
    decode() { return Promise.resolve(); }
  };
  globalThis.setTimeout = (geste, delai) => (minuteries.push({ geste, a: heure + delai }), minuteries.length);
  globalThis.clearTimeout = numero => numero && (minuteries[numero - 1].geste = null);
  calme = false;
  return $;
}
const souffle = async () => {
  for (let i = 0; i < 10; i++) await null;
};
/** `secondes` d'écran, à 60 images par seconde. */
async function passer(secondes) {
  await souffle();
  for (let i = 0; i < Math.round(60 * secondes); i++) {
    heure += 1000 / 60;
    for (const une of minuteries) if (une.a <= heure && une.geste) (une.geste(), (une.geste = null));
    for (const geste of demandes.splice(0)) geste(heure);
    await souffle();
  }
}
/** La toile que la pièce a posée dans `cadre`, à l'écran, 400 × 225. */
function vue(cadre, large = 400, haut = 225) {
  const toile = cadre.querySelector('canvas.attente');
  Object.assign(toile, { clientWidth: large, clientHeight: haut });
  toiles.get(toile)([{ target: toile, isIntersecting: true }]);
  return toile;
}

test('la pièce : le mot puis le chiffre qui saute à sa valeur, l’aperçu dans les carrés, la fin, et plus rien', async t => {
  const $ = page(t),
    { avancee } = await import('../public/vivant/avancee.mjs'),
    cadre = $('cadre'),
    img = document.createElement('img');
  cadre.append(img);
  const suite = avancee(cadre, { image: img, graine: 3 }),
    compteur = cadre.querySelector('.pourcentage'),
    toile = vue(cadre);
  assert.deepEqual([compteur.textContent, compteur.getAttribute('role'), img.style.visibility], ['Chargement', 'progressbar', 'hidden']);
  await passer(0.2);
  assert.deepEqual([toile.width, toile.height], [400, 225]);
  suite.dire({ fraction: 0.43, apercu: '/apercu' });
  assert.deepEqual([compteur.textContent, compteur.getAttribute('aria-valuenow'), suite.ou()], ['43\u00a0%', '43', 0.43]);
  await passer(0.5);
  assert.equal(toile.getAttribute('data-apercu'), '/apercu');
  assert.ok(images(toile.contexte).includes('/apercu'));
  assert.equal(img.src, undefined, 'l’aperçu ne va pas dans l’<img>');

  let finie = false;
  void suite.finir('/finie').then(() => (finie = true));
  await passer(0.5);
  assert.deepEqual([finie, compteur.classList.contains('part'), img.src, img.style.visibility], [false, true, '/finie', '']);
  await passer(1);
  assert.equal(finie, true);
  assert.equal(cadre.querySelector('canvas.attente'), null);
  await passer(0.5);
  assert.equal(cadre.querySelector('.pourcentage'), null);
  // Ce qui arrive après ne la fait pas revenir.
  suite.dire({ fraction: 0.5, apercu: '/tard' });
  suite.arreter();
  assert.equal(img.src, '/finie');
});

test('la pièce : en petit, pas de mot ; arrêtée, ses carrés s’effacent ; son image s’en va', async t => {
  const $ = page(t),
    { avancee } = await import('../public/vivant/avancee.mjs'),
    cadre = $('cadre'),
    img = document.createElement('img');
  img.setAttribute('src', '/debut');
  cadre.append(img);
  const suite = avancee(cadre, { image: img, sorte: 'video', petit: true }),
    compteur = cadre.querySelector('.pourcentage'),
    toile = vue(cadre, 106, 60);
  assert.deepEqual([compteur.textContent, compteur.classList.contains('muet'), compteur.classList.contains('petit')], ['Chargement', true, true]);
  await passer(0.2);
  suite.dire({ fraction: 0.4 });
  assert.deepEqual([compteur.textContent, compteur.classList.contains('muet')], ['40\u00a0%', false]);
  await passer(0.6);
  assert.ok(images(toile.contexte).includes('/debut'), 'l’image dont la vidéo part est dans les carrés');
  void suite.arreter();
  assert.deepEqual([img.hidden, img.getAttribute('src'), cadre.querySelector('.pourcentage')], [true, null, null]);
  await passer(0.2);
  assert.ok(cadre.querySelector('canvas.attente'), 'elle s’efface');
  await passer(0.4);
  assert.equal(cadre.querySelector('canvas.attente'), null);
});

test('la pièce : un son n’a pas d’aperçu ; fenêtre cachée ou « moins d’animations », la fin ne se joue pas', async t => {
  const $ = page(t),
    { avancee } = await import('../public/vivant/avancee.mjs');
  for (const [rang, cache, moins] of [[1, true, false], [2, false, true]]) {
    const cadre = $('son' + rang);
    calme = moins;
    const suite = avancee(cadre, { sorte: 'audio' }),
      toile = vue(cadre);
    suite.dire({ fraction: 0.5, apercu: '/jamais' });
    assert.equal(toile.getAttribute('data-apercu'), null);
    document.hidden = cache;
    await suite.finir('');
    assert.equal(cadre.querySelector('canvas.attente'), null);
    document.hidden = false;
  }
});

test('la graine : la même pour la même demande, une autre par rang de série ; le plan d’une bobine passe devant', async () => {
  const { graineDe } = await import('../public/vivant/avancee.mjs');
  const demande = { requestId: 'r1', call: { id: 'appel1' } };
  assert.equal(graineDe(demande), graineDe({ call: { id: 'appel1' } }));
  assert.equal(graineDe(demande), graineDe({ ...demande, series: { index: 1, total: 4 } }));
  assert.equal(new Set([1, 2, 3, 4].map(index => graineDe({ ...demande, series: { index, total: 4 } }))).size, 4);
  assert.equal(graineDe({ ...demande, plan: 'p1' }), graineDe({ plan: 'p1' }));
  assert.ok([demande, { plan: 'p1' }, {}].every(une => graineDe(une) >= 1 && graineDe(une) <= 1023));
});
