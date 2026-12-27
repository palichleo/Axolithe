/**
 * Un nombre d'une feuille de calcul : il se tape, se pousse avec ↑ et ↓ (Maj : de dix en dix), ou se tire à gauche et à droite. La page
 * ne sait pas de combien il avance ni ce qu'il devient : elle le demande, et montre ce qu'on lui rend.
 */
import { noeud } from '../composants/noeud.mjs';

/** Un cran tous les tant de points ; en dessous de `SEUIL`, le doigt n'a pas bougé : on écrit. */
const CRAN = 7,
  SEUIL = 4;

/** `gestes` : `taper(texte)`, `pousser(crans)`, `quitter()` ; `nom` : à voix haute. */
export function champNombre({ nom, unite = '', gestes }) {
  const champ = noeud('input', { inputmode: 'decimal', autocomplete: 'off', spellcheck: 'false', 'aria-label': unite ? `${nom}, en ${unite}` : nom }),
    mesure = noeud('span', { texte: unite }),
    element = noeud('label', { classe: 'nombre' }, champ, unite && mesure);
  let fige = false,
    tire = null;

  const ecrit = () => document.activeElement === champ && !tire;
  champ.oninput = () => gestes.taper(champ.value);
  champ.onblur = () => gestes.quitter();
  champ.onkeydown = evenement => {
    const sens = { ArrowUp: 1, ArrowDown: -1 }[evenement.key];
    if (sens && !fige) {
      evenement.preventDefault();
      gestes.pousser(sens * (evenement.shiftKey ? 10 : 1));
    } else if (evenement.key === 'Enter') champ.blur();
  };
  champ.onpointerdown = evenement => {
    if (evenement.button || fige || document.activeElement === champ) return;
    evenement.preventDefault();
    tire = { x: evenement.clientX, faits: 0, bouge: false };
    champ.setPointerCapture?.(evenement.pointerId);
  };
  champ.onpointermove = evenement => {
    if (!tire) return;
    const dx = evenement.clientX - tire.x;
    if (!tire.bouge && Math.abs(dx) < SEUIL) return;
    tire.bouge = true;
    element.classList.add('tire');
    const crans = Math.trunc(dx / CRAN),
      de_plus = crans - tire.faits;
    if (!de_plus) return;
    tire.faits = crans;
    gestes.pousser(de_plus * (evenement.shiftKey ? 10 : 1));
  };
  const lacher = evenement => {
    if (!tire) return;
    const { bouge } = tire;
    tire = null;
    element.classList.remove('tire');
    if (bouge || evenement.type === 'pointercancel') return;
    champ.focus();
    champ.select();
  };
  champ.onpointerup = champ.onpointercancel = lacher;

  return {
    element,
    /** `texte` : sa valeur, montrée sauf pendant qu'on l'écrit ; `faux` : ce qui y est tapé n'est pas possible. */
    dire({ texte, bulle = '', faux = false, fige: tenu = false }) {
      fige = tenu;
      if (!ecrit() || tenu) champ.value = texte;
      champ.readOnly = tenu;
      champ.toggleAttribute('aria-invalid', faux);
      element.classList.toggle('faux', faux);
      element.classList.toggle('fige', tenu);
      if (bulle) element.dataset.tip = bulle;
      else delete element.dataset.tip;
    },
    /** Il reprend sa valeur, le clavier avec lui. */
    remettre(texte) {
      champ.value = texte;
      champ.focus();
      champ.select();
    },
  };
}
