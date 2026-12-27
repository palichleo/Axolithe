/**
 * Les deux dessins du Lab : la qualité à chaque valeur d'un réglage, au-dessus de sa glissière, et une barre par couche du modèle. Des
 * places et des hauteurs seulement : ce qu'elles montrent vient du serveur.
 */
import { noeud } from '../composants/noeud.mjs';

const SVG = 'http://www.w3.org/2000/svg',
  /** Le carré de la glissière (composants/glissiere.css), et la courbe : du trait de la glissière jusqu'au filet de l'original. */
  POIGNEE = 12,
  COURBE = { haut: 1, bas: 39, trait: 50 },
  /** La hauteur de chaque note, de 0 à 3 ; l'original, tout en haut, vaut 1. */
  HAUTEURS = [0, 0.45, 0.75, 0.91],
  /** 8 px par bit, seize bits en haut, ce qu'il faut à gauche pour les nommer. */
  BIT = 8,
  HAUT = 16 * BIT,
  AXE = 58;

function svg(balise, traits, ...enfants) {
  const element = document.createElementNS(SVG, balise);
  for (const [nom, valeur] of Object.entries(traits)) element.setAttribute(nom, valeur);
  element.append(...enfants);
  return element;
}

let courbes = 0;
/** La courbe d'un réglage. En pointillé, c'est une estimation : personne n'a comparé le résultat à l'original. */
export function courbeDeQualite() {
  const fond = `lab-aire-${++courbes}`,
    aire = svg('path', { class: 'aire', fill: `url(#${fond})` }),
    ligne = svg('path', { class: 'ligne' }),
    fondu = svg('linearGradient', { id: fond, x1: 0, y1: 0, x2: 0, y2: 1 }, ...[[0, 0.18], [1, 0.02]].map(([offset, force]) => svg('stop', { offset, 'stop-color': '#eee8de', 'stop-opacity': force }))),
    dessin = svg('svg', { 'aria-hidden': 'true' }, svg('defs', {}, fondu), aire, ligne),
    ici = noeud('i'),
    element = noeud('span', { classe: 'lab-courbe' }, noeud('b', { texte: 'qualité de l’original' }), dessin, ici),
    // Un modèle de chat dit sa hauteur, une image sa note.
    hauteur = p => p.height ?? (p.already ? 1 : HAUTEURS[p.quality]);
  return {
    element,
    /**
     * `points` : `{ part, p }`, sa place sur la glissière (de 0 à 1) et ce que cette valeur donne. Le repère est à `part`, à la hauteur de
     * `p`. Rend la place d'un nombre écrit dessous, en pixels.
     */
    montrer({ points, part, p, mesuree = false }) {
      const large = element.clientWidth,
        x = part => Math.round(POIGNEE / 2 + part * (large - POIGNEE)),
        y = part => +(COURBE.bas - part * (COURBE.bas - COURBE.haut)).toFixed(1),
        tient = p => Boolean(p) && p.fits !== false,
        rangs = points.map((point, rang) => (tient(point.p) ? rang : -1)).filter(rang => rang >= 0),
        [debut, fin] = [points[rangs[0] ?? 0].part, points[rangs.at(-1) ?? 0].part],
        // Toujours autant de points : là où il ne tient pas, ils attendent au pied de la dernière valeur possible.
        suite = points.map((point, rang) => (tient(point.p) ? [x(point.part), y(hauteur(point.p))] : [x(rang < (rangs[0] ?? 0) ? debut : fin), COURBE.trait])),
        trace = liste => 'M' + liste.map(un => un.join(' ')).join('L'),
        haut = Math.round(y(tient(p) ? hauteur(p) : 0));
      element.classList.toggle('mesuree', mesuree);
      dessin.setAttribute('viewBox', `0 0 ${large} ${COURBE.trait}`);
      ligne.setAttribute('d', trace(suite));
      aire.setAttribute('d', trace([...suite, [x(fin), COURBE.trait], [x(debut), COURBE.trait]]) + 'Z');
      ici.style.cssText = `left:${x(part)}px;top:${haut}px;height:${Math.max(0, COURBE.trait - POIGNEE / 2 - haut)}px;opacity:${tient(p) ? 1 : 0}`;
      // (Les nombres du bord ne sortent pas de la glissière : 3,6 px par demi-chiffre.)
      return (part, mot) => Math.max(3.6 * mot.length, Math.min(large - 3.6 * mot.length, x(part)));
    },
  };
}

