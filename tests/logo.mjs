import test from 'node:test';
import assert from 'node:assert/strict';

/** Une fausse fenêtre : ses images avancent quand l'essai le dit, ses toiles comptent ce qu'on y peint. */
function fausseFenetre({ calme = false } = {}) {
  const demandes = [], attentes = [], observes = new Map(), vue = { contextes: 0, images: 0, heure: 1000 };
  const contexte = toile =>
    new Proxy({}, {
      get: (_, nom) => {
        if (nom === 'createImageData' || nom === 'getImageData') return (...n) => ({ data: new Uint8ClampedArray(4 * n.at(-1) * n.at(-2)) });
        if (nom === 'clearRect') return () => void (toile.effacee = (toile.effacee ?? 0) + 1);
        if (nom === 'canvas') return toile;
        return () => ({ addColorStop() {} });
      },
      set: () => true,
    });
  const toile = () => {
    const gestes = {}, elle = { clientWidth: 24, clientHeight: 24, width: 0, height: 0, style: {}, gestes, setAttribute() {}, addEventListener: (nom, geste) => (gestes[nom] = geste), getBoundingClientRect: () => ({ left: 0, top: 0, width: 24, height: 24 }) };
    let deux = null;
    elle.getContext = sorte => (sorte === '2d' ? (deux ??= contexte(elle)) : (vue.contextes++, null));
    return elle;
  };
  return Object.assign(vue, {
    document: { hidden: false, createElement: toile, addEventListener() {} },
    matchMedia: () => ({ matches: calme }),
    requestAnimationFrame: geste => demandes.push(geste),
    setTimeout: (geste, delai) => attentes.push({ geste, a: vue.heure + delai }),
    clearTimeout: numero => numero && attentes[numero - 1] && (attentes[numero - 1].geste = () => {}),
    devicePixelRatio: 1,
    Image: class { set src(_) {} },
    IntersectionObserver: class {
      constructor(geste) { this.geste = geste; }
      observe(cible) { observes.set(cible, this.geste); }
    },
    toile,
    voir: (cible, oui = true) => observes.get(cible)([{ target: cible, isIntersecting: oui }]),
    /** `secondes` d'écran, à 60 images par seconde ; rend combien ont été demandées. */
    passer(secondes) {
      let faites = 0;
      for (let i = 0; i < Math.round(60 * secondes); i++) {
        vue.heure += 1000 / 60;
        for (const une of attentes) if (une.a <= vue.heure) (une.geste(), (une.a = Infinity));
        for (const geste of demandes.splice(0)) (faites++, geste(vue.heure));
      }
      return faites;
    },
  });
}
// (Le dessin fait ses toiles dans la page.)
globalThis.document ??= fausseFenetre().document;
globalThis.Path2D ??= class { rect() {} };
const { creerMoteur } = await import('../public/vivant/vif.mjs'),
  { attente, avancer, cale, creer, dire, tracer } = await import('../public/vivant/logo.mjs'),
  { Axo } = await import('../public/vivant/axo.mjs'),
  { sur } = await import('../public/vivant/peindre-logo.mjs');

/** Un logo déjà dessiné une fois, et de quoi le faire vivre `secondes`. */
function logoVu(options) {
  const vue = fausseFenetre(), toile = vue.toile(), logo = creer(options), contexte = toile.getContext('2d');
  tracer(logo, toile, contexte, 24, 24, false);
  return { logo, toile, contexte, vivre: secondes => { for (let i = 0; i < Math.round(30 * secondes); i++) avancer(logo, 1 / 30); } };
}

test('la forme du logo : à chaque petite taille, tout tombe sur les pixels, rien ne se touche ni ne dépasse', () => {
  assert.deepEqual(AXO.CALES, [12, 16, 18, 20, 24, 32, 36, 40, 48]);
  for (const px of AXO.CALES) {
    const { tete, branchies } = AXO.forme(px);
    for (const p of [tete, ...branchies]) assert.ok([p.x, p.y, p.h, p === tete ? 0 : p.l].every(Number.isInteger) && p.x >= 0 && p.y >= 0 && p.x + p.l <= px && p.y + p.h <= px, `${px} : ${JSON.stringify(p)}`);
    const [haut, milieu, bas] = branchies;
    assert.ok(haut.y + haut.h < milieu.y && milieu.y + milieu.h < bas.y && branchies.every(b => b.x + b.l < tete.x), `${px} : un écart partout`);
    assert.ok(milieu.l > haut.l && milieu.h >= haut.h, `${px} : celle du milieu est la plus grande`);
  }
});

