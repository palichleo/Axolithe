/**
 * La mascotte. Elle tient les pièces de son dessin (dessin.mjs) et les fait bouger comme dans l'eau : des ressorts, un courant, jamais deux
 * fois le même mouvement. `mascotte.mjs` la pose et l'anime.
 *   m.va({ humeur: 'content' })     humeurs.mjs : ses yeux, sa bouche et ses branchies changent ensemble
 *   m.va({ petit: true })           pour une petite taille : les traits du visage un peu plus gros
 *   m.va({ mascotte: 0 })           0, le logo ; 1, la mascotte : les branchies du logo deviennent ses carrés, la tête s'allonge, puis tout pousse
 *   m.va({ part: 0.4 })             où en est un chargement, de 0 à 1 : elle s'allume pièce par pièce ; null : ce que dit son humeur
 *   m.regarde([x, y])               la souris, dans l'écran : son regard et sa lumière la suivent ; null : elle regarde ailleurs
 */
import { entre, octets, oklab } from '../tons.mjs';
import { CENTRE, LOGO, PETALES, RANGEES, RAYON, bloc, net, petale, teteDe } from './dessin.mjs';
import { EVEIL, HUMEURS, SOMMEIL } from './humeurs.mjs';

const borne = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)),
  doux = v => borne(v) ** 2 * (3 - 2 * borne(v)),
  vers = (a, b, t) => a + (b - a) * t,
  hex = couleur => '#' + octets(couleur).map(v => Math.round(v).toString(16).padStart(2, '0')).join(''),
  melange = (a, b, t) => hex(entre(oklab(a), oklab(b), t)),
  /** Le courant : lisse, jamais régulier. `g` : qui le sent. */
  courant = (t, g) => 0.55 * Math.sin(t * 0.62 + g * 2.1) + 0.3 * Math.sin(t * 1.07 + g * 4.7) + 0.15 * Math.sin(t * 1.73 + g * 1.3),
  /** Une valeur au bout d'un ressort : `w`, sa raideur ; `z`, ce qui l'amortit. */
  ressort = (v, w, z) => ({ v, u: 0, w, z }),
  poser = (element, traits) => {
    for (const [nom, valeur] of Object.entries(traits)) element.setAttribute(nom, valeur);
  };
const { TONS } = globalThis.AXO,
  YEUX = [24.5, 67.5],
  // Elle suit la souris tant de secondes après son dernier geste, puis regarde ailleurs, par petits coups.
  SUIT = 9;

export class Mascotte {
  constructor(svg, { calme = false } = {}) {
    const tout = {};
    for (const element of svg.querySelectorAll('[data-p]')) (tout[element.dataset.p] ??= []).push(element);
    Object.assign(this, { svg, calme, tout, t: Math.random() * 90, saute: false, coups: [], souris: null, vue: 0, ailleurs: null });
    this.but = { humeur: 'calme', petit: false, mascotte: 1, part: null };
    // Les carrés du bout ont des ressorts plus lents : ils traînent derrière, comme dans l'eau.
    this.carres = RANGEES.map(rangee => rangee.map(([x, y, c], s) => ({ x: ressort(x, [15, 10, 7.4][s], 0.5), y: ressort(y, [15, 10, 7.4][s], 0.5), c: ressort(c, [13, 10, 8][s], 0.62) })));
    this.petales = PETALES.map(p => ({ r: ressort(p.r, 6.2, 0.42), k: ressort(0, 7.5, 0.55), c: ressort(8.5, 4.6, 0.36) }));
    this.visage = { ferme: ressort(0, 13, 0.8), arc: ressort(-1, 13, 0.8), oeil: ressort(1, 12, 0.5), rond: ressort(0, 14, 0.8), penche: ressort(0, 6.5, 0.5), saut: ressort(0, 11, 0.42), bouche: HUMEURS.calme.bouche.map(v => ressort(v, 11, 0.62)) };
    this.mue = ressort(1, 6.4, 0.78);
    this.jour = ressort(1, 3.4, 1);
    this.regard = [ressort(0, 15, 0.82), ressort(0, 15, 0.82)];
    this.clarte = [ressort(0.76, 5, 0.9), ressort(1, 5, 0.9)];
    this.clin = this.t + 2.5;
    this.coup = this.t + 3;
  }
  /** `toutDeSuite` : sans y aller, déjà arrivée. */
  va(but, toutDeSuite = false) {
    if (but.humeur && but.humeur !== this.but.humeur) {
      if (HUMEURS[but.humeur].saut) this.visage.saut.u = HUMEURS[but.humeur].saut;
      if (HUMEURS[but.humeur].jour) PETALES.forEach((_, g) => this.coups.push({ t: this.t + g * 0.05, g, force: -1.6 }));
    }
    Object.assign(this.but, but);
    this.saute ||= toutDeSuite;
  }
  regarde(ou) {
    this.souris = ou;
    this.vue = this.t;
  }

