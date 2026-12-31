/**
 * Les pièces de la mascotte, et leurs contours. Le zéro est au bord gauche de sa tête, au milieu de la hauteur ; sa tête fait 92 de haut.
 * Ses trois rangées de carrés sont les trois branchies du logo (forme.js), un gros carré contre la tête, puis deux qui s'en vont.
 */
import '../forme.js';

export const RAYON = 46;
/** Le milieu du rond de sa tête, une fois allongée. */
export const CENTRE = 44;
/** Trois rangées de trois carrés : [x, y, côté]. */
export const RANGEES = [
  [[-16.8, -30.7, 26], [-40, -40.5, 14.4], [-56.5, -55, 8.6]],
  [[-16.8, 0, 26], [-42.5, -5, 14.4], [-61.5, -14.5, 8.6]],
  [[-16.8, 30.7, 26], [-40.5, 34, 14.4], [-59, 28.5, 8.6]],
];
/** Ses trois branchies, posées sur la tête : l'angle où chacune s'attache, vers où elle part, sa longueur. */
export const PETALES = [{ a: -46, r: -54, k: 1 }, { a: -13, r: -32, k: 1.04 }, { a: 21, r: -6, k: 0.98 }];

/** Les trois branchies du logo, à l'échelle de cette tête : la longueur, la hauteur, le milieu, le coin ; et leur écart à la tête. */
export const LOGO = (() => {
  const { tete, branchies } = globalThis.AXO.forme(100),
    k = RAYON / tete.l;
  return {
    ecart: k * (tete.x - branchies[0].x - branchies[0].l),
    branchies: branchies.map(b => ({ l: k * b.l, h: k * b.h, milieu: k * (b.y + b.h / 2 - tete.y - tete.l), coin: k * b.coin })),
  };
})();

export const net = v => v.toFixed(2);
// Le coin de sa tête.
const COIN = 4;
/** La tête, de la demi-lune du logo (`x` : 0) à la sienne (`x` : CENTRE). */
export function teteDe(x) {
  const c = Math.max(COIN, x),
    y = net(Math.sqrt(RAYON ** 2 - (c - x) ** 2));
  return `M${COIN} -${y}H${net(c)}A${RAYON} ${RAYON} 0 0 1 ${net(c)} ${y}H${COIN}Q0 ${RAYON} 0 ${RAYON - COIN}V${COIN - RAYON}Q0 -${RAYON} ${COIN} -${y}z`;
}
/** Un carré, par le milieu de son bord droit : arrondi de `a` à gauche, de `b` à droite. */
export function bloc(l, h, a, b) {
  const [haut, bas] = [-h / 2, h / 2].map(net),
    rond = `A${net(a)} ${net(a)} 0 0 1`;
  return `M${net(a - l)} ${haut}H${net(-b)}Q0 ${haut} 0 ${net(b - h / 2)}V${net(h / 2 - b)}Q0 ${bas} ${net(-b)} ${bas}H${net(a - l)}${rond} ${net(-l)} ${net(h / 2 - a)}V${net(a - h / 2)}${rond} ${net(a - l)} ${haut}z`;
}
// Une branchie posée à plat : la racine en 0, le bout en 50, pleine aux deux tiers. Ses largeurs, et les places où elle se mesure.
const [RACINE, VENTRE, BOUT] = [11.5, 17.6, 13.4],
  PLACES = Array.from({ length: 10 }, (_, i) => i / 9),
  demie = t => (t < 0.62 ? RACINE + (VENTRE - RACINE) * Math.sin(((t / 0.62) * Math.PI) / 2) : VENTRE + (BOUT - VENTRE) * (1 - Math.cos((((t - 0.62) / 0.38) * Math.PI) / 2))) / 2;
/** Une courbe qui passe par tous ces points. */
const courbe = points =>
  points.slice(1).map((v, i) => {
    const avant = points[Math.max(0, i - 1)],
      ici = points[i],
      apres = points[Math.min(points.length - 1, i + 2)];
    return 'C' + [ici[0] + (v[0] - avant[0]) / 6, ici[1] + (v[1] - avant[1]) / 6, v[0] - (apres[0] - ici[0]) / 6, v[1] - (apres[1] - ici[1]) / 6, ...v].map(net).join(' ');
  }).join('');
/** Une branchie, cambrée de `cambre`. */
export function petale(cambre) {
  const haut = [],
    bas = [];
  for (const t of PLACES) {
    const [dx, dy] = [48 * (1 - 2 * t) + 100 * t, 2 * cambre * (1 - 2 * t)],
      long = Math.hypot(dx, dy),
      [x, y] = [48 * t * (1 - t) + 50 * t * t, 2 * cambre * t * (1 - t)],
      [ex, ey] = [(dy / long) * demie(t), (-dx / long) * demie(t)];
    haut.push([x + ex, y + ey]);
    bas.unshift([x - ex, y - ey]);
  }
  const r = net(demie(1));
  return `M${haut[0].map(net).join(' ')}${courbe(haut)}A${r} ${r} 0 0 1 ${bas[0].map(net).join(' ')}${courbe(bas)}Z`;
}

let compte = 0;
/** Son dessin, vide : `corps.mjs` place les pièces dès sa première image. Sans filtre : des aplats et des dégradés, comme le logo. */
export function dessin() {
  const id = `mascotte-${++compte}`,
    fois = (n, faire) => Array.from({ length: n }, (_, i) => faire(i)).join(''),
    trait = 'fill="none" stroke-linecap="round"';
  return `<svg viewBox="-110 -82 220 164" aria-hidden="true"><defs>
<linearGradient id="${id}-l" data-p="lumiere" gradientUnits="userSpaceOnUse"><stop data-p="haut" offset="0"></stop><stop data-p="bas" offset="1"></stop></linearGradient>
${fois(3, i => `<linearGradient id="${id}-b${i}" gradientUnits="userSpaceOnUse" x1="4" y1="0" x2="50" y2="0"><stop data-p="racine" offset="0"></stop><stop data-p="bout" offset="1"></stop></linearGradient>`)}
<clipPath id="${id}-k"><path data-p="coupe"></path></clipPath></defs>
<g data-p="cadre" stroke="none">${fois(9, () => '<path data-p="carre"></path>')}${fois(3, i => `<path data-p="petale" fill="url(#${id}-b${i})" stroke="url(#${id}-b${i})" stroke-width="3" stroke-linejoin="round"></path>`)}
<g data-p="corps"><path data-p="tete" fill="url(#${id}-l)"></path><g data-p="visage" clip-path="url(#${id}-k)">${fois(2, () => '<g data-p="oeil"><circle r="1"></circle><circle data-p="eclat" r="0.27"></circle></g>')}${fois(2, () => `<path data-p="paupiere" ${trait}></path>`)}<path data-p="bouche" ${trait}></path><ellipse data-p="etonne" cx="46" cy="15.4" rx="3.4" ry="4.3"></ellipse></g></g></g></svg>`;
}
