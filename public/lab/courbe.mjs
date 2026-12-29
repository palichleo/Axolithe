/** La qualité à chaque valeur d'un réglage, au-dessus de sa glissière. Elle ne vient que quand on y touche (reglages.css). */
import { trait } from './trait.mjs';

const [LARGE, HAUT, AIR] = [100, 34, 2];

export function laCourbe() {
  const aire = trait('path', { class: 'lab-aire' }),
    ligne = trait('path', { class: 'lab-trace' });
  return {
    element: trait('svg', { class: 'lab-courbe', viewBox: `0 0 ${LARGE} ${HAUT}`, preserveAspectRatio: 'none', 'aria-hidden': 'true' }, aire, ligne),
    /** `hauteurs` : de 0 à 1, une par valeur ; null là où il ne tient pas. */
    montrer(hauteurs) {
      const points = hauteurs.flatMap((hauteur, i) => (hauteur === null ? [] : [[(LARGE * i) / Math.max(1, hauteurs.length - 1), HAUT - (HAUT - AIR) * hauteur]])),
        trace = points.map(([x, y]) => `L${x.toFixed(2)} ${y.toFixed(1)}`).join(''),
        depart = points.length ? `M${points[0][0].toFixed(2)} ${HAUT}` : '';
      ligne.setAttribute('d', depart + trace);
      aire.setAttribute('d', points.length ? `${depart}${trace}L${points.at(-1)[0].toFixed(2)} ${HAUT}Z` : '');
    },
  };
}
