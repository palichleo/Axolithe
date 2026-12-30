/**
 * La scène du Lab : un modèle comme une ville de nuit, que l'on traverse. Une tour par partie de chaque couche. Ses étages sont les bits
 * qu'elle garde ; le point qui flotte au-dessus, à seize étages, est l'original. Son pied dit son nombre de poids, son volume la place
 * qu'elle prend ; sa lumière, combien la réponse en dépend. L'input entre par la première couche, l'output sort par la dernière.
 *
 * Elle réunit les tours (tours.mjs), la caméra, la carte graphique (dessin.mjs), les mots et les gestes, et décide seule quand une image se
 * dessine : aucune quand rien ne bouge, ni quand la page est cachée.
 *
 *   const scene = Scene.ouvrir(boite, { cadre, survol, clic, main, perdue });   // null sans WebGL2 : voir ../plat.mjs, la même interface
 */
import { noeud } from '../../composants/noeud.mjs';
import { Camera } from './camera.mjs';
import { ouvrirLeDessin } from './dessin.mjs';
import { ecouterLesGestes } from './gestes.mjs';
import { lesReperes } from './reperes.mjs';
import { DUREES, Tours, semer } from './tours.mjs';

/** Au-delà de deux pixels de l'écran pour un de la page, l'œil ne voit plus la différence, la carte si. */
const FINESSE = 2,
  /** Une image en retard n'emporte pas la caméra. */
  PAS_MAX = 0.05,
  /** Une carte graphique qui ne revient pas : au-delà, les bits se montrent à plat. */
  PATIENCE = 5000;

export class Scene {
  tours = new Tours();
  choisie = -1;
  survolee = -1;
  essayee = -1;
  /** On vole dedans : l'utilisateur peut la visiter (une vue à plat, non). */
  vole = true;
  #debut = performance.now() / 1000;
  #fin = 0;
  #change = false;
  #demande = 0;
  #avant;
  #voyage = null;
  /** L'attente d'une carte graphique qui a repris le dessin. */
  #patience = 0;

