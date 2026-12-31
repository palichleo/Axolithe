/**
 * Caler une icône sur les points de l'écran. Un dessin d'`index.html` est net à 18 points ; à une autre taille (petite,
 * écran à 150 %), ses traits droits tomberaient entre deux points. Ici, chaque trait droit va sur le point le plus
 * proche, de la même façon des deux côtés du milieu, et le reste du dessin suit. Sans la page : des nombres, rien d'autre.
 */

/** Combien de nombres après chaque lettre d'un tracé. */
const NOMBRES = { m: 2, l: 2, h: 1, v: 1, c: 6, s: 4, a: 7, z: 0 };
const EGAL = 0.02;
/** Un trait est droit quand ses deux bouts ont la même place, à cela près. */
const DROIT = 0.02;

/** Un tracé, lettre par lettre, en places absolues : `M`, `L`, `C`, `A` ou `Z`, et ses nombres. */
export function lire(trace) {
  const mots = trace.match(/[a-z]|-?(?:\d*\.\d+|\d+)/gi) ?? [],
    pas = [];
  let rang = 0, ordre = '', x = 0, y = 0, debut = [0, 0], tenue = null;
  while (rang < mots.length) {
    if (/[a-z]/i.test(mots[rang])) ordre = mots[rang++];
    const sorte = ordre.toLowerCase(),
      [dx, dy] = ordre === sorte ? [x, y] : [0, 0],
      n = mots.slice(rang, (rang += NOMBRES[sorte])).map(Number);
    if (sorte === 'z') {
      pas.push(['Z']);
      [x, y] = debut;
      continue;
    }
    if (sorte === 'h') pas.push(['L', n[0] + dx, y]);
    else if (sorte === 'v') pas.push(['L', x, n[0] + dy]);
    else if (sorte === 'a') pas.push(['A', ...n.slice(0, 5), n[5] + dx, n[6] + dy]);
    else {
      const places = n.map((nombre, i) => nombre + (i % 2 ? dy : dx));
      // « s » : la courbe repart dans le sens de la précédente.
      if (sorte === 's') places.unshift(...(tenue ? [2 * x - tenue[0], 2 * y - tenue[1]] : [x, y]));
      pas.push([{ m: 'M', l: 'L' }[sorte] ?? 'C', ...places]);
    }
    const dernier = pas.at(-1);
    tenue = dernier[0] === 'C' ? dernier.slice(3, 5) : null;
    [x, y] = dernier.slice(-2);
    if (sorte === 'm') [debut, ordre] = [[x, y], ordre === 'm' ? 'l' : 'L'];
  }
  return pas;
}

/** Les places des traits droits d'un tracé, leurs bouts compris : `[[en x], [en y]]`. */
function droits(pas) {
  const places = [[], []];
  let ici = [0, 0], debut = ici;
  for (const [ordre, ...n] of pas) {
    const la = ordre === 'Z' ? debut : n.slice(-2);
    if ((ordre === 'L' || ordre === 'Z') && la.some((place, axe) => Math.abs(place - ici[axe]) < DROIT))
      for (const axe of [0, 1]) places[axe].push(ici[axe], la[axe]);
    if (ordre === 'M') debut = la;
    ici = la;
  }
  return places;
}

/** Une règle par axe : où va chaque place du dessin, en points de l'écran. */
function regle(bords, ronds, tout, { echelle, trait }) {
  const demi = (trait % 2) / 2,
    milieu = (Math.min(...tout) + Math.max(...tout)) / 2,
    // Le milieu garde sa nature : sur un trait, ou entre deux.
    surTrait = Math.abs((milieu % 1) - 0.5) < 0.2,
    centre = Math.round(milieu * echelle - demi - (surTrait ? 0 : 0.5)) + demi + (surTrait ? 0 : 0.5);
  /** La place la plus proche parmi celles qui conviennent (`demi` : entre deux points), symétrique autour du milieu. */
  const poser = (place, demi) => {
    const ecart = (place - milieu) * echelle,
      reste = Math.abs((((demi - centre) % 1) + 1) % 1);
    return centre + Math.sign(ecart) * (Math.round(Math.abs(ecart) - reste) + reste);
  };
  const guides = [];
  const guider = (de, vers) => {
    if (!guides.some(guide => Math.abs(guide[0] - de) < EGAL)) guides.push([de, vers]);
  };
  for (const [milieuRond, rayon, aplat] of ronds) {
    const bord = aplat ? 0 : demi,
      large = Math.max(1, rayon % 1 ? Math.round(rayon * echelle - 0.5) + 0.5 : Math.round(rayon * echelle)),
      pose = poser(milieuRond, (bord + large) % 1);
    guider(milieuRond - rayon, pose - large);
    guider(milieuRond + rayon, pose + large);
  }
  for (const [place, aplat] of bords) guider(place, poser(place, aplat ? 0 : demi));
  guides.sort((a, b) => a[0] - b[0]);
  return place => {
    if (!guides.length) return centre + (place - milieu) * echelle;
    const apres = guides.findIndex(guide => guide[0] >= place - EGAL);
    if (apres < 1) {
      const [de, vers] = guides.at(apres);
      return vers + (place - de) * echelle;
    }
    const [[de, vers], [de2, vers2]] = [guides[apres - 1], guides[apres]];
    return vers + ((place - de) * (vers2 - vers)) / (de2 - de);
  };
}

