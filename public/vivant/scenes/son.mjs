/** Ce qui s'entend : une musique, un bruitage, une voix. */
import { EAU, I, MAUVE, NOIR, VIOLET, alea, borne, fois, mele } from './grille.mjs';
import { COTE, HABITS, allure, chemin } from './monde.mjs';

/** Des notes que la lecture allume. */
export const musique = {
  duree: 6,
  fixe: 3.1,
  f(g, t) {
    const k = (t / 6) * g.L,
      notes = [];
    let x = 1,
      n = 6;
    for (let i = 0; x < g.L - 3; i++) {
      const l = 2 + Math.floor(alea(i, 1, 9) * 5);
      notes.push([x, 2 + n, l, i]);
      x += l + (alea(i, 2, 9) > 0.7 ? 2 : 1);
      n = borne(n + Math.round((alea(i, 3, 9) - 0.5) * 7), 0, 9);
    }
    for (let y = 1; y < 14; y += 2) g.r(0, y, g.L, 1, [17, 17, 18]);
    notes.forEach(([a, y, l, i]) => {
      const joue = k >= a && k < a + l + 1;
      g.r(a, y, l, 2, joue ? I : fois([VIOLET, EAU, MAUVE][i % 3], k > a ? 0.95 : 0.42));
      if (i % 3 === 0) g.r(a, Math.min(14, y + 5), l + 2, 1, fois(VIOLET, k > a ? 0.6 : 0.26));
    });
    g.r(Math.floor(k), 0, 1, 15, fois(I, 0.8));
    for (let i = 0; i < g.L; i += 2) {
      const h =
        1 +
        Math.round(
          2.4 * Math.abs(Math.sin(i * 1.7 + t * 5) * Math.cos(i * 0.6 - t * 3)) * Math.exp(-(((i - k) / 14) ** 2)),
        );
      g.r(i, 20 - h, 1, h, fois(I, 0.5 + 0.18 * h));
    }
  },
};
/** Des pas, et le bruit de chacun. */
export const bruitage = {
  duree: 6,
  fixe: 0.12,
  f(g, t) {
    const m = Math.floor(g.L / 2),
      u = (t * 4.5) % 2,
      f = u < 1 ? Math.exp(-u * 2.4) : 0;
    chemin(g, t, 0, g.L);
    g.r(0, 14, g.L, 6, NOIR);
    g.r(0, 13, g.L, 1, [92, 66, 128]);
    g.dessin(COTE[allure(t)], m - 4, allure(t), HABITS);
    for (let i = 0; i < g.L; i += 2) {
      const d = Math.abs(i - m) - u * 9,
        h = 1 + Math.round(4.6 * f * Math.exp(-(d * d) / 26) * (0.6 + 0.4 * alea(i, Math.floor(t * 9), 4)));
      g.r(i, 20 - h, 1, h, h > 1 ? I : [66, 63, 60]);
    }
  },
};
/** Quelqu'un parle, sa voix s'en va vers la droite. */
export const voix = {
  duree: 5,
  fixe: 1.3,
  f(g, t) {
    const dit = u =>
        Math.max(0, Math.sin(u * 7.3) * 0.6 + Math.sin(u * 12.1 + 1) * 0.5) * (Math.sin(u * 1.9) > -0.72 ? 1 : 0),
      v = dit(t),
      x = 11;
    g.tout((X, y) => {
      const a = X + 0.5 - x,
        b = y + 0.5 - 9;
      if (Math.hypot(a / 5.6, (b + 0.6) / 6.6) < 1) {
        if (b < -3 || (a < -3.4 && b < 2)) return HABITS.h;
        if ((Math.abs(a - 2.4) < 0.6 || Math.abs(a + 1.4) < 0.6) && Math.abs(b + 0.6) < 0.9) return HABITS.h;
        if (Math.abs(a - 0.6) < 1.9 && b > 2.2 && b < 2.9 + v * 2.2) return [96, 40, 74];
        return HABITS.f;
      }
      if (Math.hypot(a / 9.5, (b - 11) / 5.4) < 1) return MAUVE;
      return null;
    });
    for (let i = 0; i * 2 + 24 < g.L - 2; i++) {
      const h = dit(t - i * 0.055) * 7.5 * Math.exp(-i * 0.035) + 0.6;
      g.r(24 + i * 2, Math.round(10 - h), 1, Math.max(1, Math.round(h * 2)), mele(I, MAUVE, borne(i / 22)));
    }
  },
};