/** La couleur d'une branchie allumée, au milieu du logo, `secondes` après `etat`. */
function teinteDe(etat, secondes) {
  const px = 24,
    data = new Uint8ClampedArray(4 * px * px).map((_, i) => (i % 4 === 0 || i % 4 === 3 ? 255 : 0)),
    contexte = new Proxy({}, { get: (_, nom) => (nom === 'createImageData' ? () => (toile.peinte ??= { data: new Uint8ClampedArray(4 * px * px) }) : () => ({ addColorStop() {} })), set: () => true }),
    toile = { getContext: () => contexte },
    avant = document.createElement,
    a = new Axo();
  document.createElement = () => ({ getContext: () => new Proxy({}, { get: (_, nom) => (nom === 'getImageData' ? () => ({ data }) : () => ({ addColorStop() {} })), set: () => true }) });
  try {
    a.va(etat);
    for (let i = 0; i < 30 * secondes; i++) (a.pas(1 / 30), sur(toile, px, px, a));
  } finally {
    document.createElement = avant;
  }
  return [...toile.peinte.data.slice(4 * (12 * px + 6), 4 * (12 * px + 6) + 3)];
}
test('le logo : gris et ivoire quand il travaille ; les couleurs du fond ne viennent que quand il demande', () => {
  const ecart = ([r, v, b]) => Math.max(r, v, b) - Math.min(r, v, b);
  for (const etat of ['repos', 'lit', 'ecrit', 'ecoute']) assert.ok(ecart(teinteDe(etat, 1)) < 25, etat);
  assert.ok(ecart(teinteDe('demande', 1.6)) > 120);
});

test('le logo : le coup de queue et la chute se voient à 24 px ; la voix allume ses branchies l’une après l’autre', () => {
  const suivre = (etat, combien = 60) => {
    const a = new Axo(), vus = new Set();
    a.va(etat);
    for (let i = 0; i < combien; i++) (a.pas(1 / 30), vus.add(Math.round(24 * a.monte())));
    return [...vus].sort((x, y) => x - y);
  };
  assert.deepEqual([suivre('fini'), suivre('rate'), suivre('ecrit')], [[-1, 0, 1], [0, 1], [0]]);
  const a = new Axo(), lumieres = () => [-1, 0, 1].map(j => a.laBranchie(j)[0]);
  a.va('ecoute');
  for (let i = 0; i < 60; i++) a.pas(1 / 30);
  assert.ok(lumieres().every(l => l < 0.3), 'il se tait : elles sont sombres');
  a.voix = 1;
  for (let i = 0; i < 5; i++) a.pas(1 / 30);
  const [haut, milieu, bas] = lumieres();
  assert.ok(haut > milieu && milieu > bas, String([haut, milieu, bas]));
});

test('le logo : seul à l’écran, il ne prend rien à la carte graphique, et au repos plus aucune image n’est demandée', () => {
  const vue = fausseFenetre(), moteur = creerMoteur(vue), toile = moteur.vif('logo', { etat: 'travaille', uni: true });
  vue.voir(toile);
  // Trente images par seconde, et pas un réveil de plus (l'écran de l'essai en fait soixante).
  const travaille = vue.passer(3);
  assert.ok(travaille >= 88 && travaille <= 92, `il travaille : il suit, à 30 par seconde (${travaille})`);
  assert.equal(vue.contextes, 0);
  moteur.animer(toile, 'repos');
  vue.passer(4);
  assert.equal(vue.passer(20), 0);
  // Il repart au premier mot.
  moteur.animer(toile, 'lit', { vitesse: 900 });
  assert.ok(vue.passer(1) > 25);
});

