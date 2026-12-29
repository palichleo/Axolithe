/**
 * Sans carte graphique (ni WebGL2), les mêmes bits, à plat : une barre par couche, seize bits en haut. La même interface que
 * scene/scene.mjs ; ce qui demande une caméra n'y fait rien.
 */
import { noeud } from '../composants/noeud.mjs';

const ENTIER = 16,
  rien = () => {};

export class Plat {
  vole = false;
  essayer = rien;
  choisir = rien;
  regarder = rien;
  approcher = rien;
  arriver = rien;
  marcher = rien;
  voyager = rien;

  constructor(boite) {
    this.element = noeud('div', { classe: 'lab-plat', role: 'img' });
    boite.append(this.element);
  }
  batir(parties, couches) {
    this.parties = parties;
    this.bits = parties.map(() => ENTIER);
    this.barres = Array.from({ length: couches }, () => noeud('i'));
    this.element.replaceChildren(...this.barres);
  }
  regler(k, { bits }) {
    this.bits[k] = bits;
  }
  /** Les bits de chaque couche, en moyenne de ses poids. */
  remuer() {
    const couches = this.barres.map(() => ({ bits: 0, nombre: 0 }));
    this.parties.forEach(({ couche, nombre }, k) => {
      couches[couche - 1].bits += nombre * this.bits[k];
      couches[couche - 1].nombre += nombre;
    });
    couches.forEach(({ bits, nombre }, i) => (this.barres[i].style.backgroundSize = `100% ${((100 * bits) / (nombre || 1) / ENTIER).toFixed(1)}%`));
    this.element.setAttribute('aria-label', `${couches.length} layers`);
  }
  fermer() {
    this.element.remove();
  }
}
