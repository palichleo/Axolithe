import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile, readdir } from 'node:fs/promises';
import { creerMoteur } from '../public/vivant/vif.mjs';
import { allure, cadence, poserEssence } from '../public/vivant/essence.mjs';
import { PAS, caler } from '../public/vivant/cadence.mjs';
import { lieuDeLaPage } from '../public/vivant/fond.mjs';

const lire = nom => readFile(new URL('../public/' + nom, import.meta.url), 'utf8');

/**
 * Une fausse fenêtre : ses images avancent quand l'essai le dit ; `webgl` : elle a une carte graphique ou non ;
 * `lente` : la carte dit quand un dessin est prêt, et ne l'est qu'une fois `vue.prete` vrai ; `hz` : les images de son écran.
 */
function fausseFenetre({ webgl = true, calme = false, lente = false, hz = 60 } = {}) {
  const demandes = [],
    attentes = [],
    observes = new Map(),
    ecoutes = {},
    vue = { contextes: 0, traces: 0, dessins: 0, prete: false, attendues: 0 };
  const FINI = 7,
    // Demander autre chose que « est-ce fini ? » avant la fin fait attendre toute la page.
    demander = (_, quoi) => (quoi === FINI ? vue.prete : (vue.prete || vue.attendues++, true));
  // Tout ce qu'on demande au contexte existe : une fonction qui ne fait rien.
  const contexte = () =>
    new Proxy({}, {
      get: (_, nom) =>
        lente && nom === 'getExtension' ? () => ({ COMPLETION_STATUS_KHR: FINI }) : lente && nom === 'getProgramParameter' ? demander : nom === 'drawArrays' ? () => void vue.traces++ : nom === 'drawImage' ? () => void vue.dessins++ : /^[A-Z_\d]+$/.test(nom) ? 1 : nom === 'isContextLost' ? () => false : () => ({ addColorStop() {} }),
      set: () => true,
    });
  const toile = () => {
    const gestes = {};
    return {
      clientWidth: 40, clientHeight: 40, width: 0, height: 0, hidden: false, style: {}, traits: {}, gestes,
      setAttribute(nom, valeur) { this.traits[nom] = valeur; },
      addEventListener: (nom, geste) => (gestes[nom] = geste),
      getContext: sorte => (sorte === '2d' ? contexte() : webgl ? (vue.contextes++, contexte()) : null),
    };
  };
  Object.assign(vue, {
    document: { hidden: false, createElement: toile, addEventListener: (nom, geste) => (ecoutes[nom] = [...(ecoutes[nom] ?? []), geste]) },
    matchMedia: () => ({ matches: calme }),
    requestAnimationFrame: geste => (vue.reveils = (vue.reveils ?? 0) + 1, demandes.push(geste)),
    setTimeout: (geste, delai) => attentes.push({ geste, a: vue.heure + delai }),
    devicePixelRatio: 1,
    Image: class { width = 640; height = 400; set src(_) { queueMicrotask(() => this.onload()); } },
    IntersectionObserver: class {
      constructor(geste) { this.geste = geste; }
      observe(cible) { observes.set(cible, this.geste); }
    },
    toile,
    voir: (cible, oui) => observes.get(cible)([{ target: cible, isIntersecting: oui }]),
    cacher(oui) { vue.document.hidden = oui; for (const geste of ecoutes.visibilitychange ?? []) geste(); },
    heure: 1000,
    /** `combien` images de l'écran, à `hz` par seconde. */
    passer(combien) { for (let i = 0; i < combien; i++) { vue.heure += 1000 / hz; for (const une of attentes.splice(0)) if (une.a <= vue.heure) une.geste(); else attentes.push(une); for (const geste of demandes.splice(0)) geste(vue.heure); } },
    enAttente: () => demandes.length,
  });
  return vue;
}

