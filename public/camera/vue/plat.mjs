/**
 * Le mannequin sans carte graphique : les mêmes volumes que son nuanceur (nuanceurs.mjs, BUSTE), en silhouettes plates. Il se tourne, s'approche
 * et se laisse saisir comme l'autre ; le sol et les blocs au loin sont là aussi.
 */
import { RAD, long, moins, plus, point } from '../vecteurs.mjs';
import { SOL } from './decor.mjs';

// Du haut vers le bas, comme le fond du nuanceur.
const FOND = ['#393937', '#1d1d1c'];
const CORPS = '#66645f';
const VISAGE = '#7a7770';
const NEZ = '#928f87';
// Chaque forme est tendue autour de ses volumes (un centre, des rayons), d'un seul trait. Le corps d'abord, puis la tête, dont le visage passe
// derrière quand on la voit de dos. Le buste s'arrête à BAS, sur sa tige.
const BAS = -0.3;
const BUSTE = [
  { ton: CORPS, volumes: [[[0, -0.25, -0.006], [0.14, 0.13, 0.09]], [[0, -0.142, -0.022], [0.19, 0.06, 0.075]], [[-0.15, -0.18, -0.022], [0.056, 0.075, 0.06]], [[0.15, -0.18, -0.022], [0.056, 0.075, 0.06]]] },
  { ton: CORPS, volumes: [[[0, -0.03, -0.02], [0.048, 0.03, 0.048]], [[0, -0.12, -0.022], [0.12, 0.04, 0.06]]] },
  { ton: CORPS, volumes: [[[0, 0.05, -0.012], [0.05, 0.04, 0.052]], [[0, -0.06, -0.022], [0.05, 0.03, 0.05]]] },
];
const TETE = [
  ...[-1, 1].map(cote => ({ ton: CORPS, volumes: [[[0.081 * cote, 0.088, -0.012], [0.011, 0.026, 0.018]]] })),
  { ton: CORPS, volumes: [[[0, 0.118, -0.01], [0.08, 0.092, 0.096]], [[0, 0.05, 0.03], [0.045, 0.06, 0.055]]] },
  { ton: VISAGE, volumes: [[[0, 0.11, 0.045], [0.052, 0.05, 0.046]], [[0, 0.035, 0.05], [0.03, 0.035, 0.036]]] },
  { ton: NEZ, volumes: [[[0, 0.108, 0.086], [0.006, 0.012, 0.008]], [[0, 0.072, 0.094], [0.013, 0.011, 0.013]]] },
];
// Le tour d'un volume, en tant de points.
const TOUR = 40;
const TIGE = 0.012;
// Le sol : une ligne tous les PAS, jusqu'à LOIN. Les blocs, sur un cercle autour du sujet.
const PAS = 0.4;
const LOIN = 4;
const BLOCS = { nombre: 26, rayon: 3.4 };
const hasard = n => { const x = Math.sin(n * 12.9898) * 43758.5453; return x - Math.floor(x); };

