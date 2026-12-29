/** Un dessin au trait, fait ici plutôt que dans index.html : il change avec ce qu'il montre, ou ne sert qu'à un endroit. */
const SVG = 'http://www.w3.org/2000/svg';
export function trait(balise, traits, ...enfants) {
  const element = document.createElementNS(SVG, balise);
  for (const [nom, valeur] of Object.entries(traits)) element.setAttribute(nom, valeur);
  element.append(...enfants);
  return element;
}
