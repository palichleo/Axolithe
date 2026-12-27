/**
 * Les deux dessins du Lab : la qualité à chaque taille, au-dessus de la glissière, et une barre par couche du modèle. Des places et des
 * hauteurs seulement : ce qu'elles montrent vient du serveur.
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

/** La courbe est en pointillé : personne n'a comparé le résultat à l'original. */
export function courbeDesTailles() {
  const aire = svg('path', { class: 'aire', fill: 'url(#lab-aire)' }),
    ligne = svg('path', { class: 'ligne' }),
    fondu = svg('linearGradient', { id: 'lab-aire', x1: 0, y1: 0, x2: 0, y2: 1 }, ...[[0, 0.18], [1, 0.02]].map(([offset, force]) => svg('stop', { offset, 'stop-color': '#eee8de', 'stop-opacity': force }))),
    dessin = svg('svg', { 'aria-hidden': 'true' }, svg('defs', {}, fondu), aire, ligne),
    ici = noeud('i'),
    element = noeud('span', { classe: 'lab-courbe' }, noeud('b', { texte: 'qualité de l’original' }), dessin, ici),
    hauteur = p => (p.already ? 1 : HAUTEURS[p.quality]);
  return {
    element,
    /** Dessine `sizes`, le repère sur `taille` à la hauteur de `p` ; rend la place du nombre d'une taille, en pixels. */
    montrer(sizes, taille, p) {
      const large = element.clientWidth,
        [premiere, derniere] = [sizes[0].go, sizes.at(-1).go],
        x = go => Math.round(POIGNEE / 2 + ((go - premiere) / (derniere - premiere)) * (large - POIGNEE)),
        y = part => +(COURBE.bas - part * (COURBE.bas - COURBE.haut)).toFixed(1),
        bonnes = sizes.filter(une => une.fits !== false),
        [debut, fin] = [bonnes[0]?.go ?? derniere, bonnes.at(-1)?.go ?? derniere],
        // Toujours autant de points : là où il ne tient pas, ils attendent au pied de la première taille possible.
        points = sizes.map(une => (une.fits !== false ? [x(une.go), y(hauteur(une))] : [x(debut), COURBE.trait])),
        trace = liste => 'M' + liste.map(un => un.join(' ')).join('L'),
        tient = p && p.fits !== false,
        haut = Math.round(y(tient ? hauteur(p) : 0));
      dessin.setAttribute('viewBox', `0 0 ${large} ${COURBE.trait}`);
      ligne.setAttribute('d', trace(points));
      aire.setAttribute('d', trace([...points, [x(fin), COURBE.trait], [x(debut), COURBE.trait]]) + 'Z');
      ici.style.cssText = `left:${x(taille)}px;top:${haut}px;height:${Math.max(0, COURBE.trait - POIGNEE / 2 - haut)}px;opacity:${tient ? 1 : 0}`;
      // (Les nombres du bord ne sortent pas de la glissière : 3,6 px par demi-chiffre.)
      return go => Math.max(3.6 * String(go).length, Math.min(large - 3.6 * String(go).length, x(go)));
    },
  };
}

const bitsDits = bits => `${bits.toLocaleString('fr-FR', { maximumFractionDigits: 1 })}\u00a0bits`;
/** Ses parties, par précision : « 28 parties en 8 bits ». */
function partiesDites({ parts, cells }, couche) {
  const par = new Map();
  parts.forEach((partie, i) => cells[couche][i] && par.set(partie.bits, (par.get(partie.bits) ?? 0) + 1));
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
  /** Combien de couches sont écrites en entier, à `ecrit` octets. */
  const ecrites = (layers, ecrit) => layers.written.filter(fin => fin <= ecrit).length;
  function poser(n) {
    for (const un of [...barres, ...reperes]) un.remove();
    barres = Array.from({ length: n }, () => noeud('span', { classe: 'lab-couche' }, noeud('i')));
    reperes = [...new Set([1, ...[1, 2, 3, 4].map(quart => Math.round((quart * n) / 4))])].map(numero => noeud('span', { texte: numero }));
    plan.append(...barres);
    numeros.append(...reperes);
  }
  return {
    element,
    ecrites,
    /** `p` : ce que donne la taille. `ecrit` : les octets déjà écrits pendant une conversion, null sinon. */
    montrer({ layers }, p, ecrit) {
      element.hidden = !layers;
      if (!layers) return;
      const n = layers.count,
        large = plan.clientWidth,
        ecart = n > 40 ? 5 : 6,
        pas = Math.min(44, Math.floor((large - AXE + ecart) / n)),
        debut = pas < 44 ? large - n * pas + ecart : AXE,
        surLaCarte = new Set(layers.order.slice(0, p?.layers ?? n));
      if (barres.length !== n) poser(n);
      barres.forEach((barre, i) => {
        const faite = ecrit === null || layers.written[i] <= ecrit,
          bits = faite ? layers.bits[i] : 16,
          attend = !surLaCarte.has(i),
          force = !faite ? 0.22 : (0.5 + (0.5 * (bits - 3)) / 13) * (p?.fits === false ? 0.45 : attend ? 0.42 : 1);
        barre.style.cssText = `left:${debut + i * pas}px;width:${Math.max(1, pas - ecart)}px`;
        barre.children[0].style.cssText = `height:${Math.round(bits * BIT)}px;opacity:${force.toFixed(2)}`;
        barre.dataset.tip = `Couche ${i + 1} : ${partiesDites(layers, i)}${attend ? ', en mémoire vive' : ''}.`;
      });
      for (const repere of reperes) repere.style.left = `${debut + (Number(repere.textContent) - 1) * pas + (pas - ecart) / 2}px`;
      enVive.hidden = !p?.ram;
      vive.textContent = p?.ram ? dire(p.ram) : '';
      plan.setAttribute('aria-label', `${n} couches. ${layers.bits.map((bits, i) => `${i + 1} : ${bitsDits(bits)}`).join(', ')}.`);
    },
  };
}
