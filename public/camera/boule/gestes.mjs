/**
 * La main sur la caméra : tirer (la boule, la photo ou le bouton d'où elle sort), tourner l'anneau, la molette, le clavier. Rien
 * n'est dessiné ici ; ce que la main demande est rendu en poses (pose.mjs).
 *
 *   debut(quoi) : elle vient de saisir ('tour', 'loin') ; rend la pose d'où l'on part.
 *   tient(pose, sens, bute) : la pose tenue. `sens` : 'az', 'el', 'pres' pour un modèle à un seul mouvement, '' sinon ; `bute` : elle
 *     tire plus loin que le modèle ne tourne.
 *   echelle() : la taille de la boule, 1 en vraie grandeur : plus petite, le même geste tourne autant.
 *   lache() : elle a lâché.   refuse(sens) : elle tire dans un sens fermé.
 */
import { angleDe, distanceA, prise } from './dessin.mjs';
import { borner, tenue } from './pose.mjs';

// Un clic qui tremble n'est pas un geste.
const JEU = 3;
// À partir d'ici, le sens d'un modèle à un seul mouvement est choisi.
const CHOIX = 6;
// Un peu de jeu au bout : la main sent la butée, puis elle se dit (degrés).
const BUTEE = { jeu: 14, dite: 5 };
// Des degrés par point tiré, la boule en vraie grandeur. La photo suit la main : la caméra va dans l'autre sens.
const PAR_LA_BOULE = { az: 0.62, el: 0.5 };
const PAR_LA_PHOTO = { az: -0.34, el: -0.28 };
// Un cran de molette : une fraction de plan, et le repos après lequel elle est lâchée.
const CRAN = 0.24;
const REPOS = 260;

export function gestes({ limites, surLaBoule, echelle, debut, tient, lache, refuse }) {
  let main = null,
    repos = 0;
  const ferme = ([a, b]) => a === b;

  function demander() {
    const lim = limites(),
      { az } = lim,
      bute = Boolean(az) && (main.brute.az < az[0] - BUTEE.dite || main.brute.az > az[1] + BUTEE.dite);
    main.brute = borner(main.brute, { ...lim, az: az && [az[0] - BUTEE.jeu, az[1] + BUTEE.jeu] });
    if (lim.seul && !main.sens) return;
    const brute = borner(main.brute, lim);
    // (Un seul mouvement : le sens tenu part d'où il en était, les autres reviennent.)
    tient(tenue(lim.seul ? { az: 0, el: 0, pres: 0, [main.sens]: brute[main.sens] } : brute, lim), main.sens, bute);
  }
  /** Le sens que la main a choisi ; '' tant qu'elle hésite, ou s'il est fermé (elle le sait alors). */
  function choisir(x, y) {
    if (Math.hypot(x, y) < CHOIX) return '';
    const sens = Math.abs(x) >= Math.abs(y) ? 'az' : 'el';
    if (!ferme(limites()[sens] ?? [0, 1])) return sens;
    refuse(sens);
    return '';
  }
  function saisir(quoi) {
    clearTimeout(repos);
    main = { quoi, sens: quoi === 'loin' ? 'pres' : '', brute: { ...debut(quoi) }, x: 0, y: 0 };
  }
  function lacher() {
    clearTimeout(repos);
    if (!main) return;
    main = null;
    lache();
  }
  function tirer(dx, dy, par) {
    main.x += dx;
    main.y += dy;
    if (limites().seul) main.sens ||= choisir(main.x, main.y);
    main.brute.az += dx * par.az;
    main.brute.el -= dy * par.el;
    demander();
  }
  /** Suit la main jusqu'à ce qu'elle lâche ; `avance(evenement, dx, dy)`. Sans mouvement, rien n'a eu lieu. */
  function suivre(evenement, quoi, avance) {
    let { clientX: x, clientY: y } = evenement;
    const id = evenement.pointerId,
      bouger = e => {
        if (e.pointerId !== id) return;
        if (!main) {
          if (Math.hypot(e.clientX - x, e.clientY - y) < JEU) return;
          saisir(quoi);
        }
        avance(e, e.clientX - x, e.clientY - y);
        [x, y] = [e.clientX, e.clientY];
      },
      finir = e => {
        if (e.pointerId !== id) return;
        removeEventListener('pointermove', bouger);
        removeEventListener('pointerup', finir);
        removeEventListener('pointercancel', finir);
        lacher();
      };
    addEventListener('pointermove', bouger);
    addEventListener('pointerup', finir);
    addEventListener('pointercancel', finir);
  }
  const surLaCamera = (_, dx, dy) => tirer(dx / echelle(), dy / echelle(), PAR_LA_BOULE);
  return {
    /** La caméra tenue par la photo. */
    tirerLaPhoto(evenement) {
      if (!evenement.button) suivre(evenement, 'tour', (_, dx, dy) => tirer(dx, dy, PAR_LA_PHOTO));
    },
    /** Le bouton tiré : la main tient déjà la caméra qui en sort. */
    tirerLeBouton(evenement) {
      suivre(evenement, 'tour', surLaCamera);
    },
    /** La boule elle-même : la caméra, ou l'anneau, selon où elle est saisie. */
    prendre(evenement) {
      if (evenement.button) return;
      const quoi = prise(...surLaBoule(evenement));
      if (quoi === 'tour') return suivre(evenement, quoi, surLaCamera);
      if (quoi !== 'loin') return;
      if (ferme(limites().pres)) return refuse('pres');
      const tourner = e => {
        const degres = angleDe(...surLaBoule(e));
        // (Tout en bas, l'anneau est ouvert : la poignée ne saute pas d'un bout à l'autre.)
        if (Math.abs(degres) < 178) main.brute.pres = distanceA(degres, limites().pres);
        demander();
      };
      saisir(quoi);
      tourner(evenement);
      suivre(evenement, quoi, tourner);
    },
    molette(evenement) {
      evenement.preventDefault();
      if (ferme(limites().pres)) return refuse('pres');
      if (main && main.quoi !== 'loin') return;
      if (!main) saisir('loin');
      main.brute.pres -= Math.sign(evenement.deltaY) * CRAN;
      demander();
      clearTimeout(repos);
      repos = setTimeout(lacher, REPOS);
    },
    fermer: () => {
      clearTimeout(repos);
      main = null;
    },
  };
}
