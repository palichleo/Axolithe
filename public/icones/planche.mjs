/**
 * La planche des icônes d'`index.html`, calée sur l'écran : chaque dessin y est refait en deux tailles, la normale
 * (18 points) et la petite (14), et de nouveau quand l'écran change de réglage (100 %, 150 %). Sans ce fichier, elles
 * s'affichent quand même : seule leur netteté change.
 */
import { caler } from './caler.mjs';

const SVG = 'http://www.w3.org/2000/svg';
/** La grille d'un dessin. */
const GRILLE = 18;
/** Les deux tailles de composants/icone.css, et le nom de leur mesure. */
const TAILLES = { normale: [GRILLE, '--icone'], petite: [14, '--icone-petite'] };

/** Les formes d'un symbole, en nombres. */
function formesDe(symbole) {
  return Array.from(symbole.children, element => {
    const forme = { balise: element.localName, aplat: element.getAttribute('stroke') === 'none', element };
    for (const { name, value } of element.attributes)
      if (name === 'd') forme.d = value;
      else if (/^(x|y|width|height|rx|cx|cy|r)$/.test(name)) forme[name] = Number(value);
    return forme;
  });
}

/** Un groupe de la planche : le dessin à une taille, ses places comptées en points de l'écran. */
function groupe(page, formes, nom, points) {
  // Un point du dessin, en points entiers de l'écran.
  const trait = Math.max(1, Math.round(points / GRILLE)),
    calee = page.createElementNS(SVG, 'g');
  calee.setAttribute('class', 'icone-' + nom);
  calee.setAttribute('transform', `scale(${GRILLE / points})`);
  for (const { balise, aplat, element, epaisseur, ...traits } of caler(formes, { boite: GRILLE, points, trait })) {
    const forme = element.cloneNode(false);
    for (const [attribut, valeur] of Object.entries(traits)) forme.setAttribute(attribut, String(valeur));
    forme.setAttribute('stroke-width', String(epaisseur));
    calee.append(forme);
  }
  return calee;
}

/** Cale la planche de la page, et la recale à chaque changement d'écran. */
export function calerLaPlanche(page = document, vue = page.defaultView) {
  // Celles de la fenêtre (réduire, agrandir, fermer) restent comme la barre du démarrage les dessine : leur grille n'est pas la même.
  const dessins = Array.from(page.querySelectorAll(`.icon-defs symbol[viewBox='0 0 ${GRILLE} ${GRILLE}']`), symbole => ({ symbole, formes: formesDe(symbole) }));
  let faite = 0; // l'écran pour lequel elle est calée
  const recaler = () => {
    const finesse = vue.devicePixelRatio || 1;
    if (finesse === faite) return;
    faite = finesse;
    for (const [taille, mesure] of Object.values(TAILLES))
      page.documentElement.style.setProperty(mesure, Math.round(taille * finesse) / finesse + 'px');
    for (const { symbole, formes } of dessins)
      symbole.replaceChildren(...Object.entries(TAILLES).map(([nom, [taille]]) => groupe(page, formes, nom, Math.round(taille * finesse))));
    vue.matchMedia(`(resolution: ${finesse}dppx)`).addEventListener('change', recaler, { once: true });
  };
  // (Un changement d'écran se dit par l'un ou par l'autre, selon le système.)
  vue.addEventListener('resize', recaler);
  recaler();
}