const bitsDits = bits => `${bits.toLocaleString('fr-FR', { maximumFractionDigits: 1 })}\u00a0bits`;
/** Ses parties, par précision : « 28 parties en 8 bits ». `bits(partie)` : ceux d'une partie de cette couche, 0 quand elle ne l'a pas. */
function partiesDites(nombre, bits) {
  const par = new Map();
  for (let i = 0; i < nombre; i++) if (bits(i)) par.set(bits(i), (par.get(bits(i)) ?? 0) + 1);
  return [...par].sort(([a], [b]) => b - a).map(([bits, n], i) => `${n}${i ? '' : n > 1 ? ' parties' : ' partie'} en ${bitsDits(bits)}`).join(', ');
}

/**
 * Une barre par couche : sa hauteur est ce qu'elle garde, seize bits tout en haut, comme l'original. `dire(octets)` : un poids en mots.
 */
export function lesCouches({ dire }) {
  const vive = noeud('b'),
    enVive = noeud('span', { classe: 'lab-vive', data: { tip: 'Ces couches attendent en mémoire vive, et passent sur la carte à leur tour. Même qualité, un peu plus lent.' } }, noeud('i'), 'en mémoire vive ', vive),
    niveaux = [16, 8, 4].map(bits => noeud('span', { classe: bits === 16 ? 'lab-niveau original' : 'lab-niveau', style: `top:${HAUT - bits * BIT}px` }, noeud('b', { texte: bitsDits(bits) }))),
    plan = noeud('div', { classe: 'lab-plan', role: 'img' }, ...niveaux),
    numeros = noeud('div', { classe: 'lab-numeros' }, noeud('b', { texte: 'couche' })),
    element = noeud('div', { classe: 'lab-graphe' }, noeud('div', { classe: 'lab-entete' }, noeud('span', { texte: 'Ce qu’il garde de chaque couche' }), enVive), plan, numeros);
  let barres = [],
    reperes = [];
  function poser(n) {
    for (const un of [...barres, ...reperes]) un.remove();
    barres = Array.from({ length: n }, () => noeud('span', { classe: 'lab-couche' }, noeud('i')));
    reperes = [...new Set([1, ...[1, 2, 3, 4].map(quart => Math.round((quart * n) / 4))])].map(numero => noeud('span', { texte: numero }));
    plan.append(...barres);
    numeros.append(...reperes);
  }
  return {
    element,
    /**
     * Rien sans `couches`. `bits` : ce que garde chacune ; `partie(couche, rang)` : les bits d'une de ses `parties`, quand on les sait.
     * `faite(couche)` : elle est écrite ; `attend(couche)` : elle attend en mémoire vive, `ram` octets en tout. `petit` : rien ne tient.
     */
    montrer(couches) {
      element.hidden = !couches;
      if (!couches) return;
      const { bits, parties, partie, faite, attend, ram, petit } = couches,
        n = bits.length,
        large = plan.clientWidth,
        ecart = n > 40 ? 5 : 6,
        pas = Math.min(44, Math.floor((large - AXE + ecart) / n)),
        debut = pas < 44 ? large - n * pas + ecart : AXE;
      if (barres.length !== n) poser(n);
      barres.forEach((barre, i) => {
        const garde = faite(i) ? bits[i] : 16,
          force = !faite(i) ? 0.22 : (0.5 + (0.5 * (garde - 3)) / 13) * (petit ? 0.45 : attend(i) ? 0.42 : 1);
        barre.style.cssText = `left:${debut + i * pas}px;width:${Math.max(1, pas - ecart)}px`;
        barre.children[0].style.cssText = `height:${Math.round(garde * BIT)}px;opacity:${force.toFixed(2)}`;
        barre.dataset.tip = `Couche ${i + 1} : ${partie ? partiesDites(parties, rang => partie(i, rang)) : `${bitsDits(bits[i])} en moyenne`}${attend(i) ? ', en mémoire vive' : ''}.`;
      });
      for (const repere of reperes) repere.style.left = `${debut + (Number(repere.textContent) - 1) * pas + (pas - ecart) / 2}px`;
      enVive.hidden = !ram;
      vive.textContent = ram ? dire(ram) : '';
      plan.setAttribute('aria-label', `${n} couches. ${bits.map((siens, i) => `${i + 1} : ${bitsDits(siens)}`).join(', ')}.`);
    },
  };
}
