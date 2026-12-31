/**
 * La photo en deux plans, d'après son relief (runner/scene.py, `info`) : le sujet, et le décor plus loin. La caméra passe devant l'un
 * et l'autre comme le fera la vidéo : le plus près se déplace le plus. Ce que le sujet cachait est flou : le modèle le dessinera.
 *
 * L'unité est la distance du sujet, comme pour le mannequin (geste.mjs, `SUJET`).
 */
import { RAD, long } from '../vecteurs.mjs';
import { projection } from './plat.mjs';

// Le grand côté d'un plan, en points, au plus.
const GRAND = 1600;
// Vu de biais, un plan se pose par morceaux : chacun est presque droit.
const MORCEAUX = [20, 12];
const JOINT = 0.08;
// Le bord du sujet déborde un peu sur le décor : retiré avec lui (part de la largeur).
const BORD = 0.006;
// Dessiné tant de fois sur lui-même, un point au quart plein l'est tout à fait.
const PLEIN = 5;

const toileDe = (width, height) => Object.assign(document.createElement('canvas'), { width, height });

/** La forme du sujet, lue du relief : pleine là où il est. `runs` : combien de points dehors, puis dedans, puis dehors… */
export function pointsDe({ width, height, runs }) {
  const points = new Uint8Array(width * height);
  let ici = 0,
    dedans = false;
  for (const n of runs.split(' ').map(Number)) {
    if (dedans) points.fill(1, ici, ici + n);
    ici += n;
    dedans = !dedans;
  }
  return points;
}
function formeDe(shape) {
  const forme = toileDe(shape.width, shape.height),
    c = forme.getContext('2d'),
    image = c.createImageData(shape.width, shape.height);
  pointsDe(shape).forEach((la, i) => (image.data[i * 4 + 3] = la * 255));
  c.putImageData(image, 0, 0);
  return forme;
}
/** Une couche de `l` × `h` : `faire(c)` y dessine. */
function couche(l, h, faire) {
  const toile = toileDe(l, h),
    c = toile.getContext('2d');
  c.imageSmoothingQuality = 'high';
  faire(c);
  return toile;
}
/** Le décor, le trou du sujet rempli par ce qui l'entoure, de plus en plus flou vers son milieu. */
function sansLui(entiere, forme) {
  const { width: l, height: h } = entiere,
    bord = l * BORD,
    trouee = couche(l, h, c => {
      c.drawImage(entiere, 0, 0);
      c.globalCompositeOperation = 'destination-out';
      for (const [x, y] of [[0, 0], [bord, 0], [-bord, 0], [0, bord], [0, -bord]]) c.drawImage(forme, x, y, l, h);
    }),
    tailles = [trouee];
  while (Math.min(tailles.at(-1).width, tailles.at(-1).height) > 1) {
    const avant = tailles.at(-1),
      [pl, ph] = [avant.width, avant.height].map(n => Math.max(1, n >> 1));
    tailles.push(couche(pl, ph, c => c.drawImage(avant, 0, 0, pl, ph)));
  }
  for (let i = tailles.length - 2; i >= 0; i--) {
    const { width, height } = tailles[i],
      c = tailles[i].getContext('2d');
    c.globalCompositeOperation = 'destination-over';
    c.drawImage(tailles[i + 1], 0, 0, width, height);
    // (À moitié vide, un point le resterait : sur lui-même, il se remplit de sa couleur.)
    for (let n = 0; n < PLEIN; n++) c.drawImage(tailles[i], 0, 0);
  }
  return trouee;
}

