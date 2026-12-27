/**
 * « +2 −3 » : les lignes ajoutées et retirées d'une modification, chaque nombre dans sa couleur (compte.css). Sur
 * la ligne de la trace comme dans une bulle ; le texte ne change pas d'un signe.
 */
import { noeud } from './noeud.mjs';

/** Un morceau qui ne compte que des lignes : « +2 », « −3 », « +2 −3 ». */
const COMPTE = /^[+−]\d+( [+−]\d+)?$/;

/** Écrit `texte` dans `element` : parmi ses morceaux séparés par « · », ceux qui comptent des lignes se colorent. */
export function ecrireAvecSesComptes(element, texte) {
  const morceaux = texte.split(/( · )/);
  if (!morceaux.some(un => COMPTE.test(un))) element.textContent = texte;
  else
    element.replaceChildren(
      ...morceaux.flatMap(un =>
        COMPTE.test(un) ? un.split(/( )/).map(nombre => (nombre === ' ' ? nombre : noeud('span', { classe: nombre[0] === '+' ? 'compte-ajoute' : 'compte-retire', texte: nombre }))) : un,
      ),
    );
}
