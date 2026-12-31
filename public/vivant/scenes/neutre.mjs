/** Une création dont on ne sait rien de plus : des carrés, et l'image qui s'y forme. */
import { alea, doux, entre, fois, I } from './grille.mjs';
import { mer } from './monde.mjs';

export const neutre = {
  duree: 7,
  fixe: 3,
  f(g, t) {
    const k = doux(entre(t, 0.4, 5)) * (1 - doux(entre(t, 6.4, 7)));
    mer(g, t);
    g.tout((x, y) => (alea(x, y, 7) * 0.9 >= k ? fois(I, 0.05 + 0.2 * alea(x, y, Math.floor(t * 7))) : null));
  },
};
