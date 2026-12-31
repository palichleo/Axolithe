/**
 * Où est la caméra, en trois mots : le côté, la hauteur, le plan. `dit` : ce mot s'écarte de l'ordinaire, il s'allume.
 * Les côtés gardent les noms de la liste des angles (camera.mjs) ; la hauteur et le plan ordinaires y sont muets, ici non.
 */
import { angleOfPose } from '../../camera-gesture.mjs';
import { angleId, angleMove } from '../../camera.mjs';

const HAUTEURS = { low: 'Contre-plongée', level: 'À hauteur', elevated: 'Plongée', high: 'De haut' };
const PLANS = { wide: 'Plan large', medium: 'Plan moyen', close: 'Gros plan' };

const cote = view => angleMove(angleId('angle', { view, height: 'level', shot: 'medium' })).name;
/** Les trois mots d'une place de camera-gesture.mjs, `{ azimuth, elevation, distance }`. */
export function motsDeLaPlace(place) {
  const { view, height, shot } = angleOfPose(place);
  return [
    { texte: cote(view), dit: view !== 'front' },
    { texte: HAUTEURS[height], dit: height !== 'level' },
    { texte: PLANS[shot], dit: shot !== 'medium' },
  ];
}
/** Du début à la fin : chaque mot, puis ce qu'il devient quand il change. */
export const motsDuTrajet = (debut, fin) => {
  const arrivee = motsDeLaPlace(fin);
  return motsDeLaPlace(debut).map((mot, i) => (mot.texte === arrivee[i].texte ? mot : { texte: `${mot.texte} → ${arrivee[i].texte.toLowerCase()}`, dit: true }));
};
/** Les mouvements d'une vidéo (geste.mjs, `mouvements`), un par ligne. */
export const motsDuMouvement = mouvements =>
  mouvements.length ? mouvements.map(({ nom, vitesse }) => ({ texte: vitesse ? `${nom} ${vitesse}` : nom, dit: true })) : [{ texte: 'Plan fixe', dit: false }];
/** Sur une ligne : « 3/4 droit, plongée », « Face » ; `lien` : ' + ' entre deux mouvements. */
export const enLigne = (mots, lien = ', ') => mots.filter(({ dit }, i) => dit || !i).map(({ texte }, i) => (i ? texte.toLowerCase() : texte)).join(lien);