test('ce qui vit : un seul contexte WebGL pour tous les signes, arrêté quand plus rien ne se voit', () => {
  const vue = fausseFenetre(),
    moteur = creerMoteur(vue),
    toiles = ['filet', 'voix', 'eclipse', 'attente', 'lune'].map(forme => moteur.vif(forme, { p: 0.3 }));
  assert.equal(vue.contextes, 0, 'rien à l’écran : rien ne démarre');
  assert.equal(vue.enAttente(), 0);
  for (const toile of toiles) vue.voir(toile, true);
  vue.passer(60);
  assert.equal(vue.contextes, 1);
  assert.ok(vue.dessins > 0);
  // Deux passes par image (la commune, l'éclipse : l'attente n'en demande pas), 30 images par seconde au plus.
  assert.ok(vue.traces >= 40 && vue.traces <= 62, String(vue.traces));
  // Hors de l'écran ou retirés de la page : tout s'arrête, et repart avec le premier qui revient.
  for (const toile of toiles) vue.voir(toile, false);
  vue.passer(2);
  assert.equal(moteur.etat().tourne, false);
  vue.voir(toiles[0], true);
  assert.equal(moteur.etat().tourne, true);
  // La fenêtre cachée : pareil.
  vue.cacher(true);
  vue.passer(2);
  assert.equal(moteur.etat().tourne, false);
  vue.cacher(false);
  assert.equal(moteur.etat().tourne, true);
  assert.throws(() => moteur.vif('étoile'), /inconnue/);
});

test('ce qui vit : la nuit des Autorisations ne redemande une image que sous la souris', () => {
  const vue = fausseFenetre(),
    moteur = creerMoteur(vue),
    nuit = moteur.vif('lune', { p: 0 });
  vue.voir(nuit, true);
  vue.passer(5);
  assert.ok(vue.dessins > 0, 'dessinée');
  assert.equal(moteur.etat().tourne, false);
  moteur.avancer(nuit, 1);
  vue.passer(30);
  assert.equal(moteur.etat().tourne, true);
  moteur.avancer(nuit, 0);
  vue.passer(30);
  assert.equal(moteur.etat().tourne, false);
});

test('ce qui vit : la carte prépare son dessin sans que la page l’attende, une image fixe est là, puis tout s’anime', async () => {
  const vue = fausseFenetre({ lente: true }),
    moteur = creerMoteur(vue);
  moteur.preparer();
  assert.deepEqual([vue.contextes, vue.dessins], [1, 0], 'préparée avant le premier signe');
  const toile = moteur.vif('filet');
  vue.voir(toile, true);
  vue.passer(3);
  await Promise.resolve();
  vue.passer(60);
  assert.ok(vue.dessins > 0, 'l’image fixe');
  assert.deepEqual([moteur.etat().webgl, moteur.etat().tourne, vue.traces, vue.attendues], [false, false, 0, 0]);
  vue.prete = true;
  vue.passer(120);
  assert.deepEqual([moteur.etat().webgl, moteur.etat().tourne, vue.contextes], [true, true, 1]);
  assert.ok(vue.traces > 0, 'elle s’anime');
});

test('l’essence : rien à l’écran pendant qu’elle se prépare, pas même l’image peinte, puis elle monte', () => {
  const vue = fausseFenetre({ lente: true }),
    toile = vue.toile(), peinte = vue.toile(),
    essence = poserEssence(toile, peinte, vue);
  essence.mettre(true);
  essence.suivre({ vide: true });
  vue.passer(60);
  assert.deepEqual([toile.hidden, peinte.hidden, essence.etat().images, vue.attendues], [true, true, 0, 0]);
  // Éteinte puis rallumée pendant ce temps : une seule préparation.
  essence.mettre(false);
  essence.mettre(true);
  assert.equal(vue.contextes, 1);
  vue.prete = true;
  vue.passer(180);
  assert.ok(!toile.hidden && peinte.hidden && essence.etat().images > 0);
});

