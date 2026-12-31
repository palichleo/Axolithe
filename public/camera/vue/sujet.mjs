/**
 * Ce qu'on attrape dans l'image : le sujet, ou le décor autour de lui. Sa silhouette dit ce qui est sous la main, et son contour s'éclaire.
 * Le sujet est celui de la photo, là où son relief le trouve (plans.mjs) ; sans relief, ou quand il a pris la place, le mannequin, au milieu.
 */
import { mannequinPlat } from './plat.mjs';
import { optique } from './vue.mjs';

// La silhouette sous la main se cherche sur une petite image, de tant de points de large.
const LARGE = 200;
const CONTOUR = { epais: 1.7, pas: 16, couleur: '#eee8de' };

const toileDe = (width = 1, height = 1) => Object.assign(document.createElement('canvas'), { width, height });

/** `decor` : vue/decor.mjs, ou null sans carte graphique. */
export function sujetDe(decor) {
  const petite = toileDe(LARGE),
    forme = toileDe();
  let points = null,
    plans = null;

  function poser(c, P, l, h, pas = 0) {
    c.clearRect(0, 0, l, h);
    if (plans) return plans.silhouette(c, P, l, h, CONTOUR.couleur);
    if (!decor) return mannequinPlat(c, P, l, h, { pas, teinte: CONTOUR.couleur });
    decor.mannequin(P, optique(P, l, h), l, h, { fond: false, pas });
    decor.verser(c, l, h);
  }
  return {
    /** La vue a changé : ce qui est sous la main aussi. `montres` : les plans de la photo qu'on y voit, ou null. */
    mettre(montres) {
      points = null;
      plans = montres;
    },
    /** Le sujet est-il là ? `x`, `y` : de 0 à 1 dans l'image, qui a cette forme (`rapport`, sa largeur sur sa hauteur). */
    ici(P, rapport, x, y) {
      const h = Math.max(1, Math.round(LARGE / rapport));
      if (!points || petite.height !== h) {
        petite.height = h;
        const c = petite.getContext('2d', { willReadFrequently: true });
        poser(c, P, LARGE, h);
        points = c.getImageData(0, 0, LARGE, h).data;
      }
      const la = (v, n) => Math.min(n - 1, Math.max(0, Math.floor(v * n)));
      return points[(la(y, h) * LARGE + la(x, LARGE)) * 4 + 3] > 90;
    },
    /** Son contour, sur une toile posée devant la vue. */
    contour(toile, P, pas) {
      const c = toile.getContext('2d'),
        { width: l, height: h } = toile,
        e = CONTOUR.epais * (l / (toile.clientWidth || l));
      if (forme.width !== l || forme.height !== h) Object.assign(forme, { width: l, height: h });
      poser(forme.getContext('2d'), P, l, h, pas);
      c.globalCompositeOperation = 'source-over';
      c.clearRect(0, 0, l, h);
      for (let i = 0; i < CONTOUR.pas; i++) {
        const a = (2 * Math.PI * i) / CONTOUR.pas;
        c.drawImage(forme, e * Math.cos(a), e * Math.sin(a));
      }
      c.globalCompositeOperation = 'source-in';
      c.fillStyle = CONTOUR.couleur;
      c.fillRect(0, 0, l, h);
      c.globalCompositeOperation = 'destination-out';
      c.drawImage(forme, 0, 0);
    },
  };
}
