/**
 * Ce qui vit : le logo, l'attente des créations, la voix, l'éclipse. Une seule petite nappe de métal liquide
 * (640 × 400, WebGL), calculée une fois par image, sert à tous les signes de la page : chacun en recopie un morceau
 * dans sa propre toile. Jamais un contexte WebGL par signe.
 *
 *   const trait = vif('filet');                      // un <canvas>, à poser où l'on veut ; sa taille vient du style
 *   const attente = vif('attente', { graine: 7 });   // une création en cours ; `animer(attente, 'avance', { fraction: 0.4 })`, carres.mjs
 *   const astre = vif('eclipse');                    // entière ; `avancer(astre, 0.4)`, `avancer(astre, null, { lumiere: 0 })`
 *   const logo = vif('logo', { etat: 'travaille' }); // le logo ; `animer(logo, 'ecrit', { vitesse: 58 })`, ses états : logo.mjs
 *
 * Rien à arrêter ni à défaire : une toile retirée de la page, cachée ou hors de l'écran n'est plus dessinée, et quand
 * il n'en reste aucune, ou que la fenêtre est cachée, tout s'arrête. Entre deux images, il dort jusqu'au créneau de la
 * page (cadence.mjs) : il ne se réveille pas à chaque image de l'écran. Avec « moins d'animations », ou sans WebGL : une
 * belle image fixe, redessinée seulement quand une avancée change. La même en attendant que la nappe soit prête ;
 * `preparerLeVif` la prépare d'avance, une fois la page ouverte (fond.mjs). Le logo et l'attente d'une création se passent
 * d'elle : seuls à l'écran, ils ne l'ouvrent pas ; au repos, le logo ne redemande une image que pour son reflet.
 */
import { attenteDe, creneau, maintenant } from './cadence.mjs';
import * as carres from './carres.mjs';
import * as astre from './eclipse.mjs';
import { BRUIT, ajouter, preparer } from './gl.mjs';
import * as dessins from './formes.mjs';
import * as logos from './logo.mjs';

const LARGE = 640,
  HAUT = 400,
  IMAGE = '/assets/matiere/nappe.webp';
const DESSIN = `precision highp float;uniform vec2 R;uniform float T,Z,S;uniform sampler2D C;
${BRUIT}
vec3 en(vec3 c){return mix(12.92*c,1.055*pow(max(c,vec3(.0001)),vec3(1./2.4))-.055,step(.0031308,c));}
void main(){
vec2 u=(gl_FragCoord.xy-.5*R)/R.y,q=u*Z+S;float t=T;
vec2 w=vec2(b(vec3(q*.95,t)),b(vec3(q*.95+31.7,t*1.1)));vec2 v=q+w*1.35;
vec2 x=vec2(b(vec3(v*.9+11.3,t*.8+4.)),b(vec3(v*.9+57.1,t*.9+9.)));
float g=b(vec3(v*.62+x*1.25,t*.6+20.)),k=.30+2.35*g+q.x*.42+q.y*.10+T*.12;
vec3 c=texture2D(C,vec2(fract(k),.5)).rgb;c*=c;float o=clamp(.70+1.2*b(vec3(v*1.35+x*.6+90.,t*.7)),0.,1.35);
c*=.38+.92*o*o;
gl_FragColor=vec4(en(c*1.35),1.);}`;

const formes = new Map(Object.entries({ filet: dessins.filet, voix: dessins.voix, lune: dessins.lune, attente: null, eclipse: null, logo: null })),
  // Combien de fois par seconde une forme rattrape son avancée : la voix répond tout de suite.
  VITESSE = { voix: 16, lune: 60 };

