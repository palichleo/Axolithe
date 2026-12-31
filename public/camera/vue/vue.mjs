/**
 * Ce que la caméra voit. Avec le relief de la photo, ses deux plans (plans.mjs), et le mannequin quand elle passe trop sur le côté. Sans
 * lui, la photo tant que la caméra reste en face (plus près, plus loin), le mannequin dès qu'elle la quitte : la photo ne sait rien de ses
 * autres côtés, elle ne reste jamais là pendant que la caméra tourne. Sans carte graphique ni relief, la photo reste, assombrie, et suit ce
 * que la main déplace ; sans photo, le mannequin est plat.
 */
import { SUJET } from '../geste.mjs';
import { RAD, fois, long, moins, plus } from '../vecteurs.mjs';
import { vuePlate } from './plat.mjs';

// La photo de loin : ce qui l'entoure est elle-même, réduite à quelques points puis étalée, et assombrie.
const FLOU = 20;
const PENOMBRE = 0.5;
// Tournée d'autant de degrés autour du sujet, deux plans ne sont plus qu'une image de biais.
const DE_COTE = 56;
// Le mannequin arrive par carrés, à peu près autant sur la largeur à toute taille.
const CARRES = 74;
/** Le champ sous lequel il est vu, en degrés. */
export const CHAMP = 40;

/** De combien cette caméra s'écarte de la face : l'angle où elle regarde (degrés), ou un pas de côté. */
export function quitteLaFace({ o, d }) {
  const tourne = Math.acos(Math.max(-1, Math.min(1, -d[2]))) / RAD;
  return tourne > 1 || long([o[0], o[1], 0]) > 0.02;
}

/** Cette caméra voit-elle le sujet de trop loin sur le côté pour ses deux plans ? */
export function passeSurLeCote({ o }) {
  const la = moins(o, SUJET);
  return la[2] / (long(la) || 1) < Math.cos(DE_COTE * RAD);
}

const cote = (image, l, h) => (image[l] || image[h]);
/** `photo` : une image ou une vidéo de la page. */
const tailleDe = photo => ({ l: cote(photo, 'naturalWidth', 'videoWidth'), h: cote(photo, 'naturalHeight', 'videoHeight') });

/** Ce que l'optique de cette caméra fait d'une vue de `l` × `h` (decor.mjs, `mannequin`, `K`). */
export function optique({ fov }, l, h) {
  const f = 1 / Math.tan((fov * RAD) / 2);
  return [(f * h) / l, f];
}
/** Où tombe, dans l'image, le milieu de la photo quand la caméra regarde à côté : en parts de sa hauteur, vers la droite et vers le bas. */
function decalage({ o, d }) {
  if (d[2] > -0.1) return [0, 0];
  const [x, y] = plus(o, fois(d, (-1 - o[2]) / d[2])), haut = 2 * Math.tan((CHAMP * RAD) / 2);
  return [-x / haut, y / haut];
}
/** Le dessinateur de cette vue. `decor` : vue/decor.mjs, ou null sans carte graphique. */
export function peintre(decor) {
  const flou = Object.assign(document.createElement('canvas'), { width: 1, height: 1 });

  function entourer(c, photo, l, h) {
    flou.width = FLOU;
    flou.height = Math.max(2, Math.round((FLOU * h) / l));
    flou.getContext('2d').drawImage(photo, 0, 0, flou.width, flou.height);
    c.imageSmoothingQuality = 'high';
    c.drawImage(flou, 0, 0, l, h);
    c.fillStyle = `rgba(9,9,8,${PENOMBRE})`;
    c.fillRect(0, 0, l, h);
  }
  /** La photo couvre la vue de face ; `zoom` : combien de fois plus grande ; `glisse` : `decalage`, de combien elle s'en va. */
  function poserLaPhoto(c, photo, zoom, [gx, gy], l, h) {
    const { l: il, h: ih } = tailleDe(photo);
    if (!(il > 0 && ih > 0)) return false;
    const k = Math.max(l / il, h / ih) * zoom, pl = il * k, ph = ih * k;
    if (zoom < 0.999 || gx || gy) entourer(c, photo, l, h);
    c.drawImage(photo, (l - pl) / 2 + gx * h * zoom, (h - ph) / 2 + gy * h * zoom, pl, ph);
    return true;
  }
  /** Sa part qui est là, de 0 à 1, par-dessus ce qui est dessiné. */
  function leMannequin(c, P, l, h, part, autour) {
    if (part <= 0) return;
    if (!decor) {
      c.globalAlpha = part;
      vuePlate(c, P, l, h, autour);
      c.globalAlpha = 1;
      return;
    }
    decor.mannequin(P, optique(P, l, h), l, h, { ...autour, venue: part, cote: Math.max(8, Math.round(l / CARRES)) });
    decor.verser(c, l, h);
  }
  /**
   * `P` : la caméra (geste.mjs, `poseA`) ; `plans` : la photo en deux plans (plans.mjs), ou null ; `venue` : la part du mannequin, de 0 à 1 ; `autour` : son décor, `monde`,
   * `defile` et `pas` (decor.mjs, `mannequin`).
   */
  return function peindre(toile, { P, photo, plans, venue, autour }) {
    const c = toile.getContext('2d'), { width: l, height: h } = toile;
    c.clearRect(0, 0, l, h);
    if (plans) {
      if (venue < 1) {
        entourer(c, photo, l, h);
        plans.peindre(c, P, l, h);
      }
      return leMannequin(c, P, l, h, venue, autour);
    }
    // (Un zoom resserre le champ, un pas en avant rapproche : la photo grandit autant.)
    const zoom = Math.tan((CHAMP * RAD) / 2) / Math.tan((P.fov * RAD) / 2) / Math.max(0.05, long([P.o[0], P.o[1], P.o[2] + 1])),
      vue = photo && (venue < 1 || !decor) ? poserLaPhoto(c, photo, zoom, decalage(P), l, h) : false;
    if (!decor) {
      if (vue && venue > 0) {
        c.fillStyle = `rgba(9,9,8,${PENOMBRE * venue})`;
        c.fillRect(0, 0, l, h);
      }
      if (!vue) vuePlate(c, P, l, h, autour);
      return;
    }
    leMannequin(c, P, l, h, vue ? venue : 1, autour);
  };
}
