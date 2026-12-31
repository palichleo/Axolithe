/** Les boutons de la bande du bas de la vue des prises (vue.css), pour ce qui n'est pas une prise : une maquette, une feuille de calcul. */
import { icone, noeud } from '../composants/noeud.mjs';

export function dessin(nom) {
  const svg = icone(nom);
  svg.setAttribute('class', 'icone media-glyph');
  return svg;
}
export function action({ id, mot, dit = mot, signe, geste, bout = false }) {
  const nom = noeud('span', { classe: 'media-action-name media-word', texte: mot }),
    marque = noeud('span', { classe: 'media-action-mark' }, signe);
  return noeud(
    'button',
    { type: 'button', classe: bout ? 'media-edge is-start' : 'media-action', data: { action: id }, title: dit, 'aria-label': dit.replace('\n', '. '), onclick: geste },
    marque,
    bout ? noeud('span', { classe: 'media-edge-word' }, nom) : nom,
  );
}
/** Indisponible : grisé, sa raison dans sa bulle et au clic. */
export function griser(element, mot, raison) {
  const dit = raison ? `${mot}\n${raison}` : mot;
  element.title = dit;
  element.setAttribute('aria-label', dit.replace('\n', '. '));
  element.setAttribute('aria-disabled', String(Boolean(raison)));
  element.classList.toggle('is-off', Boolean(raison));
}
