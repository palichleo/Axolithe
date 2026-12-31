/** Un objet en 3D : le bateau du petit monde, en cubes. À gauche ce qu'on donne (une photo, ou plusieurs), à droite l'objet qui tourne. */
import { EAU, GRIS, I, MAUVE, R, fois } from './grille.mjs';
import { fenetre } from './ecrit.mjs';

/** Les cubes du bateau, dans une boîte pleine : `x` et `y` de -LOIN à LOIN, `z` de 0 à HAUT - 1. */
const LOIN = 7,
  COTE = 2 * LOIN + 1,
  HAUT = 15,
  cubes = new Array(COTE * COTE * HAUT).fill(null),
  place = (x, y, z) => (z * COTE + y + LOIN) * COTE + x + LOIN,
  poser = (x, y, z, couleur) => (cubes[place(x, y, z)] = couleur);
// La coque, et son pont ; le mât ; la grande voile, la petite ; le fanion.
for (let z = 0; z < 3; z++)
  for (let x = -LOIN; x <= LOIN; x++)
    for (let y = -2; y <= 2; y++) {
      const bout = Math.abs(x) + (2 - z) > 7.5 ? 1 : 0,
        large = 2 - bout - (Math.abs(x) > 6 ? 1 : 0) - (z === 0 ? 1 : 0);
      if (Math.abs(y) <= large && Math.abs(x) <= 5 + z)
        poser(x, y, z, z === 2 && Math.abs(y) < 2 - bout && Math.abs(x) < 6 ? [150, 108, 128] : EAU);
    }
for (let z = 3; z < HAUT; z++) poser(0, 0, z, GRIS);
for (let z = 5; z < 14; z++) for (let x = 1; x <= Math.round((14 - z) * 0.72); x++) poser(x, 0, z, I);
for (let z = 5; z < 13; z++) for (let x = 1; x <= Math.round((13 - z) * 0.5); x++) poser(-x, 0, z, [214, 196, 214]);
poser(-1, 0, 14, MAUVE);
poser(-2, 0, 14, MAUVE);

/** D'où part un rayon (le bateau tient dans une boule de 11 cubes), et de combien il monte : son milieu. */
const DEPART = 13,
  MILIEU = 6.5,
  PENCHE = 0.42;
/**
 * Le bateau vu sous l'angle `a`, au milieu de (cx, cy) ; `e` : carrés de la toile par cube. Un rayon par carré, qui avance de cube en cube jusqu'au
 * premier posé. Que des nombres, dans la boucle : une image en fait des centaines de milliers de pas.
 */
function volume(g, a, cx, cy, e, { sol = true } = {}) {
  const ca = Math.cos(a),
    sa = Math.sin(a),
    cp = Math.cos(PENCHE),
    sp = Math.sin(PENCHE),
    dx = sa * cp,
    dy = -ca * cp,
    dz = -sp,
    [sx, sy, sz] = [dx, dy, dz].map(d => (d > 0 ? 1 : -1)),
    [tx, ty, tz] = [dx, dy, dz].map(d => Math.abs(1 / (d || 1e-9))),
    // Le dessus, puis les deux sortes de côtés, plus ou moins à l'ombre.
    ombres = [0.62 + 0.2 * Math.abs(ca), 0.72 + 0.16 * Math.abs(sa), 1],
    rayon = Math.ceil(11 * e);
  for (let Y = Math.floor(cy - rayon); Y < cy + rayon; Y++)
    for (let X = Math.floor(cx - rayon); X < cx + rayon; X++) {
      const u = (X + 0.5 - cx) / e,
        w = -(Y + 0.5 - cy) / e,
        ox = ca * u + sa * sp * w - dx * DEPART,
        oy = sa * u - ca * sp * w - dy * DEPART,
        oz = cp * w - dz * DEPART + MILIEU;
      let x = Math.floor(ox + 0.5),
        y = Math.floor(oy + 0.5),
        z = Math.floor(oz + 0.5),
        mx = (dx > 0 ? x + 0.5 - ox : ox - x + 0.5) * tx,
        my = (dy > 0 ? y + 0.5 - oy : oy - y + 0.5) * ty,
        mz = (dz > 0 ? z + 0.5 - oz : oz - z + 0.5) * tz,
        face = 2;
      while (z >= -1) {
        const dedans = x >= -LOIN && x <= LOIN && y >= -LOIN && y <= LOIN && z >= 0 && z < HAUT,
          cube = dedans ? cubes[(z * COTE + y + LOIN) * COTE + x + LOIN] : null;
        if (cube) {
          g.p(X, Y, fois(cube, ombres[face]));
          break;
        }
        if (mx < my && mx < mz) {
          face = 0;
          x += sx;
          mx += tx;
        } else if (my < mz && my <= mx) {
          face = 1;
          y += sy;
          my += ty;
        } else {
          face = 2;
          z += sz;
          mz += tz;
        }
      }
      // Rien touché : le sol, son ombre ronde.
      if (z < -1 && sol && Math.hypot(x / 9, y / 4.4) < 1) g.p(X, Y, [22, 21, 26]);
    }
}
function objet(g, t, vues) {
  const e = g.H / R,
    c = 17 * e,
    h = (vues.length > 1 ? 9 : 17) * e,
    x = 2 * e;
  vues.forEach((a, i) => {
    const y = Math.round(vues.length > 1 ? i * 11 * e : 1.5 * e);
    fenetre(g, x, y, c, Math.round(h), () => {
      g.r(x, y, c, Math.round(h), [38, 34, 92]);
      volume(g, a, x + c / 2, y + h / 2, (vues.length > 1 ? 0.5 : 0.86) * e, { sol: false });
    });
  });
  volume(g, 0.42 + (t / 8) * 6.283, x + c + (g.L - x - c) / 2, g.H / 2, 1.06 * e);
}
/** Plusieurs photos. */
export const vues = { duree: 8, fixe: 1, f: (g, t) => objet(g, t, [0.1, 1.45]) };
/** Une seule. */
export const seul = { duree: 8, fixe: 1, fin: 2, f: (g, t) => objet(g, t, [0.42]) };