for (const [cas, options] of [['sans WebGL', { webgl: false }], ['avec « moins d’animations »', { calme: true }]])
  test(`ce qui vit, ${cas} : une image fixe, refaite seulement quand une prise avance`, async () => {
    const vue = fausseFenetre(options),
      moteur = creerMoteur(vue),
      toile = moteur.vif('filet', { p: 0.2 });
    vue.voir(toile, true);
    vue.passer(3);
    await Promise.resolve();
    vue.passer(3);
    const dessins = vue.dessins;
    assert.ok(dessins > 0, 'dessinée');
    vue.passer(30);
    assert.equal(vue.dessins, dessins, 'puis immobile');
    assert.equal(moteur.etat().tourne, false);
    moteur.avancer(toile, 0.6);
    vue.passer(3);
    assert.ok(vue.dessins > dessins, 'l’avancée se voit');
  });

test('le contexte perdu (la carte reprise), les signes gardent leur image, puis revivent', async () => {
  const vue = fausseFenetre(),
    faites = [],
    creer = vue.document.createElement;
  vue.document.createElement = nom => (faites.push(creer(nom)), faites.at(-1));
  const moteur = creerMoteur(vue),
    toile = moteur.vif('filet');
  vue.voir(toile, true);
  vue.passer(3);
  const nappe = faites.find(une => une.gestes.webglcontextlost);
  nappe.gestes.webglcontextlost({ preventDefault() {} });
  await Promise.resolve();
  vue.passer(3);
  assert.deepEqual([moteur.etat().webgl, moteur.etat().tourne], [false, false]);
  nappe.gestes.webglcontextrestored();
  vue.passer(3);
  assert.deepEqual([moteur.etat().webgl, moteur.etat().tourne], [true, true]);
});

test('le fond : il coule quand Axolithe travaille, ralentit quand il attend, s’éteint dans le Studio et devant une prise', () => {
  const travail = allure({ etat: 'travail' }), demande = allure({ etat: 'demande' }), repos = allure(), accueil = allure({ vide: true });
  assert.ok(travail.vitesse > demande.vitesse && demande.vitesse > repos.vitesse);
  assert.ok(travail.lumiere > demande.lumiere && demande.lumiere > repos.lumiere && accueil.lumiere > repos.lumiere);
  for (const lieu of ['studio', 'prise']) assert.equal(allure({ lieu, etat: 'travail' }).lumiere, 0);
  assert.ok(cadence(travail.vitesse) > cadence(accueil.vitesse) && cadence(accueil.vitesse) > cadence(repos.vitesse));
  const lieu = (corps, reglages) => lieuDeLaPage({ dataset: corps }, reglages);
  assert.equal(lieu({ view: 'studio' }), 'studio');
  assert.equal(lieu({ view: 'library', take: 'open' }), 'prise');
  assert.equal(lieu({ view: 'chat' }, { open: true, dataset: { tab: 'interface' } }), 'interface');
  assert.equal(lieu({}), 'chat');
});

test('l’essence ne calcule que ce qui se voit : rien quand elle n’est pas choisie, figée, éteinte, ou la fenêtre cachée', () => {
  const vue = fausseFenetre(),
    toile = vue.toile(), peinte = vue.toile(),
    essence = poserEssence(toile, peinte, vue),
    enUneSeconde = () => { const avant = essence.etat().images; vue.passer(60); return essence.etat().images - avant; };
  essence.suivre({ etat: 'travail' });
  assert.deepEqual([vue.contextes, enUneSeconde()], [0, 0], 'pas choisie');
  essence.mettre(true);
  vue.passer(600);
  const coule = enUneSeconde();
  assert.ok(coule >= 18 && coule <= 25, `en travail : ${coule}`);
  essence.suivre({ etat: 'repos' });
  vue.passer(900);
  vue.reveils = 0;
  assert.ok(enUneSeconde() <= 9 && vue.reveils <= 18, 'au repos, elle dort entre deux images : ' + vue.reveils);
  essence.figer(true);
  vue.passer(5);
  assert.deepEqual([enUneSeconde(), toile.hidden], [0, false], 'une création locale : sa dernière image');
  essence.figer(false);
  assert.ok(enUneSeconde() > 0);
  vue.cacher(true);
  vue.passer(2);
  assert.equal(enUneSeconde(), 0, 'cachée');
  vue.cacher(false);
  essence.suivre({ lieu: 'studio' });
  vue.passer(900);
  assert.deepEqual([enUneSeconde(), toile.hidden], [0, true], 'dans le Studio');
  // Sans WebGL : la même, peinte.
  const pauvre = fausseFenetre({ webgl: false }), image = pauvre.toile(), sans = poserEssence(pauvre.toile(), image, pauvre);
  sans.mettre(true);
  assert.deepEqual([image.hidden, sans.etat().tourne], [false, false]);
});