  tirer(r, but, dt) {
    if (this.saute || this.calme) {
      r.v = but;
      r.u = 0;
      return but;
    }
    for (let i = 0; i < 2; i++) {
      r.u += (r.w * r.w * (but - r.v) - 2 * r.z * r.w * r.u) * (dt / 2);
      r.v += r.u * (dt / 2);
    }
    return r.v;
  }
  /** Le courant, là où elle est ; immobile avec « moins d'animations ». */
  eau(t, g) {
    return this.calme ? 0 : courant(t, g);
  }
  pas(dt) {
    this.t += dt;
    const { t } = this,
      eveil = borne(this.tirer(this.jour, HUMEURS[this.but.humeur].jour, dt));
    this.m = borne(this.tirer(this.mue, this.but.mascotte, dt), 0, 1.04);
    // De temps en temps, elle secoue ses branchies : l'une, puis l'autre, puis la troisième. Pas quand elle dort.
    if (t > this.coup) {
      this.coup = t + 3.5 + Math.random() * 5;
      if (eveil > 0.5) PETALES.forEach((_, g) => this.coups.push({ t: t + g * 0.085, g, force: -2.6 * (0.7 + Math.random() * 0.6) }));
    }
    this.coups = this.coups.filter(({ t: quand, g, force }) => {
      if (t < quand) return true;
      this.petales[g].r.u += force * 26;
      this.carres[g].forEach((carre, s) => (carre.y.u += force * 9 * s));
      return false;
    });
    this.couleurs(eveil);
    this.lesCarres(dt);
    this.lesPetales(dt);
    this.laTete(dt);
    this.leVisage(dt, this.leRegard(dt));
    this.saute = false;
  }
  /** Pendant un chargement, chaque pièce a son tour : les carrés, la tête, puis les branchies. */
  couleurs(eveil) {
    const { tout, but, t } = this,
      { part } = but,
      m = borne(this.m),
      jour = part ?? eveil,
      allume = rang => doux(part === null ? jour : (part * 1.16 - rang * (1 + 0.45 * (1 - m))) / 0.16),
      ton = (a, b, rang = 0.5) => melange(b, a, allume(rang)),
      cle = `${jour.toFixed(3)} ${part} ${m.toFixed(2)}`;
    if (this.faite !== cle) {
      this.faite = cle;
      const trait = ton(EVEIL.trait, SOMMEIL.trait, 0.46);
      [tout.haut[0], tout.bas[0]].forEach((e, i) => e.setAttribute('stop-color', ton(EVEIL.tete[i], SOMMEIL.tete[i], 0.36 + 0.12 * i)));
      tout.carre.forEach((e, i) => {
        const s = i % 3;
        e.setAttribute('fill', ton(s ? EVEIL.carres[s] : melange(TONS.branchie, EVEIL.carres[0], m), SOMMEIL.carres[s], 0.24 - 0.11 * s + 0.04 * Math.floor(i / 3)));
      });
      PETALES.forEach((_, i) => {
        tout.racine[i].setAttribute('stop-color', ton(EVEIL.branchies[i][0], SOMMEIL.branchies[i][0], 0.6 + 0.12 * i));
        tout.bout[i].setAttribute('stop-color', ton(EVEIL.branchies[i][1], SOMMEIL.branchies[i][1], 0.66 + 0.12 * i));
      });
      tout.visage[0].setAttribute('fill', trait);
      for (const e of [tout.bouche[0], ...tout.paupiere]) e.setAttribute('stroke', trait);
      for (const e of tout.eclat) e.setAttribute('fill', ton(EVEIL.eclat, SOMMEIL.eclat));
    }
    // La petite lumière de la nuit.
    if (jour < 0.9) {
      const souffle = this.calme ? 0.7 : 0.24 + 0.76 * (0.5 + 0.5 * Math.sin(t * 1.5)) ** 1.7;
      tout.carre[2].setAttribute('fill', melange(ton(EVEIL.carres[2], SOMMEIL.carres[2], 0.02), TONS.tete, (1 - jour) * souffle));
    }
  }
  lesCarres(dt) {
    const { t } = this,
      m = borne(this.m);
    RANGEES.forEach((rangee, g) =>
      rangee.forEach(([x, y, c], s) => {
        const carre = this.carres[g][s],
          element = this.tout.carre[g * 3 + s],
          pousse = s ? doux((this.m - 0.4 - 0.15 * (s - 1)) / 0.4) : 1,
          [x0, y0] = rangee[0],
          angle = 0.09 * s * this.eau(t * 1.25 - s * 0.55, g * 3.1),
          [dx, dy] = [x - x0, y - y0],
          recule = s ? 0 : 0.5 * (1 + this.eau(t * 0.9 - Math.abs(g - 1) * 0.5, 3)),
          X = this.tirer(carre.x, x0 + dx * Math.cos(angle) - dy * Math.sin(angle) - recule, dt),
          Y = this.tirer(carre.y, y0 + dx * Math.sin(angle) + dy * Math.cos(angle) + (s ? 0.8 * this.eau(t * 0.8, g + s * 5) : 0), dt),
          C = Math.max(0, this.tirer(carre.c, c * pousse, dt));
        if (s) {
          const coin = Math.min(3, C / 2);
          return poser(element, { transform: `translate(${net(X + C / 2)} ${net(Y)})`, d: C < 1.5 ? 'M0 0Z' : bloc(C, C, coin, coin) });
        }
        // Contre la tête, la branchie du logo et le carré de la mascotte sont la même pièce.
        const logo = LOGO.branchies[g],
          [l, h] = [vers(logo.l, C, m), vers(logo.h, C, m)],
          coin = Math.min(l, h) / 2;
        poser(element, {
          transform: `translate(${net(vers(-LOGO.ecart, X + C / 2, m))} ${net(vers(logo.milieu, Y, m))})`,
          d: bloc(l, h, Math.min(coin, vers(logo.h / 2, 3.2, m)), Math.min(coin, vers(logo.coin, 3.2, m))),
        });
      }),
    );
  }
  lesPetales(dt) {
    const { t } = this,
      { leve } = HUMEURS[this.but.humeur];
    PETALES.forEach((p, i) => {
      const petit = this.petales[i],
        element = this.tout.petale[i],
        k = Math.max(0, this.tirer(petit.k, p.k * doux((this.m - 0.42 - 0.13 * i) / 0.3), dt)),
        r = this.tirer(petit.r, p.r + leve[i] + 5.2 * this.eau(t * 0.85, i * 2.3 + 11), dt),
        cambre = this.tirer(petit.c, 8.5 - petit.r.u * 0.09 + 3.4 * this.eau(t * 0.85 - 0.7, i * 2.3 + 11), dt),
        a = (p.a * Math.PI) / 180;
      element.setAttribute('display', k < 0.02 ? 'none' : 'inline');
      if (k >= 0.02) poser(element, { transform: `translate(${net(CENTRE + 51 * Math.cos(a))} ${net(51 * Math.sin(a))}) rotate(${net(r)}) scale(${net(k)})`, d: petale(borne(cambre, -6, 20)) });
    });
  }
  laTete(dt) {
    const { t, m, tout, visage } = this,
      { humeur } = this.but,
      // (Le logo, lui, est immobile.)
      souffle = m * this.eau(t * 0.75, 40),
      penche = this.tirer(visage.penche, HUMEURS[humeur].penche + (humeur === 'endormi' ? 2.4 * this.eau(t * 0.6, 60) : 0.8 * this.eau(t * 0.5, 61)), dt),
      forme = teteDe(CENTRE * m);
    if (this.forme !== forme) {
      this.forme = forme;
      for (const e of [tout.tete[0], tout.coupe[0]]) e.setAttribute('d', forme);
    }
    const saut = this.tirer(visage.saut, 0, dt);
    tout.cadre[0].setAttribute('transform', `translate(${net(vers(2.4, -41.2, m))} ${net(18.5 * m + saut)}) rotate(${net(penche * m)} ${CENTRE * 0.6} 10)`);
    tout.corps[0].setAttribute('transform', `scale(${(1 + 0.007 * souffle).toFixed(4)} ${(1 - 0.008 * souffle).toFixed(4)})`);
  }
  /** La lumière vient de la souris : le côté qui la regarde est le plus clair, et elle brille dans ses yeux. Rend où elle regarde. */
  leRegard(dt) {
    const { t, tout } = this;
    let ou = [0, 0],
      lumiere = [0.76, 1];
    if (this.souris && t - this.vue < SUIT) {
      const b = this.svg.getBoundingClientRect(),
        d = [(this.souris[0] - b.left - b.width * 0.55) / Math.max(150, b.width), (this.souris[1] - b.top - b.height * 0.5) / Math.max(130, b.height)],
        loin = Math.hypot(...d);
      ou = d.map(v => borne(v * 1.35, -1, 1));
      if (loin > 0.06) lumiere = d.map(v => (-v / loin) * 1.1);
      this.ailleurs = null;
    } else if (!this.calme) {
      if (!this.ailleurs || t > this.ailleurs.fin) this.ailleurs = { fin: t + 1.4 + Math.random() * 3, ou: Math.random() < 0.4 ? [0, 0] : [Math.random() * 1.5 - 0.7, Math.random() * 0.9 - 0.5] };
      ({ ou } = this.ailleurs);
    }
    const g = this.regard.map((r, i) => this.tirer(r, ou[i], dt)),
      L = this.clarte.map((r, i) => this.tirer(r, lumiere[i], dt)),
      n = Math.max(0.01, Math.hypot(...L)),
      [a, b] = L.map(v => (v * Math.max(0.55, n)) / n),
      demi = (CENTRE * this.m + RAYON) / 2;
    poser(tout.lumiere[0], { x1: net(demi * (1 - a)), y1: net(-RAYON * b), x2: net(demi * (1 + a)), y2: net(RAYON * b) });
    for (const e of tout.eclat) poser(e, { cx: net((-0.46 * L[0]) / n), cy: net((-0.46 * L[1]) / n) });
    return g;
  }
  leVisage(dt, [gx, gy]) {
    const { t, tout, visage } = this,
      { petit } = this.but,
      H = HUMEURS[this.but.humeur];
    // Elle cligne, parfois deux fois de suite.
    if (t > this.clin + 0.17) this.clin = t + (Math.random() < 0.16 ? 0.12 : 2.4 + Math.random() * 4.2);
    const cil = t > this.clin && !this.calme ? 1 - 0.94 * Math.sin((Math.PI * (t - this.clin)) / 0.17) ** 0.7 : 1,
      clos = this.tirer(visage.ferme, H.ferme, dt),
      arc = 8.5 * this.tirer(visage.arc, H.arc || visage.arc.v, dt),
      grand = 5.2 * this.tirer(visage.oeil, H.oeil, dt) * (petit ? 1.22 : 1),
      ouverts = 1 - borne(clos * 1.7),
      rond = borne(this.tirer(visage.rond, H.rond, dt)),
      gros = petit ? 4.2 : 3.3,
      bouche = visage.bouche.map((r, i) => net(this.tirer(r, H.bouche[i], dt) + (i % 2 ? gy : gx) * 0.9));
    tout.visage[0].setAttribute('opacity', net(borne((this.m - 0.8) / 0.12)));
    tout.etonne[0].setAttribute('opacity', net(rond));
    tout.paupiere.forEach((e, i) =>
      poser(e, { opacity: net(borne((clos - 0.4) / 0.35)), d: `M-6.4 ${net(-0.3 * arc)}Q0 ${net(arc)} 6.4 ${net(-0.3 * arc)}`, transform: `translate(${net(YEUX[i] + gx * 1.2)} ${net(5.5 + gy)})`, 'stroke-width': gros }),
    );
    tout.oeil.forEach((e, i) => e.setAttribute('transform', `translate(${net(YEUX[i] + gx * 2.9)} ${net(5.5 + gy * 2.4)}) scale(${net(grand)} ${net(grand * cil * ouverts)})`));
    poser(tout.bouche[0], { opacity: net(1 - rond), 'stroke-width': gros, d: `M${bouche[0]} ${bouche[1]}C${bouche.slice(2).join(' ')}` });
  }
}
