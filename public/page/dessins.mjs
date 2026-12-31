/** Les dessins de la page : un élément, une icône d'`index.html`. */
export { icone as icon } from '../composants/noeud.mjs';

export function node(tag, className, text) {
  const result = document.createElement(tag);
  if (className) result.className = className;
  if (text !== undefined) result.textContent = text;
  return result;
}
