/** Les mots posés dans la ville : par où l'input entre, par où l'output sort, et quelques numéros de layers. */
import { noeud } from '../../composants/noeud.mjs';
import { borner } from './camera.mjs';

/** Plus loin, un mot serait plus grand que ce qu'il nomme : il s'efface. */
const PETIT = 9;
/** En points, entre les milieux de deux mots : plus proches, ils se toucheraient. */
const LARGE = 44,
  HAUT = 16,
  DOUX = 8;

export function lesReperes() {
  const element = noeud('div', { classe: 'lab-reperes', 'aria-hidden': 'true' });
  let mots = [];
  return {
    element,
    /** `ville` : `{ couches, fond }`. La première couche, puis chaque quart. Quand deux mots se toucheraient, le premier de cette liste reste. */
    batir({ couches, fond }) {
      const quarts = [1, 2, 3, 4].map(quart => Math.round((quart * couches) / 4)),
        devant = fond + 0.75;
      mots = [
        { mot: 'input', ou: [-1.9, 0, fond * 0.62], clair: true },
        { mot: 'output', ou: [couches + 2.4, 0, devant], clair: true },
        ...[...new Set([1, ...quarts])].filter(Boolean).map(numero => ({ mot: numero === 1 ? 'layer\u00a01' : String(numero), ou: [numero - 0.5, 0, devant] })),
      ].map(un => ({ ...un, element: noeud('span', { classe: un.clair ? 'clair' : '', texte: un.mot }) }));
      element.replaceChildren(...mots.map(un => un.element));
    },
    /** Chacun à sa place, vu de cette caméra. `pres` : le plus près qui se dessine ; `portee` : au-delà, il pâlit. */
    poser(camera, { pres, portee }) {
      const poses = [];
      for (const { ou, element } of mots) {
        const [x, y, distance] = camera.projeter(ou),
          vu = distance > pres * 2 && camera.focale / distance > PETIT,
          ecart = Math.min(DOUX, ...poses.map(([ax, ay]) => Math.max(Math.abs(ax - x) - LARGE, Math.abs(ay - y) - HAUT)));
        element.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px)`;
        element.style.opacity = vu ? (borner(1.5 - distance / portee, 0.25, 1) * borner(ecart / DOUX, 0, 1)).toFixed(2) : '0';
        if (vu && ecart > 0) poses.push([x, y]);
      }
    },
  };
}
