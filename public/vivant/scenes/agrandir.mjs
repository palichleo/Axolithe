/** Agrandir : la même vue, gros carrés d'un côté du trait, fine de l'autre. Dessinée à toute taille. */
import { EAU, GRIS, I, LUNE, R, borne, ciel, fois, mele, plus } from './grille.mjs';

/** La même vue, gros carrés d'un côté du trait, fine de l'autre ; le trait va et vient. `vue(u, v)` : la couleur d'un point. */
function agrandir(g, t, vue) {
  const gros = g.H / 10,
    k = Math.round(g.L * (0.5 + 0.36 * Math.sin((t / 6) * 6.283))),
    l = g.L / g.H,
    e = Math.max(1, Math.round(g.H / R)),
    lire = (x, y) => vue(0.5 + (x / g.L - 0.5) * l, y / g.H),
    // (Un gros carré n'a qu'une couleur : lue une fois.)
    lus = new Map();
  g.tout((X, Y) => {
    if (X >= k) return lire(X + 0.5, Y + 0.5);
    const a = Math.floor(X / gros),
      b = Math.floor(Y / gros),
      cle = b * g.L + a;
    if (!lus.has(cle)) lus.set(cle, lire((a + 0.5) * gros, (b + 0.5) * gros));
    return lus.get(cle);
  });
  g.r(k - Math.floor(e / 2), 0, e, g.H, I);
}
/** Une vue qui ne bouge pas : ses points gardés d'une image à l'autre, tant que la place est la même. */
function gardee(vue) {
  const lus = new Map();
  return (u, v) => {
    const cle = Math.round(u * 1e4) * 1e5 + Math.round(v * 1e4);
    let couleur = lus.get(cle);
    if (couleur) return couleur;
    if (lus.size > 60_000) lus.clear();
    couleur = vue(u, v);
    lus.set(cle, couleur);
    return couleur;
  };
}
/** Le portrait d'un chat, à toute taille (`u`, `v` : de 0 à 1). */
function portrait(u, v) {
  const x = (u - 0.5) * 2,
    y = (v - 0.56) * 2,
    fond = ciel(0.1 + v * 0.75);
  const oreille = c => {
      const a = Math.abs(x - c * 0.46),
        h = (y + 0.92) / 0.5;
      return h > 0 && h < 1.2 && a < 0.3 * h * 0.75;
    },
    dedans = c => {
      const a = Math.abs(x - c * 0.46),
        h = (y + 0.76) / 0.5;
      return h > 0 && h < 0.7 && a < 0.16 * h;
    };
  const tete = Math.hypot(x / 0.78, (y - 0.02) / 0.64) < 1;
  if (tete || oreille(-1) || oreille(1)) {
    if (!tete && (dedans(-1) || dedans(1))) return [220, 150, 176];
    for (const c of [-1, 1]) {
      const d = Math.hypot((x - c * 0.33) / 0.17, (y + 0.02) / 0.15);
      if (d < 1) return Math.hypot((x - c * 0.33 - 0.03) / 0.07, (y + 0.02) / 0.12) < 1 ? [18, 14, 34] : EAU;
      if (Math.abs(y - 0.3 - c * (x - c * 0.5) * 0.12) < 0.018 && Math.abs(x) > 0.36 && Math.abs(x) < 0.72)
        return [150, 132, 150];
    }
    if (Math.abs(x) < 0.09 - (y - 0.2) * 0.7 && y > 0.2 && y < 0.32) return [226, 140, 168];
    if (y >= 0.32 && y < 0.46 && Math.abs(Math.abs(x) - 0.09 * Math.sin(((y - 0.32) / 0.14) * 1.57) * 1.6) < 0.03)
      return [92, 66, 96];
    return y > 0.42 + 0.12 * Math.cos(x * 5) ? I : mele(I, [206, 184, 200], borne(0.35 + 0.3 * y - 0.3 * x));
  }
  return Math.hypot(x, (y - 1.05) / 0.5) < 0.62 ? mele(I, [206, 184, 200], 0.35) : fond;
}
const dessine = gardee(portrait);
export const image = {
  duree: 6,
  fixe: 0,
  fin: 4,
  f(g, t) {
    agrandir(g, t, dessine);
  },
};
export const video = {
  duree: 6,
  fixe: 3,
  fin: 3,
  f(g, t) {
    const n = g.H / R,
      lx = (g.L / g.H) * R * 0.72;
    agrandir(g, t, (u, v) => {
      const x = (u - 0.5) * R + g.L / n / 2,
        y = v * R,
        bx = g.L / n / 2 + (t - 3) * 4.4,
        dx = x - bx,
        creux = 0.4 * Math.sin(t * 2.2),
        dy = y - creux;
      if (dy > 5 && dy < 11 && dx > 0.2 && dx < (dy - 5) * 0.75) return I;
      if (dy > 6 && dy < 11 && dx < -0.3 && dx > -(dy - 6) * 0.62) return [214, 196, 214];
      if (Math.abs(dx) < 0.18 && dy > 4.6 && dy < 11.6) return GRIS;
      if (dy > 11.5 && dy < 13.6 && Math.abs(dx) < 5.4 - (dy - 11.5) * 1.1) return EAU;
      if (y < 12) return Math.hypot(x - lx, y - 12) < 5 ? LUNE : ciel(y / 12);
      const w = (y - 12) / 8,
        c = fois(ciel(1 - w * 0.8), 0.36);
      if (Math.abs(x - lx) < 4.7 * (1 - w * 0.4) && Math.sin(y * 4.4 + x * 0.5 + t * 2.6) > 0)
        return plus(c, 92 * (1 - w * 0.6));
      return Math.sin(x * 0.45 + y * 3.1 + t * 1.6) > 0.95 ? plus(c, 34) : c;
    });
  },
};
