/** Le panneau de droite, le même pour tout ce qui s'y lit : un titre, ses phrases, un trait, des lignes ; une croix le ferme. */
import { boutonIcone } from '../../composants/bouton.mjs';
import { noeud } from '../../composants/noeud.mjs';

/** `nom` : lu à voix haute. `annonce` : ce qui y change se lit aussitôt. */
export function leCadre({ nom, id = null, annonce = false, fermer }, ...contenu) {
  const element = noeud('aside', { classe: 'lab-panneau', id, 'aria-label': nom, 'aria-live': annonce ? 'polite' : null }, ...contenu, boutonIcone({ icone: 'x', nom: 'Fermer', classe: 'lab-fermer', action: fermer }));
  return {
    element,
    ouvrir: oui => element.classList.toggle('vue', oui),
  };
}
