/** Les images qu'« Interpoler » montre : des vraies de la vidéo, et entre elles la place de celles qui viendront. */

/** Le temps que la bande couvre, en secondes : assez pour que le mouvement se voie d'une image à la suivante. */
const ETENDUE = 1;
/** Ce que porte la bande : vraie image, ou à venir. Trois vraies quand il n'en vient qu'une entre deux, sinon deux. */
export const cases = facteur => {
  const neuves = Array(Math.max(1, Math.round(facteur) - 1)).fill(false);
  return facteur > 2 ? [true, ...neuves, true] : [true, ...neuves, true, ...neuves, true];
};
/** L'instant de `nombre` images à intervalles égaux depuis `ici` ; jamais après la fin. */
export function instants(ici, nombre, duree) {
  const etendue = Math.min(ETENDUE, duree),
    debut = Math.max(0, Math.min(ici, duree - etendue));
  return Array.from({ length: nombre }, (_, rang) => debut + (etendue * (rang + 0.5)) / nombre);
}
