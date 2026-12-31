/**
 * Paramètres › Lab : la page entière, devant le faux serveur (lab-serveur.mjs), dans une petite page d'essai. La carte graphique y est une
 * doublure : elle compte les images et ne dessine rien ; tout le reste est le vrai code, la caméra et les gestes compris.
 */
import { setupLab } from '../../public/lab/lab.mjs';
import { CHAT, GO, REPOS } from './lab-serveur.mjs';
import { attendre, poserPage } from './page.mjs';
import { blocsDEssai } from './blocs.mjs';

const [LARGE, HAUT] = [1032, 680];
/** Une espace insécable se lit comme une autre. */
export const lu = element => element.textContent.replaceAll('\u00a0', ' ');

/**
 * Ce qu'une carte graphique répond ; `images` : combien de fois la ville s'est dessinée ; `perdue` : elle a tout repris ; `tours` : ce qu'elle
 * a reçu des tours, treize nombres chacune (scene/nuanceurs.mjs, `BLOC`).
 */
function doublure() {
  const compte = { images: 0, perdue: false, tours: [] },
    gl = new Proxy(
      {},
      {
        get: (_, nom) =>
          nom === 'isContextLost' ? () => compte.perdue
          : nom === 'getExtension' ? () => ({ loseContext: () => (compte.perdue = true) })
          : nom === 'clear' ? () => compte.images++
          : nom === 'bufferData' ? (_, nombres) => (compte.tours = nombres)
          : nom === 'bufferSubData' ? (_, __, nombres) => (compte.tours = nombres)
          : nom.toUpperCase() === nom ? 1
          : () => ({}),
      },
    );
  return { gl, compte };
}

/**
 * `reponses` : par route, la réponse, ou une fonction de la demande ; `f.refus[route]` : `{ message, code }`. `mouvement` : l'utilisateur en
 * veut. `sansCarte` : pas de WebGL2. `vues` : ce qu'il a déjà vu. Rend de quoi lire la page et y faire des gestes.
 */
