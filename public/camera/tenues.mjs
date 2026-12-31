/**
 * Comment la caméra d'une vidéo est tenue : un mot sous les autres, qui s'ouvre sur trois choix. Sous la souris ou le clavier, l'image montre
 * déjà ce qu'il fera (`essayer`), avant de choisir (`prendre`).
 *
 *   const t = tenues({ dans, ouvre, essayer, prendre });   coin.append(t.element);   t.mettre({ choisie, refus });   t.fermer();
 *
 * Une façon de la tenir est '' (stable), 'handheld' ou 'follow'. `choisie` : null tant que c'est le modèle qui choisit ; `refus` : pourquoi l'une ne se fait
 * pas (geste.mjs, `tenues`). `essayer(null)` : on ne regarde plus rien. `dans` : où poser le menu.
 */
import { cameraSaid } from '../camera.mjs';
import { ouvrirMenu } from '../composants/menu.mjs';
import { icone, noeud } from '../composants/noeud.mjs';
import { fermer } from '../composants/panneau.mjs';

const MOTS = { '': 'Stable', handheld: cameraSaid('handheld'), follow: cameraSaid('follow') };

export function tenues({ dans, ouvre, essayer, prendre }) {
  const mot = noeud('span'),
    element = noeud('button', { type: 'button', classe: 'camera-tenue', 'aria-haspopup': 'menu', 'aria-expanded': 'false', onclick: ouvrir }, mot, icone('chev', 'petite'));
  let menu = null,
    choisie = null,
    refus = {};

  function ouvrir() {
    ouvre();
    menu = ouvrirMenu(
      element,
      Object.entries(MOTS).map(([id, mot]) => ({ mot, choisi: choisie === id, eteint: refus[id], action: () => prendre(id) })),
      { nom: 'Comment la caméra est tenue', ecart: 3, dans: dans(), ferme: () => ((menu = null), essayer(null)) },
    );
    for (const [i, ligne] of [...(menu?.querySelectorAll('button') ?? [])].entries()) {
      const id = Object.keys(MOTS)[i];
      // (Sa raison à côté : au-dessus, elle couvrait les autres choix.)
      ligne.dataset.tipSide = 'left';
      ligne.onpointerenter = ligne.onfocus = () => essayer(refus[id] ? null : id);
    }
  }
  return {
    element,
    get ouvert() {
      return Boolean(menu);
    },
    get dite() {
      return mot.textContent;
    },
    mettre(neuf) {
      ({ choisie, refus } = neuf);
      mot.textContent = choisie === null ? 'Au choix du modèle' : MOTS[choisie];
      element.setAttribute('aria-label', `La caméra est tenue : ${mot.textContent}`);
      element.classList.toggle('dit', Boolean(choisie));
    },
    fermer: () => menu && fermer(menu),
  };
}
