/** Des couches (public/vivant/icone.mjs) peintes au pixel, sans bibliothèque : chaque point sait quelle part de lui est couverte. */

/** Les courbes d'un contour SVG (M H V L Q C A z, en absolu), en petits traits : une liste de tours. */
function traits(trace, [k, dx, dy]) {
  const tours = [],
    mots = trace.match(/[A-Za-z]|-?(?:\d+\.?\d*|\.\d+)(?:e-?\d+)?/g);
  let tour, geste, x = 0, y = 0;
  const vers = (a, b) => ((x = a), (y = b), tour.push([a * k + dx, b * k + dy])),
    courbe = (n, ou) => {
      for (let i = 1; i <= n; i++) vers(...ou(i / n));
    };
  for (let i = 0; i < mots.length; ) {
    if (/[A-Za-z]/.test(mots[i])) geste = mots[i++];
    const n = combien => Array.from({ length: combien }, () => Number(mots[i++]));
    if (geste === 'z' || geste === 'Z') continue;
    if (geste === 'M') {
      tours.push((tour = []));
      vers(...n(2));
      geste = 'L';
    } else if (geste === 'L') vers(...n(2));
    else if (geste === 'H') vers(n(1)[0], y);
    else if (geste === 'V') vers(x, n(1)[0]);
    else if (geste === 'Q') {
      const [a, b, c, d] = n(4),
        [x0, y0] = [x, y];
      courbe(24, t => [(1 - t) ** 2 * x0 + 2 * t * (1 - t) * a + t * t * c, (1 - t) ** 2 * y0 + 2 * t * (1 - t) * b + t * t * d]);
    } else if (geste === 'C') {
      const [a, b, c, d, e, f] = n(6),
        [x0, y0] = [x, y],
        en = (p, q, r, s, t) => (1 - t) ** 3 * p + 3 * t * (1 - t) ** 2 * q + 3 * t * t * (1 - t) * r + t ** 3 * s;
      courbe(24, t => [en(x0, a, c, e, t), en(y0, b, d, f, t)]);
    } else if (geste === 'A') {
      // (Un cercle : deux rayons égaux, un demi-tour au plus.)
      const [r, , , grand, sens, x1, y1] = n(7),
        [x0, y0] = [x, y],
        corde = Math.hypot(x1 - x0, y1 - y0),
        h = Math.sqrt(Math.max(0, r * r - (corde * corde) / 4)) * (grand === sens ? -1 : 1),
        cx = (x0 + x1) / 2 - (h * (y1 - y0)) / corde,
        cy = (y0 + y1) / 2 + (h * (x1 - x0)) / corde,
        debut = Math.atan2(y0 - cy, x0 - cx);
      let angle = Math.atan2(y1 - cy, x1 - cx) - debut;
      if (sens && angle < 0) angle += 2 * Math.PI;
      if (!sens && angle > 0) angle -= 2 * Math.PI;
      courbe(96, t => (t === 1 ? [x1, y1] : [cx + r * Math.cos(debut + angle * t), cy + r * Math.sin(debut + angle * t)]));
    } else throw new Error(`Geste inconnu dans un contour : ${geste}`);
  }
  return tours;
}