test('le logo au repos, en grand : il ne redemande des images que pour son reflet', () => {
  const vue = fausseFenetre(), moteur = creerMoteur(vue), toile = moteur.vif('logo');
  vue.voir(toile);
  vue.passer(7);
  const faites = vue.passer(65);
  // Dix reflets de deux secondes, sur soixante-cinq.
  assert.ok(faites > 10 * 1.8 * 30 && faites < 10 * 2.3 * 30, String(faites));
});

test('le logo : le travail fini, un coup de queue, il s’efface et tout s’arrête', () => {
  const { logo, vivre } = logoVu({ etat: 'ecrit' });
  vivre(2);
  assert.equal(logo.axo.e, 'ecrit');
  dire(logo, 'parti');
  vivre(1);
  assert.deepEqual([logo.axo.e, logo.opacite, attente(logo)], ['fini', 1, 0]);
  vivre(0.7);
  assert.ok(logo.opacite > 0 && logo.opacite < 1, 'il s’efface');
  vivre(0.4);
  assert.deepEqual([logo.opacite, attente(logo)], [0, Infinity]);
  // Raté : la queue tombe, puis pareil.
  const rate = logoVu({ etat: 'lit' });
  rate.vivre(1);
  dire(rate.logo, 'perdu');
  rate.vivre(1);
  assert.equal(rate.logo.axo.e, 'rate');
  rate.vivre(2);
  assert.equal(rate.logo.opacite, 0);
  // Jamais vu au travail : rien à montrer, pas même un instant.
  assert.equal(logoVu({ etat: 'parti' }).logo.opacite, 0);
});

test('le logo : un geste commencé va au bout, puis il se repose ; un nouveau travail l’interrompt', () => {
  const { logo, vivre } = logoVu({ etat: 'rate' });
  vivre(1);
  dire(logo, 'repos');
  vivre(1);
  assert.equal(logo.axo.e, 'rate');
  vivre(1);
  assert.equal(logo.axo.e, 'repos');
  dire(logo, 'fini');
  vivre(0.2);
  assert.equal(logo.axo.e, 'fini');
  dire(logo, 'lit');
  vivre(0.1);
  assert.equal(logo.axo.e, 'lit');
});

test('le logo : chaque vitesse est la sienne, et l’avancée ne vaut que pour ce qu’il fait', () => {
  const { logo, vivre } = logoVu({ etat: 'lit' });
  dire(logo, 'lit', { vitesse: 900, part: 0.3 });
  vivre(1);
  assert.deepEqual([logo.axo.lu, logo.axo.part], [900, 0.3]);
  dire(logo, 'ecrit', { vitesse: 12 });
  vivre(1);
  assert.deepEqual([logo.axo.lu, logo.axo.ecrit, logo.axo.part], [900, 12, null]);
  // Sans vitesse dite, la dernière reste.
  dire(logo, 'ecrit');
  vivre(0.1);
  assert.equal(logo.axo.ecrit, 12);
  assert.throws(() => dire(logo, 'nage'), /inconnu/);
});

test('le logo : son modèle chargé, il finit de s’allumer avant de travailler', () => {
  const { logo, vivre } = logoVu({ etat: 'charge' });
  dire(logo, 'charge', { part: 0.5 });
  vivre(1);
  assert.equal(logo.axo.e, 'charge');
  dire(logo, 'ecrit');
  vivre(0.5);
  assert.notEqual(logo.axo.e, 'ecrit');
  vivre(2);
  assert.equal(logo.axo.e, 'ecrit');
});

test('le logo, avec « moins d’animations » : une seule image, refaite quand ce qu’il fait change', () => {
  const vue = fausseFenetre({ calme: true }), moteur = creerMoteur(vue), toile = moteur.vif('logo', { etat: 'travaille' });
  vue.voir(toile);
  assert.equal(vue.passer(2), 1);
  assert.equal(vue.passer(10), 0);
  const peintes = toile.effacee ?? 0;
  moteur.animer(toile, 'parti');
  assert.equal(vue.passer(1), 1);
  assert.ok(toile.effacee > peintes);
});

