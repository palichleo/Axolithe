/** Reprendre une vidéo faite : quelqu'un d'autre, un autre angle, un mouvement plus fluide. */
import { I, R, VIOLET, ciel } from './grille.mjs';
import { trait } from './ecrit.mjs';
import { COTE, FACE, ROBOT, chemin, marcheur } from './monde.mjs';

/** Les mêmes pas, un autre personnage. */
export const remplacer = {
  duree: 6,
  fixe: 0.1,
  f(g, t) {
    const m = Math.floor(g.L / 2);
    chemin(g, t, 0, m);
    chemin(g, t, m, g.L - m);
    marcheur(g, COTE, t, Math.round(m / 2) - 4);
    marcheur(g, ROBOT, t, m + Math.round((g.L - m) / 2) - 4);
    trait(g, m);
  },
};
/** La même promenade, vue de face. */
export const angle = {
  duree: 6,
  fixe: 0.1,
  f(g, t) {
    const m = Math.floor(g.L / 2),
      l = g.L - m,
      c = m + l / 2;
    chemin(g, t, 0, m);
    marcheur(g, COTE, t, Math.round(m / 2) - 4);
    g.dans(m, 0, l, R, () =>
      g.tout((X, y) => {
        const x = X + 0.5 - c,
          pres = 12 + 1.2 * Math.sin(x * 0.3 + 1),
          large = 2 + (y - 11) * 1.25;
        if (y >= 12 && Math.abs(x) < large)
          return Math.floor((y - 11) ** 1.5 * 0.6 - t * 5 + 90) % 4 === 0 ? [92, 66, 128] : [30, 26, 66];
        if (y > pres) return [40, 34, 92];
        return y > 9.6 + 1.7 * Math.sin(x * 0.24 + 3) ? [62, 46, 122] : ciel(y / 14);
      }),
    );
    marcheur(g, FACE, t, Math.round(c) - 4);
    trait(g, m);
  },
};
/** La même balle : saccadée en haut, fluide en bas. */
export const fluide = {
  duree: 4,
  fixe: 2.2,
  f(g, t) {
    const u = (t / 4) % 1,
      n = 7,
      haut = v => 6 - Math.abs(Math.sin(v * 3 * Math.PI)) * (6 - v * 2.4);
    const voie = (y0, k, part) =>
      g.dans(0, y0, g.L, 10, () => {
        g.tout((x, y) => (y === y0 + 9 ? [92, 66, 128] : ciel(0.06 + ((y - y0) / 10) * 0.6)));
        const balle = (v, c) => {
          const x = Math.round(3 + v * (g.L - 9)),
            y = Math.round(y0 + haut(v));
          g.r(x, y, 3, 3, c);
        };
        for (let i = 0; i <= part; i++) balle(i / part, i / part <= k + 1e-6 ? VIOLET : [58, 52, 128]);
        balle(k, I);
      });
    voie(0, Math.min(n - 1, Math.floor(u * n)) / (n - 1), n - 1);
    voie(10, u, 40);
  },
};
