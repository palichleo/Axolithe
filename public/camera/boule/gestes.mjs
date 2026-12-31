/**
 * La main sur la caméra : tirer (la boule, ce qu'on attrape dans l'image, ou le bouton d'où elle sort), tourner l'anneau, la molette, le clavier. Rien
 * n'est dessiné ici ; ce que la main demande est rendu en poses (pose.mjs).
 *
 *   debut(quoi) : elle vient de saisir ('tour', 'loin' ; 'decor' ou 'sujet' dans l'image) ; rend la pose d'où l'on part.
 *   tient(pose, sens, bute) : la pose tenue. `sens` : celui que garde un modèle à un seul mouvement, '' sinon ; `bute` : elle
 *     tire plus loin que le modèle ne tourne.
 *   echelle() : la taille de la boule, 1 en vraie grandeur : plus petite, le même geste tourne autant.
 *   lache() : elle a lâché.   refuse(sens) : elle tire dans un sens fermé.
 */
import { angleDe, distanceA, prise } from './dessin.mjs';
import { borner, redresser, seule, tenue } from './pose.mjs';

// Un clic qui tremble n'est pas un geste.
const JEU = 3;
// À partir d'ici, le sens d'un modèle à un seul mouvement est choisi.
const CHOIX = 6;
// Un peu de jeu au bout : la main sent la butée, puis elle se dit (degrés).
const BUTEE = { jeu: 14, dite: 5 };
// Des degrés par point tiré, vers la droite et vers le bas, la boule en vraie grandeur. L'image suit la main : la caméra va dans l'autre sens.
const PAR_LA_BOULE = [0.62, -0.5];
const PAR_L_IMAGE = [-0.34, 0.28];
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
    if (lim.seul) tient(tenue(seule(brute, main.sens), lim), main.sens, bute);
    else tient(tenue(main.droit ? redresser(brute, main.base, lim.sens[main.quoi]) : brute, lim), '', bute);
  }
  /** Le sens que la main a choisi ; '' tant qu'elle hésite, ou s'il est fermé (elle le sait alors). */
  function choisir(x, y) {
    if (Math.hypot(x, y) < CHOIX) return '';
    const sens = limites().sens[main.quoi][Math.abs(x) >= Math.abs(y) ? 0 : 1];
    if (!ferme(limites()[sens] ?? [0, 1])) return sens;
    refuse(sens);
    return '';
  }
  /** `droit` : tiré à peu près droit, il va droit (ce qu'on attrape dans l'image). */
  function saisir(quoi, droit = false) {
    clearTimeout(repos);
    const base = { ...debut(quoi) };
    main = { quoi, droit, base, sens: quoi === 'loin' ? 'pres' : '', brute: { ...base }, x: 0, y: 0 };
  }
  function lacher() {
    clearTimeout(repos);
    if (!main) return;
    main = null;
    lache();
  }
  function tirer(dx, dy, [aDroite, enBas]) {
    const { sens, seul } = limites(),
      [cote, haut] = sens[main.quoi];
    main.x += dx;
    main.y += dy;
    if (seul) main.sens ||= choisir(main.x, main.y);
    main.brute[cote] += dx * aDroite;
    main.brute[haut] += dy * enBas;
    demander();
  }
  /** Suit la main jusqu'à ce qu'elle lâche ; `avance(evenement, dx, dy)`. Sans mouvement, rien n'a eu lieu. */
  function suivre(evenement, quoi, avance, droit = false) {
    let { clientX: x, clientY: y } = evenement;
    const id = evenement.pointerId,
      bouger = e => {
        if (e.pointerId !== id) return;
        if (!main) {
          if (Math.hypot(e.clientX - x, e.clientY - y) < JEU) return;
          saisir(quoi, droit);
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
    /**
     * La caméra tenue par l'image : elle tourne comme par la boule. `quoi`, `parPoint(pres)` : ce qu'on y a attrapé, et de combien de degrés
     * il faut aller pour qu'il suive la main point pour point, à cette distance.
     */
    tirerLImage(evenement, quoi = 'tour', parPoint = null) {
      if (evenement.button) return;
      const par = () => (parPoint ? [-parPoint(main.brute.pres), parPoint(main.brute.pres)] : PAR_L_IMAGE);
      suivre(evenement, quoi, (_, dx, dy) => tirer(dx, dy, par()), Boolean(parPoint));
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
