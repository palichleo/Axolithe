/**
 * La mascotte dans une page : `const m = mascotte({ petit: true })`, puis `m.element` où l'on veut, et `m.va(…)`, `m.regarde(…)`
 * (mascotte/corps.mjs). Elle suit la souris toute seule. Rien à arrêter : hors de l'écran, cachée ou retirée, elle ne bouge plus. Au pas de
 * la page (cadence.mjs) ; avec « moins d'animations », une image fixe, refaite quand son humeur ou la souris change. Elle ne se dessine
 * que la première fois qu'on la voit.
 */
import { attenteDe, creneau, maintenant } from './cadence.mjs';
import { Mascotte } from './mascotte/corps.mjs';
import { dessin } from './mascotte/dessin.mjs';

export function mascotte(but = {}, vue = globalThis) {
  const element = vue.document.createElement('span'),
    calme = vue.matchMedia?.('(prefers-reduced-motion: reduce)') ?? { matches: false };
  element.className = 'mascotte';
  let elle = null,
    visible = false,
    demande = 0,
    dernier = 0;
  function naitre() {
    element.innerHTML = dessin();
    element.firstElementChild.style.cssText = 'display: block; width: 100%; height: 100%; overflow: visible';
    elle = new Mascotte(element.firstElementChild, { calme: calme.matches });
    elle.va(but, true);
  }
  function image(heure) {
    demande = 0;
    if (!visible || vue.document.hidden) return;
    elle.pas(Math.min(0.05, Math.max(0, heure - dernier) / 1000));
    dernier = heure;
    if (!elle.calme) demande = vue.setTimeout(() => (demande = vue.requestAnimationFrame(image)), attenteDe(creneau(heure) + 1, maintenant(vue, heure)));
  }
  function reveiller() {
    if (demande || !visible || vue.document.hidden) return;
    demande = vue.requestAnimationFrame(image);
  }
  new vue.IntersectionObserver(entrees => {
    visible = entrees.at(-1).isIntersecting;
    if (visible && !elle) naitre();
    reveiller();
  }).observe(element);
  vue.document.addEventListener('visibilitychange', reveiller);
  calme.addEventListener?.('change', () => {
    if (elle) elle.calme = calme.matches;
    reveiller();
  });
  vue.addEventListener?.('pointermove', ({ clientX, clientY }) => {
    elle?.regarde([clientX, clientY]);
    reveiller();
  });
  return {
    element,
    /** Ce qu'elle fait maintenant (mascotte/corps.mjs) ; `toutDeSuite` : sans y aller, déjà arrivée. */
    va(neuf, toutDeSuite) {
      if (elle) elle.va(neuf, toutDeSuite);
      else but = { ...but, ...neuf };
      reveiller();
    },
  };
}