export async function monter(t, reponses, { mouvement = false, sansCarte = false, vues = ['lab-analyse', 'lab-resultat'], choisi = '', blocs = {} } = {}) {
  const { passer } = poserPage(t),
    avant = Object.fromEntries(['ResizeObserver', 'requestAnimationFrame', 'cancelAnimationFrame', 'devicePixelRatio'].map(nom => [nom, globalThis[nom]])),
    images = [],
    observateurs = new Set(),
    touches = [],
    cartes = [],
    creer = document.createElement;
  t.after(() => Object.assign(globalThis, avant));
  Object.assign(globalThis, {
    devicePixelRatio: 1,
    requestAnimationFrame: suite => images.push(suite),
    cancelAnimationFrame: () => images.splice(0),
    matchMedia: () => ({ matches: !mouvement }),
    ResizeObserver: class {
      constructor(suite) {
        this.suite = suite;
      }
      observe(element) {
        observateurs.add(this);
        this.element = element;
      }
      disconnect() {
        observateurs.delete(this);
      }
    },
  });
  document.createElement = nom => {
    const element = creer(nom);
    if (nom !== 'canvas') return element;
    const { gl, compte } = doublure();
    if (!sansCarte) cartes.push(compte);
    return Object.assign(element, { offsetWidth: LARGE, offsetHeight: HAUT, getContext: () => (sansCarte ? null : gl), getBoundingClientRect: () => ({ left: 0, top: 0, width: LARGE, height: HAUT }) });
  };
  document.addEventListener = (nom, geste) => nom === 'keydown' && touches.push(geste);

  const page = document.createElement('div'),
    avance = document.createElement('span'),
    vus = new Set(vues),
    f = { page, avance, cartes, appels: [], refus: {}, changes: [], bulle: '', choisi, vus, reponses: { lab: { card: 24 * GO, files: [] }, 'generation/conversion': REPOS, 'lab/analysis': { state: 'idle', path: null, parts: [] }, ...reponses } };
  document.body.append(page, avance);
  f.lab = setupLab({
    page,
    avance,
    async api(route, demande) {
      f.appels.push([route, demande]);
      // (Il répond ce qu'il savait à la demande, même quand il tarde.)
      const reponse = f.reponses[route];
      await f.lent?.[route];
      if (f.refus[route]) throw Object.assign(new Error(f.refus[route].message), { code: f.refus[route].code });
      return { json: async () => structuredClone((typeof reponse === 'function' ? reponse(demande ?? {}) : reponse) ?? {}) };
    },
    choisir: async () => f.choisi,
    change: genre => f.changes.push(genre),
    blocs: (f.blocs = blocsDEssai(blocs, { appels: f.appels })),
    vues: { vue: nom => vus.has(nom), voir: nom => vus.add(nom) },
    bulles: { show: element => (f.bulle = element.dataset.tip.replaceAll('\u00a0', ' ')), hide: () => (f.bulle = '') },
  });
  /** La page prend (ou perd) sa place à l'écran. */
  f.placer = large => {
    page.offsetWidth = large;
    for (const un of [...observateurs]) un.suite();
  };
  f.un = selecteur => page.querySelector(selecteur);
  f.tous = selecteur => page.querySelectorAll(selecteur);
  f.toile = () => f.un('canvas');
  /** Laisse passer `secondes`, image par image ; rend combien s'en sont dessinées. */
  f.tourner = (secondes = 3) => {
    let dessinees = 0;
    for (let i = 0; i < secondes * 20 && images.length; i++, dessinees++) {
      passer(50);
      images.shift()(performance.now());
    }
    return dessinees;
  };
  /** La lumière où va chaque tour, une fois l'image dessinée. */
  f.lumieres = () => {
    f.tourner();
    const { tours } = f.cartes.at(-1);
    return Array.from({ length: tours.length / 13 }, (_, k) => +tours[k * 13 + 9].toFixed(2));
  };
  f.dit = () => f.un('.lab-dit').children.map(lu).join(' · ');
  f.gestes = () => f.un('.lab-actions').children.map(lu);
  f.bouton = mot => page.querySelectorAll('button').find(un => lu(un) === mot);
  f.passage = () => ({ allume: f.un('.lab-passage').classList.contains('reduit'), dit: lu(f.un('.lab-passage')) });
  f.depot = () => [lu(f.un('.lab-depot h3')), lu(f.un('.lab-depot p'))];
  f.panneau = () => f.tous('.lab-panneau').find(un => un.classList.contains('vue')) ?? null;
  /** Les réglages qui se voient, et leurs glissières. */
  f.reglages = () => f.tous('.lab-reglage').filter(un => !un.hidden);
  f.saisies = () => f.reglages().flatMap(un => un.querySelectorAll('input'));
  f.demandes = route => f.appels.filter(([sienne]) => sienne === route).map(([, demande]) => demande);
  f.regler = (rang, valeur) => {
    const saisie = f.saisies()[rang];
    saisie.value = String(valeur);
    saisie.oninput();
  };
  /** Une touche, pressée là (la page elle-même, d'ordinaire) ; vrai quand le Lab l'a prise. */
  f.touche = (key, target = page) => {
    const evenement = { key, target, preventDefault: () => (evenement.defaultPrevented = true) };
    for (const geste of touches) geste(evenement);
    return Boolean(evenement.defaultPrevented);
  };
  /** Un geste de la souris sur la toile, en pixels. */
  f.souris = (nom, x, y, plus = {}) => f.toile().dire(nom, { clientX: x, clientY: y, ...plus });
  f.cliquer = (x, y) => {
    f.souris('pointerdown', x, y);
    f.souris('pointerup', x, y);
  };
  Object.assign(f.un('.lab-scene'), { offsetWidth: LARGE, offsetHeight: HAUT });
  f.placer(LARGE);
  await f.lab.montrer();
  return f;
}
/** Le même, un modèle de chat déjà pris. */
export async function avecUnChat(t, modele, options, plus = {}) {
  const f = await monter(t, { 'lab/preview': modele, lab: { card: 24 * GO, files: [modele.file] }, ...plus }, options);
  await f.lab.prendre(CHAT);
  await attendre();
  return f;
}
