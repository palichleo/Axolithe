// L'attente d'une création : les carrés (attente.js de la maquette « attente-creation », son calcul tel quel ; seule la façon de
// le sortir change). Ivoire sur sombre, toile 2D, sans bibliothèque ni WebGL. Ce qui l'entoure est dans carres.mjs et avancee.mjs.
// Des carrés respirent, prennent leur place depuis le centre, deviennent des fenêtres sur l'aperçu et grandissent. Ils restent tous là
// jusqu'au bout : la grille ne s'efface qu'à la fin, partout à la fois.
//   largeur, hauteur : la place, en pixels de la page. La toile peut être plus fine (125 %, 200 %) : la fonction lit sa vraie taille.
//   avancee : de 0 à 1, null tant qu'elle n'est pas connue. Pendant « finit », la part de la fin déjà jouée, de 0 à 1.
//   temps : en secondes. graine : un nombre par création. petit : le dessin des petites places. calme : « moins d'animations ».
//   etat : « prepare », « avance », « finit ». image : l'aperçu, puis l'image finie, ou null. « finit » sans image : tout s'en va sur place.
//   vierge : vrai si aucun aperçu n'a été montré avant l'image finie (facultatif).
// Rien n'est gardé d'un appel à l'autre.
export const peindre = (() => {
  const cl = (v, a = 0, b = 1) => v < a ? a : v > b ? b : v, S = v => { v = cl(v); return v * v * (3 - 2 * v); }, mix = (a, b, t) => a + (b - a) * t, frac = v => v - Math.floor(v);
  const has = (a, b = 0, c = 0) => { let h = (a * 374761393 + b * 668265263 + c * 1442695041) | 0; h = Math.imul(h ^ (h >>> 13), 1274126177); return ((h ^ (h >>> 16)) >>> 0) / 4294967296; };
  // un bruit doux, de 0 à 1, en trois dimensions (la troisième est le temps)
  const TB = new Float32Array(4096); for (let i = 0; i < 4096; i++) TB[i] = has(i, 7, 3);
  const cn = (x, y, z) => TB[(x * 73 + y * 1259 + z * 2741) & 4095];
  function bruit(x, y, z) {
    const X = Math.floor(x), Y = Math.floor(y), Z = Math.floor(z), u = S(x - X), v = S(y - Y), w = S(z - Z);
    const f = k => { const a = cn(X, Y, k), b = cn(X + 1, Y, k), d = cn(X, Y + 1, k), e = cn(X + 1, Y + 1, k); return a + (b - a) * u + (d - a + (a - b - d + e) * u) * v; };
    return f(Z) * (1 - w) + f(Z + 1) * w;
  }
  const FOND = '#0A0A09';
  // la chaleur du logo : un carré qui attend est froid (métal noir), un carré qui calcule est ivoire
  const CH = [[38, 38, 42], [50, 49, 53], [80, 78, 75], [127, 123, 116], [175, 170, 160], [208, 202, 191], [238, 232, 222]], NC = 12;
  const CHALEUR = [...Array(NC + 1).keys()].map(i => { const v = i / NC * (CH.length - 1), n = Math.min(CH.length - 2, Math.floor(v)), f = v - n; return `rgb(${CH[n].map((q, j) => Math.round(q + (CH[n + 1][j] - q) * f)).join(',')})`; });
  // l'image couvre la place, centrée
  const taille = im => [im.naturalWidth || im.videoWidth || im.width, im.naturalHeight || im.videoHeight || im.height];
  function pose(c, im, W, H) { const [a, b] = taille(im), k = Math.max(W / a, H / b); c.imageSmoothingEnabled = true; c.imageSmoothingQuality = k < 1 ? 'medium' : 'low'; c.drawImage(im, (W - a * k) / 2, (H - b * k) / 2, a * k, b * k); }
  // les trois tailles du logo : chaque carré passe vite de l'une à l'autre, et s'arrête à la troisième
  const marches = v => .42 * S(v / .1) + .22 * S((v - .34) / .12) + .18 * S((v - .62) / .12);

  return function peindre(c, o) {
    const W = c.canvas.width, H = c.canvas.height, k = W / o.largeur, fin = o.etat === 'finit', f = fin ? cl(o.avancee || 0) : 0, p = fin ? 1 : o.etat !== 'prepare' && o.avancee != null ? cl(o.avancee) : 0;
    const im = o.image && taille(o.image)[0] ? o.image : null, vierge = fin && !!o.vierge, t = o.calme ? 1.7 : o.temps, g = o.graine || 0;
    c.setTransform(1, 0, 0, 1, 0, 0); c.globalCompositeOperation = 'source-over'; c.globalAlpha = 1; c.clearRect(0, 0, W, H);
    if (fin && im && f >= 1) return pose(c, im, W, H);
    // finie sans image (un son, une création ratée ou arrêtée) : tout s'en va sur place
    if (fin && !im) { if (f >= 1) return; c.globalAlpha = 1 - S(f); } const voile = c.globalAlpha;

    // la grille : un pas entier, centrée ; les carrés du bord sont coupés par le cadre
    const P = Math.max(4, Math.round((o.petit ? 6.6 : cl(Math.sqrt(o.largeur * o.hauteur) / 46, 7.5, 12.5)) * k)), nx = Math.ceil(W / P), ny = Math.ceil(H / P), x0 = Math.floor((W - nx * P) / 2) + P / 2, y0 = Math.floor((H - ny * P) / 2) + P / 2;
    const LF = .46, q = p > 0 ? p * 1.42 : -1, tard = S((p - .45) / .55), froids = Array.from({ length: NC + 1 }, () => []), vus = [];
    for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) {
      const dx = (i + .5) / nx * 2 - 1, dy = (j + .5) / ny * 2 - 1, r = Math.sqrt(dx * dx + dy * dy) / 1.4143, h1 = has(i, j, g), h2 = has(i, j, g + 11);
      const s = q < 0 ? 0 : cl((q - r * .84 - .16 * bruit(i * .15 + 9, j * .15, g * 5.3)) / LF), x = x0 + i * P, y = y0 + j * P;
      // quelques carrés calculent : ils s'allument d'un coup, puis refroidissent en 0,3 s
      const T = 1.1 + 1.9 * h1, u = frac(t / T + h2) * T, eclat = S((bruit(i * .16, j * .16 + g * 3.7, t * .7) - .5) / .22) * (u < .05 ? u / .05 : Math.exp(-(u - .05) / .3));
      let cote, chaud;
      if (s <= 0) { // il attend : la lumière respire depuis le centre
        const re = r * (1.12 - .5 * (bruit(i * .09, j * .09, t * .4 + g) - .5)), onde = .5 + .5 * Math.sin(6.283 * (re * 1.25 - t * .36)), lueur = S(1.12 - re * 1.35) * (.2 + .8 * onde * onde) * (p > 0 ? 1 - .65 * p : 1), e = eclat * (1 - .5 * r);
        cote = Math.max(mix(.17, .5, lueur), .62 * e); chaud = Math.max(mix(.1, .62, lueur), .95 * e);
      } else if (im && !vierge) { // à sa place : une fenêtre sur l'aperçu. Elle grandit sans jamais toucher sa voisine, et respire sur place
        cote = (marches(s) + .08 * tard) * (1 - .075 * S((bruit(i * .09, j * .09 + g, t * .8) - .5) / .34) * (1 - f));
        const a = cote * P; vus.push(x - a / 2, y - a / 2, a); continue;
      } else { // à sa place, sans aperçu : un carré ivoire, plus chaud au centre, puis partout
        const m = mix(1 - S(r * 1.15), .8, tard * .8), rf = Math.exp(-Math.pow(frac(t / 3.2) * 1.7 - .2 - r, 2) / .012), pr = S(s * 1.4); cote = mix(.24, mix(.36, .56, m), pr); chaud = mix(.3, mix(.34, .56, m), pr) + .22 * rf * s + .5 * eclat * (1 - .6 * tard);
        if (vierge) { const b = mix(cote, .9, S((f - .12 * h2) / .55)) * P; vus.push(x - b / 2, y - b / 2, b); }
      }
      const a = cote * P; froids[Math.round(cl(chaud) * NC)].push(x - a / 2, y - a / 2, a);
    }
    // l'image d'abord, puis le noir percé de fenêtres : trois à quatre fois moins cher, sans carte graphique, que de remplir chaque carré avec l'image
    const trace = l => { for (let i = 0; i < l.length; i += 3) c.rect(l[i], l[i + 1], l[i + 2], l[i + 2]); };
    c.fillStyle = FOND; if (vus.length) { pose(c, im, W, H); if (fin) c.globalAlpha = 1 - S((f - (vierge ? .4 : .05)) / (vierge ? .6 : .9)); }
    c.beginPath(); c.rect(0, 0, W, H); trace(vus); c.fill('evenodd'); c.globalAlpha = vierge && im ? 1 - S(f / .45) : voile;
    froids.forEach((l, n) => { if (l.length) { c.fillStyle = CHALEUR[n]; c.beginPath(); trace(l); c.fill(); } }); c.globalAlpha = 1;
  };
})();
