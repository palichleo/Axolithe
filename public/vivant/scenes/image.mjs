/** Créer une image, écrire dedans, la retoucher. */
import { EAU, I, NOIR, alea, doux, entre, fois } from './grille.mjs';
import { fenetre, mots, vient } from './ecrit.mjs';
import { mer, minet } from './monde.mjs';

/** Des mots, puis l'image se forme à côté. */
export const creer = {
  duree: 7,
  fixe: 6,
  f(g, t) {
    const c = 18,
      x = g.L - c - 3;
    mots(g, entre(t, 0.1, 1.7), 3, 6, x - 6, {
      lignes: [[0.6, 0.28], [0.34, 0.5], [0.46]],
      curseur: t < 1.9 && Math.floor(t * 3) % 2 === 0,
    });
    const k = doux(entre(t, 1.7, 4.4));
    g.dans(x, 1, c, c, () =>
      g.tout((X, Y) => {
        const h = alea(X, Y, 7);
        if (k <= h * 0.85) return t > 1.4 ? fois(I, 0.06 + 0.2 * alea(X, Y, Math.floor(t * 9))) : [18, 18, 17];
        return null;
      }),
    );
    const avant = g.px.slice();
    minet(g, x, 1, c, c);
    g.reprendre(avant, (X, Y) => k <= alea(X, Y, 7) * 0.85, [x, 1, x + c, c + 1]);
    g.cadre(x - 1, 0, c + 2, 20, k >= 1 ? I : [70, 68, 64]);
  },
};
/** Une affiche, son titre lettre à lettre. */
export const affiche = {
  duree: 7,
  fixe: 5,
  f(g, t) {
    const L = Math.min(g.L - 6, 46),
      x = Math.round((g.L - L) / 2),
      lettres = {
        N: ['i...i', 'ii..i', 'i.i.i', 'i..ii', 'i...i', 'i...i', 'i...i'],
        U: ['i...i', 'i...i', 'i...i', 'i...i', 'i...i', 'i...i', '.iii.'],
        I: ['iii', '.i.', '.i.', '.i.', '.i.', '.i.', 'iii'],
        T: ['iiiii', '..i..', '..i..', '..i..', '..i..', '..i..', '..i..'],
      };
    vient(
      g,
      doux(entre(t, 0.2, 1.8)),
      () =>
        fenetre(g, x, 0, L, 20, () => {
          mer(g, 0, { coin: x, lune: [L * 0.8, 12, 4] });
        }),
      { depuis: 'centre' },
    );
    let u = x + 5;
    [...'NUIT'].forEach((l, i) => {
      if (t > 1.9 + i * 0.35) g.dessin(lettres[l], u, 3, { i: I });
      u += lettres[l][0].length + 2;
    });
    if (t > 3.5) g.r(x + 5, 13, Math.round(24 * doux(entre(t, 3.5, 4.1))), 1, EAU);
  },
};
/** La même image, une chose changée, d'après les mots du bas. */
export const modifier = {
  duree: 7,
  fixe: 5,
  f(g, t) {
    const m = Math.floor(g.L / 2),
      k = doux(entre(t, 1.9, 3.7)) * (1 - entre(t, 6.5, 7));
    minet(g, 0, 0, m, 16);
    minet(g, m, 0, g.L - m, 16);
    const avant = g.px.slice();
    minet(g, m, 0, g.L - m, 16, { bonnet: 1, jour: 1 });
    g.reprendre(avant, (x, y) => alea(x, y, 3) >= k, [m, 0, g.L, 16]);
    g.r(m, 0, 1, 16, I);
    g.r(0, 16, g.L, 4, NOIR);
    mots(g, entre(t, 0.1, 1.7), 3, 18, g.L * 0.78, {
      lignes: [[0.24, 0.12, 0.34, 0.16]],
      curseur: t < 1.9 && Math.floor(t * 3) % 2 === 0,
    });
  },
};