test('le logo demande : sans réponse, il reste penché et ne coûte plus rien ; il reprend au survol, ou quand autre chose arrive', () => {
  const vue = fausseFenetre(), moteur = creerMoteur(vue), demande = vue.toile(), toile = moteur.vif('logo', { etat: 'demande', souris: demande });
  vue.voir(toile);
  assert.ok(vue.passer(25) > 24 * 30, 'il penche la tête');
  vue.passer(10);
  assert.equal(vue.passer(60), 0);
  demande.gestes.pointermove({ clientX: 12, clientY: 6 });
  assert.ok(vue.passer(1) > 25);
  demande.gestes.pointerleave();
  assert.ok(vue.passer(20) > 19 * 30);
  vue.passer(15);
  assert.equal(vue.passer(60), 0);
  moteur.animer(toile, 'ecrit');
  assert.ok(vue.passer(1) > 25);
  // Arrêté, il est penché : c'est sa pose qui le dit.
  const { logo, vivre } = logoVu({ etat: 'demande' });
  vivre(40);
  assert.ok(logo.fige && Math.abs(logo.axo.pen - 0.21) < 0.03, String(logo.axo.pen));
});

test('le logo écoute : il suit la voix qu’on lui dit, et rien d’autre quand on se tait', () => {
  const { logo, vivre } = logoVu({ etat: 'ecoute' });
  vivre(2);
  assert.ok(logo.axo.e === 'ecoute' && logo.axo.niv < 0.001, 'personne ne parle : il n’invente rien');
  dire(logo, 'ecoute', { voix: 0.8 });
  vivre(0.5);
  assert.ok(Math.abs(logo.axo.niv - 0.8) < 0.05);
  dire(logo, 'ecoute', { voix: 7 });
  assert.equal(logo.voix, 1);
  // Ce qu'il fait ensuite n'en garde rien.
  dire(logo, 'ecrit');
  dire(logo, 'ecoute');
  assert.equal(logo.voix, 0);
  // « Moins d'animations » : sa seule image, que la voix ne redemande pas.
  const vue = fausseFenetre({ calme: true }), moteur = creerMoteur(vue), toile = moteur.vif('logo', { etat: 'ecoute' });
  vue.voir(toile);
  vue.passer(1);
  moteur.animer(toile, 'ecoute', { voix: 0.6 });
  assert.equal(vue.passer(1), 0);
  moteur.animer(toile, 'ecrit');
  assert.equal(vue.passer(1), 1);
});

test('le logo : net à toute échelle d’écran, un petit dessin n’est jamais agrandi d’une fraction de pixel', () => {
  // 100 % et 200 % : le sien, ou le double. 125 % : 20 et 40 pour 16 et 32 ; 24 et 48 pour 20 et 40, qui en font 25 et 50.
  assert.deepEqual([[16, 16], [20, 40], [40, 80], [16, 20], [32, 40]].map(tailles => cale(...tailles)), [0, 0, 0, 0, 0]);
  assert.deepEqual([[20, 25], [40, 50]].map(tailles => cale(...tailles)), [24, 48]);
  // Aucun assez proche : agrandi, plutôt que bien plus petit que sa place.
  assert.equal(cale(24, 30), 0);
  const { logo, toile, contexte } = logoVu({ etat: 'repos' });
  tracer(logo, toile, contexte, 40, 50, false);
  assert.deepEqual([logo.brouillon.width, logo.brouillon.height], [48, 48]);
});

test('le logo : un reflet suit la souris sur ce qui le porte, puis le laisse tranquille', () => {
  const vue = fausseFenetre(), moteur = creerMoteur(vue), bouton = vue.toile(), toile = moteur.vif('logo', { uni: false, souris: bouton });
  vue.voir(toile);
  vue.passer(2);
  bouton.gestes.pointermove({ clientX: 12, clientY: 6 });
  assert.ok(vue.passer(1) > 25);
  bouton.gestes.pointerleave();
  vue.passer(2);
  assert.ok(vue.passer(60) < 60 * 30 / 2, 'seuls ses reflets restent');
});
