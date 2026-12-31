/**
 * Quelle scène montre quoi. Une scène va à un geste (un usage de runner/families : « animer une image »), jamais à un modèle : un
 * modèle inconnu a la sienne dès que sa fiche dit ce qu'il fait ; sans geste connu, la scène neutre d'une création.
 *
 * Une scène : `duree`, sa boucle en secondes ; `fixe`, l'instant qui l'explique quand elle ne bouge pas ; `f(g, t, { pas })`, son
 * dessin sur la grille ; `fin`, combien de fois plus fins sont ses carrés ; `muette`, sans la bande du son même quand il y en a un.
 */
import * as agrandir from './agrandir.mjs';
import * as image from './image.mjs';
import { neutre } from './neutre.mjs';
import * as objet from './objet.mjs';
import * as reprise from './reprise.mjs';
import * as son from './son.mjs';
import * as video from './video.mjs';

/** Par usage. Deux dessins pour un même usage : celui que dit le média, ou le nombre de vues données. */
const SCENES = {
  image: image.creer,
  with_text: image.affiche,
  image_edit: image.modifier,
  video: video.creer,
  animate: video.animer,
  between: video.entreDeux,
  camera_move: video.camera,
  subjects: video.sujets,
  extend: video.prolonger,
  replace: reprise.remplacer,
  camera: reprise.angle,
  interpolate: reprise.fluide,
  music: son.musique,
  sound: son.bruitage,
  voice: son.voix,
  upscale: ({ media }) => (media === 'video' ? agrandir.video : agrandir.image),
  object: ({ vues }) => (vues > 1 ? objet.vues : objet.seul),
};

/** La scène d'un usage. `media` : ce que le modèle rend ; `vues` : combien d'images du même objet il prend. */
export function sceneDe(usage, { media = '', vues = 1 } = {}) {
  const scene = Object.hasOwn(SCENES, usage) ? SCENES[usage] : neutre;
  return typeof scene === 'function' ? scene({ media, vues }) : scene;
}
/** Les usages qui ont la leur. */
export const DESSINES = Object.keys(SCENES);
