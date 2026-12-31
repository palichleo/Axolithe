/** Faire une vidéo, et ce qu'on lui demande : partir d'une image, suivre une caméra, garder des sujets, aller d'une image à l'autre, continuer. */
import { I, LUNE, MAUVE, NOIR, R, VIOLET, alea, borne, ciel, doux, entre, fois } from './grille.mjs';
import { etapes, fenetre, lecture, mots, vient } from './ecrit.mjs';
import { CHAT, COTE, FRIMOUSSE, HABITS, PELAGE, allure, chemin, marcheur, mer } from './monde.mjs';

/** Des mots, puis la mer prend leur place. */
export const creer = {
  duree: 8,
  fixe: 2.55,
  f(g, t) {
    mots(g, entre(t, 0.1, 1.7), 4, 6, g.L * 0.62, { curseur: t < 1.9 && Math.floor(t * 3) % 2 === 0 });
    vient(g, doux(entre(t, 1.7, 3.5)) * (1 - entre(t, 7.4, 8)), () => mer(g, t, { bateau: g.L * 0.72 - 40 + t * 5.4 }));
  },
};
/** Une image encadrée, « lecture », et elle vit. */
export const animer = {
  duree: 8,
  fixe: 1.6,
  f(g, t) {
    const k = doux(entre(t, 2.1, 3)),
      fin = 1 - doux(entre(t, 7.3, 7.9)),
      o = k * fin,
      mx = Math.round(((g.L - 34) / 2) * (1 - o)),
      my = Math.round(2 * (1 - o)),
      va = Math.max(0, t - 2.3);
    fenetre(
      g,
      mx - (o > 0.98 ? 1 : 0),
      my - (o > 0.98 ? 1 : 0),
      g.L - 2 * mx + (o > 0.98 ? 2 : 0),
      R - 2 * my + (o > 0.98 ? 2 : 0),
      () => mer(g, va, { bateau: g.L / 2 - 16 + va * 3.6, lune: [g.L / 2 + 10, 12, 4.6] }),
    );
    if (t > 0.9 && t < 2.1) {
      const m = Math.round(g.L / 2);
      for (let y = 3; y < 17; y++)
        for (let x = 0; x < g.L; x++) if (Math.hypot(x + 0.5 - m, y + 0.5 - 10) < 6) g.p(x, y, [14, 12, 24]);
      lecture(g, m - 2, 6);
    }
  },
};
/** Le regard glisse, puis monte. */
export const camera = {
  duree: 9,
  fixe: 2.35,
  f(g, t) {
    const va = doux(entre(t, 0.6, 3.6)) - doux(entre(t, 6.4, 8.8)),
      monte = doux(entre(t, 4.1, 5.5)) - doux(entre(t, 6.4, 8.8)),
      cx = va * 34,
      cy = monte * 6,
      moitie = g.L / 2;
    g.tout((x, Y) => {
      const y = Y - cy,
        X = x + cx * 1.5 + 6,
        n = Math.floor(X / 26),
        s = X - n * 26 - 6 - alea(n, 1, 8) * 6,
        cime = 6 + alea(n, 2, 8) * 4;
      if (y >= 18 || (y > cime && Math.abs(s) < 0.9 + ((y - cime) % 4) * 0.9 + (y - cime) * 0.16)) return [14, 15, 36];
      const m = x + cx * 0.6 - (moitie + 24),
        loin = 9 + 2.6 * Math.sin((x + cx * 0.25) * 0.17 + 1) + 1.4 * Math.sin((x + cx * 0.25) * 0.41),
        pres = 14 + 1.5 * Math.sin((x + cx * 0.6) * 0.2 + 3);
      if (y >= 7 && y < 11 && Math.abs(m - 5) < (y - 6) * 1.5) return MAUVE;
      if (y >= 11 && y < 17 && m >= 0.5 && m < 9.5)
        return m >= 2 && m < 4 && y < 14 && y >= 12 ? LUNE : m >= 6 && m < 8 && y >= 13 ? [44, 30, 74] : [128, 88, 160];
      if (y > pres) return [36, 31, 82];
      if (y > loin) return [62, 46, 122];
      return Math.hypot(x + Math.floor(cx * 0.06) - Math.floor(g.L * 0.3), Math.floor(y) - 4) < 3.7
        ? LUNE
        : alea(Math.floor(x + cx * 0.04), Math.floor(y + 40), 5) > 0.975
          ? fois(I, 0.6)
          : ciel(borne((y + 5) / 18));
    });
    for (const [x, y, a, b] of [
      [2, 1, 1, 1],
      [g.L - 3, 1, -1, 1],
      [2, 18, 1, -1],
      [g.L - 3, 18, -1, -1],
    ]) {
      for (let i = 0; i < 4; i++) g.p(x + a * i, y, I);
      for (let i = 0; i < 3; i++) g.p(x, y + b * i, I);
    }
    if (t > 0.6 && t < 3.6) {
      const x = g.L - 12;
      g.r(x, 5, 6, 1, I);
      for (let i = 1; i < 3; i++) for (const s of [-1, 1]) g.p(x + 5 - i, 5 + s * i, I);
    }
    if (t > 4.1 && t < 5.5) {
      g.r(moitie, 3, 1, 6, I);
      for (let i = 1; i < 3; i++) for (const s of [-1, 1]) g.p(moitie + s * i, 3 + i, I);
    }
  },
};
/** La suite s'ajoute au bout de la vidéo. */
export const prolonger = {
  duree: 8,
  fixe: 3.3,
  f(g, t) {
    const d = Math.round(g.L * 0.48),
      k = doux(entre(t, 1.4, 5)),
      b = Math.round(d + (g.L - d) * k),
      va = t * 4.6;
    g.dans(0, 0, b, 17, () => mer(g, t, { bateau: 3 + va }));
    g.tout((x, y) =>
      y < 17 && x >= b - 7 && x < b && alea(x, y, 4) < (x - b + 8) / 9 && k < 1
        ? alea(x, y, 6) > 0.5
          ? [38, 34, 74]
          : NOIR
        : null,
    );
    g.r(0, 17, g.L, 3, NOIR);
    g.r(0, 18, d, 1, I);
    g.r(d, 18, b - d, 1, VIOLET);
    g.r(d - 1, 17, 1, 3, I);
    if (k < 1) g.r(Math.min(g.L - 1, b), 0, 1, 17, k > 0 ? VIOLET : I);
  },
};
/** Deux portraits, et tous deux dans la même promenade. */
export const sujets = {
  duree: 6,
  fixe: 0.1,
  f(g, t) {
    const x = 17;
    chemin(g, t, x, g.L - x);
    marcheur(g, COTE, t, x + 6);
    g.dessin(CHAT[allure(t + 0.12)], x + 18, 10, HABITS);
    g.r(0, 0, x, R, NOIR);
    fenetre(g, 1, 0, 13, 9, () => {
      g.r(1, 0, 13, 9, [44, 40, 118]);
      g.dessin(COTE[0].slice(0, 8), 4, 1, HABITS);
    });
    fenetre(g, 1, 11, 13, 9, () => {
      g.r(1, 11, 13, 9, [96, 52, 132]);
      g.dessin(FRIMOUSSE, 3, 12, PELAGE);
    });
  },
};
/** La première image, la dernière, et le chemin entre elles ; en dessous, ses étapes. */
export const entreDeux = {
  duree: 7,
  fixe: 3.4,
  muette: true,
  f(g, t, { pas = 20 }) {
    const k = doux(entre(t, 0.8, 5.6)),
      a = 14,
      m = g.L - 2 * a - 8,
      vue = (x, l, v) =>
        mer(g, t * (v > 0 && v < 1 ? 1 : 0), {
          coin: x,
          horizon: 9,
          jour: 1 - v,
          lune: [l * (0.2 + 0.6 * v), 9 - 5.5 * Math.sin(v * 1.9), 2.4],
        });
    fenetre(g, 1, 1, a, 14, () => vue(1, a, 0), k <= 0 ? I : [120, 116, 110]);
    fenetre(g, g.L - a - 1, 1, a, 14, () => vue(g.L - a - 1, a, 1), k >= 1 ? I : [120, 116, 110]);
    g.dans(a + 4, 1, m, 14, () => vue(a + 4, m, k));
    etapes(g, pas, k, 1, 17, g.L - 2);
  },
};
