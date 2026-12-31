/**
 * L'icône d'Axolithe : le logo sur sa tuile grise, les branchies aux couleurs du fond. En couches, que la page écrit en SVG
 * (`enSvg`) et que l'outil des icônes peint au pixel (rust/outils/icones.mjs).
 *
 * Une couche : `trace`, son contour ; `teinte`, une couleur, ou un dégradé `{ de: [x, y], a: [x, y], tons }` ; `place` : [échelle, x, y].
 */
import './forme.js';

const { ESSENCE, TONS, forme, tracer } = globalThis.AXO,
  /** Le gris de la tuile, éclairci vers le haut, et son filet : sinon elle se fond dans une barre sombre. */
  GRIS = { fond: ['#453b43', '#2e252c'], filet: ['#6a5e67', '#453b43'] },
  // La taille du logo dans une tuile : toujours une taille calée sur les pixels. Au-delà, sa part de la tuile.
  DANS = { 16: 12, 20: 16, 24: 18, 30: 20, 32: 24, 36: 24, 40: 32, 48: 36, 64: 48 },
  PART = 0.68;
export const BORD = GRIS.fond[1];

/** Un carré aux coins ronds ; `envers` : tourné dans l'autre sens, il creuse celui qui l'entoure. */
function carre(x, c, r, envers = false) {
  const a = x + r,
    b = x + c - r,
    fin = x + c;
  if (!r) return `M${x} ${x}H${fin}V${fin}H${x}z`;
  return envers
    ? `M${a} ${x}A${r} ${r} 0 0 0 ${x} ${a}V${b}A${r} ${r} 0 0 0 ${a} ${fin}H${b}A${r} ${r} 0 0 0 ${fin} ${b}V${a}A${r} ${r} 0 0 0 ${b} ${x}z`
    : `M${a} ${x}H${b}A${r} ${r} 0 0 1 ${fin} ${a}V${b}A${r} ${r} 0 0 1 ${b} ${fin}H${a}A${r} ${r} 0 0 1 ${x} ${b}V${a}A${r} ${r} 0 0 1 ${a} ${x}z`;
}

/** Les couches du logo seul, à `cote` : la tête, puis les branchies. */
export function logo(cote, { tete = TONS.tete, branchies = TONS.branchie, place = [1, 0, 0] } = {}) {
  const f = forme(cote);
  return [
    { trace: tracer(f.tete), teinte: tete, place },
    { trace: f.branchies.map(tracer).join(''), teinte: branchies, place },
  ];
}

/** Sur le bureau, `fleche` : la flèche des raccourcis de Windows prend le coin du bas, à gauche ; le logo s'en écarte. `plein` : sans coins ronds. */
export function icone(px, { fleche = false, plein = false } = {}) {
  const cote = DANS[px] ?? px * PART,
    marge = (px - cote) / 2,
    coin = plein ? 0 : Math.round(px * 22) / 100,
    vertical = tons => ({ de: [0, 0], a: [0, px], tons }),
    place = [1, marge + (fleche ? Math.round(px * 0.05) : 0), marge - (fleche ? Math.round(px * 0.07) : 0)];
  return [
    { trace: carre(0, px, coin), teinte: vertical(GRIS.fond) },
    // (À 20 pixels et moins, un filet brouille le bord.)
    ...(px > 20 && !plein ? [{ trace: carre(0, px, coin) + carre(1, px - 2, coin - 1, true), teinte: vertical(GRIS.filet) }] : []),
    ...logo(cote, { branchies: { de: [cote * 0.1, 0], a: [cote * 0.4, cote], tons: ESSENCE }, place }),
  ];
}

/** Des couches, dans une image SVG de `large` sur `haut`. */
export function enSvg(couches, large, haut = large, plus = '') {
  const degrades = [],
    peindre = teinte => {
      if (typeof teinte === 'string') return teinte;
      const { de, a, tons } = teinte,
        id = 'd' + degrades.length;
      degrades.push(
        `<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="${de[0]}" y1="${de[1]}" x2="${a[0]}" y2="${a[1]}">` +
          tons.map((ton, i) => `<stop offset="${i / (tons.length - 1)}" stop-color="${ton}"/>`).join('') +
          '</linearGradient>',
      );
      return `url(#${id})`;
    },
    traces = couches.map(({ trace, teinte, place: [k, x, y] = [1, 0, 0] }) => {
      const ou = k === 1 && !x && !y ? '' : ` transform="translate(${x} ${y})${k === 1 ? '' : ` scale(${k})`}"`;
      return `<path${ou} fill="${peindre(teinte)}" d="${trace}"/>`;
    });
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${large} ${haut}" width="${large}" height="${haut}">` +
    (degrades.length ? `<defs>${degrades.join('')}</defs>` : '') + traces.join('') + plus + '</svg>'
  );
}
