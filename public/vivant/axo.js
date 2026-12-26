/**
 * Axolithe, le logo vivant. Ivoire seul, sans WebGL : le processeur calcule une petite image, la toile la découpe. Le
 * même fichier sert la page (vivant/logo.mjs l'importe) et l'ouverture du programme (un script) : il pose `AXO`.
 *
 * Un seul geste de travail : la face se défait en carrés, puis se range. Il lit, en rafale ; il écrit, au rythme de ses
 * tokens.
 *
 *   const a = new AXO.Axo();          // { uni: true } : en aplat ; { fin: 80 } : l'image de la matière, sous 60 px
 *   a.va('lit');    a.lu = 1760;      // tokens d'entrée par seconde
 *   a.part = 0.4;                     // où il en est de sa lecture ou de son chargement ; null : inconnu
 *   a.va('ecrit');  a.ecrit = 58;     // tokens de sortie par seconde
 *   a.pas(dt);  AXO.peindre(toile, 24, a);   // à chaque image, sur autant de toiles qu'on veut
 *   a.calme = true;                   // « moins d'animations » ; a.pose('ecrit', 1.4) : une image fixe
 */
globalThis.AXO ??= (() => {
  const R = 46, P = 18.4, X = 55, E = 1.4, COTES = [.86, .64, .42], RANGS = [[-2, -1, 0, 1, 2], [-1, 0, 1], [-1, 1]];
  const cl = (v, a = 0, b = 1) => v < a ? a : v > b ? b : v, S = v => { v = cl(v); return v * v * (3 - 2 * v); }, mix = (a, b, t) => a + (b - a) * t, frac = v => v - Math.floor(v);
  const has = (a, b = 0, c = 0) => { let h = (a * 374761393 + b * 668265263 + c * 1442695041) | 0; h = Math.imul(h ^ (h >>> 13), 1274126177); return ((h ^ (h >>> 16)) >>> 0) / 4294967296; };
  const vers = (v, but, dt, vit) => v + (but - v) * (1 - Math.exp(-dt * vit));

  // ---- le bruit, en trois dimensions (la troisième est le temps)
  const PM = new Uint8Array(512); { let g = 71; const q = [...Array(256).keys()]; for (let i = 255; i > 0; i--) { g = g * 16807 % 2147483647; const j = g % (i + 1); [q[i], q[j]] = [q[j], q[i]]; } for (let i = 0; i < 512; i++) PM[i] = q[i & 255]; }
  const gr = (h, x, y, z) => { h &= 15; const u = h < 8 ? x : y, v = h < 4 ? y : h === 12 || h === 14 ? x : z; return (h & 1 ? -u : u) + (h & 2 ? -v : v); };
  function n3(x, y, z) {
    const a = Math.floor(x), b = Math.floor(y), c = Math.floor(z), A = a & 255, B = b & 255, C = c & 255; x -= a; y -= b; z -= c;
    const u = x * x * x * (x * (x * 6 - 15) + 10), v = y * y * y * (y * (y * 6 - 15) + 10), w = z * z * z * (z * (z * 6 - 15) + 10);
    const p = PM[A] + B, q = PM[A + 1] + B, aa = PM[p] + C, ab = PM[p + 1] + C, ba = PM[q] + C, bb = PM[q + 1] + C, l = (s, t, k) => s + (t - s) * k;
    return l(l(l(gr(PM[aa], x, y, z), gr(PM[ba], x - 1, y, z), u), l(gr(PM[ab], x, y - 1, z), gr(PM[bb], x - 1, y - 1, z), u), v),
      l(l(gr(PM[aa + 1], x, y, z - 1), gr(PM[ba + 1], x - 1, y, z - 1), u), l(gr(PM[ab + 1], x, y - 1, z - 1), gr(PM[bb + 1], x - 1, y - 1, z - 1), u), v), w);
  }

  // ---- les matières : des rampes de 1024 couleurs, mélangées en OKLab
  const lin = h => [1, 3, 5].map(i => { const v = parseInt(h.slice(i, i + 2), 16) / 255; return v < .04045 ? v / 12.92 : Math.pow((v + .055) / 1.055, 2.4); });
  const ok = c => { const l = Math.cbrt(.4122214708 * c[0] + .5363325363 * c[1] + .0514459929 * c[2]), m = Math.cbrt(.2119034982 * c[0] + .6806995451 * c[1] + .1073969566 * c[2]), s = Math.cbrt(.0883024619 * c[0] + .2817188376 * c[1] + .6299787005 * c[2]); return [.2104542553 * l + .793617785 * m - .0040720468 * s, 1.9779984951 * l - 2.428592205 * m + .4505937099 * s, .0259040371 * l + .7827717662 * m - .808675766 * s]; };
  const un = o => { const l = Math.pow(o[0] + .3963377774 * o[1] + .2158037573 * o[2], 3), m = Math.pow(o[0] - .1055613458 * o[1] - .0638541728 * o[2], 3), s = Math.pow(o[0] - .0894841775 * o[1] - 1.291485548 * o[2], 3); return [4.0767416621 * l - 3.3077115913 * m + .2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - .3413193965 * s, -.0041960863 * l - .7034186147 * m + 1.707614701 * s]; };
  function rampe(stops) {
    const c = stops.map(s => ok(lin(s[1]))), d = new Uint8ClampedArray(1024 * 3);
    for (let i = 0; i < 1024; i++) {
      const t = i / 1024; let k = 0; while (k < stops.length - 2 && t > stops[k + 1][0]) k++;
      const u = S((t - stops[k][0]) / (stops[k + 1][0] - stops[k][0])), r = un([0, 1, 2].map(j => c[k][j] * (1 - u) + c[k + 1][j] * u));
      for (let j = 0; j < 3; j++) { const v = cl(r[j]); d[i * 3 + j] = 255 * (v < .0031308 ? v * 12.92 : 1.055 * Math.pow(v, 1 / 2.4) - .055); }
    }
    return d;
  }
  // Une seule échelle, la chaleur : 0, métal noir, éteint ; 1, l'ivoire du logo. Entre les deux, des gris, sans aucune couleur.
  const IVOIRE = rampe([[0, '#26262a'], [.16, '#323135'], [.34, '#504e4b'], [.52, '#7f7b74'], [.70, '#afaaa0'], [.85, '#d0cabf'], [1, '#eee8de']]);
  const mots = [], teinte = h => { const i = Math.round(cl(h) * 255); if (!mots[i]) { const q = Math.min(1023, i * 4 + 3) * 3; mots[i] = i >= 255 ? '#EEE8DE' : `rgb(${IVOIRE[q]},${IVOIRE[q + 1]},${IVOIRE[q + 2]})`; } return mots[i]; };

  // ---- l'image de la matière : 150 unités de côté (de -25 à 125), le logo est au milieu. Sa transparence dit où elle est.
  // Elle a N points de côté : 200 pour le grand dessin ; sous 60 px, 80 donnent la même image, six fois plus vite.
  const G = 40, g3 = new Float32Array(G * G), TR = new Int8Array(4096); for (let i = 0; i < 4096; i++) TR[i] = Math.round((has(i, 9) - .5) * 3);
  const cadrans = {}; function cadran(N) {
    if (cadrans[N]) return cadrans[N]; const ANG = new Float32Array(N * N), BRO = new Float32Array(N * N);
    for (let j = 0, q = 0; j < N; j++) for (let i = 0; i < N; i++, q++) { const x = -25 + 150 * (i + .5) / N - 50, y = -25 + 150 * (j + .5) / N - 50, t = Math.atan2(y, x), d = Math.hypot(x, y); ANG[q] = t; const k = (t + 3.1416) * 66, n = Math.floor(k), f = k - n; BRO[q] = ((has(n, 41) - .5) * (1 - f) + (has(n + 1, 41) - .5) * f) * S(d / 14); }
    return cadrans[N] = { N, ANG, BRO };
  }
  class Pli { // deux faces du même pli : `cv`, le chaud (l'ivoire satiné), et `froid`, le métal
    constructor(N) { Object.assign(this, cadran(N)); const n = () => { const c = document.createElement('canvas'); c.width = c.height = N; const x = c.getContext('2d'), im = x.createImageData(N, N); return { c, x, im, d: im.data }; }; this.a = n(); this.b = n(); this.cv = this.a.c; this.froid = this.b.c; this.c = this.a.x; }
    calcule(a) {
      const { N, ANG, BRO } = this, T = a.tm, V = IVOIRE, d = this.a.d, D2 = this.b.d;
      for (let j = 0, k = 0; j < G; j++) for (let i = 0; i < G; i++, k++) g3[k] = n3((i / (G - 1) - .5) * 3.9 + 3, (j / (G - 1) - .5) * 3.9 + 3, a.t * .9);
      // deux lumières, l'une forte, l'autre faible : elles balaient le disque avec le temps, et un peu avec la nage
      const u0 = -.95 + .8 * Math.sin(T * 1.9) + .16 * Math.sin(a.phi) * a.nage, u1 = 1.15 + .6 * Math.sin(T * 1.3 + 2);
      const pas = (G - 1) / N, br = a.reflets, nb = br.length;
      for (let j = 0, q = 0, tr = (a.t * 60 | 0) * 37 & 4095; j < N; j++) {
        const fy = (j + .5) * pas, y0 = fy | 0, v = fy - y0, uy = -25 + 150 * (j + .5) / N, l0 = y0 * G, l1 = l0 + G, bi = (50 - uy) * .0034;
        for (let i = 0; i < N; i++, q += 4) {
          const fx = (i + .5) * pas, x0 = fx | 0, u = fx - x0, A = (1 - u) * (1 - v), B = u * (1 - v), C = (1 - u) * v, D = u * v, p0 = l0 + x0, p1 = l1 + x0;
          const f = g3[p0] * A + g3[p0 + 1] * B + g3[p1] * C + g3[p1 + 1] * D, ux = -25 + 150 * (i + .5) / N, nx = (ux - 3.7) / 92.3, nf = nx + f * .12;
          let me; { const h = (a.plein - nf) / .15, o = (nf - a.vide) / .15; me = h <= 0 || o <= 0 ? 0 : (h >= 1 ? 1 : h * h * (3 - 2 * h)) * (o >= 1 ? 1 : o * o * (3 - 2 * o)); }
          let li = 0, au = 0; for (let z = 0; z < nb; z++) { const e = (nx + bi - br[z][0]) / br[z][2], e2 = e * e; if (e2 < 26) { li += br[z][1] * Math.exp(-e2); au += br[z][1] * Math.exp(-e2 * .19); } } if (li > 1) li = 1; if (au > me) me = au > 1 ? 1 : au;
          const w = q >> 2, c0 = Math.cos(ANG[w] - u0), c1 = Math.cos(ANG[w] - u1), e0 = c0 * c0, e1 = c1 * c1, ec = Math.min(1, e0 * e0 * e0 * .86 + e1 * e1 * e1 * e1 * .4 + BRO[w] * .1), t0 = TR[(tr++ * 7) & 4095];
          const tq = .3 * e1 * e1 * e1 * (1 - ec * .6), h = Math.min(1023, (.845 + .19 * ec + li * .1) * 1023 | 0) * 3, hq = Math.min(1023, (.8 + .14 * ec) * 1023 | 0) * 3, g = Math.min(1023, (.2 + .44 * ec * ec + .08 * ec + li * .3) * 1023 | 0) * 3, lu = .985 + .075 * ec * ec + li * .05;
          for (let z = 0; z < 3; z++) { d[q + z] = (V[h + z] + (V[hq + z] - V[h + z]) * tq) * lu + t0; D2[q + z] = V[g + z] + t0; } d[q + 3] = 255 * me; D2[q + 3] = 255;
        }
      }
      this.a.x.putImageData(this.a.im, 0, 0); this.b.x.putImageData(this.b.im, 0, 0);
    }
  }

  // ---- une géométrie par taille : le grand dessin, ou une petite taille calée sur les pixels
  const PETITS = { 48: [7, 2, 5, 3, 2, 26, 17, 9, 3], 40: [6, 1, 4, 3, 3, 22, 15, 9, 3], 32: [5, 1, 3, 2, 1, 17, 11, 6, 2], 24: [3, 2, 3, 2, 0, 12, 8, 4, 1], 20: [3, 1, 3, 1, 0, 10, 6, 2, 0], 16: [2, 1, 2, 1, 1, 9, 6, 3, 1] }, memo = {};
  function geo(T) {
    if (memo[T]) return memo[T]; const h = PETITS[T], q = []; let o;
    if (h) {
      const [sq, ga, t2, tq, y0, xb, x1, x2, x3] = h, H = 5 * sq + 4 * ga, r = (v, k) => v % 1 ? (k < 2 ? Math.floor(v) : Math.ceil(v)) : v;
      const met = (k, x, c, i) => q.push({ i, j: k - 2, x: x + c / 2, y: r(y0 + k * (sq + ga) + sq / 2 - c / 2, k) + c / 2, k: c });
      for (let k = 0; k < 5; k++) met(k, x1, sq, 0); for (const k of [1, 2, 3]) met(k, x2, t2, 1); for (const k of [1, 3]) met(k, x3, tq, 2);
      o = { u: T, petit: 1, X: xb, cx: xb, cy: y0 + H / 2, r: H / 2, p: sq + ga, q };
    } else { RANGS.forEach((l, i) => l.forEach(j => q.push({ i, j, x: X - E - P * (i + .5), y: 50 + P * j, k: P * COTES[i] }))); o = { u: 100, petit: 0, X, cx: 50, cy: 50, r: R, p: P, q }; }
    o.z = o.u / 100; o.cases = []; const n = Math.ceil((o.cx + o.r - o.X) / o.p - .02); for (let i = 0; i < n; i++) for (let j = -2; j <= 2; j++) o.cases.push({ i, j, n: o.cases.length, x: o.X + o.p * (i + .5), y: o.cy + o.p * j, o: .62 * i / 2 + .38 * has(o.cases.length, 21) });
    return memo[T] = o;
  }
  // la petite lumière de la veille : le premier carré de la queue. C'est aussi lui qui s'allume en premier à l'ouverture
  const VEILLEUSE = (i, j) => i === 2 && j === -1, TOUR = (i, j) => i === 2 ? (j < 0 ? 0 : .1) : i === 1 ? .19 + .045 * (j + 1) : .34 + .035 * (j + 2);

  // ---- ce qui vit. Chaque état donne des buts ; les ressorts font le reste, donc aucun passage ne saute
  const ETATS = { veille: {}, ouverture: {}, charge: { plein: 1, vit: .3 }, repos: {}, lit: { plein: 1, travaille: 1 }, ecrit: { plein: 1, travaille: 1 }, ecoute: { plein: 1, vit: .2 }, demande: { plein: 1, vit: .12 }, fini: {}, rate: {} };
  class Axo {
    constructor({ uni = false, graine = 0, fin = 200 } = {}) {
      Object.assign(this, { uni, graine, calme: false, t: graine * 7.3, te: 0, e: 'repos', lu: 1760, ecrit: 58, part: null, voix: null,
        phi: 0, nage: 0, freq: 1.4, coup: 0, elan: 0, elv: 0, plein: -.3, vide: -.3, tm: 3 + graine * 5, trav: 0, lec: 0, lv: Math.log(58), c: .62, tb: graine * 31, cl: 0, avance: 0, ecoute: 0, pen: 0, pev: 0, chu: 0, chv: 0, eteint: 0, nuit: 0, leve: 9, ouvre: 9, nom: 1, reflets: [], souris: null, sf: 0, sp: .5 });
      this.niv = 0; this.hist = new Float32Array(40); this.img = uni ? null : new Pli(fin); this.muet = false;
    }
    va(e) {
      const d = this.e; this.e = e; this.te = 0; if (this.calme && e === 'ouverture') { this.e = 'repos'; this.ouvre = 9; this.nom = 1; return; }
      if (e === 'ouverture') Object.assign(this, { ouvre: 0, nom: 0, nuit: 0, leve: 9, plein: 1.4, vide: -.3, trav: 0, nage: 0, coup: 0, chu: 0, eteint: 0, ecoute: 0, tm: 3 }); else if (e !== 'charge' && this.ouvre < 9 && this.ouvre > 1.6) this.ouvre = 9;
      if (e === 'charge') Object.assign(this, { ouvre: .3, nuit: 0, leve: 9, plein: 1.4, vide: -.3, trav: 0 });
      if (d === 'veille' && e !== 'veille' && e !== 'ouverture' && e !== 'charge') this.leve = 0;
      if (e === 'ecrit') { if (this.trav < .3 || d === 'lit') this.c = .62; } if (e === 'lit') this.avance = 0;
      if (e === 'fini' && !this.calme) { this.phi = 0; this.coup = 1; this.elv += 30; } if (e === 'rate') this.chv = 0;
    }
    pas(dt) {
      this.t += dt; this.te += dt; const te = this.te, o = ETATS[this.e], lit = this.e === 'lit'; let plein = o.plein, vit = o.vit || .05; this.reflets.length = 0;
      // la vitesse : lue ou écrite, elle glisse d'une valeur à l'autre au lieu de sauter
      const v = Math.exp(this.lv = vers(this.lv, Math.log(Math.max(.5, lit ? this.lu : this.ecrit)), dt, 7)); this.lec = vers(this.lec, lit ? 1 : 0, dt, 13); this.trav = vers(this.trav, o.travaille ? 1 : 0, dt, o.travaille ? 11 : 9); if (this.trav < .003) this.trav = 0;
      if (o.travaille) {
        const w = Math.exp(cl(this.lv, 0, 6.4)) / 27, rythme = .6 * Math.pow(w, .55); this.c += dt * rythme * (1 - this.lec); this.tb += dt * mix(6 * Math.pow(w, .38), 13, this.lec);
        this.cl += dt * this.lec * cl(1.7 + 1.15 * Math.log10(Math.max(v, 20) / 20), 1.7, 5.2);
        if (lit) this.avance = this.part != null ? vers(this.avance, this.part, dt, 16) : frac(te / 1.6); vit = mix(.17 * Math.pow(w, .35), .7, this.lec); this.freq = mix(1.1 + .5 * Math.pow(w, .3), 3.4, this.lec);
        if (this.lec < .5) { const p = (frac(this.c) - .5) / .34 * 1.7 - .3; if (p > -.3 && p < 1.4) this.reflets.push([p, .8 * this.trav, .075]); }
      }
      this.nage = vers(this.nage, this.calme ? 0 : o.travaille ? mix(.36, .14, this.lec) : 0, dt, 5);
      if (this.e === 'repos' && !this.calme) { const u = te % 6.5; if (u > 2.6 && u < 4.1) this.reflets.push([(u - 2.6) / 1.5 * 1.8 - .4, .9, .075]); }
      if (this.e === 'ouverture') { this.ouvre = te; if (te > 1.72) { plein = 0; this.reflets.push([(te - 1.72) / .8 * 1.9 - .4, 1, .085]); } else plein = 1; this.nom = S((te - 1.95) / .6); vit = .3; if (te > 2.6) this.ouvre = 9; } else if (this.e === 'charge') { this.ouvre = vers(this.ouvre, .3 + 1.42 * cl(this.part || 0), dt, 12); if (this.part >= 1 && this.ouvre > 1.7) { this.e = 'ouverture'; this.te = 1.72; } } else if (this.ouvre < 9) { this.ouvre += dt * 2; if (this.ouvre > 2) this.ouvre = 9; }
      // il écoute : la voix entre par la queue
      this.ecoute = vers(this.ecoute, this.e === 'ecoute' ? 1 : 0, dt, 9); if (this.ecoute > .01) { const t = this.t, s = this.voix != null ? this.voix : cl(Math.pow(.5 + .5 * Math.sin(t * 17 + 2 * Math.sin(t * 3.1)), 1.4) * (.35 + .5 + .45 * n3(t * 3.1, 1.3, 2)) * S((Math.sin(t * 1.9) + .75) * 1.6)); this.niv = vers(this.niv, s, dt, s > this.niv ? 34 : 8); this.hist.copyWithin(1, 0); this.hist[0] = this.niv; }
      // il demande : il penche la tête
      let but = 0; if (this.e === 'demande' && this.calme) but = .21; else if (this.e === 'demande') { const u = te % 3.4; if (u < dt * 1.5 || (u > 1.72 && u - dt <= 1.72)) this.coup = Math.max(this.coup, .26); but = u < 1.7 ? .21 : 0; if (u < 1.7) this.reflets.push([(u - .1) * 1.25 - .3, .9, .08]); } this.pev += ((but - this.pen) * 150 - this.pev * 12.5) * dt; this.pen += this.pev * dt;
      // raté : la queue tombe, rebondit un peu, puis se remet en place
      const bas = this.e === 'rate' && te < 2.2; if (bas && !this.calme) { this.chv += 9.5 * dt; this.chu += this.chv * dt; if (this.chu > 1) { this.chu = 1; this.chv *= -.34; } } else { this.chv += (-this.chu * 130 - this.chv * 13) * dt; this.chu += this.chv * dt; if (Math.abs(this.chu) < .002 && Math.abs(this.chv) < .01) this.chu = this.chv = 0; } this.eteint = vers(this.eteint, bas ? 1 : 0, dt, 6);
      this.elv += (-this.elan * 60 - this.elv * 9) * dt; this.elan += this.elv * dt; this.coup *= Math.exp(-dt * 2.5); if (this.coup < .004) this.coup = 0; this.phi += 6.28319 * dt * (this.coup > .02 ? Math.max(1.2, 1.1 + 1.5 * this.coup) : this.freq);
      // la veille : tout s'éteint, sauf une petite lumière. Au réveil, elle gagne le reste
      this.nuit = vers(this.nuit, this.e === 'veille' ? 1 : 0, dt, this.e === 'veille' ? 4.5 : 30); if (this.nuit < .004) this.nuit = 0; if (this.leve < 9) { this.leve += dt; if (this.leve > 1) this.leve = 9; }
      // la matière entre par la queue, elle sort par la tête
      if (plein) { this.vide = this.vide > -.3 ? Math.max(-.3, this.vide - dt * 4) : -.3; this.plein = Math.min(1.4, this.plein + dt * 2.8); } else if (this.plein > -.3) { this.vide += dt * (this.e === 'ouverture' ? 1.95 : 2.4); if (this.vide >= 1.4) this.plein = this.vide = -.3; }
      // la souris : un reflet la suit, comme sur un objet poli
      { const m = this.souris; if (m) { const p = (m[0] - 3.7) / 92.3 + (50 - m[1]) * .0034; if (this.sf < .02) this.sp = p; this.sp = vers(this.sp, p, dt, 11); } this.sf = vers(this.sf, m && !plein && this.e !== 'veille' ? 1 : 0, dt, 7); if (this.sf > .01) { this.reflets.push([this.sp, this.sf, .1]); vit = Math.max(vit, .12); } }
      this.tm += dt * (this.calme ? 0 : vit); if (!this.muet && !this.plat()) this.img.calcule(this);
    }
    // une image fixe : l'état, tel qu'il est au bout de t secondes. Pour une capture, ou un dessin qui ne bouge pas
    pose(e, t = 1.4) { this.muet = true; this.va(e); for (let i = Math.round(t * 60); i > 0; i--) this.pas(1 / 60); this.muet = false; if (!this.plat()) this.img.calcule(this); return this; }
    plat() { return this.uni || (this.plein <= -.3 && !this.reflets.length); }
    // ce qu'un carré a de lumière : 0, métal noir ; 1, ivoire. (i, j) null : la face
    jour(i, j) {
      const f = i === null; if (this.ouvre < 9) { const t = this.ouvre - .3 - (f ? .62 : TOUR(i, j)); return VEILLEUSE(i, j) ? S(this.ouvre / .25) : S(t / .16); }
      if (this.leve < 9) return VEILLEUSE(i, j) ? 1 : S((this.leve - (f ? .34 : TOUR(i, j) * .7)) / .2); if (!this.nuit) return 1;
      const souffle = this.calme ? .7 : .24 + .76 * Math.pow(.5 + .5 * Math.sin(this.t * 1.5), 1.7); return VEILLEUSE(i, j) ? mix(1, souffle, this.nuit) : 1 - this.nuit;
    }
    // la colonne vertébrale : une onde qui grandit vers la queue. s : la distance à la face
    onde(s) { const a = this.nage + this.coup, A = .5 + .03 * s + .0043 * s * s, w = this.phi - .052 * s, si = Math.sin(w); return [a * A * si, a * ((.03 + .0086 * s) * si - .052 * A * Math.cos(w))]; }
    forme(g) {
      const l = [], z = g.z, pet = g.petit, cran = v => pet ? Math.round(v * z * 1.25 * g.s) / g.s : v * z;
      for (const q of g.q) {
        const [yy, pente] = this.onde(E + P * (q.i + .5)), r = pet ? 0 : -Math.atan(pente) * [.3, .58, .8][q.i], o = { x: q.x, y: q.y, k: q.k, r, s: 1, ec: 0, ox: 0, oy: 0, e: this.jour(q.i, q.j), n: q.j + 2 }; let d = q.y - g.cy;
        if (this.ouvre < 9 || this.leve < 9) { const t = (this.ouvre < 9 ? this.ouvre - .3 - TOUR(q.i, q.j) : this.leve - TOUR(q.i, q.j) * .7) / .3; if (t > 0 && t < 1) { o.s *= 1 + (pet ? 0 : .15) * Math.sin(Math.PI * t); o.ec = .7 * (1 - t); } }
        if (this.ecoute > .004) { const lv = this.hist[Math.min(39, 3 + (2 - q.i) * 5)] * this.ecoute; d *= 1 + lv * [0, .3, .62][q.i]; o.s *= 1 + lv * [.12, .42, .7][q.i]; }
        if (this.chu) { const f = this.chu * [.16, .55, 1][q.i]; d += f * 15 * z; if (!pet) { o.r += f * (q.j >= 0 ? .28 : -.22) * (q.i ? 1 : .3); o.x -= f * 1.5; } }
        const dy = cran(yy); if (pet) o.y = g.cy + d + dy; else { o.x -= Math.sin(r) * d; o.y = g.cy + Math.cos(r) * d + dy; }
        o.ox = cl(-Math.atan(pente) * 46 + (has(q.i, q.j, 4) - .5) * 12, -26, 14); o.oy = yy * 1.6 + (has(q.i, q.j, 8) - .5) * 14; l.push(o);
      }
      return l;
    }
    corps(g) { return { t: this.onde(0)[1], r: g.petit ? 0 : -Math.atan(this.onde(E + P / 2)[1]) * .3 + this.chu * .035, dy: g.petit ? 0 : this.onde(0)[0] * g.z }; }
    // une case de la face : [défaite (0 rangée, 1 dans le bruit), son éclat quand elle se pose, sa lumière]
    case_(q) {
      if (this.ouvre < 9) { const p = S((this.ouvre - 1.02 - .5 * q.o) / .13); return [1 - p, p > 0 ? .8 * (1 - S((this.ouvre - 1.04 - .5 * q.o) / .24)) : 0, S((this.ouvre - .84 - .2 * has(q.n, 5)) / .12)]; }
      const h = frac(this.c - q.o * .5), ecrit = S(h / .09) * (1 - S((h - .72) / .13)), lu = S((this.avance * 3.5 - q.i - .45 * has(q.n, 21)) / .4); return [this.trav * (1 - mix(ecrit, lu, this.lec)), this.trav * (1 - this.lec) * .75 * S(h / .03) * (1 - S((h - .03) / .1)), 1];
    }
  }

  // la chaleur d'une case qui cherche : froide, chacune à sa façon ; posée, elle est ivoire
  const froideur = (m, n, pas) => 1 - m * (.2 + .34 * has(n, pas, 31));

  // ---- peindre
  function peindre(cv, T, a) {
    const mg = T > 60 ? .16 : 0, dpr = Math.min(3, window.devicePixelRatio || 1), px = Math.round(T * (1 + 2 * mg) * dpr); if (cv.width !== px || cv.height !== px) { cv.width = cv.height = px; cv.style.width = cv.style.height = px / dpr + 'px'; cv.style.margin = -mg * T + 'px'; }
    sur(cv, px, T, a, mg);
  }
  // la même chose, sur une toile qui a déjà ses dimensions : px, ses vrais pixels ; T, la taille du logo à l'écran
  function sur(cv, px, T, a, mg = 0) { const c = cv.getContext('2d'); dessine(c, px, T, mg, a, false); trainee(cv, c, px, T, mg, a); }
  // ombre : le même logo en gris, un gris par chaleur, pour la traînée
  function dessine(c, px, T, mg, a, ombre) {
    const g = geo(PETITS[px] ? px : T), z = g.z, s = px / (1 + 2 * mg) / g.u, bo = mg * T * (px / (T * (1 + 2 * mg))), plat = a.plat() || ombre; if (!ombre) g.s = s; c.setTransform(1, 0, 0, 1, 0, 0); c.clearRect(0, 0, px, px); c.globalAlpha = 1; c.imageSmoothingQuality = 'high';
    const pc = Math.cos(a.pen), ps = Math.sin(a.pen), el = g.petit ? 0 : a.elan * z, M = [s * pc, s * ps, -s * ps, s * pc]; { const x0 = 52 * z, y0 = 50 * z; M.push(bo + s * (x0 + el) - M[0] * x0 - M[2] * y0, bo + s * y0 - M[1] * x0 - M[3] * y0); }
    const base = () => c.setTransform(...M), couvert = !plat && a.plein >= 1.4 && a.vide <= -.3, gris = h => { const v = Math.round(255 * cl(h)); return `rgb(${v},${v},${v})`; }, lk = a.calme ? 0 : a.lec * a.trav;
    // remplit le chemin courant à la chaleur h. En grand, un pli de la matière, décalé comme une plaque qui s'incline
    const emplit = (ox, oy, ec, e, m = 0, n = 0, pas = 0) => {
      const h = Math.min(e, m > .001 ? froideur(m, n, pas) : 1) * (1 - .66 * lk);
      if (ombre) { c.fillStyle = gris(Math.max(h, ec)); c.fill(); return; }
      if (plat || !couvert || h < 1 || g.petit) { c.fillStyle = teinte(h); c.fill(); }
      if (!plat && e > .01) {
        const chaud = S((h - .45) / .5), t = 150 * z, o = 50 * z - t / 2; c.save(); c.clip(); base();
        if (chaud < 1 && !g.petit) { c.globalAlpha *= e * .9; c.drawImage(a.img.froid, o + ox * z, o + oy * z, t, t); c.globalAlpha /= e * .9; }
        if (chaud > 0) { c.globalAlpha *= e * chaud * (g.petit ? .62 : 1); c.drawImage(a.img.cv, o + ox * z, o + oy * z, t, t); } c.restore();
      }
      if (ec > .01) { c.save(); c.globalAlpha *= ec; c.fillStyle = '#FFFDF8'; c.fill(); c.restore(); }
    };
    // la lecture : sur chaque rangée, des traits de lumière filent de la queue jusqu'où la face est lue
    const file = []; if (lk > .02) { const x1 = g.X + (g.cx + g.r - g.X) * a.avance + 10 * z; for (let r = 0; r < 5; r++) for (let h = 0; h < 2; h++) { const x = mix(-8 * z, x1 + 14 * z, frac(a.cl + has(r, 3) + h * .5)); file.push([r, x]); } }
    const files = r => { if (!file.length) return; for (const [n, x] of file) { if (n !== r) continue; const w = 34 * z, d = c.createLinearGradient(x - w, 0, x + 5 * z, 0); if (ombre) { d.addColorStop(0, 'rgba(255,255,255,0)'); d.addColorStop(.84, 'rgba(255,255,255,1)'); d.addColorStop(1, 'rgba(255,255,255,0)'); } else { const q = (h, o) => teinte(h).replace('rgb(', 'rgba(').replace(')', `,${o})`); d.addColorStop(0, q(.4, 0)); d.addColorStop(.35, q(.6, .55)); d.addColorStop(.66, q(.86, .9)); d.addColorStop(.84, 'rgba(255,253,248,1)'); d.addColorStop(1, q(.7, 0)); } c.save(); c.clip(); base(); c.globalAlpha *= lk; c.fillStyle = d; c.fillRect(x - w, -g.u, w + 5 * z, 3 * g.u); c.restore(); } };
    base(); const b = a.corps(g), an = Math.acos((g.X - g.cx) / g.r), tr = () => { base(); c.translate(60 * z, g.cy + b.dy); c.rotate(b.r); c.translate(-60 * z, -g.cy); }, demi = () => { tr(); c.beginPath(); c.arc(g.cx, g.cy, g.r, -an, an); c.closePath(); };
    const obx = cl(b.t * 90, -12, 12), oby = b.dy * 2.4, defait = a.trav > .01 || (a.ouvre > .84 && a.ouvre < 1.8);
    if (defait && !a.calme) {
      c.save(); demi(); c.clip(); if (a.ouvre < 9) { c.fillStyle = ombre ? '#000' : teinte(0); c.globalAlpha *= 1 - S((a.ouvre - .8) / .3); demi(); c.fill(); c.globalAlpha = 1; } const TL = g.petit ? [.42, .42, .75, .75] : [.24, .42, .6, .8];
      for (const q of g.cases) {
        const [m, ec, e] = a.case_(q); if (e < .01) continue; const T1 = a.tb + (a.ouvre < 9 ? a.ouvre * 11 : 0) + has(q.n, 22) * 5, n0 = Math.floor(T1), u = S((T1 - n0) / .55), br = mix(TL[has(q.n, n0, 23) * 4 | 0], TL[has(q.n, n0 + 1, 23) * 4 | 0], u) * mix(1, .8, a.lec), pas = Math.floor(T1 * .5); let k = g.p * mix(1.05, br, m);
        if (g.petit) k = m > .02 ? Math.max(1 / g.s, g.p - 2 * Math.round((g.p - k) * g.s / 2) / g.s) : g.p + 2 / g.s; tr(); c.beginPath(); c.rect(q.x - k / 2, q.y - k / 2, k, k); emplit((has(q.n, pas, 24) - .5) * 60 * m + obx, (has(q.n, pas, 25) - .5) * 60 * m + oby, ec, e, m, q.n, pas); tr(); c.beginPath(); c.rect(q.x - k / 2, q.y - k / 2, k, k); files(q.j + 2);
      }
      c.restore();
    } else { demi(); emplit(obx, oby, 0, a.jour(null)); }
    for (const o of a.forme(g)) { const f = () => { base(); c.translate(o.x, o.y); c.rotate(o.r); c.scale(o.s, o.s); c.beginPath(); c.rect(-o.k / 2, -o.k / 2, o.k, o.k); }; f(); emplit(o.ox, o.oy, o.ec, o.e); if (file.length) { f(); files(o.n); } }
    if (!ombre) { const v = (1 - .52 * a.eteint) * (a.ouvre < .3 ? S(a.ouvre / .3) : 1); if (v < .999) { c.setTransform(1, 0, 0, 1, 0, 0); c.globalCompositeOperation = 'destination-in'; c.fillStyle = `rgba(0,0,0,${v})`; c.fillRect(0, 0, px, px); c.globalCompositeOperation = 'source-over'; } }
  }
  // la traînée : ce qui vient de s'éteindre ou de bouger refroidit en passant par les gris, dessous
  const DUREE = .3;
  function trainee(cv, c, px, T, mg, a) {
    if (a.calme) return; const n = px > 260 ? Math.round(px / 2) : px; let t = cv.tr; if (!t || t.n !== n) { const f = r => { const k = document.createElement('canvas'); k.width = k.height = n; return k.getContext('2d', { willReadFrequently: r }); }; t = cv.tr = { n, o: f(true), s: f(true), I: new Float32Array(n * n), im: null, t: a.t, repos: 0 }; t.im = t.s.createImageData(n, n); }
    const dt = cl(a.t - t.t, 0, .1); t.t = a.t; const fixe = a.plat() && a.e === 'repos' && !a.coup && !a.trav; t.repos = fixe ? t.repos + dt : 0; if (t.repos > 2) { if (t.repos < 9) { t.I.fill(0); t.repos = 9; } return; }
    dessine(t.o, n, T, mg, a, true); const o = t.o.getImageData(0, 0, n, n).data, d = t.im.data, I = t.I, L = IVOIRE, k = Math.exp(-dt / DUREE), v = 1 - .5 * a.eteint; let vu = false;
    for (let i = 0, q = 0; i < I.length; i++, q += 4) { const h = o[q] * o[q + 3] / 65025; let w = I[i] * k; if (h > w) w = h; I[i] = w; const e = w - h; if (e < .03) { d[q + 3] = 0; continue; } vu = true; const p = Math.min(1023, (.1 + .36 * w) * 1023 | 0) * 3; d[q] = L[p]; d[q + 1] = L[p + 1]; d[q + 2] = L[p + 2]; d[q + 3] = 255 * Math.min(1, w * 1.25) * Math.min(1, e * 6) * v; }
    if (!vu) return; t.s.putImageData(t.im, 0, 0); c.setTransform(1, 0, 0, 1, 0, 0); c.globalAlpha = 1; c.globalCompositeOperation = 'destination-over'; c.imageSmoothingQuality = 'high'; c.drawImage(t.s.canvas, 0, 0, px, px); c.globalCompositeOperation = 'source-over';
  }
  return { Axo, peindre, sur, teinte, geo, ETATS };
})();