/** Ce que voit la caméra `P` (geste.mjs, `poseA`) en `l` × `h` : un lieu en [x, y, profondeur, points par unité] ; null derrière elle. */
export function projection({ o, d, r, u, fov }, l, h) {
  const f = h / 2 / Math.tan((fov * RAD) / 2);
  return lieu => {
    const v = moins(lieu, o), z = point(v, d);
    return z < 0.05 ? null : [l / 2 + (point(v, r) * f) / z, h / 2 - (point(v, u) * f) / z, z, f / z];
  };
}
/** Le tour d'un volume dans l'image : l'ombre d'un ellipsoïde est une ellipse, dont voici les axes vus par la caméra. */
function contourDe([x, y, , k], [a, b, e], { r, u }) {
  const X = [a * r[0], b * r[1], e * r[2]], Y = [a * u[0], b * u[1], e * u[2]],
    xx = point(X, X), yy = point(Y, Y), xy = point(X, Y), milieu = (xx + yy) / 2, ecart = Math.hypot((xx - yy) / 2, xy),
    grand = Math.sqrt(milieu + ecart) * k, petit = Math.sqrt(Math.max(0, milieu - ecart)) * k, penche = Math.atan2(2 * xy, xx - yy) / 2;
  return Array.from({ length: TOUR }, (_, i) => {
    const t = (2 * Math.PI * i) / TOUR, p = grand * Math.cos(t), q = petit * Math.sin(t);
    return [x + p * Math.cos(penche) - q * Math.sin(penche), y - p * Math.sin(penche) - q * Math.cos(penche)];
  });
}
/** Le fil tendu autour de ces points. */
function tendre(points) {
  const suite = [...points].sort((a, b) => a[0] - b[0] || a[1] - b[1]),
    moitie = liste => {
      const fil = [];
      for (const p of liste) {
        for (let n = fil.length; n > 1; n--) {
          const [a, b] = [fil[n - 2], fil[n - 1]];
          if ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) > 0) break;
          fil.pop();
        }
        fil.push(p);
      }
      return fil.slice(0, -1);
    };
  return [...moitie(suite), ...moitie(suite.reverse())];
}
/** Le mannequin seul. `teinte` : la même partout (ce que la main attrape), les siennes sinon. */
export function mannequinPlat(c, P, l, h, { pas = 0, teinte = '' } = {}) {
  const voir = projection(P, l, h), ici = lieu => plus(lieu, [0, 0.012 + pas, -1]),
    haut = voir(ici([0, BAS, 0])), bas = voir([0, SOL, -1]);
  if (haut && bas) {
    c.strokeStyle = teinte || CORPS;
    c.lineWidth = 2 * TIGE * haut[3];
    c.beginPath();
    c.moveTo(haut[0], haut[1]);
    c.lineTo(bas[0], bas[1]);
    c.stroke();
  }
  c.save();
  if (haut) {
    c.beginPath();
    c.rect(0, 0, l, haut[1]);
    c.clip();
  }
  const vues = formes =>
    formes.flatMap(({ ton, volumes }) => {
      const centres = volumes.map(([centre]) => voir(ici(centre)));
      return centres.includes(null) ? [] : [{ ton, loin: centres[0][2], fil: tendre(volumes.flatMap(([, rayons], i) => contourDe(centres[i], rayons, P))) }];
    });
  for (const { ton, fil } of [...vues(BUSTE), ...vues(TETE).sort((p, q) => q.loin - p.loin)]) {
    c.beginPath();
    for (const [x, y] of fil) c.lineTo(x, y);
    c.closePath();
    c.fillStyle = teinte || ton;
    c.fill();
  }
  c.restore();
}
function lieuPlat(c, voir, defile) {
  const { nombre, rayon } = BLOCS, tour = (2 * Math.PI) / nombre;
  for (let n = 0; n < nombre; n++) {
    const milieu = (n + 0.5) * tour - defile / rayon, demi = (0.15 + 0.2 * hasard(n)) * tour, sommet = SOL + 0.45 + 1.15 * hasard(n + 7),
      coins = [[-demi, SOL], [demi, SOL], [demi, sommet], [-demi, sommet]].map(([a, y]) => voir([rayon * Math.sin(milieu + a), y, -1 - rayon * Math.cos(milieu + a)]));
    if (coins.includes(null)) continue;
    c.beginPath();
    for (const [x, y] of coins) c.lineTo(x, y);
    c.fillStyle = `rgba(238,232,222,${0.05 + 0.05 * hasard(n + 3)})`;
    c.fill();
  }
  const fin = Math.round(LOIN / PAS), glisse = defile % PAS;
  c.lineWidth = 1;
  for (let i = -fin; i <= fin; i++)
    for (let j = -fin; j < fin; j++)
      for (const [de, a] of [[[i * PAS - glisse, j * PAS], [i * PAS - glisse, (j + 1) * PAS]], [[j * PAS, i * PAS], [(j + 1) * PAS, i * PAS]]]) {
        const [p, q] = [de, a].map(([x, z]) => voir([x, SOL, z - 1]));
        if (!p || !q) continue;
        c.strokeStyle = `rgba(238,232,222,${0.2 * Math.exp(-0.7 * long([...de, 0]))})`;
        c.beginPath();
        c.moveTo(p[0], p[1]);
        c.lineTo(q[0], q[1]);
        c.stroke();
      }
}
/** La vue entière ; `monde`, `defile`, `pas` : decor.mjs, `mannequin`. */
export function vuePlate(c, P, l, h, { monde = 0, defile = 0, pas = 0 } = {}) {
  const fond = c.createLinearGradient(0, 0, 0, h);
  FOND.forEach((teinte, i) => fond.addColorStop(i, teinte));
  c.fillStyle = fond;
  c.fillRect(0, 0, l, h);
  if (monde) lieuPlat(c, projection(P, l, h), defile);
  mannequinPlat(c, P, l, h, { pas });
}
