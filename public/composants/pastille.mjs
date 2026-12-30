/**
 * Une pastille de couleur (pastille.css) : sa couleur d'aujourd'hui et son nom ; un clic ouvre le choix de couleur du système.
 *
 *   const fond = pastille({ nom: 'Fond', essayer: valeur => …, choisir: valeur => … });
 *   fond.dire({ valeur: '#ff0000', alpha: 1, raison: '' });
 *
 * `essayer` : pendant qu'il choisit ; `choisir` : quand il a choisi. Impossible, elle est grisée, sa raison dans sa bulle.
 */
import { eteindre, noeud } from './noeud.mjs';

export function pastille({ nom, essayer, choisir }) {
  const champ = noeud('input', { type: 'color', 'aria-label': nom }),
    couleur = noeud('i', { classe: 'pastille-couleur', 'aria-hidden': 'true' }),
    element = noeud('label', { classe: 'neuf pastille' }, couleur, noeud('span', { texte: nom }), champ);
  champ.oninput = () => {
    couleur.style.background = champ.value;
    couleur.classList.remove('vide');
    essayer(champ.value);
  };
  champ.onchange = () => choisir(champ.value);
  /** `alpha` à 0 : rien n'est peint. */
  element.dire = ({ valeur, alpha = 1, raison = '' }) => {
    champ.value = valeur;
    champ.disabled = Boolean(raison);
    couleur.style.background = alpha ? valeur : '';
    couleur.classList.toggle('vide', !alpha);
    eteindre(element, raison);
  };
  return element;
}
