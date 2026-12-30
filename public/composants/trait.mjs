/** L'avancée d'un travail : un trait fin et gris, que l'ivoire remplit. Sans nombre à dire, un court segment y glisse (trait.css). */
import { noeud } from './noeud.mjs';

/** `nom` est lu à voix haute. `dire(0.4)` : 40 % ; `dire(null)` : ça travaille, rien ne se mesure. */
export function trait(nom) {
  const plein = noeud('i'),
    element = noeud('div', { classe: 'trait', role: 'progressbar', 'aria-label': nom, 'aria-valuemin': '0', 'aria-valuemax': '100' }, plein);
  return {
    element,
    dire(part) {
      const mesure = Number.isFinite(part),
        pourcent = mesure ? Math.min(1, Math.max(0, part)) * 100 : 0;
      if (mesure) {
        delete element.dataset.glisse;
        element.setAttribute('aria-valuenow', String(Math.round(pourcent)));
      } else {
        element.dataset.glisse = 'oui';
        element.removeAttribute('aria-valuenow');
      }
      plein.style.width = mesure ? `${pourcent.toFixed(1)}%` : '';
    },
  };
}
