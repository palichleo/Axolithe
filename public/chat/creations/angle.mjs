/**
 * Une prise vue d'un autre angle, dans sa demande : la prise, une flèche, la nouvelle vue (le mannequin plat de la caméra, sans carte
 * graphique) et l'angle en mots. Quand la caméra bouge, le mouvement se joue trois fois, et de nouveau sous la souris.
 */
import { ballOf } from '../../camera-gesture.mjs';
import { angleMove } from '../../camera.mjs';
import { enLigne, motsDuTrajet } from '../../camera/boule/mots.mjs';
import { bouge, poseA } from '../../camera/geste.mjs';
import { vuePlate } from '../../camera/vue/plat.mjs';
import { icone, noeud } from '../../composants/noeud.mjs';

/** Combien de fois le mouvement se joue, et ce qu'il dure, puis se tient, en millisecondes. */
const FOIS = 3,
  JOUE = 2200,
  TENU = 700;
/** La plus grande de ses deux images, en points de la page. */
const LARGE = 176,
  HAUT = 118,
  /** Le champ de la nouvelle, en degrés : plus serré qu'au Studio, le mannequin se lit en petit. */
  CHAMP = 27;

/** La boule (camera-gesture.mjs) de l'angle que cette demande propose ; null : elle ne montre pas une prise d'ailleurs. */
export function bouleDeLaDemande({ refilm, camera }) {
  if (refilm?.camera) return ballOf({ start: refilm.camera_start ?? refilm.camera, end: refilm.camera });
  const angle = String(camera?.move ?? '').startsWith('turn:') ? angleMove(camera.move) : null;
  return angle && ballOf({ start: angle, end: angle });
}
/** La prise que la nouvelle montre d'ailleurs, telle que le serveur la nomme ; null pour une image jointe. */
export function priseDeLaDemande({ plan }, talkId) {
  const source = plan?.references?.[0];
  return source?.output_id ? { id: source.output_id, index: source.output_index ?? 0, conversation: source.output_conversation ?? talkId } : null;
}
/** Ce que le Studio en a réglé (`args` : demande.mjs du Studio), comme `tools/revise` le prend. */
export const changeDuStudio = ({ camera, camera_start: debut, size, prompt }, video) =>
  video ? { camera, camera_start: debut ?? null, ...(size ? { size } : {}) } : { camera, ...(prompt ? { prompt } : {}) };

/** La nouvelle vue, dessinée ; `dire` : ce qu'elle montre. */
function nouvelleVue(boule, dire, { largeur, hauteur }) {
  const net = Math.min(2, globalThis.devicePixelRatio || 1),
    toile = noeud('canvas', { width: Math.round(largeur * net), height: Math.round(hauteur * net), role: 'img', 'aria-label': dire }),
    dessin = toile.getContext?.('2d'),
    dessiner = t => dessin && vuePlate(dessin, poseA(boule, t, { fov: CHAMP }), toile.width, toile.height, { monde: 1 });
  dessiner(1);
  if (!bouge(boule) || !dessin || globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches) return toile;
  let depart = 0,
    tour = 0;
  const battre = heure => {
    depart ||= heure;
    const passe = heure - depart,
      fini = passe >= FOIS * (JOUE + TENU) || (depart !== heure && !toile.isConnected);
    dessiner(fini ? 1 : Math.min(1, (passe % (JOUE + TENU)) / JOUE));
    tour = fini ? 0 : requestAnimationFrame(battre);
  };
  const jouer = () => {
    if (tour) return;
    depart = 0;
    tour = requestAnimationFrame(battre);
  };
  toile.addEventListener('pointerenter', jouer);
  jouer();
  return toile;
}
/** Ce que la demande montre sous son titre ; null quand elle ne change pas d'angle. */
export function angleDeLaDemande(request) {
  const boule = bouleDeLaDemande(request);
  if (!boule) return null;
  const { largeur: l = 16, hauteur: h = 9, image = '' } = request.cadre ?? {},
    part = Math.min(LARGE / l, HAUT / h),
    taille = { largeur: Math.round(l * part), hauteur: Math.round(h * part) },
    mots = enLigne(motsDuTrajet(boule.start, boule.end)),
    avant = image || request.plan?.references?.[0]?.preview;
  return noeud(
    'div',
    { classe: 'creation-angle', style: `--l: ${taille.largeur}; --h: ${taille.hauteur}` },
    avant ? noeud('img', { src: avant, alt: 'La prise de départ', draggable: 'false' }) : noeud('span', { classe: 'creation-angle-sans' }),
    icone('vers'),
    nouvelleVue(boule, mots, taille),
    noeud('p', { texte: mots }),
  );
}