/** La part couverte de chaque point, de 0 à 1 : l'aire exacte sous chaque trait, additionnée ligne à ligne. */
export function couverture({ trace, place = [1, 0, 0] }, large, haut) {
  const somme = new Float64Array(large * haut + 1),
    couvert = new Float64Array(large * haut);
  for (const tour of traits(trace, place))
    tour.forEach((p, n) => {
      const q = tour[(n + 1) % tour.length];
      if (p[1] === q[1]) return;
      const [signe, a, b] = p[1] < q[1] ? [1, p, q] : [-1, q, p],
        pente = (b[0] - a[0]) / (b[1] - a[1]);
      let x = a[0] + pente * Math.max(0, -a[1]);
      for (let ligne = Math.max(0, Math.floor(a[1])); ligne < Math.min(haut, Math.ceil(b[1])); ligne++) {
        const dy = Math.min(ligne + 1, b[1]) - Math.max(ligne, a[1]),
          suite = x + pente * dy,
          d = signe * dy,
          [x0, x1] = x < suite ? [x, suite] : [suite, x],
          i0 = Math.floor(x0),
          i1 = Math.ceil(x1),
          pose = (i, v) => {
            if (i < large) somme[ligne * large + Math.max(0, i)] += v;
          };
        if (i1 <= i0 + 1) {
          const milieu = (x0 + x1) / 2 - i0;
          pose(i0, d * (1 - milieu));
          pose(i0 + 1, d * milieu);
        } else {
          const s = 1 / (x1 - x0),
            a0 = 0.5 * s * (1 - (x0 - i0)) ** 2,
            am = 0.5 * s * (x1 - i1 + 1) ** 2;
          pose(i0, d * a0);
          if (i1 === i0 + 2) pose(i0 + 1, d * (1 - a0 - am));
          else {
            const a1 = s * (1.5 - (x0 - i0));
            pose(i0 + 1, d * (a1 - a0));
            for (let i = i0 + 2; i < i1 - 1; i++) pose(i, d * s);
            pose(i1 - 1, d * (1 - (a1 + (i1 - i0 - 3) * s) - am));
          }
          pose(i1, d * am);
        }
        x = suite;
      }
    });
  for (let y = 0; y < haut; y++)
    for (let x = 0, s = 0; x < large; x++) {
      s += somme[y * large + x];
      couvert[y * large + x] = Math.min(1, Math.abs(s));
    }
  return couvert;
}

const rvb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
function teinteA(teinte, [k, dx, dy]) {
  if (typeof teinte === 'string') {
    const c = rvb(teinte);
    return () => c;
  }
  const { de, a, tons } = teinte,
    v = [a[0] - de[0], a[1] - de[1]],
    long = v[0] ** 2 + v[1] ** 2,
    c = tons.map(rvb);
  return (x, y) => {
    const t = (((x - dx) / k - de[0]) * v[0] + ((y - dy) / k - de[1]) * v[1]) / long,
      ou = Math.min(1, Math.max(0, t)) * (c.length - 1),
      i = Math.min(c.length - 2, Math.floor(ou));
    return c[i].map((un, z) => un + (c[i + 1][z] - un) * (ou - i));
  };
}

/** Les points (rouge, vert, bleu, transparence) des couches peintes l'une sur l'autre. */
export function peindre(couches, large, haut = large) {
  const points = new Float64Array(4 * large * haut); // (les couleurs, déjà multipliées par leur transparence)
  for (const couche of couches) {
    const couvert = couche.couvert ?? couverture(couche, large, haut),
      teinte = teinteA(couche.teinte, couche.place ?? [1, 0, 0]);
    for (let y = 0, i = 0; y < haut; y++)
      for (let x = 0; x < large; x++, i++) {
        const a = couvert[i] * (couche.opacite ?? 1);
        if (!a) continue;
        const c = teinte(x + 0.5, y + 0.5);
        for (let z = 0; z < 3; z++) points[4 * i + z] = c[z] * a + points[4 * i + z] * (1 - a);
        points[4 * i + 3] = a + points[4 * i + 3] * (1 - a);
      }
  }
  return Uint8Array.from(points, (v, i) => {
    const a = points[i | 3];
    return Math.round(i % 4 === 3 ? 255 * v : a && v / a);
  });
}

/** Une ombre : ce que couvre un dessin, flouté de `ecart` pixels et descendu de `bas`. */
export function ombre(couvert, large, haut, ecart, bas = 0) {
  const r = Math.ceil(3 * ecart),
    noyau = Array.from({ length: 2 * r + 1 }, (_, i) => Math.exp(-((i - r) ** 2) / (2 * ecart * ecart))),
    total = noyau.reduce((s, v) => s + v),
    passer = (de, pas, n, fin, saut) => {
      const vers = new Float64Array(de.length);
      for (let l = 0; l < fin; l++)
        for (let i = 0; i < n; i++) {
          let s = 0;
          for (let j = Math.max(-r, -i); j <= Math.min(r, n - 1 - i); j++) s += de[l * saut + (i + j) * pas] * noyau[j + r];
          vers[l * saut + i * pas] = s / total;
        }
      return vers;
    },
    flou = passer(passer(couvert, 1, large, haut, large), large, haut, large, 1);
  return flou.map((_, i) => (i >= bas * large ? flou[i - bas * large] : 0));
}