/** Le moteur : un seul par page (`vif`, plus bas) ; les essais font le leur. */
export function creerMoteur(vue = globalThis) {
  const page = vue.document,
    calme = vue.matchMedia?.('(prefers-reduced-motion: reduce)') ?? { matches: false },
    // Chaque toile : sa forme, sa graine, son avancée voulue et montrée.
    etats = new WeakMap(),
    visibles = new Set();
  let nappe = null, // { toile, gl, programme, u }, et `eclipse`, son second dessin, à la première éclipse
    image = null, // la matière fixe
    couronne = null, // celle de l'éclipse, fixe
    demandee = false,
    essaye = false,
    demande = 0,
    sommeil = 0, // la minuterie d'un logo au repos, jusqu'à son prochain reflet
    net = true, // la prochaine image n'attend pas son tour
    dernier = 0,
    temps = 7,
    seconde = 3,
    compte = 0;

  function ouvrir() {
    essaye = true;
    const toile = page.createElement('canvas');
    toile.width = LARGE;
    toile.height = HAUT;
    const lancer = () =>
      preparer(
        toile,
        DESSIN,
        ['R', 'T', 'Z', 'S'],
        { alpha: true, premultipliedAlpha: true },
        prete => {
          if (!prete) return;
          nappe = { toile, ...prete };
          reveiller();
        },
        vue,
      );
    // La carte graphique reprise par Windows ou par une création : l'image fixe, puis la nappe dès qu'elle revient.
    toile.addEventListener('webglcontextlost', evenement => {
      evenement.preventDefault();
      nappe = null;
      chargerImage();
    });
    toile.addEventListener('webglcontextrestored', lancer);
    lancer();
  }
  function chargerImage() {
    if (image) return reveiller();
    if (demandee) return;
    demandee = true;
    const chargee = new vue.Image();
    chargee.onload = () => {
      image = chargee;
      reveiller();
    };
    chargee.src = IMAGE;
  }
  /** La matière commune, maintenant. */
  function passe() {
    const { gl, programme, u } = nappe;
    gl.useProgram(programme);
    gl.viewport(0, 0, LARGE, HAUT);
    gl.uniform2f(u.R, LARGE, HAUT);
    gl.uniform1f(u.T, temps);
    gl.uniform1f(u.Z, 1.5);
    gl.uniform1f(u.S, 3.1);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }
  const bouge = () => !calme.matches && Boolean(nappe);

  /** L'éclipse a son propre dessin et son propre état (eclipse.mjs) : au milieu de sa case, plus fine que l'écran. */
  function dessinerEclipse(toile, e, etat, dt) {
    const large = toile.clientWidth,
      haut = toile.clientHeight;
    if (large < 2 || haut < 2) return;
    const fin = Math.min(3, LARGE / large, HAUT / haut, Math.max(2, vue.devicePixelRatio || 1)),
      l = Math.round(large * fin),
      h = Math.round(haut * fin);
    if (toile.width !== l || toile.height !== h) {
      toile.width = l;
      toile.height = h;
    }
    if (nappe && nappe.eclipse === undefined) {
      const celle = nappe;
      celle.eclipse = null;
      ajouter(celle.gl, astre.ENTIERE.fragment, astre.ENTIERE.valeurs, prete => ((celle.eclipse = prete ?? false), reveiller()), vue);
    }
    const c = (etat.c ??= toile.getContext('2d')),
      dessin = nappe?.eclipse;
    astre.placer(e, large / 2, haut / 2, haut * astre.DISQUE, { net: true });
    if (dessin && bouge()) astre.pas(e, dt);
    // (Pendant que la carte se prépare : l'anneau seul, et la lumière monte ensuite.)
    else if (calme.matches || !nappe || dessin === false) astre.poser(e);
    c.clearRect(0, 0, l, h);
    if (dessin) {
      dessin.gl.clear(dessin.gl.COLOR_BUFFER_BIT);
      astre.tracer(dessin, e, fin, h);
      return c.drawImage(nappe.toile, 0, HAUT - h, l, h, 0, 0, l, h);
    }
    if (!couronne && e.b > 0) {
      couronne = new vue.Image();
      couronne.onload = () => ((couronne.prete = true), reveiller());
      couronne.src = astre.IMAGE;
    }
    astre.peindre(c, e, fin, couronne?.prete ? couronne : null, (large, haut) => brouillon(etat, large, haut));
  }
  function brouillon(etat, large, haut) {
    const b = (etat.brouillon ??= page.createElement('canvas'));
    if (b.width !== large || b.height !== haut) {
      b.width = large;
      b.height = haut;
    }
    return { toile: b, d: b.getContext('2d') };
  }

  function dessinerLogo(toile, etat, dt, passees) {
    const taille = Math.round(toile.clientWidth),
      px = Math.round(taille * Math.min(2, vue.devicePixelRatio || 1));
    if (px < 8) return;
    const neuve = toile.width !== px || toile.height !== px;
    if (neuve) toile.width = toile.height = px;
    const fixe = !neuve && !calme.matches && logos.attente(etat.logo) > 0;
    if (!calme.matches) logos.avancer(etat.logo, dt, passees);
    if (!fixe) logos.tracer(etat.logo, toile, (etat.c ??= toile.getContext('2d')), taille, px, calme.matches);
  }

  /** L'attente d'une création : sa toile 2D, à l'échelle de l'écran (2 au plus), sans la nappe (carres.mjs). */
  function dessinerAttente(toile, etat, dt, px) {
    const large = toile.clientWidth,
      haut = toile.clientHeight,
      l = Math.round(large * px),
      h = Math.round(haut * px);
    if (large < 2 || haut < 2) return;
    const neuve = toile.width !== l || toile.height !== h;
    if (neuve) [toile.width, toile.height] = [l, h];
    if (!carres.avancer(etat.carres, dt, calme.matches) && !neuve) return;
    carres.tracer(etat.carres, (etat.c ??= toile.getContext('2d')), large, haut, (dernier / 1000) % 3600, calme.matches);
  }

  function dessinerUne(toile, etat, dt, px) {
    if (etat.astre) return dessinerEclipse(toile, etat.astre, etat, dt);
    const l = Math.round(toile.clientWidth * px),
      h = Math.round(toile.clientHeight * px);
    if (l < 2 || h < 2) return;
    if (toile.width !== l || toile.height !== h) {
      toile.width = l;
      toile.height = h;
    }
    etat.p = bouge() ? etat.p + (etat.but - etat.p) * Math.min(1, dt * (VITESSE[etat.forme] ?? 4)) : etat.but;
    const c = etat.c ?? (etat.c = toile.getContext('2d'));
    c.clearRect(0, 0, l, h);
    const matiere = nappe?.toile ?? image,
      m = { c, l, h, px, t: seconde, graine: etat.graine, p: etat.p, calme: !bouge(), image, toile };
    const ex = matiere.width / LARGE,
      ey = matiere.height / HAUT;
    m.peint = (x, y, large, haut, sx, sy, sl, sh, ou = c) => ou.drawImage(matiere, sx * ex, sy * ey, sl * ex, sh * ey, x, y, large, haut);
    m.brouillon = (large, haut) => brouillon(etat, large, haut);
    formes.get(etat.forme)?.(m);
  }
  function dessiner(dt, passees) {
    const px = Math.min(2, vue.devicePixelRatio || 1),
      seules = [],
      autres = [];
    for (const toile of visibles) {
      const etat = etats.get(toile);
      if (etat?.logo) dessinerLogo(toile, etat, dt, passees);
      else if (etat?.carres) dessinerAttente(toile, etat, dt, px);
      else if (etat) (formes.get(etat.forme) ? autres : seules).push([toile, etat]);
    }
    if (!seules.length && !autres.length) return;
    if (!essaye) ouvrir();
    if (!nappe && !image) return void chargerImage();
    // La matière commune une fois pour tous les signes ; puis chaque éclipse, qui a la sienne.
    if (autres.length && nappe) passe();
    for (const [toile, etat] of [...autres, ...seules]) dessinerUne(toile, etat, dt, px);
  }
  /** Dans combien de secondes l'écran change tout seul : 0, à la prochaine image ; Infinity, une image suffit. */
  function prochaine() {
    let quand = Infinity;
    for (const toile of visibles) {
      const etat = etats.get(toile);
      if (etat?.logo) quand = Math.min(quand, calme.matches ? Infinity : logos.attente(etat.logo));
      else if (etat?.carres) quand = Math.min(quand, carres.auRepos(etat.carres, calme.matches) ? Infinity : 0);
      // (La nuit des Autorisations, sans la souris dessus, est une image fixe.)
      else if (etat && bouge() && !(etat.forme === 'lune' && !etat.but && etat.p < 0.01)) return 0;
    }
    return quand;
  }
  /** La prochaine image : au créneau d'après, sans un réveil d'ici là. */
  function dormir(heure) {
    const attente = attenteDe(creneau(heure) + 1, maintenant(vue, heure));
    demande = vue.setTimeout(() => (demande = vue.requestAnimationFrame(tour)), attente);
  }
  function tour(heure) {
    demande = 0;
    if (page.hidden || !visibles.size) return;
    // Une image par créneau au plus (30 par seconde) ; `net` : un changement après un long repos se voit tout de suite.
    if (net || creneau(heure) > creneau(dernier)) {
      const passees = (heure - dernier) / 1000,
        dt = Math.min(0.08, passees);
      net = false;
      dernier = heure;
      if (bouge()) {
        temps += dt * 0.62;
        seconde += dt;
      }
      dessiner(dt, passees);
    }
    // (Réveillé pendant qu'il dessinait, la carte prête : une seule boucle.)
    if (demande) return;
    // Rien ne bouge (moins d'animations, sans WebGL, un logo au repos) : jusqu'au prochain changement.
    const quand = prochaine();
    if (!quand) dormir(heure);
    else if (quand < Infinity) sommeil = vue.setTimeout(reveiller, quand * 1000);
  }
  function reveiller() {
    if (demande || page.hidden || !visibles.size) return;
    vue.clearTimeout?.(sommeil);
    net = true;
    demande = vue.requestAnimationFrame(tour);
  }
  const regard = new vue.IntersectionObserver(entrees => {
    for (const { target, isIntersecting } of entrees) visibles[isIntersecting ? 'add' : 'delete'](target);
    reveiller();
  });
  // Une toile qui change de taille se redessine, même quand rien ne bouge.
  const taille = vue.ResizeObserver ? new vue.ResizeObserver(() => reveiller()) : null;
  page.addEventListener('visibilitychange', reveiller);
  calme.addEventListener?.('change', reveiller);

  return {
    /** Prépare la nappe avant le premier signe. */
    preparer() {
      if (!essaye) ouvrir();
    },
    /** `etat`, `uni` : ceux d'un logo (logo.mjs) ; `souris` : l'élément où un reflet la suit. `graine`, `ajuster` : d'une attente (carres.mjs). */
    vif(forme, { p = 0, classe = '', etat: fait, uni, souris, graine, ajuster } = {}) {
      if (!formes.has(forme)) throw new Error(`Forme inconnue : ${forme}`);
      const toile = page.createElement('canvas');
      toile.className = `vif ${forme}${classe ? ' ' + classe : ''}`;
      toile.setAttribute('aria-hidden', 'true');
      const etat = { forme, graine: ++compte * 1.7, but: p, p };
      if (forme === 'attente') etat.carres = carres.creer({ toile: () => page.createElement('canvas'), graine, ajuster });
      if (forme === 'eclipse') etat.astre = astre.eclipse({ loin: astre.LOIN.case });
      if (forme === 'logo') {
        etat.logo = logos.creer({ etat: fait, uni });
        toile.setAttribute('data-etat', etat.logo.veut);
        const suivre = ou => ((etat.logo.souris = ou), visibles.has(toile) && reveiller());
        souris?.addEventListener('pointermove', geste => {
          const place = toile.getBoundingClientRect();
          suivre([(100 * (geste.clientX - place.left)) / place.width, (100 * (geste.clientY - place.top)) / place.height]);
        });
        souris?.addEventListener('pointerleave', () => suivre(null));
      }
      etats.set(toile, etat);
      regard.observe(toile);
      taille?.observe(toile);
      return toile;
    },
    /**
     * L'avancée d'un filet, d'une nuit ou de l'éclipse, de 0 à 1 : elle y glisse. `net` : tout de suite. L'éclipse : null, elle
     * est entière ; `lumiere` (eclipse.mjs, `eclairer`) : 1, 'attend' ou 0.
     */
    avancer(toile, p, { net = false, lumiere } = {}) {
      const etat = etats.get(toile);
      if (!etat) return;
      etat.but = Math.min(1, Math.max(0, Number(p) || 0));
      if (net) etat.p = etat.but;
      if (etat.astre) {
        astre.avancer(etat.astre, p, { net });
        if (lumiere !== undefined) astre.eclairer(etat.astre, lumiere);
      }
      if (visibles.has(toile)) reveiller();
    },
    /** Ce que fait un logo maintenant, et à quelle vitesse (logo.mjs, `dire`) ; ce que montre une attente (carres.mjs, `dire`). */
    animer(toile, etat, options) {
      const { logo, carres: attente } = etats.get(toile) ?? {};
      if (attente) {
        carres.dire(attente, etat, options);
        if (visibles.has(toile)) reveiller();
      }
      if (!logo) return;
      // (Son état se lit sur lui : une règle de style, un essai.)
      const change = etat !== logo.veut;
      if (change) toile.setAttribute('data-etat', etat);
      logos.dire(logo, etat, options);
      // (« Moins d'animations » : la voix, 25 fois par seconde, ne change rien à son image fixe.)
      if (visibles.has(toile) && (change || options?.voix === undefined || !calme.matches)) reveiller();
    },
    /** Pour les essais et la mesure : ce qui tourne maintenant. */
    etat: () => ({ visibles: visibles.size, tourne: demande !== 0, webgl: Boolean(nappe) }),
  };
}

let moteur = null;
const leMoteur = () => (moteur ??= creerMoteur());
export const vif = (forme, options) => leMoteur().vif(forme, options);
export const avancer = (toile, p, options) => leMoteur().avancer(toile, p, options);
export const animer = (toile, etat, options) => leMoteur().animer(toile, etat, options);
export const preparerLeVif = () => leMoteur().preparer();
