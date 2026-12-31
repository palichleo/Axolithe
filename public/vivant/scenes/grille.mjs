/**
 * La grille des petites scènes : des carrés, un cadre où l'on dessine, des dessins de lettres ; et leurs couleurs, celles de la nuit des
 * Autorisations. Rien ici ne sait ce qu'une scène raconte.
 */
/** Les rangées ; les colonnes suivent la place. */
export const R = 20;
const hex = s => [1, 3, 5].map(i => parseInt(s.slice(i, i + 2), 16));
export const I = hex('#eee8de');
export const LUNE = [246, 228, 232];
export const VIOLET = hex('#8f86ff');
export const EAU = hex('#5fb7b0');
export const MAUVE = hex('#b06ad0');
export const NOIR = [10, 10, 9];
export const GRIS = hex('#8d8981');
const NUIT = [
    [11, 13, 34],
    [44, 40, 118],
    [112, 58, 150],
    [196, 112, 172],
  ],
  JOUR = [
    [10, 40, 58],
    [14, 98, 112],
    [48, 176, 162],
    [178, 236, 216],
  ];
export const borne = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
export const doux = v => ((v = borne(v)), v * v * (3 - 2 * v));
/** Où en est `t` entre deux instants, de 0 à 1. */
export const entre = (t, a, b) => borne((t - a) / (b - a));
export const mele = (a, b, k) => a.map((z, i) => z + (b[i] - z) * k);
export const fois = (a, k) => a.map(z => z * k);
export const plus = (a, k) => a.map(z => z + k);
/** Un hasard toujours le même pour un carré. */
export const alea = (x, y, g = 0) => {
  let h = (x * 374761393 + y * 668265263 + g * 1442695041) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
};
/** Le ciel à la hauteur `v` (0 en haut), de la nuit au jour. */
export function ciel(v, jour = 0) {
  const a = borne(v, 0, 0.9999) * 3,
    i = Math.floor(a),
    c = p => mele(p[i], p[i + 1], a - i);
  return jour <= 0 ? c(NUIT) : jour >= 1 ? c(JOUR) : mele(c(NUIT), c(JOUR), jour);
}
/** `p` pose un carré, `r` un rectangle, `tout` peint le cadre, `dans` le resserre, `dessin` pose des lettres ; `reprendre` rend les carrés de `avant` là où `garde` le dit. */
export function grille(L, H) {
  const px = new Uint8ClampedArray(L * H * 4);
  let bord = [0, 0, L, H];
  const g = {
    L,
    H,
    px,
    p(x, y, c) {
      x = Math.floor(x);
      y = Math.floor(y);
      if (x < bord[0] || y < bord[1] || x >= bord[2] || y >= bord[3]) return;
      const i = (y * L + x) * 4;
      px[i] = c[0];
      px[i + 1] = c[1];
      px[i + 2] = c[2];
      px[i + 3] = 255;
    },
    r(x, y, l, h, c) {
      for (let j = 0; j < h; j++) for (let i = 0; i < l; i++) g.p(x + i, y + j, c);
    },
    tout(f) {
      for (let y = bord[1]; y < bord[3]; y++)
        for (let x = bord[0]; x < bord[2]; x++) {
          const c = f(x, y);
          if (c) g.p(x, y, c);
        }
    },
    dans(x, y, l, h, f) {
      const avant = bord;
      bord = [Math.max(avant[0], x), Math.max(avant[1], y), Math.min(avant[2], x + l), Math.min(avant[3], y + h)];
      f();
      bord = avant;
    },
    reprendre(avant, garde, [x0, y0, x1, y1] = [0, 0, L, H]) {
      for (let y = y0; y < y1; y++)
        for (let x = x0; x < x1; x++)
          if (garde(x, y)) {
            const i = (y * L + x) * 4;
            px.set(avant.subarray(i, i + 4), i);
          }
    },
    cadre(x, y, l, h, c = I) {
      g.r(x, y, l, 1, c);
      g.r(x, y + h - 1, l, 1, c);
      g.r(x, y, 1, h, c);
      g.r(x + l - 1, y, 1, h, c);
    },
    dessin(lignes, x, y, couleurs) {
      lignes.forEach((ligne, j) =>
        [...ligne].forEach((lettre, i) => couleurs[lettre] && g.p(x + i, y + j, couleurs[lettre])),
      );
    },
  };
  g.r(0, 0, L, H, NOIR);
  return g;
}