const net = nombre => +nombre.toFixed(3);
/** Une oblique ou une courbe d'un seul point, à cheval sur deux, paraît plus pâle qu'un trait droit : ce qu'elle prend en plus. */
const APPOINT = 0.2;
/** Rien que des traits droits ? */
const toutDroit = ({ balise, pas = [], rx = 0 }) => {
  if (balise !== 'path') return balise === 'rect' && !rx;
  let ici = null, debut = null;
  return pas.every(([ordre, ...n]) => {
    const la = ordre === 'Z' ? debut : n.slice(-2),
      droit = ordre === 'M' || ((ordre === 'L' || ordre === 'Z') && la.some((place, axe) => Math.abs(place - ici[axe]) < DROIT));
    if (ordre === 'M') debut = la;
    ici = la;
    return droit;
  });
};

/**
 * Le dessin calé. `formes` : `{ balise: 'path' | 'rect' | 'circle', aplat, … }`, avec les attributs du dessin (`d`, ou
 * `x`, `y`, `width`, `height`, `rx`, ou `cx`, `cy`, `r`). `boite` : la grille du dessin. `points` : sa largeur sur
 * l'écran. `trait` : l'épaisseur, en points entiers. Rend les mêmes formes, places comptées en points de l'écran, et la
 * leur (`epaisseur`).
 */
export function caler(formes, { boite, points, trait }) {
  const echelle = points / boite,
    lues = formes.map(forme => (forme.balise === 'path' ? { ...forme, pas: lire(forme.d) } : forme));
  const regles = [0, 1].map(axe => {
    const bords = [], ronds = [], tout = [];
    for (const forme of lues) {
      if (forme.pas) {
        bords.push(...droits(forme.pas)[axe].map(place => [place, forme.aplat]));
        tout.push(...forme.pas.filter(pas => pas[0] !== 'Z').map(pas => pas.at(axe - 2)));
      } else if (forme.balise === 'circle') {
        const milieu = axe ? forme.cy : forme.cx;
        ronds.push([milieu, forme.r, forme.aplat]);
        tout.push(milieu - forme.r, milieu + forme.r);
      } else {
        const debut = axe ? forme.y : forme.x,
          fin = debut + (axe ? forme.height : forme.width);
        bords.push([debut, forme.aplat], [fin, forme.aplat]);
        tout.push(debut, fin);
      }
    }
    return regle(bords, ronds, tout, { echelle, trait });
  });
  const [enX, enY] = regles;
  return lues.map(({ pas, ...lue }) => {
    const forme = { ...lue, epaisseur: trait + (trait > 1 || toutDroit({ ...lue, pas }) ? 0 : APPOINT) };
    if (pas) {
      const d = pas.map(([ordre, ...n]) => {
        const libres = ordre === 'A' ? [n[0] * echelle, n[1] * echelle, ...n.slice(2, 5)] : [];
        return ordre + [...libres, ...n.slice(libres.length).map((place, i) => (i % 2 ? enY : enX)(place))].map(net).join(' ');
      });
      return { ...forme, d: d.join('') };
    }
    if (forme.balise === 'circle') {
      const gauche = enX(forme.cx - forme.r), haut = enY(forme.cy - forme.r),
        r = (enX(forme.cx + forme.r) - gauche) / 2;
      return { ...forme, cx: net(gauche + r), cy: net(haut + r), r: net(r) };
    }
    const x = enX(forme.x), y = enY(forme.y);
    return { ...forme, x: net(x), y: net(y), width: net(enX(forme.x + forme.width) - x), height: net(enY(forme.y + forme.height) - y), rx: net((forme.rx ?? 0) * echelle) };
  });
}