  /**
   * `cadre()` : le rectangle où la ville tient. `survol(k, x, y)` : la tour sous la souris, -1 quand il n'y en a plus. `clic(k)`. `main()` :
   * l'utilisateur a pris la caméra. `perdue()` : la carte graphique ne revient pas.
   */
  static ouvrir(boite, suite) {
    const toile = noeud('canvas', { tabindex: 0, role: 'application', 'aria-label': 'Le modèle, une tour par partie' }),
      dessin = ouvrirLeDessin(toile);
    return dessin && new Scene(boite, toile, dessin, suite);
  }
  constructor(boite, toile, dessin, { cadre, survol, clic, main, perdue }) {
    Object.assign(this, { toile, dessin, survol });
    this.camera = new Camera(this.tours, cadre);
    this.reperes = lesReperes();
    this.calme = matchMedia('(prefers-reduced-motion: reduce)').matches;
    this.taille = new ResizeObserver(() => this.remuer());
    dessin.suivre({
      perdu: () => (this.#patience = setTimeout(perdue, PATIENCE)),
      rendu: () => {
        clearTimeout(this.#patience);
        if (this.tours.couches) dessin.poserLesGrains(semer(this.tours.couches));
        this.#change = true;
        this.remuer();
      },
    });
    ecouterLesGestes(toile, {
      survoler: (x, y) => this.#survoler(this.tours.toucher(this.camera.regardEn(x, y), this.heure), x, y),
      quitter: () => this.#survoler(-1),
      prise: () => {
        this.#survoler(-1);
        main();
      },
      tourner: (dx, dy) => this.#conduire(() => this.camera.tourner(dx, dy)),
      glisser: (dx, dy) => this.#conduire(() => this.camera.glisser(dx, dy)),
      avancer: (x, y, cran) => this.#conduire(() => this.camera.approcherDe(x, y, cran)),
      cliquer: (x, y) => clic(this.tours.toucher(this.camera.regardEn(x, y), this.heure)),
    });
    boite.append(toile, this.reperes.element);
    this.taille.observe(toile);
  }
  get heure() {
    return performance.now() / 1000 - this.#debut;
  }
  /** La main a pris la caméra : le voyage en cours s'arrête là. */
  #conduire(geste) {
    if (!this.tours.couches) return;
    this.#voyage = null;
    geste();
    this.remuer();
  }

  // ------------------------------------------------------------------------------------------------ la ville
  /** Une ville neuve : `parties` (tours.mjs) ; ses tours sortent du sol au premier `regler`. */
  batir(parties, couches) {
    this.tours.batir(parties, couches);
    this.choisie = this.survolee = this.essayee = -1;
    this.dessin.poserLesGrains(semer(couches));
    this.reperes.batir(this.tours);
    this.#change = true;
  }
  /** Ce que devient une tour : `{ bits, lumiere, teinte, retard }`. Une tour qui ne change pas ne coûte rien. */
  regler(k, neuf) {
    const fin = this.tours.regler(k, neuf, this.heure, this.calme);
    if (!fin) return;
    this.#fin = Math.max(this.#fin, fin);
    this.#change = true;
  }
  /** `cle` : la tour choisie, celle sous la souris, celle que l'étude essaie. */
  #montrer(cle, k) {
    if (this[cle] === k) return;
    this[cle] = k;
    this.#change = true;
    this.remuer();
  }
  choisir(k) {
    this.#montrer('choisie', k);
  }
  essayer(k) {
    this.#montrer('essayee', k);
  }
  #survoler(k, x, y) {
    this.toile.style.cursor = k < 0 ? '' : 'pointer';
    this.#montrer('survolee', k);
    this.survol(k, x, y);
  }

  /** Où est le toit d'une tour, en pixels de la page. */
  ou(k) {
    return this.camera.projeter(this.tours.toit(k, this.heure));
  }

  // ------------------------------------------------------------------------------------------------ la caméra
  regarder(neuf, vif) {
    this.camera.regarder(neuf, vif);
    this.remuer();
  }
  /** Aller à une tour, sans reculer si l'on est déjà plus près. */
  approcher(k) {
    const { voulu } = this.camera,
      [x, haut, z] = this.tours.toit(k, Infinity);
    this.regarder({ x, y: Math.max(this.tours.etage * 2, haut * 0.55), z, pres: Math.max(voulu.pres, this.tours.couches / 7), pente: Math.min(voulu.pente, 21) }, 2.6);
  }
  arriver() {
    if (!this.calme) this.camera.arriver(this.toile.offsetWidth, this.toile.offsetHeight);
  }
  marcher(devant, cote, secondes) {
    this.camera.marcher(devant, cote, secondes);
  }
  /** `pas(secondes)` à chaque image, jusqu'à ce qu'il rende faux ; null : plus rien. */
  voyager(pas) {
    this.#voyage = pas;
    this.remuer();
  }

  // ------------------------------------------------------------------------------------------------ les images
  /** Une image, s'il n'y en a pas déjà une de demandée. */
  remuer() {
    if (this.tours.couches && !this.#demande) this.#demande = requestAnimationFrame(instant => this.#image(instant));
  }
  #image(instant) {
    this.#demande = 0;
    const { toile, tours, camera, dessin } = this,
      [large, haut] = [toile.offsetWidth, toile.offsetHeight];
    if (!large || !haut || !dessin.pret) return void (this.#avant = undefined);
    const secondes = Math.min(PAS_MAX, (instant - (this.#avant ?? instant - 16)) / 1000);
    this.#avant = instant;
    if (this.#voyage && !this.#voyage(secondes)) this.#voyage = null;
    const bouge = camera.avancer(secondes, haut, this.calme),
      ici = this.heure,
      { dist } = camera.oeil,
      pres = Math.max(0.08, dist * 0.02);
    if (this.#change) dessin.poserLesTours(tours.remplir(k => (k === this.choisie ? 1 : k === this.survolee ? 0.6 : 0)));
    this.#change = false;
    dessin.image({
      large,
      haut,
      finesse: Math.min(FINESSE, devicePixelRatio * (toile.getBoundingClientRect().width / large)),
      oeil: camera.oeil,
      axes: camera.axes,
      focale: camera.focale,
      bornes: [pres, dist + tours.couches * 6],
      temps: [ici, DUREES.hauteur, DUREES.lumiere],
      monde: [tours.etage, tours.originale, tours.couches * 1.15],
      rayon: this.essayee,
    });
    this.reperes.poser(camera, { pres, portee: dist * 0.9 + tours.couches });
    if (bouge || this.#voyage || ici < this.#fin) this.remuer();
    else this.#avant = undefined;
  }

  /** Tout s'en va, et la carte graphique reprend sa mémoire. */
  fermer() {
    cancelAnimationFrame(this.#demande);
    clearTimeout(this.#patience);
    // (Comme si une image était toujours attendue : plus aucune ne se demande.)
    this.#demande = 1;
    this.taille.disconnect();
    this.dessin.fermer();
    this.toile.remove();
    this.reperes.element.remove();
  }
}