test('le style : l’ancien tient tout entier dans sa couche, les nouvelles feuilles sont toutes appelées', async () => {
  const nue = async nom => (await lire(nom)).replace(/\/\*[\s\S]*?\*\//g, '').trim(),
    feuille = await nue('axolithe.css');
  let ouverts = 0, fin = -1;
  for (let i = 0; i < feuille.length && fin < 0; i++)
    if (feuille[i] === '{') ouverts++;
    else if (feuille[i] === '}' && --ouverts === 0) fin = i;
  assert.ok(feuille.startsWith('@layer ancien {') && fin === feuille.length - 1, 'axolithe.css : une règle est hors de la couche « ancien »');
  // La page n'appelle qu'elle et style.css, qui appelle toutes les autres, chacune dans sa couche et ses accolades refermées.
  const style = await lire('style/style.css'), page = await lire('index.html');
  assert.deepEqual([...page.matchAll(/<link rel="stylesheet" href="([^"]+)"/g)].map(trouve => trouve[1]), ['/style/style.css', '/axolithe.css']);
  assert.match(style, /@layer ancien, valeurs, base, composants, lieux, calme;/);
  const appelees = new Map([...style.matchAll(/@import url\('([^']+)'\)(?: layer\(([\w.]+)\))?;/g)].map(([, adresse, couche]) => [new URL(adresse, 'https://m/style/').pathname.slice(1), couche ?? '']));
  for (const nom of (await readdir(new URL('../public/', import.meta.url), { recursive: true })).map(nom => nom.replaceAll('\\', '/')).filter(nom => nom.endsWith('.css') && !nom.startsWith('vendor/') && !['axolithe.css', 'style/style.css'].includes(nom))) {
    assert.ok(appelees.has(nom), `${nom} n'est appelée nulle part`);
    const texte = await nue(nom);
    assert.equal(texte.split('{').length, texte.split('}').length, `${nom} : une accolade manque`);
    // Le nouveau style gagne par sa couche, jamais par un « !important ».
    assert.doesNotMatch(texte, /!\s*important/, nom);
  }
  assert.deepEqual([...new Set(appelees.values())].sort(), ['', 'base', 'calme', 'composants', 'lieux', 'lieux.dessous', 'valeurs']);
  for (const nom of appelees.keys()) await lire(nom);
});

test('après un « :has() », une pièce dit son nom : sinon toute la conversation est relue au moindre changement', async () => {
  // Le navigateur garde une seule liste pour toutes ces règles : une seule sans nom (« > * », « > :not(…) », « > span »)
  // et tout ce qui est autour d'un changement est recalculé (30 ms par changement dans une longue conversation).
  const fautes = [];
  for (const nom of (await readdir(new URL('../public/', import.meta.url), { recursive: true })).map(nom => nom.replaceAll('\\', '/')).filter(nom => nom.endsWith('.css') && !nom.startsWith('vendor/')))
    for (const [, regle] of (await lire(nom)).replace(/\/\*[\s\S]*?\*\//g, '').matchAll(/([^{};]*:has\([^{};]*)\{/g)) {
      let dedans = 0;
      const tout = [...regle.trim()].map(lettre => ((dedans += lettre === '(' ? 1 : lettre === ')' ? -1 : 0), dedans && /[\s>+~,]/.test(lettre) ? '_' : lettre)).join('');
      for (const une of tout.split(',')) {
        const pieces = une.trim().split(/[\s>+~]+/), debut = pieces.findIndex(piece => piece.includes(':has('));
        for (const piece of debut < 0 ? [] : pieces.slice(debut + 1))
          if (/^(?:\*|div|span)?(?::(?!is|where)|$)/.test(piece)) fautes.push(nom + ' : ' + une.trim());
      }
    }
  assert.deepEqual(fautes, []);
});

test('chaque icône demandée existe dans la page', async () => {
  const page = await lire('index.html'),
    connues = new Set([...page.matchAll(/id="k-([\w-]+)"/g)].map(trouve => trouve[1])),
    demandees = new Map();
  const dossiers = (await readdir(new URL('../public/', import.meta.url), { recursive: true })).map(nom => nom.replaceAll('\\', '/'));
  // Les fichiers qui se servent des composants : eux seuls prennent les icônes « k- ».
  for (const nom of dossiers.filter(nom => nom.endsWith('.mjs') && !nom.startsWith('vendor/'))) {
    const code = (await lire(nom)).replace(/\/\*[\s\S]*?\*\//g, '');
    if (!nom.startsWith('composants/') && !code.includes('composants/')) continue;
    for (const [, icone] of code.matchAll(/(?:\bicone\(|\bicone: )'([\w-]+)'/g)) demandees.set(icone, nom);
  }
  assert.deepEqual([...demandees].filter(([icone]) => !connues.has(icone)), []);
  assert.equal(connues.size >= 70, true);
});

/* ---------- au repos, la fenêtre n'est dessinée que quand quelque chose change (vivant/cadence.mjs) */

test('sur un écran rapide, les signes et l’essence dorment entre deux images : un réveil par image, 30 par seconde au plus', () => {
  const vue = fausseFenetre({ hz: 240 }),
    moteur = creerMoteur(vue),
    filet = moteur.vif('filet'),
    essence = poserEssence(vue.document.createElement('canvas'), vue.document.createElement('canvas'), vue),
    /** Une seconde d'écran : les réveils demandés, et ce qui a été dessiné. */
    uneSeconde = (chaqueImage = () => {}) => {
      const [reveils, traces] = [vue.reveils, vue.traces];
      for (let i = 0; i < 240; i++) (chaqueImage(), vue.passer(1));
      return [vue.reveils - reveils, vue.traces - traces];
    };
  vue.voir(filet, true);
  vue.passer(480);
  let [reveils, images] = uneSeconde();
  assert.ok(images >= 29 && images <= 31 && reveils <= images + 1, `le filet : ${reveils} réveils, ${images} images`);
  // Dit à chaque image de l'écran qu'il a changé, il n'est pas dessiné plus souvent.
  [reveils, images] = uneSeconde(() => moteur.avancer(filet, Math.random()));
  assert.ok(images <= 31 && reveils <= 32, `le filet, sans cesse changé : ${reveils} réveils, ${images} images`);
  vue.voir(filet, false);
  essence.mettre(true);
  for (const [etat, moins, plus] of [['travail', 23, 25], ['repos', 8, 9]]) {
    essence.suivre({ etat });
    vue.passer(1440);
    [reveils, images] = uneSeconde();
    assert.ok(images >= moins && images <= plus && reveils <= images + 1, `l’essence, ${etat} : ${reveils} réveils, ${images} images`);
  }
});

test('une animation sans fin est calée sur les créneaux, de moins d’un créneau ; une qui finit reste comme elle est', () => {
  const une = (iterations, startTime, delay) => {
      const animation = { startTime, delay, effect: { getTiming: () => ({ iterations, delay: animation.delay }), updateTiming: neuf => (animation.delay = neuf.delay) } };
      return (caler(animation), animation.delay);
    },
    reste = heure => ((heure % PAS) + PAS) % PAS;
  for (const [debut, retard] of [[12.5, 0], [1234.567, -200], [99.99, -800]]) {
    const neuf = une(Infinity, debut, retard);
    assert.ok(Math.min(reste(debut + neuf), PAS - reste(debut + neuf)) < 0.01, String(neuf));
    assert.ok(neuf <= retard && retard - neuf < PAS);
  }
  assert.equal(une(1, 12.5, 0), 0);
  assert.equal(une(Infinity, null, -200), -200);
});

test('toute animation sans fin d’une feuille de style est en steps(), chacun de ses pas sur un créneau (30 par seconde au plus)', async () => {
  const fautes = [];
  let vues = 0;
  for (const nom of (await readdir(new URL('../public/', import.meta.url), { recursive: true })).map(nom => nom.replaceAll('\\', '/')).filter(nom => nom.endsWith('.css') && !nom.startsWith('vendor/'))) {
    // Les images-clés d'abord, mises de côté : il reste les règles.
    const images = new Map();
    const feuille = (await lire(nom))
      .replace(/\/\*[\s\S]*?\*\//g, '')
      .replace(/@keyframes\s+([\w-]+)\s*\{((?:[^{}]*\{[^{}]*\})*)\s*\}/g, (_, anim, corps) => {
        const places = [...corps.matchAll(/([^{}]+)\{/g)].flatMap(([, liste]) => liste.split(',').map(un => ({ from: 0, to: 1 })[un.trim()] ?? parseFloat(un) / 100));
        images.set(anim, [...new Set([0, 1, ...places])].sort((a, b) => a - b));
        return '';
      });
    const regles = [...feuille.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map(([, qui, corps]) => ({ qui: qui.trim(), corps })),
      lue = (corps, propriete) => corps.match(new RegExp('(?:^|;)\\s*' + propriete + ':\\s*([^;]+)'))?.[1].trim(),
      duree = texte => {
        const [, calc, sur, nombre, unite] = texte.match(/calc\(\s*([\d.]+)s\s*\/\s*([\d.]+)\s*\)|(?:^|\s)([\d.]+)(m?s)\b/) ?? [];
        return calc ? (1000 * calc) / sur : nombre * (unite === 's' ? 1000 : 1);
      },
      pas = texte => Number(texte?.match(/steps\(\s*(\d+)/)?.[1]);
    for (const { qui, corps } of regles) {
      if (/animation-iteration-count:\s*infinite/.test(corps)) fautes.push(`${nom} : ${qui} : écrivez-la en « animation: »`);
      const animation = lue(corps, 'animation');
      if (!animation || !/\binfinite\b/.test(animation)) continue;
      const laquelle = [...images.keys()].find(anim => animation.split(/\s+/).includes(anim));
      // La règle, et ce que d'autres lui changent (« :nth-child »).
      for (const autre of [{ qui, corps }, ...regles.filter(une => une.qui.startsWith(qui + ':nth-child'))]) {
        vues++;
        const temps = duree(lue(autre.corps, 'animation-duration') ?? animation),
          n = pas(lue(autre.corps, 'animation-timing-function') ?? animation),
          places = images.get(laquelle);
        if (!n) fautes.push(`${nom} : « ${laquelle} » (${autre.qui}) n'est pas en steps()`);
        else if (places.some((place, i) => i && Math.abs(Math.round(((place - places[i - 1]) * temps) / n / PAS) * PAS - ((place - places[i - 1]) * temps) / n) > 0.05 || (i && ((place - places[i - 1]) * temps) / n < PAS - 0.05)))
          fautes.push(`${nom} : « ${laquelle} » (${autre.qui}) : ses pas ne tombent pas sur les créneaux (${temps} ms, steps(${n}))`);
      }
    }
  }
  assert.ok(vues >= 18, `${vues} animations sans fin lues`);
  assert.deepEqual(fautes, []);
});
