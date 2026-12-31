/**
 * Une scène sur sa toile : la grille calculée, la bande du son dessous, le gris de ce qui n'est pas encore là, puis le tout agrandi
 * d'un coup. Les carrés restent des carrés à toute taille d'écran.
 */
import { I, NOIR, R, alea, grille } from './grille.mjs';

const BANDE = 3;

/** Le son, sous l'image : une barre une colonne sur deux. */
function bande(px, L, H, T, e, t) {
  for (let x = 0; x < L; x++) {
    const i = Math.floor(x / e),
      v = Math.round(2.3 * Math.abs(Math.sin(i * 0.9 + t * 5.3) * Math.cos(i * 0.37 - t * 3.1)));
    for (let y = H; y < T; y++) {
      const plein = i % 2 === 0 && T - y <= Math.max(v, 1) * e;
      px.set(plein ? (v > 0 ? I : [66, 63, 60]) : NOIR, (y * L + x) * 4);
      px[(y * L + x) * 4 + 3] = 255;
    }
  }
}
/** Ce qui n'est pas là est gris ; les couleurs viennent carré par carré, comme une création. */
function griser(px, L, T, part) {
  for (let y = 0; y < T; y++)
    for (let x = 0; x < L; x++) {
      if (alea(x, y, 11) < part) continue;
      const i = (y * L + x) * 4,
        v = (0.3 * px[i] + 0.52 * px[i + 1] + 0.18 * px[i + 2]) * 0.6 + 5;
      px[i] = v * 1.02;
      px[i + 1] = v;
      px[i + 2] = v * 0.96;
    }
}
const instant = (scene, t) => ((t % scene.duree) + scene.duree) % scene.duree;

/**
 * Les carrés d'une scène à l'instant `t`. `large`, `haut` : la place. `son` : elle en a un ; `part` : de 0 (grise) à 1 (en couleurs) ;
 * `pas` : le nombre d'étapes du modèle ; `avant` : la scène qu'elle remplace, `{ scene, t, k }`, `k` de 0 à 1.
 */
export function carres(scene, t, { large, haut, son = false, part = 1, pas, avant = null }) {
  const e = scene.fin ?? 1,
    dessous = son && !scene.muette ? BANDE * e : 0,
    H = R * e,
    T = H + dessous,
    L = Math.max(R, Math.round((large / haut) * T)),
    g = grille(L, H);
  scene.f(g, instant(scene, t), { pas });
  if (avant && avant.k < 1 && (avant.scene.fin ?? 1) === e) {
    const ancienne = grille(L, H);
    avant.scene.f(ancienne, instant(avant.scene, avant.t), { pas });
    g.reprendre(ancienne.px, (x, y) => alea(x, y, 21) > avant.k);
  }
  const px = dessous ? new Uint8ClampedArray(L * T * 4) : g.px;
  if (dessous) {
    px.set(g.px);
    bande(px, L, H, T, e, t);
  }
  if (part < 1) griser(px, L, T, part);
  return { px, L, T };
}

/** `brouillon` : une petite toile hors de la page, gardée d'une image à l'autre. */
export function peindre(contexte, brouillon, { px, L, T }) {
  if (brouillon.width !== L || brouillon.height !== T) [brouillon.width, brouillon.height] = [L, T];
  const b = brouillon.getContext('2d'),
    image = b.createImageData(L, T);
  image.data.set(px);
  b.putImageData(image, 0, 0);
  contexte.imageSmoothingEnabled = false;
  contexte.drawImage(brouillon, 0, 0, contexte.canvas.width, contexte.canvas.height);
}
