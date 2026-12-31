/**
 * Axolithe, le logo vivant : ce qui bouge. Sa forme est dans forme.js, sa peinture dans peindre-logo.mjs ; la page le pose par logo.mjs.
 *
 * Un seul geste de travail : la tête se défait en carrés, puis se range. Il lit, en rafale ; il écrit, au rythme de ses tokens.
 *
 *   const a = new Axo();
 *   a.va('lit');    a.lu = 1760;      // tokens d'entrée par seconde
 *   a.part = 0.4;                     // où il en est de sa lecture ou de son chargement ; null : inconnu
 *   a.va('ecrit');  a.ecrit = 58;     // tokens de sortie par seconde
 *   a.pas(dt);                        // à chaque image
 *   a.calme = true;                   // « moins d'animations » ; a.pose('ecrit', 1.4) : une image fixe
 */

export const cl = (v, a = 0, b = 1) => (v < a ? a : v > b ? b : v);
/** Une montée douce, de 0 à 1. */
export const S = v => cl(v) * cl(v) * (3 - 2 * cl(v));
export const mix = (a, b, t) => a + (b - a) * t;
/** Un hasard qui ne change pas : le même pour les mêmes nombres. */
export const has = (a, b = 0, c = 0) => {
  let h = (a * 374761393 + b * 668265263 + c * 1442695041) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
};
export const vers = (v, but, dt, vit) => v + (but - v) * (1 - Math.exp(-dt * vit));
const frac = v => v - Math.floor(v);

// Chaque état donne des buts ; les ressorts font le reste, donc aucun passage ne saute. `occupe` : un reflet n'y suit pas la souris.
export const ETATS = {
  veille: {},
  ouverture: {},
  charge: { occupe: true },
  repos: {},
  lit: { occupe: true, travaille: true },
  ecrit: { occupe: true, travaille: true },
  ecoute: { occupe: true },
  demande: { occupe: true },
  fini: {},
  rate: {},
};
// L'ouverture commence où finit le chargement : tout est allumé, un reflet passe.
const ALLUME = 1.72;
// L'ordre où les branchies s'allument (j : -1, en haut ; 1, en bas). Celle du haut est la petite lumière de la veille : la première.
const VEILLEUSE = j => j === -1,
  TOUR = j => 0.2 + 0.07 * (j + 1);

