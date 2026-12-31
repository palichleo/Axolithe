/** Les couleurs qui se mélangent, en OKLab : jamais par une couleur qu'on n'a pas voulue. */
const lin = v => (v < 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4));

/** Une couleur « #rrggbb ». */
export function oklab(hex) {
  const c = [1, 3, 5].map(i => lin(parseInt(hex.slice(i, i + 2), 16) / 255)),
    l = Math.cbrt(0.4122214708 * c[0] + 0.5363325363 * c[1] + 0.0514459929 * c[2]),
    m = Math.cbrt(0.2119034982 * c[0] + 0.6806995451 * c[1] + 0.1073969566 * c[2]),
    s = Math.cbrt(0.0883024619 * c[0] + 0.2817188376 * c[1] + 0.6299787005 * c[2]);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}
/** Rouge, vert, bleu, de 0 à 255. */
export function octets(o) {
  const l = Math.pow(o[0] + 0.3963377774 * o[1] + 0.2158037573 * o[2], 3),
    m = Math.pow(o[0] - 0.1055613458 * o[1] - 0.0638541728 * o[2], 3),
    s = Math.pow(o[0] - 0.0894841775 * o[1] - 1.291485548 * o[2], 3);
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ].map(v => {
    const c = Math.min(1, Math.max(0, v));
    return 255 * (c < 0.0031308 ? c * 12.92 : 1.055 * Math.pow(c, 1 / 2.4) - 0.055);
  });
}
/** De la couleur `a` à la couleur `b`. */
export function entre(a, b, t) {
  return a.map((v, i) => v + (b[i] - v) * t);
}
