/** Ce qui s'écrit, ce qui se forme, ce qui sépare. */
import { EAU, I, MAUVE, VIOLET, alea, borne } from './grille.mjs';

/** Des mots, en traits : trois lignes tapées l'une après l'autre. k : de 0 à 1. */
export function mots(
  g,
  k,
  x,
  y,
  l,
  { lignes = [[0.55, 0.3], [0.3, 0.2, 0.36], [0.42]], pas = 4, curseur = true } = {},
) {
  const total = lignes.reduce((n, morceaux) => n + morceaux.reduce((a, b) => a + b, 0), 0);
  let reste = k * total,
    bout = [x, y];
  lignes.forEach((morceaux, j) => {
    let u = x;
    morceaux.forEach((part, i) => {
      const vu = borne(reste / part),
        large = Math.round(part * l * vu);
      if (large > 0) {
        g.r(u, y + j * pas, large, 1, [VIOLET, I, EAU, MAUVE][(j * 2 + i) % 4]);
        bout = [u + large, y + j * pas];
      }
      reste = Math.max(0, reste - part);
      u += Math.round(part * l) + 2;
    });
  });
  if (curseur) g.r(bout[0] + 1, bout[1] - 1, 1, 3, I);
}
/** Le monde prend la place de ce qui était là, carré par carré, d'un bord à l'autre. */
export function vient(g, k, dessine, { depuis = 'droite', trame = 0.34 } = {}) {
  if (k <= 0) return;
  const avant = k < 1 ? g.px.slice() : null;
  dessine();
  if (!avant) return;
  const loin = (x, y) => (depuis === 'droite' ? 1 - x / g.L : Math.hypot(x / g.L - 0.5, (y / g.H - 0.5) * 0.6) * 1.7);
  g.reprendre(avant, (x, y) => loin(x, y) * (1 - trame) + alea(x, y, 3) * trame > k);
}
export const trait = (g, x) => g.r(x, 0, 1, g.H, I);
export const lecture = (g, x, y) => {
  for (let j = 0; j < 9; j++) g.r(x, y + j, 1 + (j < 5 ? j : 8 - j), 1, I);
};
export const fenetre = (g, x, y, l, h, dessine, c = I) => {
  g.dans(x + 1, y + 1, l - 2, h - 2, dessine);
  g.cadre(x, y, l, h, c);
};
/** Des étapes : autant de carrés que le modèle en fait. */
export function etapes(g, n, k, x, y, l) {
  const c = Math.max(1, Math.floor(l / n) - 1),
    a = x + Math.floor((l - n * (c + 1) + 1) / 2);
  for (let i = 0; i < n; i++) g.r(a + i * (c + 1), y, c, 2, i < Math.floor(k * n + 1e-6) ? I : [52, 50, 48]);
}
