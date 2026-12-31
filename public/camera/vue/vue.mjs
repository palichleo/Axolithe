/**
 * Ce que la caméra voit : la photo tant qu'elle reste en face (plus près, plus loin), le mannequin dès qu'elle la quitte. La
 * photo ne sait rien de ses autres côtés : elle ne reste jamais là pendant que la caméra tourne.
 */
import { RAD, long } from '../vecteurs.mjs';

// La photo de loin : ce qui l'entoure est elle-même, réduite à quelques points puis étalée, et assombrie.
const FLOU = 20;
const PENOMBRE = 0.5;
// Le mannequin arrive par carrés, à peu près autant sur la largeur à toute taille.
const CARRES = 74;
/** Le champ sous lequel il est vu, en degrés. */
export const CHAMP = 40;

/** De combien cette caméra s'écarte de la face : l'angle où elle regarde (degrés), ou un pas de côté. */
export function quitteLaFace({ o, d }) {
  const tourne = Math.acos(Math.max(-1, Math.min(1, -d[2]))) / RAD;
  return tourne > 1 || long([o[0], o[1], 0]) > 0.02;
}

const cote = (image, l, h) => (image[l] || image[h]);
/** `photo` : une image ou une vidéo de la page. */
const tailleDe = photo => ({ l: cote(photo, 'naturalWidth', 'videoWidth'), h: cote(photo, 'naturalHeight', 'videoHeight') });

/** Le dessinateur de cette vue. `decor` : vue/decor.mjs, ou null : la photo seule, assombrie quand la caméra la quitte. */
export function peintre(decor) {
  const flou = Object.assign(document.createElement('canvas'), { width: 1, height: 1 });

  /** La photo couvre la vue de face ; `zoom` : combien de fois plus grande. */
  function poserLaPhoto(c, photo, zoom, l, h) {
    const { l: il, h: ih } = tailleDe(photo);
    if (!(il > 0 && ih > 0)) return false;
    const k = Math.max(l / il, h / ih) * zoom, pl = il * k, ph = ih * k;
    if (zoom < 0.999) {
      flou.width = FLOU;
      flou.height = Math.max(2, Math.round((FLOU * h) / l));
      flou.getContext('2d').drawImage(photo, 0, 0, flou.width, flou.height);
      c.imageSmoothingQuality = 'high';
      c.drawImage(flou, 0, 0, l, h);
      c.fillStyle = `rgba(9,9,8,${PENOMBRE})`;
      c.fillRect(0, 0, l, h);
    }
    c.drawImage(photo, (l - pl) / 2, (h - ph) / 2, pl, ph);
    return true;
  }
  /**
   * `P` : la caméra (geste.mjs, `poseA`, vue sous CHAMP) ; `venue` : la part du mannequin, de 0 à 1. Rend vrai si la photo ou
   * le mannequin a été dessiné.
   */
  return function peindre(toile, { P, photo, venue }) {
    const c = toile.getContext('2d'), { width: l, height: h } = toile;
    c.clearRect(0, 0, l, h);
    // (Un zoom resserre le champ, un pas en avant rapproche : la photo grandit autant.)
    const zoom = Math.tan((CHAMP * RAD) / 2) / Math.tan((P.fov * RAD) / 2) / Math.max(0.05, long([P.o[0], P.o[1], P.o[2] + 1])),
      vue = photo && (venue < 1 || !decor) ? poserLaPhoto(c, photo, zoom, l, h) : false;
    if (!decor) {
      if (vue && venue > 0) {
        c.fillStyle = `rgba(9,9,8,${PENOMBRE * venue})`;
        c.fillRect(0, 0, l, h);
      }
      return vue;
    }
    const part = vue ? venue : 1;
    if (part <= 0) return true;
    const f = 1 / Math.tan((P.fov * RAD) / 2);
    decor.mannequin(P, [(f * h) / l, f], l, h, { venue: part, cote: Math.max(8, Math.round(l / CARRES)) });
    decor.verser(c, l, h);
    return true;
  };
}
