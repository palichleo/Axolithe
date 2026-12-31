/**
 * La boule, dessinée : le sujet au milieu, la caméra posée dessus, et l'axe qui va de l'une à l'autre. Autour, l'anneau :
 * reculer, approcher. On la regarde toujours du même point, à droite et un peu au-dessus (la caméra de face s'y voit de
 * profil : on la reconnaît) ; la caméra bouge, jamais la boule. L'unité est la distance du sujet, placé en (0, 0, 0).
 */
import { RAD, croix, fois, long, moins, plus, point, unite } from '../vecteurs.mjs';

/** Sa toile (l, h), son centre, son rayon, celui de l'anneau. */
export const BOULE = { l: 196, h: 204, x: 98, y: 92, rayon: 55, anneau: 79 };
// L'anneau va de « large » (en bas à gauche) à « gros plan » (en bas à droite) ; le plan moyen est en haut.
const OUVERTURE = 142;
const TAILLE = 0.36;
const { l: L, h: H, x: X, y: Y, rayon: R, anneau: A } = BOULE;

/** Une place autour du sujet. */
export function autour({ az, el, pres }) {
  const a = az * RAD, e = el * RAD, k = 2 ** -pres;
  return [Math.sin(a) * Math.cos(e) * k, Math.sin(e) * k, Math.cos(a) * Math.cos(e) * k];
}
/** Sur la boule, plus loin que nature se voit moins loin : la caméra tient toujours dans l'anneau. */
const serrer = place => { const n = long(place) || 1; return fois(place, (1 + (n - 1) * 0.46) / n); };
const degresDe = (pres, [loin, pres_]) => (pres > 0 ? pres / pres_ : -pres / loin) * OUVERTURE;
/** La distance que montre l'anneau à cet angle, en degrés depuis le haut. */
export const distanceA = (degres, [loin, pres]) => { const part = Math.max(-1, Math.min(1, degres / OUVERTURE)); return part > 0 ? part * pres : -part * loin; };
export const angleDe = (x, y) => Math.atan2(x - X, Y - y) / RAD;
/** Ce qu'on saisit en (x, y) : la caméra ('tour'), l'anneau ('loin'), ou rien. */
export function prise(x, y) {
  const d = Math.hypot(x - X, y - Y);
  return d < R + 11 ? 'tour' : d < A + 20 && Math.abs(angleDe(x, y)) < OUVERTURE + 26 ? 'loin' : '';
}