/** Où tombe, dans une vue de `l` × `h`, le point (`x`, `y`, de 0 à 1) d'un plan à cette distance ; null derrière la caméra. */
export function lieuDe(P, { fov, loin, rapport }, l, h) {
  const voir = projection(P, l, h),
    haut = 2 * Math.tan((fov * RAD) / 2) * loin;
  return (x, y) => voir([(x - 0.5) * haut * rapport, (0.5 - y) * haut, -loin]);
}
/** `relief` : ce que le moteur dit de cette photo ; `rapport` : la forme de la vidéo, sa largeur sur sa hauteur. */
export function plansDe(photo, relief, rapport) {
  const { naturalWidth: il, naturalHeight: ih } = photo,
    k = Math.min(il / rapport, ih),
    [cl, ch] = [k * rapport, k],
    reduite = Math.min(1, GRAND / Math.max(cl, ch)),
    [l, h] = [cl, ch].map(n => Math.max(2, Math.round(n * reduite))),
    { fov, shape } = relief,
    auSujet = { fov, loin: 1, rapport },
    auDecor = { fov, loin: relief.backdrop / relief.distance, rapport },
    entiere = couche(l, h, c => c.drawImage(photo, (il - cl) / 2, (ih - ch) / 2, cl, ch, 0, 0, l, h)),
    forme = shape && formeDe(shape),
    sujet = forme && couche(l, h, c => {
      c.drawImage(entiere, 0, 0);
      c.globalCompositeOperation = 'destination-in';
      c.drawImage(forme, 0, 0, l, h);
    }),
    decor = forme ? sansLui(entiere, forme) : entiere;
  let teintee = null;

  function poser(c, P, image, plan, vl, vh) {
    const lieu = lieuDe(P, plan, vl, vh),
      [nx, ny] = P.d[2] > -0.99999 ? MORCEAUX : [1, 1],
      { width: sl, height: sh } = image;
    c.save();
    c.imageSmoothingQuality = 'high';
    for (let i = 0; i < nx; i++)
      for (let j = 0; j < ny; j++) {
        const coins = [[i, j], [i + 1, j], [i, j + 1], [i + 1, j + 1]].map(([x, y]) => lieu(x / nx, y / ny));
        if (coins.includes(null)) continue;
        const [a, b, d, e] = coins, tl = sl / nx, th = sh / ny,
          // Autour de son milieu, la pente moyenne de ses côtés.
          sur = k => [(b[k] - a[k] + e[k] - d[k]) / 2 / tl, (d[k] - a[k] + e[k] - b[k]) / 2 / th, (a[k] + b[k] + d[k] + e[k]) / 4],
          [[xx, xy, mx], [yx, yy, my]] = [sur(0), sur(1)],
          // (Il déborde un peu sur ses voisins : pas de fil entre eux.)
          plus = nx > 1 ? JOINT : 0,
          x = Math.max(0, (i - plus) * tl), y = Math.max(0, (j - plus) * th),
          pl = Math.min(sl, (i + 1 + plus) * tl) - x, ph = Math.min(sh, (j + 1 + plus) * th) - y;
        c.setTransform(xx, yx, xy, yy, mx, my);
        c.drawImage(image, x, y, pl, ph, x - (i + 0.5) * tl, y - (j + 0.5) * th, pl, ph);
      }
    c.restore();
  }
  return {
    /** Le champ sous lequel la photo est vue, en degrés. */
    fov,
    /** Ce que la caméra `P` en voit (geste.mjs, `poseA`), dans une vue de `vl` × `vh`. */
    peindre(c, P, vl, vh) {
      // (Tournée sur place, elle ne découvre rien : la photo entière, telle quelle.)
      if (long(P.o) < 1e-3) return poser(c, P, entiere, auSujet, vl, vh);
      poser(c, P, decor, auDecor, vl, vh);
      if (sujet) poser(c, P, sujet, auSujet, vl, vh);
    },
    /** La silhouette du sujet, d'une seule couleur ; rien sans sujet. */
    silhouette(c, P, vl, vh, couleur) {
      if (!forme) return;
      teintee ??= couche(forme.width, forme.height, t => {
        t.fillStyle = couleur;
        t.fillRect(0, 0, forme.width, forme.height);
        t.globalCompositeOperation = 'destination-in';
        t.drawImage(forme, 0, 0);
      });
      poser(c, P, teintee, auSujet, vl, vh);
    },
  };
}
