/**
 * La peinture du logo vivant (axo.mjs), dans une toile 2D : rien n'est demandé à la carte graphique. Il se dessine d'abord en
 * chaleur (0, métal noir ; 1, allumé), puis chaque point prend sa couleur : la tête ivoire, les branchies un ton en dessous. Une case de
 * la tête qui s'allume a d'abord le ton des branchies : ce qui entre par elles devient la tête. Les couleurs du fond d'Axolithe ne
 * viennent que quand il demande, puis s'en vont.
 */
import './forme.js';
import { S, cl, has, mix, vers } from './axo.mjs';
import { entre, octets, oklab } from './tons.mjs';

const { CALES, ESSENCE, TONS, forme, tracer } = globalThis.AXO,
  NOIR = '#17171f',
  // Ce qui vient de s'éteindre ou de bouger refroidit en autant de secondes.
  TRAINE = 0.3,
  // En chaleurs, et en couleurs du fond, de haut en bas.
  CRANS = 64;

// ---- les tons
const rampe = faire => Array.from({ length: CRANS }, (_, i) => octets(faire(i / (CRANS - 1)))),
  noir = oklab(NOIR),
  branchie = oklab(TONS.branchie),
  essence = ESSENCE.map(oklab);
const BRANCHIE = rampe(h => entre(entre(noir, branchie, 0.12), branchie, S(h))),
  TETE = rampe(h => (h < 0.55 ? entre(noir, branchie, S(h / 0.55)) : entre(branchie, oklab(TONS.tete), S((h - 0.55) / 0.4)))),
  FOND = rampe(t => {
    const x = t * (essence.length - 1),
      k = Math.min(essence.length - 2, Math.floor(x));
    return entre(essence[k], essence[k + 1], x - k);
  });

// ---- un plan par taille, calé sur les pixels
const plans = new Map();
/** Pour un logo de `taille` à l'écran, dans `px` vrais pixels : le dessin de ces pixels, sinon celui de sa taille, agrandi. */
function planDe(taille, px) {
  const cote = CALES.includes(px) ? px : taille;
  if (plans.has(cote)) return plans.get(cote);
  const { tete, branchies } = forme(cote),
    p = tete.h / 3,
    milieu = tete.y + tete.h / 2,
    plan = {
      cote,
      tete,
      p,
      milieu,
      contour: new Path2D(tracer(tete)),
      branchies: branchies.map((b, i) => ({ j: i - 1, contour: new Path2D(tracer(b)) })),
      // Les cases où la tête se défait : deux colonnes de trois. `o` : l'ordre où elles se posent.
      cases: [0, 1].flatMap(i => [-1, 0, 1].map(j => ({ i, j, n: 3 * i + j + 1, x: tete.x + p * (i + 0.5), y: milieu + p * j, o: 0.31 * i + 0.38 * has(3 * i + j + 1, 21) }))),
    };
  plans.set(cote, plan);
  return plan;
}

// ---- la chaleur
// Une case qui cherche est froide, chacune à sa façon ; posée, elle est allumée.
const froideur = (m, n, pas) => 1 - m * (0.2 + 0.34 * has(n, pas, 31)),
  // La taille d'une case qui cherche, en part de sa place : plus souvent petite que grande.
  CHERCHE = [0.42, 0.42, 0.75, 0.75];

/** Le logo en chaleur : dans le rouge, la chaleur ; dans le bleu, ce qui est de la tête. */
function chauffer(c, px, plan, a) {
  const { cote, tete, p } = plan,
    s = (plan.ech = px / cote),
    un = cote / 100,
    lit = a.calme ? 0 : a.lec * a.trav,
    sAllume = a.ouvre < 9;
  // Penché, il dépasserait de sa place : il se fait un peu plus petit le temps du geste.
  const echelle = s * (1 - 0.5 * Math.abs(a.pen)),
    cos = echelle * Math.cos(a.pen),
    sin = echelle * Math.sin(a.pen),
    [x0, y0] = [0.52 * cote, 0.5 * cote],
    base = () => c.setTransform(cos, sin, -sin, cos, s * x0 - cos * x0 + sin * y0, s * y0 - sin * x0 - cos * y0),
    gris = (h, bleu) => `rgb(${Math.round(255 * cl(h))},0,${bleu})`,
    chaleur = (h, eclat) => Math.max(h * (1 - 0.66 * lit), eclat);
  // La lecture : sur chaque rangée, des traits de lumière filent des branchies jusqu'où la tête est lue.
  const loin = tete.x + tete.l * a.avance + 10 * un,
    traits = (contour, rang, bleu) => {
      if (lit <= 0.02) return;
      for (const h of [0, 1]) {
        const o = a.cl + has(rang, 3) + h * 0.5,
          x = mix(-8 * un, loin + 14 * un, o - Math.floor(o)),
          large = 34 * un,
          trait = c.createLinearGradient(x - large, 0, x + 5 * un, 0);
        for (const [ou, force] of [[0, 0], [0.35, 0.3], [0.84, 1], [1, 0]]) trait.addColorStop(ou, `rgba(255,0,${bleu},${force})`);
        c.save();
        c.clip(contour);
        base();
        c.globalAlpha *= lit;
        c.fillStyle = trait;
        c.fillRect(x - large, -cote, large + 5 * un, 3 * cote);
        c.restore();
      }
    };

  c.setTransform(1, 0, 0, 1, 0, 0);
  c.clearRect(0, 0, px, px);
  c.globalAlpha = 1;
  base();
  if (!a.calme && (a.trav > 0.01 || (a.ouvre > 0.84 && a.ouvre < 1.8))) {
    c.save();
    c.clip(plan.contour);
    if (sAllume) {
      c.globalAlpha = 1 - S((a.ouvre - 0.8) / 0.3);
      c.fillStyle = gris(0, 255);
      c.fill(plan.contour);
      c.globalAlpha = 1;
    }
    for (const q of plan.cases) {
      const [defaite, eclat, jour] = a.laCase(q);
      if (jour < 0.01) continue;
      const temps = a.tb + (sAllume ? a.ouvre * 11 : 0) + has(q.n, 22) * 5,
        n = Math.floor(temps),
        taille = quand => CHERCHE[(has(q.n, quand, 23) * CHERCHE.length) | 0],
        cherche = p * mix(1.05, mix(taille(n), taille(n + 1), S((temps - n) / 0.55)) * mix(1, 0.8, a.lec), defaite),
        k = defaite > 0.02 ? Math.max(1 / s, p - (2 * Math.round(((p - cherche) * s) / 2)) / s) : p + 2 / s,
        carre = new Path2D();
      carre.rect(q.x - k / 2, q.y - k / 2, k, k);
      c.fillStyle = gris(chaleur(Math.min(jour, defaite > 0.001 ? froideur(defaite, q.n, Math.floor(temps * 0.5)) : 1), eclat), 255);
      c.fill(carre);
      traits(carre, q.j + 2, 255);
    }
    c.restore();
  } else {
    c.fillStyle = gris(chaleur(a.jour(null), 0), 255);
    c.fill(plan.contour);
  }
  // Elles bougent d'un nombre entier de pixels : elles restent nettes.
  const dy = Math.round(a.monte() * px) / s;
  for (const { j, contour } of plan.branchies) {
    base();
    c.translate(0, dy);
    c.fillStyle = gris(chaleur(...a.laBranchie(j)), 0);
    c.fill(contour);
    traits(contour, j + 2, 0);
  }
}