// ---------- la petite caméra : un corps, un objectif, un pare-soleil, deux bobines
const boite = (c, m) => ({
  v: [[-1, -1, -1], [1, -1, -1], [1, 1, -1], [-1, 1, -1], [-1, -1, 1], [1, -1, 1], [1, 1, 1], [-1, 1, 1]].map(v => v.map((x, i) => c[i] + x * m[i])),
  f: [[0, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [3, 7, 6, 2], [1, 2, 6, 5], [0, 4, 7, 3]],
});
const rond = (axe, c, r, demi, n) => {
  const tour = Array.from({ length: n }, (_, i) => i),
    v = [-1, 1].flatMap(s => tour.map(i => {
      const x = Math.cos((i / n) * 2 * Math.PI) * r, y = Math.sin((i / n) * 2 * Math.PI) * r;
      return axe === 'x' ? [c[0] + s * demi, c[1] + x, c[2] + y] : [c[0] + x, c[1] + y, c[2] + s * demi];
    }));
  return { v, f: [[...tour].reverse(), tour.map(i => i + n), ...tour.map(i => [i, (i + 1) % n, n + ((i + 1) % n), n + i])] };
};
const evase = (z0, l0, h0, z1, l1, h1) => ({ ...boite([0, 0, 0], [1, 1, 1]), v: [[-l1, -h1, z1], [l1, -h1, z1], [l1, h1, z1], [-l1, h1, z1], [-l0, -h0, z0], [l0, -h0, z0], [l0, h0, z0], [-l0, h0, z0]] });
// `ton` : la clarté de chaque pièce, de 0 à 1.
const CAMERA = [
  { ...boite([0, -0.04, 0], [0.27, 0.31, 0.46]), ton: 1 },
  { ...rond('z', [0, -0.04, -0.56], 0.18, 0.12, 14), ton: 0.62 },
  { ...evase(-0.66, 0.2, 0.17, -0.98, 0.37, 0.3), ton: 0.78 },
  { ...rond('x', [0, 0.62, 0.27], 0.37, 0.12, 22), ton: 0.94 },
  { ...rond('x', [0, 0.56, -0.4], 0.3, 0.12, 20), ton: 0.94 },
];

// ---------- d'où on la regarde
const E = unite(autour({ az: 38, el: 20, pres: 0 })),
  D = unite(croix(fois(E, -1), [0, 1, 0])),
  U = croix(D, fois(E, -1)),
  LUMIERE = unite(plus(plus(fois(D, -0.5), fois(U, 0.85)), fois(E, 0.55)));
const pj = p => [X + R * point(p, D), Y - R * point(p, U), point(p, E)],
  ivoire = a => `rgba(238,232,222,${a})`;

/** Le dessinateur d'une boule. `decor` (vue/decor.mjs) y met le sujet et la peau de verre ; sans lui, une silhouette plate. */
export function dessinateur(decor) {
  const petit = Object.assign(document.createElement('canvas'), { width: 1, height: 1 });

  /** Une ligne sur la boule, vive devant et pâle derrière. */
  function ligne(c, lieux, devant, derriere, epais) {
    const points = lieux.map(p => pj(serrer(p)));
    for (let i = 1; i < points.length; i++) {
      const [a, b] = [points[i - 1], points[i]], k = Math.min(1, Math.max(0, ((a[2] + b[2]) / 2) * 2.6 + 0.5));
      c.beginPath();
      c.moveTo(a[0], a[1]);
      c.lineTo(b[0], b[1]);
      c.strokeStyle = ivoire(derriere + (devant - derriere) * k);
      c.lineWidth = epais;
      c.stroke();
    }
  }
  /** La caméra en `o`, tournée vers `d`. `clair` : sa lumière. */
  function camera(c, o, d, clair, opaque) {
    const r = unite(croix(d, [0, 1, 0])), u = croix(r, d),
      pieces = CAMERA.map(({ v, f, ton }) => {
        const w = v.map(q => plus(o, plus(plus(fois(r, q[0] * TAILLE), fois(u, q[1] * TAILLE)), fois(d, -q[2] * TAILLE))));
        return { f, w, s: w.map(pj), ton, z: w.reduce((n, q) => n + point(q, E), 0) / w.length };
      }).sort((a, b) => a.z - b.z);
    c.save();
    c.globalAlpha = opaque;
    c.lineJoin = 'round';
    for (const { f, w, s, ton } of pieces)
      for (const face of f) {
        const [a, b, g] = face.map(i => w[i]);
        let n = unite(croix(moins(b, a), moins(g, a)));
        // (Une face vue de dos ne se dessine pas ; celles des bobines, si : un disque n'a pas d'envers.)
        if (point(n, E) < 0) { if (face.length !== 4) continue; n = fois(n, -1); }
        const t = Math.min(1, (0.26 + 0.86 * Math.max(0, point(n, LUMIERE))) * ton * clair);
        c.beginPath();
        face.forEach((i, k) => (k ? c.lineTo(s[i][0], s[i][1]) : c.moveTo(s[i][0], s[i][1])));
        c.closePath();
        c.fillStyle = `rgb(${Math.round(18 + 226 * t)},${Math.round(17 + 221 * t)},${Math.round(16 + 211 * t)})`;
        c.fill();
        c.strokeStyle = face.length > 4 ? 'rgba(11,11,10,.9)' : c.fillStyle;
        c.lineWidth = face.length > 4 ? 0.9 : 0.5;
        c.stroke();
      }
    c.restore();
  }
  /** L'arc de l'anneau, de `a` à `b` degrés depuis le haut. */
  function arc(c, a, b, couleur, epais) {
    c.beginPath();
    c.arc(X, Y, A, (Math.min(a, b) - 90) * RAD, (Math.max(a, b) - 90) * RAD);
    c.strokeStyle = couleur;
    c.lineWidth = epais;
    c.lineCap = 'round';
    c.stroke();
  }
  const surAnneau = (a, r = A) => [X + r * Math.sin(a * RAD), Y - r * Math.cos(a * RAD)];
  /** Une tête et des épaules, plates : `t` son rayon. */
  function silhouette(c, x, y, t) {
    c.beginPath();
    c.arc(x, y, t, 0, 7);
    c.fill();
    c.beginPath();
    c.ellipse(x, y + t * 2.55, t * 1.7, t * 1.35, 0, 0, 7);
    c.fill();
  }
  /** Au bout de l'anneau, un cadre et quelqu'un dedans : petit de loin, grand de près. */
  function cadre(c, a, tete, vif) {
    const [x, y] = surAnneau(a, A + 1);
    c.save();
    c.strokeStyle = c.fillStyle = ivoire(vif);
    c.lineWidth = 1.2;
    c.strokeRect(x - 7.5, y - 6, 15, 12);
    c.beginPath();
    c.rect(x - 7, y - 5.5, 14, 11);
    c.clip();
    silhouette(c, x, y - (tete > 2 ? 0.4 : 0), tete);
    c.restore();
  }
  function sujet(c, px, vive) {
    const cote = Math.round(R * 2 * px);
    c.save();
    c.beginPath();
    c.arc(X, Y, R - 1, 0, 7);
    c.clip();
    c.globalAlpha = 0.72 + 0.28 * vive;
    if (decor) {
      // (Le même à chaque image : dessiné une fois par taille.)
      if (petit.width !== cote) {
        petit.width = petit.height = cote;
        const o = plus([0, 0, -1], fois(E, 6));
        decor.mannequin({ o, d: fois(E, -1), r: D, u: U }, [8.4, 8.4], cote, cote, { fond: false });
        decor.verser(petit.getContext('2d'), cote, cote);
      }
      c.drawImage(petit, X - R, Y - R, R * 2, R * 2);
    } else {
      c.fillStyle = '#3a3936';
      silhouette(c, X, Y - 10, 11);
    }
    c.restore();
  }

  /**
   * `camera` : `{ o, d }`, sa place autour du sujet et où elle regarde ; `pres` et `bornes` : ce que dit l'anneau, `bornes` à null
   * quand il est éteint ; `points` : les places connues ; `chemin` : les places d'un mouvement, de son début à sa fin ; `vive` : de
   * 0 (au repos) à 1 (tenue) ; `tenu` : 'tour', 'loin' ou ''. `px` : les points de la toile par unité.
   */
  return function dessiner(c, px, { camera: { o, d }, pres, bornes, points, chemin, vive, tenu }) {
    c.setTransform(px, 0, 0, px, 0, 0);
    c.clearRect(0, 0, L, H);
    // Un verre fumé : la boule se lit sur une image claire comme sur une sombre.
    const bord = A + 13, fume = c.createRadialGradient(X, Y, R * 0.2, X, Y, bord);
    fume.addColorStop(0, `rgba(9,9,8,${0.66 + 0.12 * vive})`);
    fume.addColorStop(R / bord, `rgba(9,9,8,${0.6 + 0.12 * vive})`);
    fume.addColorStop(0.8, `rgba(9,9,8,${0.4 + 0.16 * vive})`);
    fume.addColorStop(1, 'rgba(9,9,8,0)');
    c.fillStyle = fume;
    c.fillRect(0, 0, L, H);
    c.fillStyle = 'rgba(11,11,10,.55)';
    c.beginPath();
    c.arc(X, Y, R, 0, 7);
    c.fill();

    const place = serrer(o), devant = point(place, E) > -0.05,
      el = Math.asin(Math.max(-1, Math.min(1, o[1] / (long(o) || 1)))) / RAD,
      az = Math.atan2(o[0], o[2]) / RAD,
      rails = Array.from({ length: 73 }, (_, i) => autour({ az: i * 5, el, pres: 0 })),
      lespoints = quoi => {
        for (const p of points) {
          const [x, y, z] = pj(p);
          // (Celle où est la caméra est dessous.)
          if (z > 0 !== quoi || long(moins(p, fois(o, 1 / long(o)))) < 0.03) continue;
          c.fillStyle = ivoire(quoi ? 0.34 + 0.34 * vive : 0.12);
          c.beginPath();
          c.arc(x, y, quoi ? 1.35 : 1, 0, 7);
          c.fill();
        }
      },
      lacamera = () => {
        // L'axe : de l'objectif jusqu'à ce qu'elle regarde, à la distance du sujet.
        const but = pj(plus(place, fois(d, long(place)))), bout = pj(plus(place, fois(d, TAILLE))), g = c.createLinearGradient(bout[0], bout[1], but[0], but[1]);
        g.addColorStop(0, ivoire(0.95));
        g.addColorStop(1, ivoire(0.3));
        c.beginPath();
        c.moveTo(bout[0], bout[1]);
        c.lineTo(but[0], but[1]);
        c.strokeStyle = g;
        c.lineWidth = 1.5;
        c.stroke();
        camera(c, place, d, (devant ? 0.92 : 0.6) + 0.08 * vive, devant ? 1 : 0.72);
      };
    c.lineCap = 'butt';
    ligne(c, rails, 0, 0.1 + 0.05 * vive, 1);
    lespoints(false);
    if (!devant) lacamera();
    sujet(c, px, vive);
    if (decor) {
      const tl = Math.round(L * px), th = Math.round(H * px);
      decor.bulle(tl, th, X * px, Y * px, R * px, az * RAD + el * 0.02, vive);
      c.setTransform(1, 0, 0, 1, 0, 0);
      decor.verser(c, tl, th);
      c.setTransform(px, 0, 0, px, 0, 0);
    }
    ligne(c, rails, 0.26 + 0.2 * vive, 0, 1);
    lespoints(true);
    if (chemin) {
      ligne(c, chemin, 1, 0.34, 2.4);
      for (const [bout, plein] of [[chemin[0], false], [chemin.at(-1), true]]) {
        const [x, y, z] = pj(serrer(bout));
        c.beginPath();
        c.arc(x, y, 3.4, 0, 7);
        c.fillStyle = plein ? ivoire(z > 0 ? 1 : 0.5) : '#0b0b0a';
        c.fill();
        c.strokeStyle = ivoire(z > 0 ? 1 : 0.5);
        c.lineWidth = 1.4;
        c.stroke();
      }
    }
    if (devant) lacamera();

    // L'anneau. Éteint, il reste à sa place, sans poignée.
    const vif = !bornes ? 0.4 : 1, la = bornes ? degresDe(pres, bornes) : 0;
    arc(c, -OUVERTURE, OUVERTURE, ivoire((0.17 + 0.1 * vive) * vif), 2);
    for (const a of [-OUVERTURE, 0, OUVERTURE]) {
      const [x1, y1] = surAnneau(a, A - 5), [x2, y2] = surAnneau(a, A + 5);
      c.beginPath();
      c.moveTo(x1, y1);
      c.lineTo(x2, y2);
      c.strokeStyle = ivoire((0.34 + 0.24 * vive) * vif);
      c.lineWidth = 1.2;
      c.stroke();
    }
    cadre(c, -OUVERTURE - 14, 1.7, (0.6 + 0.3 * vive) * vif);
    cadre(c, OUVERTURE + 14, 3.6, (0.6 + 0.3 * vive) * vif);
    if (!bornes) return;
    if (Math.abs(la) > 1.5) arc(c, 0, la, ivoire(0.95), 2.4);
    const [kx, ky] = surAnneau(la);
    c.save();
    c.shadowColor = 'rgba(0,0,0,.6)';
    c.shadowBlur = 6;
    c.fillStyle = tenu === 'loin' ? '#fff' : '#eee8de';
    c.beginPath();
    c.arc(kx, ky, tenu === 'loin' ? 7.4 : 6.2, 0, 7);
    c.fill();
    c.restore();
  };
}
