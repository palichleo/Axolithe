/**
 * Où est la caméra, en trois mots : le côté, la hauteur, le plan. `dit` : ce mot s'écarte de l'ordinaire, il s'allume.
 * Dans le nom d'un angle, la hauteur et le plan ordinaires sont muets, ici non (places.mjs).
 */
import { angleOfPose } from '../../camera-gesture.mjs';
import { cameraSaid } from '../../camera.mjs';
import { PLACES } from '../places.mjs';

const nomDe = (liste, id) => liste.find(place => place.id === id).name;
/** Les trois mots d'une place de camera-gesture.mjs, `{ azimuth, elevation, distance }`. */
export function motsDeLaPlace(place) {
  const { view, height, shot } = angleOfPose(place);
  return [
    { texte: nomDe(PLACES.sides, view), dit: view !== 'front' },
    { texte: nomDe(PLACES.heights, height), dit: height !== 'level' },
    { texte: nomDe(PLACES.shots, shot), dit: shot !== 'medium' },
  ];
}
/** Du début à la fin : chaque mot, puis ce qu'il devient quand il change. */
export const motsDuTrajet = (debut, fin) => {
  const arrivee = motsDeLaPlace(fin);
  return motsDeLaPlace(debut).map((mot, i) => (mot.texte === arrivee[i].texte ? mot : { texte: `${mot.texte} → ${arrivee[i].texte.toLowerCase()}`, dit: true }));
};
/** Ce que fait la caméra d'une vidéo (geste.mjs, `mouvements` ou `gestesDits`), un par ligne. */
export const motsDuMouvement = dits => (dits.length ? dits.map(texte => ({ texte, dit: true })) : [{ texte: cameraSaid('static'), dit: false }]);
/** Sur une ligne : « 3/4 droit, plongée », « Face » ; `lien` : ' + ' entre deux mouvements. */
export const enLigne = (mots, lien = ', ') => mots.filter(({ dit }, i) => dit || !i).map(({ texte }, i) => (i ? texte.toLowerCase() : texte)).join(lien);