// ---- la couleur
const memoires = new WeakMap();
/** Ce qu'une toile garde d'une image à l'autre : son brouillon, ce qui refroidit, la couleur qui vient ou s'en va. */
function memoireDe(toile, contexte, px, t) {
  let m = memoires.get(toile);
  if (m?.px === px) return m;
  const brouillon = document.createElement('canvas');
  brouillon.width = brouillon.height = px;
  m = { px, t, essence: 0, brouillon: brouillon.getContext('2d', { willReadFrequently: true }), garde: new Float32Array(px * px), image: contexte.createImageData(px, px) };
  memoires.set(toile, m);
  return m;
}

/** Peint le logo `a` dans `toile`, de `px` vrais pixels de côté ; `taille`, la sienne à l'écran. */
export function sur(toile, px, taille, a) {
  const c = toile.getContext('2d'),
    plan = planDe(taille, px),
    m = memoireDe(toile, c, px, a.t);
  chauffer(m.brouillon, px, plan, a);
  const chaud = m.brouillon.getImageData(0, 0, px, px).data,
    { garde } = m,
    d = m.image.data,
    { tete, milieu, cote, ech } = plan,
    dt = cl(a.t - m.t, 0, 0.1),
    reste = a.calme ? 0 : Math.exp(-dt / TRAINE),
    vu = (1 - 0.52 * a.eteint) * (a.ouvre < 0.3 ? S(a.ouvre / 0.3) : 1),
    veut = a.e === 'demande' ? 1 : 0;
  m.t = a.t;
  m.essence = a.calme ? veut : vers(m.essence, veut, dt, 5);
  for (let j = 0, i = 0; j < px; j++) {
    const y = (j + 0.5) / ech;
    for (let k = 0; k < px; k++, i++) {
      const q = i * 4,
        couvert = chaud[q + 3] / 255,
        h = chaud[q] / 255,
        w = (garde[i] = Math.max(couvert * h, garde[i] * reste)),
        traine = w - couvert * h,
        dedans = couvert > 0.004;
      if (!dedans && traine < 0.03) {
        d[q + 3] = 0;
        continue;
      }
      const x = (k + 0.5) / ech,
        surTete = dedans && chaud[q + 2] > 127,
        cran = Math.min(CRANS - 1, ((dedans ? h : 0.25 + 0.6 * w) * (CRANS - 1) + 0.5) | 0),
        ton = (surTete ? TETE : BRANCHIE)[cran];
      let feu = 0;
      if (dedans && a.reflets.length) {
        const ou = ((100 * x) / cote - 3.7) / 92.3 + (50 - (100 * y) / cote) * 0.0034;
        for (const [centre, force, large] of a.reflets) {
          const e = (ou - centre) / (large * 1.25);
          if (e * e < 9) feu += force * Math.exp(-e * e);
        }
        feu = Math.min(0.55, feu * 0.5) * h;
      }
      const colore = m.essence > 0.01 && !surTete ? m.essence * (dedans ? 0.15 + 0.85 * h : 0.6) : 0,
        fond = colore && FOND[Math.min(CRANS - 1, Math.max(0, (((0.08 * x) / cote + (0.94 * (y - milieu + tete.l)) / tete.h) * CRANS) | 0))];
      for (let z = 0; z < 3; z++) {
        const v = colore ? mix(ton[z], fond[z], colore) : ton[z];
        d[q + z] = v + (255 - v) * feu;
      }
      d[q + 3] = 255 * Math.max(couvert, a.calme ? 0 : Math.min(1, w * 1.1) * Math.min(1, traine * 5) * 0.6) * vu;
    }
  }
  c.setTransform(1, 0, 0, 1, 0, 0);
  c.putImageData(m.image, 0, 0);
}
