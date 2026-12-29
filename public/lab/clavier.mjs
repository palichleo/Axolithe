/**
 * Le clavier. La ville reçoit le focus : une tour se montre, la dernière choisie ou celle du milieu ; Entrée la choisit, une flèche va à sa
 * voisine. Z Q S D (ou W A S D) marchent dans la ville. Échap ferme ce qui est ouvert, une chose à la fois ; quand il n'y a plus rien, il est
 * aux Paramètres.
 */
import { laPlusLourde } from './parties.mjs';

const SENS = { z: [1, 0], w: [1, 0], s: [-1, 0], q: [0, -1], a: [0, -1], d: [0, 1] },
  /** Où mène chaque flèche : le long d'une rangée, de layer en layer, ou d'une rangée à l'autre dans la même layer. */
  FLECHES = { ArrowRight: ['rangee', 'couche', 1], ArrowLeft: ['rangee', 'couche', -1], ArrowUp: ['couche', 'rangee', 1], ArrowDown: ['couche', 'rangee', -1] };

/** La voisine de la partie `k` : la plus proche dans cette direction, elle-même au bord. */
export function voisine(parties, k, touche) {
  const [reste, change, sens] = FLECHES[touche],
    ici = parties[k],
    devant = parties.filter(une => une[reste] === ici[reste] && (une[change] - ici[change]) * sens > 0),
    proche = devant.toSorted((a, b) => (a[change] - b[change]) * sens)[0];
  return proche ? parties.indexOf(proche) : k;
}

export function leClavier(page, etat, ville, visite) {
  const tenues = new Set();
  let derniere = { modele: '', k: -1 };
  etat.suivre(() => {
    if (etat.choisie >= 0) derniere = { modele: etat.chemin, k: etat.choisie };
  });

  // ------------------------------------------------------------------------------------------------ la tour montrée
  const laVille = evenement => evenement.target === ville.vue?.toile;
  page.addEventListener('focusin', evenement => {
    // (Un clic donne aussi le focus : lui a déjà montré ce qu'il choisit.)
    if (!laVille(evenement) || !evenement.target.matches(':focus-visible') || !etat.modele.parties.length) return;
    etat.changer({ visee: derniere.modele === etat.chemin ? derniere.k : laPlusLourde(etat.modele.parties, Math.ceil(etat.modele.couches / 2)) });
    ville.nommerLaVisee();
  });
  page.addEventListener('focusout', evenement => laVille(evenement) && etat.visee >= 0 && etat.changer({ visee: -1 }));
  /** Choisie, elle a sa fiche : sa bulle s'en va. */
  function choisir(k) {
    ville.nommer(-1);
    etat.changer({ choisie: k, visee: etat.visee >= 0 ? k : -1, libre: false });
  }

  // ------------------------------------------------------------------------------------------------ marcher
  function marcher(touche) {
    tenues.add(touche);
    if (!etat.libre) etat.changer({ libre: true });
    ville.vue.voyager(secondes => {
      const [devant, cote] = [...tenues].reduce((somme, une) => [somme[0] + SENS[une][0], somme[1] + SENS[une][1]], [0, 0]);
      if (tenues.size) ville.vue.marcher(devant, cote, secondes);
      return tenues.size > 0;
    });
  }
  /** Ce qu'Échap ferme maintenant ; faux quand il n'y a rien. */
  function fermer() {
    if (etat.visite >= 0) visite.passer();
    else if (etat.choisie >= 0 || etat.libre) etat.changer({ choisie: -1, libre: false });
    else if (etat.panneau) etat.changer({ classement: false });
    else return false;
    return true;
  }
  // (Entendu sur toute la page : le bouton pressé a pu s'en aller, et le focus n'est alors plus nulle part.)
  document.addEventListener('keydown', evenement => {
    const { key, target } = evenement;
    if (!page.offsetWidth || !(page.contains(target) || target === document.body)) return;
    if (!etat.modele || evenement.defaultPrevented || evenement.ctrlKey || evenement.metaKey || evenement.altKey) return;
    if (key === 'Escape') return void (fermer() && evenement.preventDefault());
    if (etat.visite >= 0 || !ville.vue?.vole) return;
    const ici = etat.choisie >= 0 ? etat.choisie : etat.visee;
    // (Une glissière garde ses flèches ; pendant l'étude et la réduction, rien ne se choisit.)
    if (FLECHES[key] || (key === 'Enter' && laVille(evenement))) {
      if (ici < 0 || etat.occupe || target.type === 'range') return;
      evenement.preventDefault();
      return choisir(FLECHES[key] ? voisine(etat.modele.parties, ici, key) : ici);
    }
    const touche = key.toLowerCase();
    if (SENS[touche] && !tenues.has(touche)) marcher(touche);
  });
  // (Relâchée ailleurs, ou la fenêtre quittée, une touche ne reste pas tenue.)
  globalThis.addEventListener?.('keyup', evenement => tenues.delete(evenement.key.toLowerCase()));
  globalThis.addEventListener?.('blur', () => tenues.clear());
}