export class Axo {
  constructor({ graine = 0 } = {}) {
    Object.assign(this, {
      calme: false, t: graine * 7.3, te: 0, e: 'repos', lu: 1760, ecrit: 58, part: null, voix: 0,
      phi: 0, coup: 0, trav: 0, lec: 0, lv: Math.log(58), c: 0.62, tb: graine * 31, cl: 0, avance: 0,
      ecoute: 0, niv: 0, hist: new Float32Array(40), pen: 0, pev: 0, chu: 0, chv: 0, eteint: 0, nuit: 0, leve: 9, ouvre: 9, reflets: [],
      souris: null, sf: 0, sp: 0.5,
    });
  }
  va(e) {
    const d = this.e;
    this.e = e;
    this.te = 0;
    if (e === 'charge') Object.assign(this, { ouvre: 0.3, nuit: 0, leve: 9, trav: 0 });
    else if (this.ouvre < 9 && this.ouvre > 1.6) this.ouvre = 9;
    if (d === 'veille' && e !== 'veille' && e !== 'charge') this.leve = 0;
    if (e === 'ecrit' && (this.trav < 0.3 || d === 'lit')) this.c = 0.62;
    if (e === 'lit') this.avance = 0;
    if (e === 'fini' && !this.calme) {
      this.phi = 0;
      this.coup = 1;
    }
    if (e === 'rate') this.chv = 0;
  }
  pas(dt) {
    this.t += dt;
    this.te += dt;
    this.reflets.length = 0;
    const etat = ETATS[this.e];
    this.travailler(dt, etat);
    this.sAllumer(dt);
    this.ecouter(dt);
    this.demander(dt);
    this.tomber(dt);
    this.battre(dt);
    this.veiller(dt);
    this.suivreLaSouris(dt, etat);
  }
  /** Il lit, il écrit : la vitesse glisse d'une valeur à l'autre au lieu de sauter. */
  travailler(dt, { travaille }) {
    const lit = this.e === 'lit',
      vitesse = Math.log(Math.max(0.5, lit ? this.lu : this.ecrit));
    this.lv = vers(this.lv, vitesse, dt, 7);
    this.lec = vers(this.lec, lit ? 1 : 0, dt, 13);
    this.trav = vers(this.trav, travaille ? 1 : 0, dt, travaille ? 11 : 9);
    if (this.trav < 0.003) this.trav = 0;
    if (travaille) {
      const w = Math.exp(cl(this.lv, 0, 6.4)) / 27;
      this.c += dt * 0.6 * Math.pow(w, 0.55) * (1 - this.lec);
      this.tb += dt * mix(6 * Math.pow(w, 0.38), 13, this.lec);
      this.cl += dt * this.lec * cl(1.7 + 1.15 * Math.log10(Math.max(Math.exp(this.lv), 20) / 20), 1.7, 5.2);
      if (lit) this.avance = this.part !== null ? vers(this.avance, this.part, dt, 16) : frac(this.te / 1.6);
      const p = ((frac(this.c) - 0.5) / 0.34) * 1.7 - 0.3;
      if (this.lec < 0.5 && p > -0.3 && p < 1.4) this.reflets.push([p, 0.8 * this.trav, 0.075]);
    }
    // Au repos, un reflet passe de temps en temps.
    const u = this.te % 6.5;
    if (this.e === 'repos' && !this.calme && u > 2.6 && u < 4.1) this.reflets.push([((u - 2.6) / 1.5) * 1.8 - 0.4, 0.9, 0.075]);
  }
  /** Son modèle se charge : il s'allume d'après la vraie avancée ; chargé, il finit seul. */
  sAllumer(dt) {
    if (this.e === 'ouverture') {
      this.ouvre = this.te;
      if (this.te > ALLUME) this.reflets.push([((this.te - ALLUME) / 0.8) * 1.9 - 0.4, 1, 0.085]);
      if (this.te > 2.6) this.ouvre = 9;
    } else if (this.e === 'charge') {
      this.ouvre = vers(this.ouvre, 0.3 + 1.42 * cl(this.part || 0), dt, 12);
      if (this.part >= 1 && this.ouvre > 1.7) {
        this.e = 'ouverture';
        this.te = ALLUME;
      }
    } else if (this.ouvre < 9) {
      this.ouvre += dt * 2;
      if (this.ouvre > 2) this.ouvre = 9;
    }
  }
  /** La voix entre par les branchies. */
  ecouter(dt) {
    this.ecoute = vers(this.ecoute, this.e === 'ecoute' ? 1 : 0, dt, 9);
    if (this.ecoute <= 0.01) return;
    this.niv = vers(this.niv, this.voix, dt, this.voix > this.niv ? 34 : 8);
    this.hist.copyWithin(1, 0);
    this.hist[0] = this.niv;
  }
  /** Il demande : il penche la tête. */
  demander(dt) {
    let but = 0;
    if (this.e === 'demande' && this.calme) but = 0.21;
    else if (this.e === 'demande') {
      const u = this.te % 3.4;
      if (u < 1.7) {
        but = 0.21;
        this.reflets.push([(u - 0.1) * 1.25 - 0.3, 0.9, 0.08]);
      }
    }
    this.pev += ((but - this.pen) * 150 - this.pev * 12.5) * dt;
    this.pen += this.pev * dt;
  }
  /** Raté : les branchies tombent, rebondissent un peu, puis se remettent en place. */
  tomber(dt) {
    const bas = this.e === 'rate' && this.te < 2.2;
    if (bas && !this.calme) {
      this.chv += 9.5 * dt;
      this.chu += this.chv * dt;
      if (this.chu > 1) {
        this.chu = 1;
        this.chv *= -0.34;
      }
    } else {
      this.chv += (-this.chu * 130 - this.chv * 13) * dt;
      this.chu += this.chv * dt;
      if (Math.abs(this.chu) < 0.002 && Math.abs(this.chv) < 0.01) this.chu = this.chv = 0;
    }
    this.eteint = vers(this.eteint, bas ? 1 : 0, dt, 6);
  }
  /** Fini : un coup de queue, qui s'amortit. */
  battre(dt) {
    this.phi += 6.28319 * dt * (1.1 + 1.5 * this.coup);
    this.coup *= Math.exp(-dt * 2.5);
    if (this.coup < 0.004) this.coup = 0;
  }
  /** La veille : tout s'éteint, sauf une petite lumière. Au réveil, elle gagne le reste. */
  veiller(dt) {
    const veille = this.e === 'veille';
    this.nuit = vers(this.nuit, veille ? 1 : 0, dt, veille ? 4.5 : 30);
    if (this.nuit < 0.004) this.nuit = 0;
    if (this.leve < 9) {
      this.leve += dt;
      if (this.leve > 1) this.leve = 9;
    }
  }
  /** Un reflet suit la souris, comme sur un objet poli. */
  suivreLaSouris(dt, { occupe }) {
    const m = this.souris;
    if (m) {
      const p = (m[0] - 3.7) / 92.3 + (50 - m[1]) * 0.0034;
      if (this.sf < 0.02) this.sp = p;
      this.sp = vers(this.sp, p, dt, 11);
    }
    this.sf = vers(this.sf, m && !occupe && this.e !== 'veille' ? 1 : 0, dt, 7);
    if (this.sf > 0.01) this.reflets.push([this.sp, this.sf, 0.1]);
  }
  /** Une image fixe : l'état, tel qu'il est au bout de `t` secondes. */
  pose(e, t = 1.4) {
    this.va(e);
    for (let i = Math.round(t * 60); i > 0; i--) this.pas(1 / 60);
    return this;
  }
  /** Ce qu'une branchie a de lumière : 0, métal noir ; 1, allumée. `j` null : la tête. */
  jour(j) {
    const tete = j === null;
    if (this.ouvre < 9) return VEILLEUSE(j) ? S(this.ouvre / 0.25) : S((this.ouvre - 0.3 - (tete ? 0.62 : TOUR(j))) / 0.16);
    if (this.leve < 9) return VEILLEUSE(j) ? 1 : S((this.leve - (tete ? 0.34 : TOUR(j) * 0.7)) / 0.2);
    if (!this.nuit) return 1;
    const souffle = this.calme ? 0.7 : 0.24 + 0.76 * Math.pow(0.5 + 0.5 * Math.sin(this.t * 1.5), 1.7);
    return VEILLEUSE(j) ? mix(1, souffle, this.nuit) : 1 - this.nuit;
  }
  /** De combien les branchies montent ou descendent, en part du logo : le coup de queue, la chute. */
  monte() {
    return 0.06 * (this.coup * Math.sin(this.phi) + this.chu);
  }
  /** Une branchie maintenant : [sa lumière, son éclat quand elle s'allume]. Il écoute : la voix les allume l'une après l'autre. */
  laBranchie(j) {
    const t = (this.ouvre < 9 ? this.ouvre - 0.3 - TOUR(j) : this.leve - TOUR(j) * 0.7) / 0.3,
      voix = this.ecoute * (1 - this.hist[3 * (j + 1)]);
    return [this.jour(j) * (1 - 0.72 * voix), t > 0 && t < 1 ? 0.7 * (1 - t) : 0];
  }
  /** Une case de la tête : [défaite (0 rangée, 1 dans le bruit), son éclat quand elle se pose, sa lumière]. */
  laCase(q) {
    if (this.ouvre < 9) {
      const p = S((this.ouvre - 1.02 - 0.5 * q.o) / 0.13);
      return [1 - p, p > 0 ? 0.8 * (1 - S((this.ouvre - 1.04 - 0.5 * q.o) / 0.24)) : 0, S((this.ouvre - 0.84 - 0.2 * has(q.n, 5)) / 0.12)];
    }
    const h = frac(this.c - q.o * 0.5),
      ecrit = S(h / 0.09) * (1 - S((h - 0.72) / 0.13)),
      lu = S((this.avance * 3.5 - q.i - 0.45 * has(q.n, 21)) / 0.4);
    return [this.trav * (1 - mix(ecrit, lu, this.lec)), this.trav * (1 - this.lec) * 0.75 * S(h / 0.03) * (1 - S((h - 0.03) / 0.1)), 1];
  }
}
