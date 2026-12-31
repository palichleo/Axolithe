/**
 * Avant d'agrandir : la prise d'aujourd'hui dans le cadre qu'elle aura, à la même échelle, le reste en creux ; et une loupe sur un de
 * ses détails, point par point. Rien de ce qui sera fait n'est montré : le cadre est vide.
 */
const LOUPE = 104,
  /** Un point de la prise, dans la loupe. */
  POINT = 3,
  /** Pour chercher où regarder : la prise, réduite à cette largeur. */
  APERCU = 72;

/** Sa taille en points de l'écran, prête à dessiner ; null sans dessin (une page d'essai). */
function toile(canvas, large, haut) {
  const finesse = globalThis.devicePixelRatio || 1;
  canvas.width = Math.round(large * finesse);
  canvas.height = Math.round(haut * finesse);
  return canvas.getContext?.('2d') ?? null;
}

/** Le coin le plus détaillé d'une image, en parts de ses côtés, plutôt près du milieu. `points` : ses octets, `large` : sa largeur. */
export function coinDetaille(points, large, cote) {
  const haut = points.length / 4 / large,
    gris = (x, y) => points[4 * (y * large + x)] + points[4 * (y * large + x) + 1] + points[4 * (y * large + x) + 2];
  let mieux = { x: 0.5, y: 0.5, vaut: 0 };
  for (let y = 0; y + cote < haut; y += 2)
    for (let x = 0; x + cote < large; x += 2) {
      let vaut = 0;
      for (let j = y; j < y + cote; j++) for (let i = x; i < x + cote; i++) vaut += Math.abs(gris(i, j) - gris(i + 1, j)) + Math.abs(gris(i, j) - gris(i, j + 1));
      const milieu = { x: (x + cote / 2) / large, y: (y + cote / 2) / haut };
      vaut *= 1 - 0.6 * Math.hypot(milieu.x - 0.5, milieu.y - 0.5);
      if (vaut > mieux.vaut) mieux = { ...milieu, vaut };
    }
  return mieux;
}

/** `{ element, montrer(source), viser(x, y) }` : `source` est l'image ou la vidéo, lue ; `x` et `y`, en parts de ses côtés. */
export function cadres({ node, de, vers }) {
  const element = node('div', 'avant-cadres'),
    grand = node('div', 'avant-futur'),
    petit = node('canvas', 'avant-present'),
    repere = node('i', 'avant-repere'),
    loupe = node('canvas', 'avant-loupe'),
    part = de.width / vers.width;
  element.style.setProperty?.('--rapport', String(vers.width / vers.height));
  element.style.setProperty?.('--part', String(part));
  loupe.title = 'Un détail d’aujourd’hui, de près';
  grand.append(petit, repere);
  element.append(grand, loupe);
  let source = null,
    vise = null; // où la souris l'a mise en dernier

  /** La loupe là où l'on regarde : elle y reste quand l'image change. */
  const viser = (x, y) => peindre(...(vise = [x, y]));
  function peindre(x, y) {
    const dessin = source && toile(loupe, LOUPE, LOUPE);
    if (!dessin) return;
    const point = Math.round((POINT * loupe.width) / LOUPE),
      cote = loupe.width / point,
      // (La vraie taille du fichier, quand la fiche de la prise en dit une autre.)
      large = source.naturalWidth || source.videoWidth || de.width,
      haut = source.naturalHeight || source.videoHeight || de.height,
      debut = (place, longueur) => Math.round(Math.max(0, Math.min(longueur - cote, place * longueur - cote / 2)));
    dessin.imageSmoothingEnabled = false;
    dessin.drawImage(source, debut(x, large), debut(y, haut), cote, cote, 0, 0, loupe.width, loupe.width);
    repere.style.left = `${100 * x * part}%`;
    repere.style.bottom = `${100 * (1 - y) * part}%`;
    element.classList.add('est-pret');
  }
  function montrer(neuve) {
    source = neuve;
    // (264 : la largeur du dessin dans la colonne, avant.css.)
    toile(petit, 264 * part, (264 * part * de.height) / de.width)?.drawImage(source, 0, 0, petit.width, petit.height);
    if (vise) return peindre(...vise);
    const essai = node('canvas'),
      dessin = essai.getContext?.('2d', { willReadFrequently: true });
    if (!dessin) return;
    [essai.width, essai.height] = [APERCU, Math.round((APERCU * de.height) / de.width)];
    dessin.drawImage(source, 0, 0, essai.width, essai.height);
    const { x, y } = coinDetaille(dessin.getImageData(0, 0, essai.width, essai.height).data, APERCU, 6);
    peindre(x, y);
  }
  return { element, montrer, viser };
}
